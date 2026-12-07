using System.Drawing;
using System.Globalization;
using System.IO;
using System.Text;

namespace OddSnap.Services;

/// <summary>A line of text and when it is said.</summary>
internal sealed record Caption(TimeSpan From, TimeSpan To, string Text);

/// <summary>Writes captions as files: one to draw them on a video, one to use elsewhere.</summary>
internal static class CaptionTrack
{
    private const string FontName = "Segoe UI Semibold";

    /// <summary>Captions as they come in the finished recording: shifted by cuts and speed, without those that are gone.</summary>
    public static IReadOnlyList<Caption> ForResult(IEnumerable<Caption> captions, RecordingTimeline timeline) => captions
        .Where(caption => caption.Text.Trim().Length > 0)
        .Select(caption => new Caption(timeline.ToResult(caption.From), timeline.ToResult(caption.To), caption.Text.Trim()))
        .Where(caption => caption.To - caption.From >= TimeSpan.FromMilliseconds(120))
        .ToArray();

    public static string ToSrt(IReadOnlyList<Caption> captions)
    {
        var text = new StringBuilder();
        for (int i = 0; i < captions.Count; i++)
            text.Append(i + 1).Append('\n').Append(Srt(captions[i].From)).Append(" --> ").Append(Srt(captions[i].To)).Append('\n').Append(captions[i].Text).Append("\n\n");
        return text.ToString();

        static string Srt(TimeSpan time) => time.ToString(@"hh\:mm\:ss\,fff", CultureInfo.InvariantCulture);
    }

    /// <summary>White text on a dark rounded box near the bottom, sized for the video.</summary>
    public static string ToAss(IReadOnlyList<Caption> captions, Size video)
    {
        // In script units, so the video may still be scaled afterwards.
        float size = FontSize(video);
        var text = new StringBuilder(
            $"""
            [Script Info]
            ScriptType: v4.00+
            PlayResX: {video.Width}
            PlayResY: {video.Height}
            WrapStyle: 2
            ScaledBorderAndShadow: yes

            [V4+ Styles]
            Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
            Style: Box,Arial,20,&H38100F0F,&H0,&H0,&H0,0,0,0,0,100,100,0,0,1,0,0,7,0,0,0,1
            Style: Text,{FontName},{Number(AssSize(size))},&H00FFFFFF,&H0,&H0,&H0,0,0,0,0,100,100,0,0,1,0,0,5,0,0,0,1

            [Events]
            Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text

            """);
        foreach (var caption in captions)
        {
            var layout = Arrange(caption.Text, video);
            string when = $"{Ass(caption.From)},{Ass(caption.To)}";
            text.Append(CultureInfo.InvariantCulture, $"Dialogue: 0,{when},Box,,0,0,0,,{{\\an7\\pos(0,0)\\p1}}{Box(layout.Box, size * 0.35f)}\n");
            for (int i = 0; i < layout.Lines.Length; i++)
                text.Append(CultureInfo.InvariantCulture, $"Dialogue: 1,{when},Text,,0,0,0,,{{\\an5\\pos({Number(layout.Box.X + layout.Box.Width / 2)},{Number(layout.Middle(i))})}}{Escape(layout.Lines[i])}\n");
        }

        return text.ToString();

        static string Ass(TimeSpan time) => time.ToString(@"h\:mm\:ss\.ff", CultureInfo.InvariantCulture);
    }

    /// <summary>How a caption is laid out on a picture of the given size. The preview uses the same.</summary>
    public sealed record Layout(string[] Lines, RectangleF Box, float FontSize, float LineHeight, float Padding)
    {
        public float Middle(int line) => Box.Y + Padding + LineHeight * (line + 0.5f);
    }

    public static Layout Arrange(string text, Size video)
    {
        float size = FontSize(video), line = size * 1.3f, room = video.Width * 0.86f;
        using var font = new Font(FontName, size, GraphicsUnit.Pixel);
        using var picture = new Bitmap(1, 1);
        using var g = Graphics.FromImage(picture);
        float Width(string part) => g.MeasureString(part, font, PointF.Empty, StringFormat.GenericTypographic).Width;

        var lines = new List<string>();
        string current = "";
        foreach (var (word, space) in SplitWords(text))
        {
            string longer = current.Length == 0 ? word : current + space + word;
            if (current.Length > 0 && Width(longer) > room - size * 1.4f)
            {
                lines.Add(current);
                longer = word;
            }

            current = longer;
        }

        lines.Add(current);
        float padding = size * 0.32f, width = Math.Min(video.Width, lines.Max(Width) + size * 1.2f), height = lines.Count * line + padding * 2;
        return new Layout([.. lines], new RectangleF((video.Width - width) / 2, video.Height - height - video.Height * 0.055f, width, height), size, line, padding);
    }

    /// <summary>Languages without spaces can break anywhere.</summary>
    private static IEnumerable<(string Word, string Space)> SplitWords(string text)
    {
        foreach (string word in text.Split([' ', '\r', '\n', '\t'], StringSplitOptions.RemoveEmptyEntries))
        {
            if (word.Length <= 20)
            {
                yield return (word, " ");
                continue;
            }

            string space = " ";
            foreach (string piece in Read(StringInfo.GetTextElementEnumerator(word)))
            {
                yield return (piece, space);
                space = "";
            }
        }

        static IEnumerable<string> Read(TextElementEnumerator elements)
        {
            while (elements.MoveNext())
                yield return elements.GetTextElement();
        }
    }

    private static float FontSize(Size video) => Math.Clamp(Math.Min(video.Height * 0.05f, video.Width * 0.042f), 12f, 96f);

    /// <summary>In these scripts a size is the height of the whole line of the font, not of the letter box.</summary>
    private static float AssSize(float pixels)
    {
        using var family = new FontFamily(FontName);
        return pixels * (family.GetCellAscent(FontStyle.Regular) + family.GetCellDescent(FontStyle.Regular)) / family.GetEmHeight(FontStyle.Regular);
    }

    private static string Box(RectangleF r, float radius)
    {
        radius = Math.Min(radius, Math.Min(r.Width, r.Height) / 2);
        float k = radius * 0.4477f;
        string P(float x, float y) => Number(x) + " " + Number(y);
        return $"m {P(r.Left + radius, r.Top)} l {P(r.Right - radius, r.Top)} b {P(r.Right - k, r.Top)} {P(r.Right, r.Top + k)} {P(r.Right, r.Top + radius)} " +
            $"l {P(r.Right, r.Bottom - radius)} b {P(r.Right, r.Bottom - k)} {P(r.Right - k, r.Bottom)} {P(r.Right - radius, r.Bottom)} " +
            $"l {P(r.Left + radius, r.Bottom)} b {P(r.Left + k, r.Bottom)} {P(r.Left, r.Bottom - k)} {P(r.Left, r.Bottom - radius)} " +
            $"l {P(r.Left, r.Top + radius)} b {P(r.Left, r.Top + k)} {P(r.Left + k, r.Top)} {P(r.Left + radius, r.Top)}";
    }

    /// <summary>Braces start commands and backslashes line breaks, so they become look-alikes.</summary>
    private static string Escape(string text) => text.Replace('\\', '⧵').Replace('{', '❴').Replace('}', '❵');

    private static string Number(float value) => value.ToString("0.##", CultureInfo.InvariantCulture);
}
