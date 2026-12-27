using System.Drawing;
using Avalonia.Input;
using Avalonia.Input.Platform;
using OddSnap.Services;
using OddSnap.Toolkit;
using SkiaSharp;
using Xunit;
using AvaloniaBitmap = Avalonia.Media.Imaging.Bitmap;

namespace OddSnap.Desktop.Tests;

public class ClipboardTests
{
    private static string Folder()
    {
        var folder = Directory.CreateTempSubdirectory("oddsnap-clipboard-").FullName;
        AppThread.CleanUp.Add(folder);
        return folder;
    }

    private static Bitmap Picture()
    {
        var picture = new Bitmap(5, 3);
        for (int y = 0; y < picture.Height; y++)
            for (int x = 0; x < picture.Width; x++)
                picture.SetPixel(x, y, Color.FromArgb(x == 4 ? 0 : 255 - y * 60, 250 - x * 40, y * 90, x * 50));
        return picture;
    }

    private static byte[] Encode(SKColorType color, SKAlphaType alpha, SKEncodedImageFormat format = SKEncodedImageFormat.Png)
    {
        using var pixels = new SKBitmap(new SKImageInfo(7, 3, color, alpha));
        for (int y = 0; y < 3; y++)
            for (int x = 0; x < 7; x++)
                pixels.SetPixel(x, y, new SKColor((byte)(x * 30), (byte)(y * 80), 200, alpha == SKAlphaType.Opaque ? (byte)255 : (byte)(x * 40)));
        using var data = pixels.Encode(format, 95);
        return data.ToArray();
    }

    /// <summary>What another program offers. It says when it is asked for the picture itself.</summary>
    private static void Offer(Func<AvaloniaBitmap?>? picture, string? text, params string[] files) => Clipboards.Wait(async () =>
    {
        var window = new Avalonia.Controls.Window();
        var data = new DataTransfer();
        foreach (var path in files)
            data.Add(DataTransferItem.CreateFile(Directory.Exists(path) ? await window.StorageProvider.TryGetFolderFromPathAsync(new Uri(path)) : await window.StorageProvider.TryGetFileFromPathAsync(new Uri(path))));
        var item = new DataTransferItem();
        if (text is not null)
            item.SetText(text);
        if (picture is not null)
            item.Set(DataFormat.Bitmap, picture);
        // Formats that can't be read as a picture on any of the systems.
        item.Set(DataFormat.CreateBytesPlatformFormat("image/bmp"), [1, 2, 3]);
        data.Add(item);
        await window.Clipboard!.SetDataAsync(data);
        return true;
    });

    [Fact]
    public void AskingForAPictureDoesNotFetchIt() => AppThread.Run(() =>
    {
        using var picture = Picture();
        int fetched = 0;
        Offer(() =>
        {
            fetched++;
            return Clipboards.ToAvalonia(picture);
        }, "with words");

        Assert.True(ClipboardService.HasPicture());
        Assert.Equal(0, fetched);
        using var read = ClipboardService.ReadPicture();
        Assert.NotNull(read);
        Assert.Equal(1, fetched);
    });

