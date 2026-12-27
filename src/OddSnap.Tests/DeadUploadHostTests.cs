using System.IO;
using System.Net;
using System.Net.Http;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

// Nothing here goes on the network: the hosts are functions, and the connection is a stream in memory.
public sealed class DeadUploadHostTests : IDisposable
{
    private readonly string _file = Path.Combine(Path.GetTempPath(), $"oddsnap-hosts-{Guid.NewGuid():N}.png");
    private readonly List<UploadDestination> _asked = [];
    private long _now = 1_000_000;

    public DeadUploadHostTests() => File.WriteAllBytes(_file, new byte[200_000]);

    public void Dispose() => File.Delete(_file);

    private static readonly UploadResult Worked = new() { Success = true, Url = "https://example.com/a.png" };
    private static UploadResult Down() => new() { Error = "down", HostFailed = true };
    private static UploadResult Refused() => new() { Error = "not this kind of file" };

    private async Task<UploadDestination[]> AskedFor(UploadService.FailedHosts memory, Func<UploadDestination, UploadResult> host)
    {
        _asked.Clear();
        await UploadService.UploadTemporaryHostsAsync(_file, memory, (destination, _) =>
        {
            _asked.Add(destination);
            return Task.FromResult(host(destination));
        }, TestContext.Current.CancellationToken);
        return [.. _asked];
    }

    [Fact]
    public async Task AHostThatIsDownIsAskedOnceInTenMinutes()
    {
        var memory = new UploadService.FailedHosts(() => _now);
        UploadResult FirstIsDown(UploadDestination host) => host == UploadDestination.Litterbox ? Down() : Worked;

        Assert.Equal([UploadDestination.Litterbox, UploadDestination.TmpFiles], await AskedFor(memory, FirstIsDown));
        for (var i = 0; i < 5; i++)
            Assert.Equal([UploadDestination.TmpFiles], await AskedFor(memory, FirstIsDown));

        _now += 10 * 60 * 1000;
        Assert.Equal([UploadDestination.Litterbox], await AskedFor(memory, _ => Worked));
    }

    [Fact]
    public async Task AHostThatFailedIsStillAskedWhenTheOthersFail()
    {
        var memory = new UploadService.FailedHosts(() => _now);
        await AskedFor(memory, host => host == UploadDestination.Litterbox ? Down() : Worked);

        var asked = await AskedFor(memory, host => host == UploadDestination.Litterbox ? Worked : Down());
        Assert.Equal(5, asked.Length);
        Assert.Equal(UploadDestination.Litterbox, asked[^1]);

        Assert.Equal([UploadDestination.Litterbox], await AskedFor(memory, _ => Worked));
    }

    [Fact]
    public async Task WithoutAConnectionTheOrderStays()
    {
        var memory = new UploadService.FailedHosts(() => _now);
        Assert.Equal(5, (await AskedFor(memory, _ => Down())).Length);
        Assert.Equal([UploadDestination.Litterbox], await AskedFor(memory, _ => Worked));
    }

    [Fact]
    public async Task ARefusedFileDoesNotCountAgainstTheHost()
    {
        var memory = new UploadService.FailedHosts(() => _now);
        await AskedFor(memory, host => host == UploadDestination.Litterbox ? Refused() : Worked);
        Assert.Equal([UploadDestination.Litterbox], await AskedFor(memory, _ => Worked));
    }

