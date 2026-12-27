using System.Collections.Concurrent;
using System.Diagnostics;
using System.IO;
using System.Net;
using System.Net.Http;
using System.Threading;

namespace OddSnap.Services;

// What happens when a host is down: it is asked last for a while, and an upload where nothing moves is given up.
public static partial class UploadService
{
    internal static readonly FailedHosts RecentlyFailedHosts = new(() => Environment.TickCount64);

    /// <summary>Remembers which free hosts just failed, so that the next upload doesn't wait for them again.</summary>
    internal sealed class FailedHosts(Func<long> clock)
    {
        private const long RememberedMilliseconds = 10 * 60 * 1000;
        private readonly ConcurrentDictionary<UploadDestination, long> _failedAt = new();

        /// <summary>The same hosts in the same order, but those that just failed come last.</summary>
        public UploadDestination[] PutLast(IEnumerable<UploadDestination> hosts)
        {
            var now = clock();
            return hosts
                .OrderBy(host => _failedAt.TryGetValue(host, out var at) && now - at < RememberedMilliseconds)
                .ToArray();
        }

        /// <summary>Only called when a host worked. If all of them fail, it is the connection and not the hosts.</summary>
        public void Remember(IEnumerable<UploadDestination> failed, UploadDestination worked)
        {
            foreach (var host in failed)
                _failedAt[host] = clock();
            _failedAt.TryRemove(worked, out _);
        }
    }

    internal static readonly AsyncLocal<UploadPatience?> CurrentPatience = new();

    /// <summary>
    /// Stops an upload when nothing has moved for too long, instead of after the time that a slow connection would need for the whole file.
    /// </summary>
    internal sealed class UploadPatience(CancellationTokenSource upload, TimeSpan wholeUpload, long bytes, bool othersToTry)
    {
        private readonly long _started = Stopwatch.GetTimestamp();

        /// <summary>
        /// Between two pieces of the file. A connection that is only slow moves one every few seconds.
        /// It also covers connecting, where Windows can spend some 20 seconds on a dead IPv6 address before it tries the next one.
        /// </summary>
        public TimeSpan Gap { get; } = TimeSpan.FromSeconds(othersToTry ? 25 : 120);

        /// <summary>
        /// After the last piece. The system still holds some of the file then, and the host may be storing or checking it.
        /// Behind a proxy or virus scanner that takes all of it at once, the slow part only starts then, so it gets the time of a slow connection.
        /// Without another host to try it is longer still: the file may well have arrived, and trying again would upload it twice.
        /// </summary>
        public TimeSpan Answer { get; } = TimeSpan.FromSeconds((othersToTry ? 30 : 300) + bytes / 64_000);

        /// <summary>The limit that runs now.</summary>
        public TimeSpan Waiting { get; private set; }

        public HttpStatusCode? LastStatus { get; set; }

        /// <summary>A host that is broken or busy, not one that refuses this file or these credentials.</summary>
        public bool HostFailed => LastStatus is >= HttpStatusCode.InternalServerError or HttpStatusCode.TooManyRequests;

        public void WaitAtMost(TimeSpan limit)
        {
            var left = wholeUpload - Stopwatch.GetElapsedTime(_started);
            Waiting = limit < left ? limit : left;
            try
            {
                upload.CancelAfter(Waiting > TimeSpan.Zero ? Waiting : TimeSpan.Zero);
            }
            catch (ObjectDisposedException)
            {
                // The host answered before it had the whole file, and the upload is over.
            }
        }
    }

    /// <summary>
    /// A connection that breaks while the answer is read is a plain IOException, like a file that can't be read.
    /// There is only an answer after the file was read, which tells them apart.
    /// </summary>
    internal static bool IsHostFailure(Exception ex, bool answered)
        => ex is OperationCanceledException or HttpRequestException || (answered && ex is IOException);

    /// <summary>Tells the upload that is running each time a piece of it was sent.</summary>
    internal sealed class UploadProgressHandler(HttpMessageHandler inner) : DelegatingHandler(inner)
    {
        protected override async Task<HttpResponseMessage> SendAsync(HttpRequestMessage request, CancellationToken cancellationToken)
        {
            if (CurrentPatience.Value is not { } patience)
                return await base.SendAsync(request, cancellationToken).ConfigureAwait(false);

            patience.WaitAtMost(patience.Gap);
            if (request.Content is { } content)
                request.Content = new WatchedContent(content, patience);

            var response = await base.SendAsync(request, cancellationToken).ConfigureAwait(false);
            patience.LastStatus = response.StatusCode;
            patience.WaitAtMost(patience.Answer);
            return response;
        }
    }

    /// <summary>The same content and headers. Each piece that the connection took counts as progress.</summary>
    private sealed class WatchedContent : HttpContent
    {
        private readonly HttpContent _content;
        private readonly UploadPatience _patience;

        public WatchedContent(HttpContent content, UploadPatience patience)
        {
            _content = content;
            _patience = patience;
            foreach (var header in content.Headers)
                Headers.TryAddWithoutValidation(header.Key, header.Value);
        }

        protected override bool TryComputeLength(out long length)
        {
            length = _content.Headers.ContentLength ?? -1;
            return length >= 0;
        }

        protected override Task SerializeToStreamAsync(Stream stream, TransportContext? context)
            => SerializeToStreamAsync(stream, context, CancellationToken.None);

        protected override async Task SerializeToStreamAsync(Stream stream, TransportContext? context, CancellationToken cancellationToken)
        {
            _patience.WaitAtMost(_patience.Gap);
            await _content.CopyToAsync(new WatchedStream(stream, _patience), context, cancellationToken).ConfigureAwait(false);
            _patience.WaitAtMost(_patience.Answer);
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing)
                _content.Dispose();
            base.Dispose(disposing);
        }
    }

    private sealed class WatchedStream(Stream connection, UploadPatience patience) : Stream
    {
        public override async ValueTask WriteAsync(ReadOnlyMemory<byte> buffer, CancellationToken cancellationToken = default)
        {
            await connection.WriteAsync(buffer, cancellationToken).ConfigureAwait(false);
            patience.WaitAtMost(patience.Gap);
        }

        public override Task WriteAsync(byte[] buffer, int offset, int count, CancellationToken cancellationToken)
            => WriteAsync(buffer.AsMemory(offset, count), cancellationToken).AsTask();

        public override void Write(byte[] buffer, int offset, int count)
        {
            connection.Write(buffer, offset, count);
            patience.WaitAtMost(patience.Gap);
        }

        public override void Flush() => connection.Flush();
        public override Task FlushAsync(CancellationToken cancellationToken) => connection.FlushAsync(cancellationToken);

        public override bool CanRead => false;
        public override bool CanSeek => false;
        public override bool CanWrite => true;
        public override long Length => throw new NotSupportedException();
        public override long Position { get => throw new NotSupportedException(); set => throw new NotSupportedException(); }
        public override int Read(byte[] buffer, int offset, int count) => throw new NotSupportedException();
        public override long Seek(long offset, SeekOrigin origin) => throw new NotSupportedException();
        public override void SetLength(long value) => throw new NotSupportedException();
    }
}