    [Fact]
    public void AskingForAPictureAgreesWithReadingIt() => AppThread.Run(() =>
    {
        var folder = Folder();
        string At(string name, byte[] content)
        {
            var path = Path.Combine(folder, name);
            File.WriteAllBytes(path, content);
            return path;
        }

        var png = Encode(SKColorType.Bgra8888, SKAlphaType.Unpremul);
        string good = At("zażółć 1.PNG", png), jpeg = At("b.jpeg", Encode(SKColorType.Bgra8888, SKAlphaType.Opaque, SKEncodedImageFormat.Jpeg));
        string webp = At("c.webp", Encode(SKColorType.Bgra8888, SKAlphaType.Opaque, SKEncodedImageFormat.Webp)), cut = At("cut.png", png[..^20]);
        string empty = At("empty.png", []), broken = At("broken.jpg", "<html>"u8.ToArray()), words = At("words.txt", png);
        var gone = At("gone.png", png);
        string directory = Directory.CreateDirectory(Path.Combine(folder, "folder.png")).FullName;
        using var own = Picture();
        AvaloniaBitmap Image() => Clipboards.ToAvalonia(own);

        void Check(bool expected, string what)
        {
            using var read = ClipboardService.ReadPicture();
            Assert.True(expected == read is not null, "reading: " + what);
            Assert.True(expected == ClipboardService.HasPicture(), "asking: " + what);
        }

        Clipboards.Wait(async () =>
        {
            await new Avalonia.Controls.Window().Clipboard!.ClearAsync();
            return true;
        });
        Check(false, "nothing");
        Offer(null, "words");
        Check(false, "text, and a format that is not read");
        Offer(Image, null);
        Check(true, "a picture");
        foreach (var file in new[] { good, jpeg, webp, cut })
        {
            Offer(null, null, file);
            Check(true, Path.GetFileName(file));
        }

        Offer(null, null, words, good);
        Check(true, "a picture after another file");
        Offer(null, null, words);
        Check(false, "another file");
        Offer(Image, null, words);
        Check(true, "another file with a picture of it");
        Offer(null, null, directory);
        Check(false, "a folder with the name of a picture");
        foreach (var file in new[] { empty, broken })
        {
            Offer(null, null, file);
            Check(false, Path.GetFileName(file));
            Offer(Image, null, file);
            Check(false, Path.GetFileName(file) + " with a picture");
        }

        Offer(null, null, gone);
        File.Delete(gone);
        Check(false, "a file that is gone");
        Offer(Image, null, good);
        Check(true, "a file and its picture");
    });

    [Fact]
    public void APastedPictureKeepsItsPixels() => AppThread.Run(() =>
    {
        using var picture = Picture();
        Clipboards.Wait(async () =>
        {
            await Clipboards.Set(picture);
            return true;
        });

        // Twice: the first time must not close what is in the clipboard.
        for (int i = 0; i < 2; i++)
        {
            using var read = ClipboardService.ReadPicture()!;
            Assert.Equal(picture.Size, read.Size);
            Assert.Equal(System.Drawing.Imaging.PixelFormat.Format32bppArgb, read.PixelFormat);
            Assert.Equal(96, read.HorizontalResolution);
            for (int y = 0; y < picture.Height; y++)
                for (int x = 0; x < picture.Width; x++)
                {
                    Color was = picture.GetPixel(x, y), now = read.GetPixel(x, y);
                    Assert.Equal(was.A, now.A);
                    Assert.InRange(Math.Max(Math.Abs(was.R - now.R), Math.Max(Math.Abs(was.G - now.G), Math.Abs(was.B - now.B))), 0, was.A == 0 ? 255 : 1);
                }
        }
    });

    [Theory]
    [InlineData(SKColorType.Bgra8888, SKAlphaType.Unpremul, SKEncodedImageFormat.Png)]
    [InlineData(SKColorType.Bgra8888, SKAlphaType.Opaque, SKEncodedImageFormat.Png)]
    [InlineData(SKColorType.Bgra8888, SKAlphaType.Opaque, SKEncodedImageFormat.Jpeg)]
    [InlineData(SKColorType.Gray8, SKAlphaType.Opaque, SKEncodedImageFormat.Png)]
    [InlineData(SKColorType.RgbaF16, SKAlphaType.Unpremul, SKEncodedImageFormat.Png)]
    public void PixelsAreTheSameAsThroughAPng(SKColorType color, SKAlphaType alpha, SKEncodedImageFormat format) => AppThread.Run(() =>
    {
        using var picture = new AvaloniaBitmap(new MemoryStream(Encode(color, alpha, format)));
        using var stream = new MemoryStream();
        picture.Save(stream, new Avalonia.Media.Imaging.PngBitmapEncoderOptions());
        stream.Position = 0;
        using var expected = new Bitmap(stream);
        using var actual = Clipboards.FromAvalonia(picture);

        Assert.Equal(expected.Size, actual.Size);
        var (was, now) = (expected.Pixels.Bytes, actual.Pixels.Bytes);
        for (int i = 0; i < was.Length; i++)
            Assert.InRange(Math.Abs(was[i] - now[i]), 0, i % 4 == 3 ? 0 : 1);
    });
}
