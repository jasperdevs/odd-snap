using System.Drawing;
using System.IO;
using OddSnap.Services;

namespace OddSnap.SystemCheck;

/// <summary>A history as people have it, for the pictures: bright and dark captures, some of them uploaded.</summary>
internal static class Samples
{
    public static void Fill(HistoryService history, string folder)
    {
        Directory.CreateDirectory(folder);
        (string Name, Size Size, Color Page, Color Bar, string? Host)[] pictures =
        [
            ("Report.png", new(1280, 800), Color.White, Color.SteelBlue, "Imgur"),
            ("Terminal at night.png", new(900, 600), Color.FromArgb(24, 26, 32), Color.SeaGreen, null),
            ("Phone.png", new(390, 844), Color.FromArgb(250, 244, 232), Color.Tomato, null),
            ("A long name of a screenshot that does not fit on the card.png", new(1920, 420), Color.FromArgb(238, 240, 246), Color.MediumPurple, "Catbox"),
            ("Sketch.png", new(640, 640), Color.White, Color.Goldenrod, null),
        ];
        foreach (var (name, size, page, bar, host) in pictures)
        {
            var entry = history.TrackExistingCapture(Draw(Path.Combine(folder, name), size, page, bar), size.Width, size.Height);
            if (host is null)
                continue;
            (entry.UploadProvider, entry.UploadUrl) = (host, "https://example.com/" + Path.GetFileNameWithoutExtension(name)[..6].Trim());
            history.SaveEntry(entry);
        }

        // What a file is goes by its name here, so a picture will do.
        history.TrackExistingCapture(Draw(Path.Combine(folder, "Bright clip.gif"), new(800, 500), Color.White, Color.SteelBlue), 800, 500, HistoryKind.Gif);
        history.TrackExistingCapture(Draw(Path.Combine(folder, "Dark clip.gif"), new(800, 500), Color.FromArgb(24, 26, 32), Color.SeaGreen), 800, 500, HistoryKind.Gif, "Imgur");
        history.SaveOcrEntry("The quick brown fox jumps over the lazy dog.\nPack my box with five dozen liquor jugs.");
        history.SaveOcrEntry("Meeting moved to Thursday, 10:30");
        foreach (var color in (string[])["#1E40AF", "#F97316", "#16A34A", "#FFFFFF"])
            history.SaveColorEntry(color);
        history.SaveCodeEntry("https://getoddsnap.com/", "QR_CODE");
    }

    private static string Draw(string path, Size size, Color page, Color bar)
    {
        using var picture = new Bitmap(size.Width, size.Height);
        using (var graphics = Graphics.FromImage(picture))
        {
            graphics.Clear(page);
            using var ink = new SolidBrush(bar);
            graphics.FillRectangle(ink, 0, 0, size.Width, 48);
            using var lines = new SolidBrush(Color.FromArgb(90, bar));
            for (int y = 90; y < size.Height - 30; y += 42)
                graphics.FillRectangle(lines, 32, y, (size.Width - 64) * (60 + y % 41) / 100, 16);
        }

        using var file = File.Create(path);
        picture.Save(file, System.Drawing.Imaging.ImageFormat.Png);
        return path;
    }
}
