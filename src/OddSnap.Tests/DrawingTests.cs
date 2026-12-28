using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.IO.Compression;
using OddSnap.Capture;
using OddSnap.Models;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class DrawingTests
{
    private static Rectangle NoBounds(Annotation _) => Rectangle.Empty;

    private static Annotation[] OneOfEach(Bitmap picture) =>
    [
        new ArrowAnnotation(new(1, 2), new(30, 40), Color.Red) { Weight = 2, HandDrawn = true, Seed = 7 },
        new CurvedArrowAnnotation([new(1, 1), new(5, 9), new(20, 4)], Color.Blue),
        new LineAnnotation(new(3, 3), new(9, 9), Color.Green),
        new RulerAnnotation(new(3, 3), new(9, 9)),
        new DrawStroke([new(1, 1), new(2, 2)], Color.Black),
        new BlurRect(new(1, 2, 30, 40)) { Scale = 1.5f },
        new SpotlightAnnotation(new(1, 2, 30, 40)),
        new HighlightAnnotation(new(1, 2, 30, 40), Color.Yellow),
        new RectShapeAnnotation(new(1, 2, 30, 40), Color.Red, Filled: true),
        new CircleShapeAnnotation(new(1, 2, 30, 40), Color.Red),
        new EraserFill(new(1, 2, 3, 4), Color.White),
        new StepNumberAnnotation(new(5, 5), 3, Color.Red),
        new EmojiAnnotation(new(5, 5), "🍅", 32),
        new MagnifierAnnotation(new(5, 5), new(1, 1, 41, 41)),
        new TextAnnotation(new(5, 5), "Hi \"there\"", 20, Color.Red, true, false, true, false, true, "Segoe UI", 3f, TextBackgroundStyle.Light),
        new ImageAnnotation(new(2, 2, 8, 8), picture, 0.5f),
    ];

    [Fact]
    public void EveryDrawingSurvivesSaving()
    {
        using var onTop = new Bitmap(8, 8);
        onTop.SetPixel(3, 3, Color.Orange);
        var document = new DrawingDocument
        {
            Picture = new Bitmap(60, 50),
            Drawings = OneOfEach(onTop),
            Shown = new Rectangle(10, 20, 60, 50),
            NextStepNumber = 4,
            Backdrop = new AddedBackdrop(new Bitmap(20, 10), new BackdropStyle { Background = "ocean" }, new Rectangle(1, 2, 20, 10)),
            Original = ([1, 2, 3], ".jpg"),
        };
        using var stream = new MemoryStream();
        document.Write(stream, @"C:\a.png");

        stream.Position = 0;
        Assert.Equal(@"C:\a.png", DrawingDocument.ReadSavedAs(stream));
        stream.Position = 0;
        using var back = DrawingDocument.Read(stream);
        Assert.Equal(document.Drawings.Length, back.Drawings.Length);
        for (int i = 0; i < back.Drawings.Length; i++)
        {
            Assert.Equal(document.Drawings[i].GetType(), back.Drawings[i].GetType());
            switch (back.Drawings[i])
            {
                case CurvedArrowAnnotation curve: Assert.Equal(((CurvedArrowAnnotation)document.Drawings[i]).Points, curve.Points); break;
                case DrawStroke stroke: Assert.Equal(((DrawStroke)document.Drawings[i]).Points, stroke.Points); break;
                case ImageAnnotation image: Assert.Equal(Color.Orange.ToArgb(), image.Picture.GetPixel(3, 3).ToArgb()); break;
                case ArrowAnnotation arrow: Assert.Equal((Color.Red.ToArgb(), 2f, true, 7), (arrow.Color.ToArgb(), arrow.Weight, arrow.HandDrawn, arrow.Seed)); break;
                case TextAnnotation text: Assert.Equal(("Hi \"there\"", TextBackgroundStyle.Light), (text.Text, text.BackgroundStyle)); break;
            }
        }

        Assert.Equal((document.Shown, 4, "ocean", new Rectangle(1, 2, 20, 10)), (back.Shown, back.NextStepNumber, back.Backdrop!.Look.Background, back.Backdrop.Placement));
        Assert.Equal([1, 2, 3], back.Original!.Value.File);
    }

    /// <summary>See-through pixels keep the color below them too. The last column is solid.</summary>
    internal static Bitmap Noise(int width, int height)
    {
        var picture = new Bitmap(width, height, PixelFormat.Format32bppArgb);
        var random = new Random(3);
        for (int y = 0; y < height; y++)
            for (int x = 0; x < width; x++)
                picture.SetPixel(x, y, Color.FromArgb(x == width - 1 ? 255 : random.Next(4) * 85, random.Next(256), random.Next(256), random.Next(256)));
        return picture;
    }

    /// <summary>What <see cref="PngCodec"/> makes of the picture, which is many times as fast as Windows, and not packed a second time.</summary>
    internal static void AssertStoredFast(Stream document, string name, Bitmap picture, bool keepInches)
    {
        using var expected = new MemoryStream();
        PngCodec.Write(picture, expected, keepInches);
        using var archive = new ZipArchive(document, ZipArchiveMode.Read, leaveOpen: true);
        var entry = archive.GetEntry(name)!;
        Assert.Equal(expected.Length, entry.Length);
        using var content = entry.Open();
        using var actual = new MemoryStream();
        content.CopyTo(actual);
        Assert.Equal(expected.ToArray(), actual.ToArray());
        Assert.InRange(entry.CompressedLength, entry.Length, entry.Length + entry.Length / 1000 + 64);
    }

    /// <summary>Puts a picture into a document the way OddSnap did before it used <see cref="PngCodec"/>.</summary>
    internal static void StoreLikeBefore(Stream document, string name, Bitmap picture)
    {
        using var archive = new ZipArchive(document, ZipArchiveMode.Update, leaveOpen: true);
        archive.GetEntry(name)!.Delete();
        using var memory = new MemoryStream();
        picture.Save(memory, ImageFormat.Png);
        using var entry = archive.CreateEntry(name, CompressionLevel.NoCompression).Open();
        memory.WriteTo(entry);
    }

    [Theory]
    [InlineData(false)]
    [InlineData(true)]
    public void PicturesKeepEveryPixel(bool writtenBefore)
    {
        using var onTop = Noise(9, 7);
        using var document = new DrawingDocument
        {
            Picture = Noise(41, 150),
            Drawings = [new ImageAnnotation(new(2, 2, 9, 7), new Bitmap(onTop), 1f)],
            Shown = new Rectangle(0, 0, 41, 150),
            Backdrop = new AddedBackdrop(Noise(1, 1), new BackdropStyle { Background = "ocean" }, new Rectangle(0, 0, 1, 1)),
        };
        document.Picture.SetResolution(144, 120); // what new pictures have on a scaled screen
        var image = ((ImageAnnotation)document.Drawings[0]).Picture;
        (string Name, Bitmap Picture)[] pictures = [("picture.png", document.Picture), ("before-background.png", document.Backdrop.Picture), ("0.png", image)];
        using var stream = new MemoryStream();
        document.Write(stream, null);
        foreach (var (name, picture) in pictures)
        {
            stream.Position = 0;
            if (writtenBefore)
                StoreLikeBefore(stream, name, picture);
            else
                AssertStoredFast(stream, name, picture, keepInches: true);
        }

        stream.Position = 0;
        using var back = DrawingDocument.Read(stream);
        AssertSame(document.Picture, back.Picture);
        AssertSame(document.Backdrop.Picture, back.Backdrop!.Picture);
        AssertSame(image, Assert.IsType<ImageAnnotation>(Assert.Single(back.Drawings)).Picture);
    }

    private static void AssertSame(Bitmap expected, Bitmap actual)
    {
        Assert.Equal(expected.Size, actual.Size);
        Assert.Equal(expected.HorizontalResolution, actual.HorizontalResolution, 0.1f);
        Assert.Equal(expected.VerticalResolution, actual.VerticalResolution, 0.1f);
        for (int y = 0; y < expected.Height; y++)
            for (int x = 0; x < expected.Width; x++)
                Assert.Equal(expected.GetPixel(x, y).ToArgb(), actual.GetPixel(x, y).ToArgb());
    }

    [Fact]
    public void BlackedOutPixelsAreNotKept()
    {
        using var secret = new Bitmap(100, 80, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(secret))
            g.Clear(Color.Magenta);
        // Shown at half size, like large pictures are.
        Annotation[] drawings = [new StepNumberAnnotation(new(15, 15), 1, Color.Red), new BlackoutRect(new(5, 5, 20, 20)), new StepNumberAnnotation(new(15, 15), 2, Color.Red)];
        var (picture, others) = RegionOverlayForm.BakeBlackouts(secret, new Rectangle(0, 0, 50, 40), drawings, _ => new Rectangle(10, 10, 10, 10));
        using (picture)
        {
            for (int y = 10; y < 50; y++)
            {
                for (int x = 10; x < 50; x++)
                    Assert.Equal(Color.Black.ToArgb(), picture.GetPixel(x, y).ToArgb());
            }
        }

        // What was behind it is gone too, what is in front of it stays.
        Assert.Equal(2, Assert.IsType<StepNumberAnnotation>(Assert.Single(others)).Number);
    }

    [Fact]
    public void CoversNeverShrinkWhenThePictureChanges()
    {
        for (float scale = 0.3f; scale < 2.5f; scale += 0.17f)
        {
            var moved = (BlackoutRect)DrawingTransform.Apply(new BlackoutRect(new(13, 7, 31, 11)), p => new PointF(p.X * scale - 2.4f, p.Y * scale + 1.3f), scale, NoBounds)!;
            Assert.True(moved.Rect.Left <= 13 * scale - 2.4f + 0.01f && moved.Rect.Right >= 44 * scale - 2.4f - 0.01f);
            Assert.True(moved.Rect.Top <= 7 * scale + 1.3f + 0.01f && moved.Rect.Bottom >= 18 * scale + 1.3f - 0.01f);
        }
    }

    [Fact]
    public void CuttingOutMovesWhatComesAfterIt()
    {
        var band = new RectangleF(0, 100, 500, 50);
        Assert.Equal(new PointF(10, 80), RegionOverlayForm.CloseGap(new(10, 80), band, horizontal: true));
        Assert.Equal(new PointF(10, 100), RegionOverlayForm.CloseGap(new(10, 120), band, horizontal: true));
        Assert.Equal(new PointF(10, 150), RegionOverlayForm.CloseGap(new(10, 200), band, horizontal: true));
        Assert.Null(DrawingTransform.Apply(new BlurRect(new(10, 110, 30, 20)), p => RegionOverlayForm.CloseGap(p, band, true), 1f, NoBounds));
    }

    [Theory]
    [InlineData(RotateFlipType.Rotate90FlipNone)]
    [InlineData(RotateFlipType.Rotate270FlipNone)]
    [InlineData(RotateFlipType.RotateNoneFlipX)]
    [InlineData(RotateFlipType.RotateNoneFlipY)]
    public void PointsTurnWithThePicture(RotateFlipType turn)
    {
        using var picture = new Bitmap(40, 30);
        picture.SetPixel(7, 11, Color.Red);
        picture.RotateFlip(turn);
        var at = RegionOverlayForm.Turn(new PointF(7.5f, 11.5f), new Size(40, 30), turn);
        Assert.Equal(Color.Red.ToArgb(), picture.GetPixel((int)at.X, (int)at.Y).ToArgb());
    }

    [Fact]
    public void ACurveFollowsTheEndThatIsDragged()
    {
        var curve = RegionOverlayForm.StretchCurve([new(0, 0), new(50, 40), new(100, 0)], end: 1, new Point(0, 200));
        Assert.Equal([new(0, 0), new(-80, 100), new(0, 200)], curve);
    }

    [Fact]
    public void EveryDrawingToolHasItsOwnLetter()
    {
        var letters = ToolDef.AllTools.Where(tool => tool.Group == 1 || tool.Id == "rect").Select(tool => tool.Letter).ToArray();
        Assert.DoesNotContain('\0', letters);
        Assert.Equal(letters.Length, letters.Distinct().Count());
    }

    [Theory]
    [InlineData(200, 100, 1)]
    [InlineData(4000, 2000, 1)]
    [InlineData(1200, 12000, 8)]
    public void PrintsEverythingWithoutEnlarging(int width, int height, int sheets)
    {
        var paper = new RectangleF(40, 40, 747, 1089);
        var arranged = PrintService.Arrange(new Size(width, height), paper);
        Assert.InRange(arranged.Count, sheets - 1 == 0 ? 1 : sheets - 2, sheets);
        Assert.Equal(height, arranged.Sum(sheet => sheet.Part.Height), 0.5f);
        Assert.All(arranged, sheet => Assert.True(paper.Contains(RectangleF.Inflate(sheet.Place, -0.1f, -0.1f)) && sheet.Place.Width <= width * 100f / 96 + 0.1f));
    }

    [Fact]
    public void PrintingCountsFromWhereThePrinterStarts()
    {
        using var picture = new Bitmap(20, 20);
        using (var fill = Graphics.FromImage(picture))
            fill.Clear(Color.Red);
        using var paper = new Bitmap(100, 100);
        using (var g = Graphics.FromImage(paper))
            PrintService.Draw(g, picture, new PrintService.Sheet(new(0, 0, 20, 20), new(40, 40, 20, 20)), new PointF(15, 10));
        Assert.Equal(0, paper.GetPixel(23, 40).A);
        Assert.Equal(0, paper.GetPixel(35, 28).A);
        Assert.Equal(Color.Red.ToArgb(), paper.GetPixel(27, 32).ToArgb());
        Assert.Equal(Color.Red.ToArgb(), paper.GetPixel(43, 48).ToArgb());
        Assert.Equal(0, paper.GetPixel(47, 40).A);
    }

    [Theory]
    [InlineData(80, 400)]
    [InlineData(60, 60)]
    [InlineData(827, 1169)]
    public void SmallPaperHasRoomForThePicture(int width, int height)
    {
        var inside = PrintService.Inside(new SizeF(width, height));
        Assert.True(inside.Width >= width * 0.79f && inside.Height >= height * 0.79f);
        Assert.Equal(width, inside.Left + inside.Right, 0.01f);
        Assert.True(inside.Left <= 40 && inside.Top <= 40);
        Assert.All(PrintService.Arrange(new Size(300, 200), inside), sheet => Assert.True(sheet.Place.Width > 1 && sheet.Place.Height > 1));
    }
}
