using System.IO;
using System.Net;
using System.Net.Http;
using System.Net.Sockets;
using System.Security.Cryptography;
using System.Text;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

/// <summary>Large files ask before they are sent. A small server on this PC plays the host.</summary>
public class UploadRefusalTests
{
    private const int Large = (int)UploadService.AskFirstBytes + 1;

    [Fact]
    public async Task ExpiredToken_IsRefusedBeforeTheFileIsSent()
    {
        var (status, text, seen) = await SendAsync(Large, _ => ["401 Unauthorized"]);

        Assert.Equal(HttpStatusCode.Unauthorized, status);
        Assert.Equal("answer", text);
        Assert.Equal(0, Assert.Single(seen).Body);
    }

    [Fact]
    public async Task GoodUpload_ArrivesWholeAndOnce()
    {
        var (status, _, seen) = await SendAsync(Large, _ => ["100 Continue", "200 OK"]);

        Assert.Equal(HttpStatusCode.OK, status);
        var request = Assert.Single(seen);
        Assert.Equal(Large, request.Body);
        Assert.Equal(HashOf(Large), request.Hash);
        Assert.Contains("Authorization: Bearer token\r\n", request.Head);
        Assert.Contains("Content-Type: image/gif\r\n", request.Head);
        Assert.Contains($"Content-Length: {Large}\r\n", request.Head);
    }

    [Fact]
    public async Task SmallFile_IsSentWithoutAsking()
    {
        var (_, _, seen) = await SendAsync(Large - 1, _ => ["", "200 OK"]);

        var request = Assert.Single(seen);
        Assert.False(request.Asked);
        Assert.Equal(Large - 1, request.Body);
    }

    [Fact]
    public async Task ServerThatIgnoresTheQuestion_GetsTheFile()
    {
        var (status, _, seen) = await SendAsync(Large, _ => ["", "200 OK"]);

        Assert.Equal(HttpStatusCode.OK, status);
        Assert.Equal(HashOf(Large), Assert.Single(seen).Hash);
    }

    [Theory]
    [InlineData("417 Expectation Failed")]
    [InlineData("400 Bad Request")]
    [InlineData("hang up")]
    public async Task ServerThatCannotHandleTheQuestion_IsSentTheFileWithoutIt(string answer)
    {
        var (status, _, seen) = await SendAsync(Large, asked => asked ? [answer] : ["", "200 OK"]);

        Assert.Equal(HttpStatusCode.OK, status);
        Assert.All(seen.SkipLast(1), request => Assert.Equal(0, request.Body));
        Assert.False(seen[^1].Asked);
        Assert.Equal(HashOf(Large), seen[^1].Hash);
        Assert.Contains("Authorization: Bearer token\r\n", seen[^1].Head);
    }

    [Theory]
    [InlineData("400 Bad Request")]
    [InlineData("417 Expectation Failed")]
    public async Task RefusalAfterTheFileWasSent_IsNotSentAgain(string answer)
    {
        var (_, _, seen) = await SendAsync(Large, _ => ["100 Continue", answer]);

        Assert.Equal(Large, Assert.Single(seen).Body);
    }

    [Theory]
    [InlineData("s3.eu-west-1.amazonaws.com", true)]
    [InlineData("s3.cn-north-1.amazonaws.com.cn", true)]
    [InlineData("account.r2.cloudflarestorage.com", false)]
    [InlineData("amazonaws.com.example.net", false)]
    public void OnlyAmazonItselfIsAsked(string host, bool expected) => Assert.Equal(expected, UploadService.IsAmazonHost(host));

    private static byte[] Bytes(int size)
    {
        var bytes = new byte[size];
        new Random(7).NextBytes(bytes);
        return bytes;
    }

    private static string HashOf(int size) => Convert.ToHexString(SHA256.HashData(Bytes(size)));

    private sealed record Seen(string Head, bool Asked, long Body, string Hash);

    /// <summary>
    /// The first answer comes before the file is read, and "" is no answer. When there is a second, the file is read before it.
    /// </summary>
    private static async Task<(HttpStatusCode Status, string Text, List<Seen> Seen)> SendAsync(int size, Func<bool, string[]> answer)
    {
        using var listener = new TcpListener(IPAddress.Loopback, 0);
        listener.Start();
        var seen = new List<Seen>();
        var server = Task.Run(async () =>
        {
            while (true)
            {
                using var client = await listener.AcceptTcpClientAsync();
                var stream = client.GetStream();
                var head = new StringBuilder();
                while (!head.ToString().EndsWith("\r\n\r\n", StringComparison.Ordinal))
                {
                    int next = stream.ReadByte();
                    if (next < 0)
                        break;
                    head.Append((char)next);
                }

                bool asked = head.ToString().Contains("Expect: 100-continue\r\n", StringComparison.Ordinal);
                var answers = answer(asked);
                if (answers[0] == "hang up")
                {
                    seen.Add(new Seen(head.ToString(), asked, 0, ""));
                    continue;
                }

                await AnswerAsync(stream, answers[0]);
                var body = new MemoryStream();
                var buffer = new byte[64 * 1024];
                int read;
                while ((answers.Length == 1 || body.Length < size) && (read = await stream.ReadAsync(buffer)) > 0)
                    body.Write(buffer, 0, read);

                seen.Add(new Seen(head.ToString(), asked, body.Length, Convert.ToHexString(SHA256.HashData(body.ToArray()))));
                if (answers.Length > 1)
                    await AnswerAsync(stream, answers[1]);
            }
        });

        using var request = new HttpRequestMessage(HttpMethod.Put, $"http://127.0.0.1:{((IPEndPoint)listener.LocalEndpoint).Port}/file")
        {
            Content = new StreamContent(new MemoryStream(Bytes(size)))
        };
        request.Headers.TryAddWithoutValidation("Authorization", "Bearer token");
        request.Content.Headers.TryAddWithoutValidation("Content-Type", "image/gif");
        request.Content.Headers.ContentLength = size;
        using var stop = new CancellationTokenSource(TimeSpan.FromSeconds(60));
        string text;
        HttpStatusCode status;
        using (var response = await UploadService.SendFileRequestAsync(request, stop.Token))
        {
            status = response.StatusCode;
            text = await response.Content.ReadAsStringAsync(stop.Token);
        }

        listener.Stop();
        await Assert.ThrowsAnyAsync<Exception>(() => server);
        return (status, text, seen);
    }

    private static async Task AnswerAsync(Stream stream, string status)
    {
        if (status.Length == 0)
            return;
        var rest = status.StartsWith("100", StringComparison.Ordinal) ? "" : "Content-Length: 6\r\nConnection: close\r\n\r\nanswer";
        await stream.WriteAsync(Encoding.ASCII.GetBytes($"HTTP/1.1 {status}\r\n{(rest.Length == 0 ? "\r\n" : rest)}"));
    }
}
