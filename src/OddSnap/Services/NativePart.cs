using System.Buffers.Binary;
using System.IO;
using System.IO.Compression;
using System.Net;
using System.Net.Http;
using System.Net.Http.Headers;
using System.Runtime.InteropServices;
using System.Security.Cryptography;

namespace OddSnap.Services;

/// <summary>
/// A large library that only some people need. OddSnap comes without it, and gets it from NuGet, where its makers
/// publish it, when it is first used. The package there holds the files for every system, and is up to 184 MB; only
/// the part with the file for this PC is downloaded.
/// </summary>
internal sealed class NativePart(string fileName, string package, string version, IReadOnlyDictionary<Architecture, NativePart.Place> places)
{
    /// <param name="Offset">Where in the package the file starts.</param>
    /// <param name="Packed">How many bytes it takes up there.</param>
    internal sealed record Place(long Offset, int Packed, int Bytes, string Hash);

    /// <summary>Runs the sticker models.</summary>
    public static readonly NativePart ModelRunner = new("onnxruntime.dll", "microsoft.ml.onnxruntime", "1.32.0", new Dictionary<Architecture, Place>
    {
        [Architecture.X64] = new(171375588, 7192376, 20602168, "348c3d29d6995eee37e3451825eaddb7ea7400be3afda6ca2286b12bc775f042"),
        [Architecture.Arm64] = new(159012390, 6884614, 19053920, "d9db6113549a3bd1eae55dbcb96bd95ee1f35c2823f39a42972664abab6517d2"),
    });

    /// <summary>Writes WebP pictures.</summary>
    public static readonly NativePart PictureLibrary = new("libSkiaSharp.dll", "skiasharp.nativeassets.win32", "4.159.0", new Dictionary<Architecture, Place>
    {
        [Architecture.X64] = new(28879987, 5600524, 13272416, "9f01058a37f223fd03ce5e25cdf7a7d986ea5421cc6f291dc27520e646138a44"),
        [Architecture.X86] = new(59644707, 5126949, 11464544, "b701349d472e1c18dec53ea73bc1d9bcd5bb462a4507e152ba7a76d4f108e497"),
        [Architecture.Arm64] = new(78616, 5042212, 11350368, "14a1bfcd5254a98f00f4ec81bef979e756b60ed3323185b9ca8c44652abac259"),
    });

    private static readonly HttpClient Http = new() { Timeout = TimeSpan.FromMinutes(5) };

    private readonly SemaphoreSlim _gate = new(1, 1);
    private volatile bool _loaded;

    internal string FileName => fileName;
    internal string Version => version;
    internal Place? Here => places.GetValueOrDefault(RuntimeInformation.ProcessArchitecture);

    private string DownloadedPath => Path.Combine(AppStoragePaths.RuntimeDirectory("parts"), $"{Path.GetFileNameWithoutExtension(fileName)}-{version}", fileName);

    /// <summary>While OddSnap is developed, the file lies next to it.</summary>
    private string? FindFile()
    {
        var own = Path.Combine(AppContext.BaseDirectory, "runtimes", RuntimeInformation.RuntimeIdentifier, "native", fileName);
        if (File.Exists(own))
            return own;
        own = Path.Combine(AppContext.BaseDirectory, fileName);
        if (File.Exists(own))
            return own;
        return Here is { } place && new FileInfo(DownloadedPath) is { Exists: true } file && file.Length == place.Bytes ? file.FullName : null;
    }

    public bool IsReady => _loaded || FindFile() is not null;

    /// <summary>Gets the library if it is not on this PC yet, and loads it. What uses it then finds it by its name.</summary>
    public async Task EnsureAsync(CancellationToken cancellationToken = default)
    {
        if (_loaded)
            return;
        await _gate.WaitAsync(cancellationToken).ConfigureAwait(false);
        try
        {
            if (_loaded)
                return;
            if (FindFile() is not { } path)
                await DownloadAsync(path = DownloadedPath, cancellationToken).ConfigureAwait(false);
            NativeLibrary.Load(path);
            _loaded = true;
        }
        finally
        {
            _gate.Release();
        }
    }

    /// <summary>For code that can't wait any other way.</summary>
    public void Ensure()
    {
        if (!_loaded)
            Task.Run(() => EnsureAsync()).GetAwaiter().GetResult();
    }

    /// <summary>Gets the library ahead of time. When that does not work, it is tried again when it is needed.</summary>
    public void Prepare()
    {
        if (!_loaded)
            _ = Task.Run(async () =>
            {
                try { await EnsureAsync().ConfigureAwait(false); }
                catch (Exception ex) { AppDiagnostics.LogWarning("native-part.prepare", $"{fileName}: {ex.Message}", ex); }
            });
    }

    internal async Task DownloadAsync(string path, CancellationToken cancellationToken)
    {
        var place = Here ?? throw new PlatformNotSupportedException($"{fileName} does not come for this processor.");
        const int header = 30, longestNames = 1024;
        using var request = new HttpRequestMessage(HttpMethod.Get, $"https://api.nuget.org/v3-flatcontainer/{package}/{version}/{package}.{version}.nupkg");
        request.Headers.Range = new RangeHeaderValue(place.Offset, place.Offset + header + longestNames + place.Packed);
        using var response = await Http.SendAsync(request, HttpCompletionOption.ResponseHeadersRead, cancellationToken).ConfigureAwait(false);
        response.EnsureSuccessStatusCode();
        if (response.StatusCode != HttpStatusCode.PartialContent)
            throw new HttpRequestException("The server only offers the whole package.");

        Directory.CreateDirectory(Path.GetDirectoryName(path)!);
        string partial = $"{path}.{Guid.NewGuid():N}.part";
        try
        {
            await using (var source = await response.Content.ReadAsStreamAsync(cancellationToken).ConfigureAwait(false))
            {
                var start = new byte[header];
                await source.ReadExactlyAsync(start, cancellationToken).ConfigureAwait(false);
                int names = BinaryPrimitives.ReadUInt16LittleEndian(start.AsSpan(26)) + BinaryPrimitives.ReadUInt16LittleEndian(start.AsSpan(28));
                if (BinaryPrimitives.ReadUInt32LittleEndian(start) != 0x04034B50 || names > longestNames)
                    throw Damaged();
                await source.ReadExactlyAsync(new byte[names], cancellationToken).ConfigureAwait(false);

                await using var unpacked = new DeflateStream(source, CompressionMode.Decompress);
                await using var file = File.Create(partial);
                var buffer = new byte[1 << 16];
                long done = 0;
                for (int read; done <= place.Bytes && (read = await unpacked.ReadAsync(buffer, cancellationToken).ConfigureAwait(false)) > 0; done += read)
                    await file.WriteAsync(buffer.AsMemory(0, read), cancellationToken).ConfigureAwait(false);
            }

            await using (var written = File.OpenRead(partial))
                if (!Convert.ToHexString(await SHA256.HashDataAsync(written, cancellationToken).ConfigureAwait(false)).Equals(place.Hash, StringComparison.OrdinalIgnoreCase))
                    throw Damaged();
            File.Move(partial, path, overwrite: true);
        }
        finally
        {
            try { File.Delete(partial); }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { }
        }

        static InvalidDataException Damaged() => new(LocalizationService.Translate("The download was damaged. Try again."));
    }
}
