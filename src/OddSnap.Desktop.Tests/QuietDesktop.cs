using System.Drawing;
using System.Windows.Forms;
using OddSnap.Toolkit;
using Monitor = OddSnap.Toolkit.Monitor;

namespace OddSnap.Desktop.Tests;

/// <summary>A system with one monitor, where nothing happens.</summary>
internal sealed class QuietDesktop : IDesktop
{
    private sealed class Nothing : IDisposable
    {
        public void Dispose() { }
    }

    public string Name => "Test";
    public IReadOnlyList<Monitor> Monitors { get; } = [new Monitor("Display", new Rectangle(0, 0, 1920, 1080), new Rectangle(0, 0, 1920, 1040), 1, true)];
    public Point PointerPosition { get; private set; } = new(900, 500);
    public void MovePointer(Point position) => PointerPosition = position;
    public PointerPicture? GetPointer() => null;

    public CaptureResult Capture(Rectangle area, bool pointer = false)
    {
        var picture = new Bitmap(area.Width, area.Height);
        using var graphics = Graphics.FromImage(picture);
        graphics.Clear(Color.SteelBlue);
        return new CaptureResult(picture, false);
    }

    public Bitmap? CaptureWindow(nint window) => null;
    public bool CanCapture => true;
    public void AskToCapture() { }
    public IReadOnlyList<DesktopWindow> GetWindows() => [];
    public nint ActiveWindow => 0;
    public void Activate(nint window) { }
    public void SetClickThrough(nint window, bool on) { }
    public bool SetExcludedFromCapture(nint window, bool excluded) => true;
    public void SetAboveEverything(nint window, Rectangle bounds) { }
    public List<nint> Free { get; } = [];
    public void SetFree(nint window) => Free.Add(window);
    public bool TipsTakeTheMouse { get; set; }
    public bool BlendsWindows { get; set; } = true;
    public Dictionary<nint, IReadOnlyList<Rectangle>> Shapes { get; } = [];
    public void SetShape(nint window, IReadOnlyList<Rectangle> parts) => Shapes[window] = parts;

    public sealed record QuietFlash(Rectangle Area, Point[]? Outline, bool IsWindow, TimeSpan Length, Func<TimeSpan, double> Level) : IDisposable
    {
        public bool HasEnded { get; private set; }
        public void Dispose() => HasEnded = true;
    }

    public List<QuietFlash> Flashes { get; } = [];
    public Action? OnFlash { get; set; }

    public IDisposable? Flash(Rectangle area, Point[]? outline, bool isWindow, TimeSpan length, Func<TimeSpan, double> level)
    {
        OnFlash?.Invoke();
        Flashes.Add(new QuietFlash(area, outline, isWindow, length, level));
        return Flashes[^1];
    }

    public IDisposable? RegisterHotkey(uint modifiers, uint key, Action pressed, string? name = null) => new Nothing();
    public IDisposable? WatchInput(Action<Point, MouseButtons, bool> mouse, Action<uint, uint, string?> key) => null;
    public bool IsKeyDown(uint key) => false;
    public bool CanScrollWheel => true;

    public void ScrollWheel(int amount) { }
    public IScreenStream OpenStream(Rectangle area, bool pointer) => throw new NotSupportedException();
    public IReadOnlyList<Rectangle> GetWindowParts(nint window, Point point) => [];
    public IDisposable KeepAwake(string reason) => new Nothing();
    public void MoveToTrash(string path) => throw new NotSupportedException();
    public void ShowInFolder(string path) => throw new NotSupportedException();
    public void Notify(string title, string text) { }
    public string? WallpaperPath => null;
    public bool ReducesMotion { get; set; } = true;
    public GlassKind Glass { get; set; }
    public bool HasControls { get; set; }
    public bool HasControl(ControlKind kind) => HasControls;
    public bool IsDark { get; set; } = true;
    public Color? Accent { get; set; } = Color.FromArgb(0x35, 0x84, 0xE4);
#pragma warning disable CS0067
    public event Action? LookChanged;
#pragma warning restore CS0067
}
