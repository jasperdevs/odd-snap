using System.IO;
using System.IO.Compression;
using System.Net.Http;
using System.Runtime.InteropServices;
using System.Security.Cryptography;

namespace OddSnap.Services;

/// <summary>
/// Gets FFmpeg for people whose system does not have it, without a password or another program. It comes from the
/// package imageio-ffmpeg on PyPI, which holds one file that runs by itself.
/// </summary>
internal static class FfmpegDownload
{
    private const string Host = "https://files.pythonhosted.org/packages/";
    private const string Name = "imageio_ffmpeg-0.8.2-py3-none-";

    private static readonly HttpClient Http = new() { Timeout = Timeout.InfiniteTimeSpan };

    /// <summary>Where the package is, and the SHA-256 it must have.</summary>
    internal static (string Address, string Hash) Find(bool mac, Architecture processor) => (mac, processor) switch
    {
        (true, Architecture.Arm64) => ($"{Host}dc/4d/6dd3d55215c69761ffcdd5042ac761cc8b70f2777f363e0e7850336523d0/{Name}macosx_12_0_arm64.whl", "113f7c0b6ea4bbc67005ddb0d8b63ed27a35b01c13c79ea9c459442f627aa4f3"),
        (true, Architecture.X64) => ($"{Host}9a/ba/3fec33193ac1ac28eb1a096d753955fa1db6cb09affc9eb935f3f6abbb2f/{Name}macosx_10_13_x86_64.whl", "f9cbd6416cf0238f0e94167d91b3326b22d4588eeae1fd788c2e7cac9fc0c7c5"),
        (false, Architecture.Arm64) => ($"{Host}1f/bb/215ed2738b3bc7ecfd2021d6017fcecfdd596615ff2ee4316e04ddd34868/{Name}manylinux_2_28_aarch64.whl", "adc2265a001ea60b92b11898c01e47a4d1f3ff8443d7d5992c8e907dbfe8da92"),
        (false, Architecture.X64) => ($"{Host}5d/14/3b70aad546d18016d41ab45f41046ea0ab857a9b353fdf12f3f07a7a6f15/{Name}manylinux_2_28_x86_64.whl", "4749aa8d7c46c0c194373e97d0dba0b8cee66cd1c4fcea84a91ac37d46f79dc1"),
        _ => throw new PlatformNotSupportedException("FFmpeg does not come for this processor."),
    };

    /// <summary>Puts FFmpeg in the folder, where VideoRecorder looks for it.</summary>
    public static async Task GetAsync(string folder, Action<InstallProgress> report, CancellationToken cancellationToken)
    {
        var (address, hash) = Find(OperatingSystem.IsMacOS(), RuntimeInformation.ProcessArchitecture);
        Directory.CreateDirectory(folder);
        string target = Path.Combine(folder, "ffmpeg");
        string partial = $"{target}.{Guid.NewGuid():N}.part";
        // Nobody else has the file open, and it is gone when this is done or OddSnap closes.
        await using var package = new FileStream($"{partial}.zip", FileMode.CreateNew, FileAccess.ReadWrite, FileShare.None, 1 << 16, FileOptions.DeleteOnClose | FileOptions.Asynchronous);
        try
        {
            using (var response = await Http.GetAsync(address, HttpCompletionOption.ResponseHeadersRead, cancellationToken).ConfigureAwait(false))
            {
                response.EnsureSuccessStatusCode();
                await using var source = await response.Content.ReadAsStreamAsync(cancellationToken).ConfigureAwait(false);
                var buffer = new byte[1 << 16];
                int percent = -1;
                for (int read; (read = await source.ReadAsync(buffer, cancellationToken).ConfigureAwait(false)) > 0;)
                {
                    await package.WriteAsync(buffer.AsMemory(0, read), cancellationToken).ConfigureAwait(false);
                    if (response.Content.Headers.ContentLength is > 0 and var length && (int)(package.Length * 100 / length) is var now && now != percent)
                        report(new InstallProgress((percent = now) / 100d, Replacing: false));
                }
            }

            package.Position = 0;
            if (!Convert.ToHexString(await SHA256.HashDataAsync(package, cancellationToken).ConfigureAwait(false)).Equals(hash, StringComparison.OrdinalIgnoreCase))
                throw new InvalidDataException(LocalizationService.Translate("The download was damaged. Try again."));

            package.Position = 0;
            using var files = new ZipArchive(package, ZipArchiveMode.Read, leaveOpen: true);
            var program = files.Entries.Single(entry => entry.FullName.StartsWith("imageio_ffmpeg/binaries/ffmpeg-", StringComparison.Ordinal));
            await using (var from = program.Open())
            await using (var to = File.Create(partial))
                await from.CopyToAsync(to, cancellationToken).ConfigureAwait(false);
            if (!OperatingSystem.IsWindows())
                File.SetUnixFileMode(partial, UnixFileMode.UserRead | UnixFileMode.UserWrite | UnixFileMode.UserExecute | UnixFileMode.GroupRead | UnixFileMode.OtherRead);
            File.Move(partial, target, overwrite: true);
        }
        finally
        {
            File.Delete(partial);
        }
    }
}
