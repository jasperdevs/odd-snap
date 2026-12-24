using System.IO;
using System.Security.Cryptography;
using OddSnap.Services;

namespace System.Security.Cryptography;

internal enum DataProtectionScope { CurrentUser }

/// <summary>What Windows does with a key of the user, done with a key in a file that only the user can read.</summary>
internal static class ProtectedData
{
    private static readonly Lazy<byte[]> Key = new(LoadKey);

    private static byte[] LoadKey()
    {
        string path = Path.Combine(AppStoragePaths.DataDirectory, "secrets.key");
        if (File.Exists(path) && File.ReadAllBytes(path) is { Length: 32 } key)
            return key;
        key = RandomNumberGenerator.GetBytes(32);
        Directory.CreateDirectory(AppStoragePaths.DataDirectory);
        var options = new FileStreamOptions { Mode = FileMode.Create, Access = FileAccess.Write };
        if (!OperatingSystem.IsWindows())
            options.UnixCreateMode = UnixFileMode.UserRead | UnixFileMode.UserWrite;
        using var file = new FileStream(path, options);
        file.Write(key);
        return key;
    }

    public static byte[] Protect(byte[] data, byte[] entropy, DataProtectionScope scope)
    {
        using var aes = new AesGcm(Key.Value, 16);
        var result = new byte[12 + 16 + data.Length];
        RandomNumberGenerator.Fill(result.AsSpan(0, 12));
        aes.Encrypt(result.AsSpan(0, 12), data, result.AsSpan(28), result.AsSpan(12, 16), entropy);
        return result;
    }

    public static byte[] Unprotect(byte[] data, byte[] entropy, DataProtectionScope scope)
    {
        using var aes = new AesGcm(Key.Value, 16);
        var result = new byte[data.Length - 28];
        aes.Decrypt(data.AsSpan(0, 12), data.AsSpan(28), data.AsSpan(12, 16), result, entropy);
        return result;
    }
}
