using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Native;
using OddSnap.Services;

namespace OddSnap.Capture;

/// <summary>Shows mouse clicks and pressed keys in a recording. Only watches while the recording runs.</summary>
public sealed partial class RecordingInputOverlay : IDisposable
{
    private static readonly TimeSpan ClickDuration = TimeSpan.FromMilliseconds(450);
    private static readonly TimeSpan KeyDuration = TimeSpan.FromMilliseconds(1500);
    private static readonly TimeSpan KeyFade = TimeSpan.FromMilliseconds(250);
    private static readonly Color LeftClick = Color.FromArgb(255, 200, 0);
    private static readonly Color OtherClick = Color.FromArgb(60, 150, 255);

    private readonly bool _clicks;
    private readonly RecordingKeys? _keys;
    private readonly object _gate = new();
    private readonly List<Click> _recentClicks = [];
    private readonly RecordedKeys _pressed;
    private long _lastKey;

    private sealed record Click(Point Position, bool Left, long Time) { public bool Held { get; set; } = true; }

    public RecordingInputOverlay(bool clicks, RecordingKeys? keys, bool watch = true)
    {
        _clicks = clicks;
        _keys = keys;
        _pressed = new RecordedKeys(keys ?? RecordingKeys.Shortcuts);
        if (watch)
            StartWatching();
    }

    private partial void StartWatching();
    private partial void StopWatching();

    internal void AddClick(Point position, bool left)
    {
        lock (_gate)
        {
            _recentClicks.RemoveAll(click => !click.Held && Stopwatch.GetElapsedTime(click.Time) > ClickDuration);
            _recentClicks.Add(new Click(position, left, Stopwatch.GetTimestamp()));
        }
    }

    internal void ReleaseClicks()
    {
        lock (_gate)
            _recentClicks.ForEach(click => click.Held = false);
    }

    internal void AddKey(uint modifiers, uint key, string? typed)
    {
        lock (_gate)
        {
            bool fresh = Stopwatch.GetElapsedTime(_lastKey) > KeyDuration;
            if (_pressed.Add(modifiers, key, typed, fresh))
                _lastKey = Stopwatch.GetTimestamp();
        }
    }

    /// <summary>What there is to show at one moment, in the picture.</summary>
    internal sealed record Moment(Size Picture, ClickMark[] Clicks, string Keys, float KeysOpacity)
    {
        // Big enough to read when a large recording is watched in a small player.
        public float Scale => Math.Clamp(Math.Min(Picture.Width, Picture.Height) / 900f, 0.8f, 2.2f);

        /// <summary>Everything that <see cref="RecordingInputOverlay.Draw(Graphics, Moment)"/> can cover.</summary>
        public IEnumerable<Rectangle> GetAreas()
        {
            int reach = (int)Math.Ceiling(40 * Scale);
            foreach (var click in Clicks)
                yield return new Rectangle(click.At.X - reach, click.At.Y - reach, reach * 2, reach * 2);
            if (Keys.Length > 0)
            {
                int height = (int)Math.Ceiling(120 * Scale);
                yield return new Rectangle(0, Picture.Height - height, Picture.Width, height);
            }
        }
    }

    internal readonly record struct ClickMark(Point At, bool Left, bool Held, float Progress);

    /// <summary>Draws what is happening now. <paramref name="region"/> is the recorded part of the desktop.</summary>
    public void Draw(Graphics graphics, Rectangle region)
    {
        if (Observe(region) is { } now)
            Draw(graphics, now);
    }

    /// <summary>What is happening now, or null when that is nothing.</summary>
    internal Moment? Observe(Rectangle region)
    {
        Click[] clicks;
        string keys;
        TimeSpan keyAge;
        lock (_gate)
        {
            clicks = _recentClicks.Where(click => click.Held || Stopwatch.GetElapsedTime(click.Time) < ClickDuration).ToArray();
            keys = _pressed.Text;
            keyAge = Stopwatch.GetElapsedTime(_lastKey);
        }

        bool showKeys = keys.Length > 0 && _lastKey != 0 && keyAge < KeyDuration;
        if (clicks.Length == 0 && !showKeys)
            return null;

        return new Moment(region.Size, clicks.Select(click => Observe(click, region)).ToArray(),
            showKeys ? keys : "", (float)Math.Clamp((KeyDuration - keyAge) / KeyFade, 0, 1));
    }

    private static ClickMark Observe(Click click, Rectangle region)
    {
        var at = click.Held && User32.GetCursorPos(out var cursor) ? new Point(cursor.X, cursor.Y) : click.Position;
        return new ClickMark(new Point(at.X - region.X, at.Y - region.Y), click.Left, click.Held,
            (float)Math.Clamp(Stopwatch.GetElapsedTime(click.Time) / ClickDuration, 0, 1));
    }

