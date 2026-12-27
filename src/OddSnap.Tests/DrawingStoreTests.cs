using System.Drawing;
using System.IO;
using System.Security.Cryptography;
using Microsoft.Data.Sqlite;
using OddSnap.Models;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class DrawingStoreTests : IDisposable
{
    private readonly string _directory = Directory.CreateTempSubdirectory("oddsnap-drawings-").FullName;
    private readonly string _before = DrawingStore.Folder;

    public DrawingStoreTests()
    {
        DrawingStore.Folder = Path.Combine(_directory, "drawings");
        Directory.CreateDirectory(DrawingStore.Folder);
    }

    public void Dispose()
    {
        DrawingStore.Folder = _before;
        SqliteConnection.ClearAllPools();
        Directory.Delete(_directory, recursive: true);
    }

    // In the save window any name can be typed, and the picture then has that name.
    [Theory]
    [InlineData(CaptureImageFormat.Png, "a.png")]
    [InlineData(CaptureImageFormat.Jpeg, "a.jpg")]
    [InlineData(CaptureImageFormat.Bmp, "a.bmp")]
    [InlineData(CaptureImageFormat.Webp, "a.webp")]
    [InlineData(CaptureImageFormat.Png, "a.gif")]
    [InlineData(CaptureImageFormat.Png, "a.mp4")]
    public void DeletingAPicture_DeletesItsDrawingsAndNoOthers(CaptureImageFormat format, string name)
    {
        var (capture, copy, other) = (Picture(name, Color.Red, format), Path.Combine(_directory, "copy-" + name), Picture("other.png", Color.Blue));
        File.Copy(capture, copy);
        SaveDrawings(capture);
        SaveDrawings(other);
        File.WriteAllText(Kept(capture, ".sticker"), "sticker");
        Assert.Equal([Kept(capture, ".drawing"), Kept(capture, ".sticker")], DrawingStore.FilesFor(capture));

        // The copy has the same drawings: what was under them must not stay behind.
        DeleteFromHistory(copy);

        Assert.False(File.Exists(copy));
        Assert.True(File.Exists(capture) && File.Exists(other));
        Assert.Equal([Kept(other, ".drawing")], Directory.GetFiles(DrawingStore.Folder));
    }

    // They can be gigabytes. A file under the hash of one, which OddSnap never makes, shows that the hash is not asked for.
    [Theory]
    [InlineData("GIF89a..........")]
    [InlineData("\0\0\0\u0018ftypmp42....")]
    [InlineData("\u001A\u0045\u00DF\u00A3............")]
    public void DeletingARecording_DoesNotReadAllOfIt(string content)
    {
        var recording = Path.Combine(_directory, "recording");
        File.WriteAllBytes(recording, System.Text.Encoding.Latin1.GetBytes(content));
        File.WriteAllText(Kept(recording, ".drawing"), "");

        Assert.Empty(DrawingStore.FilesFor(recording));
        DeleteFromHistory(recording);

        Assert.False(File.Exists(recording));
        Assert.Single(Directory.GetFiles(DrawingStore.Folder));
    }

    [Theory]
    [InlineData("")]
    [InlineData("GIF")]
    [InlineData("something else")]
    public void WhatIsNotRecognized_CountsAsAPicture(string content)
    {
        var file = Path.Combine(_directory, "file.mp4");
        File.WriteAllText(file, content);
        File.WriteAllText(Kept(file, ".drawing"), "");

        Assert.Equal([Kept(file, ".drawing")], DrawingStore.FilesFor(file));
    }

    [Fact]
    public void PictureInUse_KeepsItsDrawings()
    {
        var capture = Picture("a.png", Color.Red);
        SaveDrawings(capture);
        using (File.Open(capture, FileMode.Open, FileAccess.Read, FileShare.None))
            DeleteFromHistory(capture);

        Assert.True(File.Exists(capture));
        Assert.Single(DrawingStore.FilesFor(capture));
    }

    private string Picture(string name, Color color, CaptureImageFormat format = CaptureImageFormat.Png)
    {
        var path = Path.Combine(_directory, name);
        using var bitmap = new Bitmap(40, 30);
        using (var graphics = Graphics.FromImage(bitmap))
            graphics.Clear(color);
        CaptureOutputService.SaveBitmap(bitmap, path, format, 85);
        return path;
    }

    private static void SaveDrawings(string capture)
    {
        using var document = new DrawingDocument { Picture = new Bitmap(4, 4), Drawings = [], Shown = new Rectangle(0, 0, 4, 4) };
        DrawingStore.Save(capture, document);
    }

    private static string Kept(string capture, string extension)
        => Path.Combine(DrawingStore.Folder, Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(capture))) + extension);

    // For good, so nothing gets into the Recycle Bin of the user.
    private void DeleteFromHistory(string path)
    {
        using var service = new HistoryService(Path.Combine(_directory, "history"));
        service.Load();
        service.DeleteEntry(service.TrackExistingCapture(path, 1, 1));
    }
}
