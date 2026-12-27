using System.IO;
using System.IO.Pipes;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public class UploadS3HashTests
{
    /// <summary>A pipe is a file that is not finished until the test says so. Nothing is sent: the upload is canceled first.</summary>
    [Fact]
    public async Task HashingDoesNotHoldTheCaller()
    {
        var limit = TimeSpan.FromSeconds(30);
        var name = "oddsnap-test-" + Guid.NewGuid().ToString("N");
        using var pipe = new NamedPipeServerStream(name, PipeDirection.Out, 1, PipeTransmissionMode.Byte, PipeOptions.Asynchronous);
        using var cancel = new CancellationTokenSource();
        var settings = new UploadSettings { S3Endpoint = "s3.invalid", S3Bucket = "b", S3AccessKey = "a", S3SecretKey = "s" };

        var caller = Task.Factory.StartNew(
            () => UploadService.UploadS3($@"\\.\pipe\{name}", settings, cancel.Token),
            CancellationToken.None, TaskCreationOptions.LongRunning, TaskScheduler.Default);
        Task<UploadResult> upload;
        try
        {
            await pipe.WaitForConnectionAsync(TestContext.Current.CancellationToken).WaitAsync(limit, TestContext.Current.CancellationToken);
            upload = await caller.WaitAsync(limit, TestContext.Current.CancellationToken);
            Assert.False(upload.IsCompleted);
        }
        finally
        {
            cancel.Cancel();
            pipe.Dispose();
        }

        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => upload.WaitAsync(limit, TestContext.Current.CancellationToken));
    }
}