    internal static void Draw(Graphics graphics, Moment moment)
    {
        var state = graphics.Save();
        graphics.SmoothingMode = SmoothingMode.AntiAlias;
        graphics.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
        foreach (var click in moment.Clicks)
            DrawClick(graphics, click, moment.Scale);
        if (moment.Keys.Length > 0)
            DrawKeys(graphics, moment.Keys, moment.Picture, moment.Scale, moment.KeysOpacity);
        graphics.Restore(state);
    }

    private static void DrawClick(Graphics graphics, ClickMark click, float scale)
    {
        float progress = click.Progress;
        float eased = 1 - (1 - progress) * (1 - progress);
        float x = click.At.X, y = click.At.Y;
        var color = click.Left ? LeftClick : OtherClick;

        if (click.Held)
        {
            float held = 17 * scale;
            using var fill = new SolidBrush(Color.FromArgb(110, color));
            graphics.FillEllipse(fill, x - held, y - held, held * 2, held * 2);
        }

        if (progress < 1)
        {
            float radius = (12 + 22 * eased) * scale;
            using var ring = new Pen(Color.FromArgb((int)(230 * (1 - progress)), color), 4 * scale);
            graphics.DrawEllipse(ring, x - radius, y - radius, radius * 2, radius * 2);
        }
    }

    private static void DrawKeys(Graphics graphics, string keys, Size region, float scale, float opacity)
    {
        using var font = new Font("Segoe UI Semibold", 26 * scale, GraphicsUnit.Pixel);
        using var format = new StringFormat(StringFormat.GenericTypographic) { FormatFlags = StringFormatFlags.NoWrap | StringFormatFlags.MeasureTrailingSpaces };
        var size = graphics.MeasureString(keys, font, PointF.Empty, format);
        float padX = 18 * scale, padY = 9 * scale;
        float width = size.Width + padX * 2, height = size.Height + padY * 2;
        // A narrow recording shrinks the text instead of cutting it off.
        float fit = Math.Min(1, (region.Width - 16) / width);
        graphics.TranslateTransform(region.Width / 2f, region.Height - 28 * scale - height * fit);
        graphics.ScaleTransform(fit, fit);

        using var path = WindowsDockRenderer.RoundedRect(new RectangleF(-width / 2, 0, width, height), Look.SurfaceRadius * scale);
        using var back = new SolidBrush(Color.FromArgb((int)(225 * opacity), 24, 24, 24));
        using var ink = new SolidBrush(Color.FromArgb((int)(255 * opacity), 255, 255, 255));
        graphics.FillPath(back, path);
        graphics.DrawString(keys, font, ink, -size.Width / 2, padY, format);
    }

    public void Dispose() => StopWatching();
}

/// <summary>Decides which key presses a recording shows, and how.</summary>
internal sealed class RecordedKeys(RecordingKeys keys)
{
    private const int MaxTyped = 28;
    private string _shown = "";
    private bool _typing;
    private int _times;

    public string Text => _times > 1 ? $"{_shown} ×{_times}" : _shown;

    /// <param name="typed">The text the key types, when everything is shown.</param>
    /// <param name="fresh">Whether the last key is no longer on screen.</param>
    /// <returns>False when this key is not shown.</returns>
    public bool Add(uint modifiers, uint key, string? typed, bool fresh)
    {
        if (key is 0x10 or 0x11 or 0x12 or 0x5B or 0x5C or (>= 0xA0 and <= 0xA5) or 0x14 or 0x90 or 0x91)
            return false; // a modifier or lock key by itself

        // AltGr counts as Ctrl+Alt, but types a character.
        bool shortcut = (modifiers & (User32.MOD_CONTROL | User32.MOD_ALT | User32.MOD_WIN)) != 0 && typed is null;
        bool named = key is 0x08 or 0x09 or 0x0D or 0x1B or (>= 0x21 and <= 0x28) or 0x2C or 0x2D or 0x2E or (>= 0x70 and <= 0x87);
        if (shortcut || named)
        {
            string name = HotkeyFormatter.Format(modifiers, key).Replace("+", " + ");
            _times = !fresh && !_typing && name == _shown ? _times + 1 : 1;
            _shown = name;
            _typing = false;
            return true;
        }

        if (keys != RecordingKeys.All || typed is null)
            return false;

        _shown = fresh || !_typing ? typed : _shown + typed;
        if (_shown.Length > MaxTyped)
            _shown = _shown[^MaxTyped..];
        _typing = true;
        _times = 1;
        return true;
    }
}