    [Fact]
    public async Task ACanceledUploadDoesNotCountAgainstTheHost()
    {
        var memory = new UploadService.FailedHosts(() => _now);
        using var cancel = new CancellationTokenSource();
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => UploadService.UploadTemporaryHostsAsync(_file, memory, (_, _) =>
        {
            cancel.Cancel();
            return Task.FromResult(new UploadResult { Error = "Upload canceled." });
        }, cancel.Token));
        Assert.Equal([UploadDestination.Litterbox], await AskedFor(memory, _ => Worked));
    }

    [Theory]
    [InlineData(HttpStatusCode.ServiceUnavailable, true)]
    [InlineData(HttpStatusCode.TooManyRequests, true)]
    [InlineData(HttpStatusCode.OK, false)]
    [InlineData(HttpStatusCode.Unauthorized, false)]
    [InlineData(HttpStatusCode.UnsupportedMediaType, false)]
    public void OnlyABrokenOrBusyHostCounts(HttpStatusCode status, bool counts)
    {
        using var stop = new CancellationTokenSource();
        var patience = new UploadService.UploadPatience(stop, TimeSpan.FromHours(1), 1, othersToTry: true) { LastStatus = status };
        Assert.Equal(counts, patience.HostFailed);
    }

    [Fact]
    public void AFileThatCannotBeReadDoesNotCountAgainstTheHost()
    {
        Assert.False(UploadService.IsHostFailure(new IOException("locked"), answered: false));
        Assert.True(UploadService.IsHostFailure(new IOException("reset"), answered: true));
        Assert.True(UploadService.IsHostFailure(new HttpRequestException("refused"), answered: false));
        Assert.True(UploadService.IsHostFailure(new TaskCanceledException("no answer"), answered: false));
    }

    [Theory]
    [InlineData(500_000_000, false, 120, 8112)]
    [InlineData(1_000_000, false, 120, 315)]
    [InlineData(100_000_000, true, 25, 1592)]
    [InlineData(1_000_000, true, 25, 45)]
    public void AHostGetsLongerToAnswerThanToTakeTheNextPiece(long bytes, bool othersToTry, int gap, int answer)
    {
        using var stop = new CancellationTokenSource();
        var patience = new UploadService.UploadPatience(stop, TimeSpan.FromHours(3), bytes, othersToTry);
        Assert.Equal(TimeSpan.FromSeconds(gap), patience.Gap);
        Assert.Equal(TimeSpan.FromSeconds(answer), patience.Answer);
    }

    [Fact]
    public void ProgressNeverMakesTheWholeUploadLonger()
    {
        using var stop = new CancellationTokenSource();
        var patience = new UploadService.UploadPatience(stop, TimeSpan.FromSeconds(20), 1, othersToTry: false);
        patience.WaitAtMost(patience.Gap);
        Assert.InRange(patience.Waiting, TimeSpan.Zero, TimeSpan.FromSeconds(20));
    }

    [Fact]
    public async Task EveryPieceCountsAsProgressAndTheBytesStayTheSame()
    {
        using var stop = new CancellationTokenSource();
        var patience = new UploadService.UploadPatience(stop, TimeSpan.FromHours(3), 500_000_000, othersToTry: false);
        MultipartFormDataContent Body()
        {
            var body = new MultipartFormDataContent("same");
            body.Add(new StringContent("72h"), "time");
            body.Add(new StreamContent(File.OpenRead(_file)), "file", "a.png");
            return body;
        }

        using var plain = Body();
        var expected = await plain.ReadAsByteArrayAsync(TestContext.Current.CancellationToken);
        var expectedHeaders = plain.Headers.ToString();

        var connection = new Connection(patience);
        using var client = new HttpClient(new UploadService.UploadProgressHandler(connection));
        UploadService.CurrentPatience.Value = patience;
        using var request = new HttpRequestMessage(HttpMethod.Post, "https://example.com") { Content = Body() };
        using var response = await client.SendAsync(request, TestContext.Current.CancellationToken);

        Assert.Equal(expected, connection.Received);
        Assert.Equal(expectedHeaders, connection.Headers);
        Assert.True(connection.LongestWaits.Count > 2);
        Assert.All(connection.LongestWaits, wait => Assert.True(wait <= patience.Gap));
        Assert.True(connection.WaitForAnswer > patience.Gap);
        Assert.Equal(HttpStatusCode.OK, patience.LastStatus);
    }

    private sealed class Connection(UploadService.UploadPatience patience) : HttpMessageHandler
    {
        public byte[] Received = [];
        public string Headers = "";
        public TimeSpan WaitForAnswer;
        public readonly List<TimeSpan> LongestWaits = [];

        protected override async Task<HttpResponseMessage> SendAsync(HttpRequestMessage request, CancellationToken cancellationToken)
        {
            Assert.Equal(200_204, request.Content!.Headers.ContentLength);
            Headers = request.Content.Headers.ToString();
            using var wire = new Wire(() => LongestWaits.Add(patience.Waiting));
            await request.Content.CopyToAsync(wire, cancellationToken);
            Received = wire.ToArray();
            WaitForAnswer = patience.Waiting;
            return new HttpResponseMessage(HttpStatusCode.OK);
        }
    }

    private sealed class Wire(Action onWrite) : MemoryStream
    {
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer, CancellationToken cancellationToken = default)
        {
            onWrite();
            return base.WriteAsync(buffer, cancellationToken);
        }
    }
}
