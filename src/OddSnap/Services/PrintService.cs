using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Printing;
using System.Windows.Forms;

namespace OddSnap.Services;

/// <summary>Prints a capture through the Windows print dialog.</summary>
internal static class PrintService
{
    /// <summary>Hundredths of an inch, which is what Windows measures paper in.</summary>
    private const float PixelSize = 100f / 96f;
    private const int Margin = 40;

    /// <summary>The part of the sheet to print on. Labels and receipts get a smaller margin, or nothing would be left of them.</summary>
    internal static RectangleF Inside(SizeF sheet)
    {
        float x = Math.Min(Margin, sheet.Width / 10), y = Math.Min(Margin, sheet.Height / 10);
        return new RectangleF(x, y, sheet.Width - 2 * x, sheet.Height - 2 * y);
    }

    /// <summary>What goes on one sheet: a part of the picture, and where.</summary>
    internal readonly record struct Sheet(RectangleF Part, RectangleF Place);

    /// <summary>Asks for a printer and prints. Takes ownership of <paramref name="picture"/>.</summary>
    /// <param name="owner">The window that asks, on the same thread. The dialog stays in front of it.</param>
    /// <returns>False when the user cancelled.</returns>
    public static bool Print(Bitmap picture, IWin32Window? owner = null)
    {
        var document = CreateDocument(picture);
        using var dialog = new PrintDialog { Document = document, UseEXDialog = true };
        if (dialog.ShowDialog(owner) != DialogResult.OK)
        {
            document.Dispose();
            picture.Dispose();
            return false;
        }

        // Windows spools in the background, but large pictures take a moment to get there.
        _ = Task.Run(() =>
        {
            using (picture)
            using (document)
            {
                try
                {
                    document.Print();
                }
                catch (Exception ex)
                {
                    AppDiagnostics.LogError("print", ex);
                    UI.ToastWindow.ShowError("Printing failed", ex.Message);
                }
            }
        });
        return true;
    }

    internal static PrintDocument CreateDocument(Bitmap picture)
    {
        var document = new PrintDocument { DocumentName = "OddSnap", PrintController = new StandardPrintController() };
        document.DefaultPageSettings.Landscape = picture.Width > picture.Height;
        int page = 0;
        document.BeginPrint += (_, _) => page = 0;
        document.PrintPage += (_, e) =>
        {
            var sheets = Arrange(picture.Size, Inside(e.PageBounds.Size));
            Draw(e.Graphics!, picture, sheets[page], new PointF(e.PageSettings.HardMarginX, e.PageSettings.HardMarginY));
            e.HasMorePages = ++page < sheets.Count;
        };
        return document;
    }

    /// <param name="start">Where on the paper the printer starts: it cannot reach the edge, and measures from there.</param>
    internal static void Draw(Graphics g, Bitmap picture, Sheet sheet, PointF start)
    {
        g.InterpolationMode = InterpolationMode.HighQualityBicubic;
        g.PixelOffsetMode = PixelOffsetMode.HighQuality;
        g.TranslateTransform(-start.X, -start.Y);
        g.DrawImage(picture, sheet.Place, sheet.Part, GraphicsUnit.Pixel);
    }

    /// <summary>Fits the picture on the paper without enlarging it. Very long ones, like scrolling captures, go on several sheets.</summary>
    internal static IReadOnlyList<Sheet> Arrange(Size picture, RectangleF paper)
    {
        float whole = Math.Min(PixelSize, Math.Min(paper.Width / picture.Width, paper.Height / picture.Height));
        float wide = Math.Min(PixelSize, paper.Width / picture.Width);
        // Only when one sheet would make it less than half as large as it could be.
        float scale = whole * 2 < wide ? wide : whole;
        float width = picture.Width * scale, left = paper.X + (paper.Width - width) / 2;
        var sheets = new List<Sheet>();
        for (float done = 0; done < picture.Height - 0.5f;)
        {
            float part = Math.Min(picture.Height - done, paper.Height / scale);
            sheets.Add(new Sheet(new RectangleF(0, done, picture.Width, part), new RectangleF(left, paper.Y, width, part * scale)));
            done += part;
        }

        return sheets;
    }
}
