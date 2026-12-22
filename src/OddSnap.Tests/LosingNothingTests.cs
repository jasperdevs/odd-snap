using System.Drawing;
using System.IO;
using System.Net;
using System.Net.Http;
using System.Text;
using System.Text.Json.Nodes;
using OddSnap.Capture;
using OddSnap.Models;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class LosingNothingTests : IDisposable
{
    private readonly string _folder = Directory.CreateTempSubdirectory("oddsnap-tests-").FullName;

    public void Dispose() => Directory.Delete(_folder, recursive: true);

    [Fact]
    public void AFailedSaveLeavesTheOldPictureAsItWas()
    {
        var path = Path.Combine(_folder, "shot.png");
        File.WriteAllText(path, "old");
        File.SetAttributes(path, FileAttributes.ReadOnly);
        try
        {
            using var picture = new Bitmap(4, 4);
            Assert.ThrowsAny<Exception>(() => CaptureOutputService.SaveBitmap(picture, path, CaptureImageFormat.Png, 90));
            Assert.Equal("old", File.ReadAllText(path));
            Assert.Single(Directory.GetFiles(_folder));
        }
        finally
        {
            File.SetAttributes(path, FileAttributes.Normal);
        }
    }

    [Fact]
    public void TheEditorOnlyClosesOnceItsPictureIsSaved()
    {
        Exception? failure = null;
        var thread = new Thread(() =>
        {
            try
            {
                using var editor = RegionOverlayForm.CreateEditor(new Bitmap(40, 30), new Rectangle(0, 0, 800, 600));
                _ = editor.Handle; // never shown
                int saves = 0;
                editor.EditorSaved += result =>
                {
                    saves++;
                    result.Picture.Dispose();
                    result.Document.Dispose();
                };

                editor.SaveEditor();
                Assert.False(editor.Enabled);

                editor.FinishSaving(false);
                System.Windows.Forms.Application.DoEvents();
                Assert.False(editor.IsDisposed);
                Assert.True(editor.Enabled);

                editor.SaveEditor();
                editor.FinishSaving(true);
                System.Windows.Forms.Application.DoEvents();
                Assert.Equal(2, saves);
                Assert.True(editor.IsDisposed);
            }
            catch (Exception ex)
            {
                failure = ex;
            }
        });
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        thread.Join();
        Assert.Null(failure);
    }

    [Fact]
    public void SeeThroughPartsBecomeWhiteForFormatsWithoutThem()
    {
        using var picture = new Bitmap(2, 1);
        picture.SetPixel(1, 0, Color.Red);

        CaptureOutputService.FillSeeThrough(picture);

        Assert.Equal(Color.White.ToArgb(), picture.GetPixel(0, 0).ToArgb());
        Assert.Equal(Color.Red.ToArgb(), picture.GetPixel(1, 0).ToArgb());
    }

    [Fact]
    public void OnlyFramesOfAnOldRecordingAreAbandoned()
    {
        var frames = Path.Combine(_folder, "frames.mkv");
        File.WriteAllText(frames, "");
        Assert.False(GifRecorder.IsAbandoned(_folder));

        File.SetLastWriteTimeUtc(frames, DateTime.UtcNow.AddDays(-2));
        Directory.SetLastWriteTimeUtc(_folder, DateTime.UtcNow.AddDays(-2));
        Assert.True(GifRecorder.IsAbandoned(_folder));
    }

    [Theory]
    [InlineData("""{"error":{"message":"Bad key"}}""", "Bad key")]
    [InlineData("""{"error":"invalid_grant"}""", "invalid_grant")]
    [InlineData("""{"error_summary":"path/conflict","error":{".tag":"path"}}""", "path/conflict")]
    [InlineData("""{"data":{"error":{"message":"Too large","code":1}}}""", "Too large")]
    [InlineData("""{"message":"Sha wasn't supplied"}""", "Sha wasn't supplied")]
    [InlineData("""{"message":5}""", """{"message":5}""")]
    [InlineData("""["no"]""", """["no"]""")]
    public void AnUploadErrorOfAnyShapeIsShown(string body, string expected)
    {
        using var response = new HttpResponseMessage(HttpStatusCode.BadRequest);
        Assert.Equal(expected, UploadService.BuildHttpError("Host", response, body, JsonNode.Parse(body)));
    }

    [Fact]
    public void HeadersFromTheTextBoxAreSeparated()
        => Assert.Equal(["A: 1", "B: 2"], UploadService.SplitCustomHeaders("A: 1\r\n\r\n B: 2\r\n"));

    [Fact]
    public void ALargeUploadGetsMoreTime()
    {
        Assert.Equal(120, UploadService.UploadTimeoutSeconds(120, 60_000));
        Assert.Equal(1720, UploadService.UploadTimeoutSeconds(120, 102_400_000));
        Assert.True(UploadService.UploadTimeoutSeconds(90, 10L * 1024 * 1024 * 1024) > 0);
    }

    [Theory]
    [InlineData(null)]
    [InlineData("abc123")]
    public async Task GitHubIsToldWhichFileIsReplaced(string? sha)
    {
        var path = Path.Combine(_folder, "shot.png");
        File.WriteAllBytes(path, [1, 2, 3, 4]);
        using var content = new UploadService.GitHubContentsUploadContent(path, "Upload", "main", sha);

        var bytes = await content.ReadAsByteArrayAsync(TestContext.Current.CancellationToken);

        Assert.Equal(content.Headers.ContentLength, bytes.Length);
        var json = JsonNode.Parse(Encoding.UTF8.GetString(bytes))!;
        Assert.Equal(sha, json["sha"]?.GetValue<string>());
        Assert.Equal(new byte[] { 1, 2, 3, 4 }, Convert.FromBase64String(json["content"]!.GetValue<string>()));
    }
}
