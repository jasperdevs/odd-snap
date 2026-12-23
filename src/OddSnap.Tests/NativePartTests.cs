using System.IO;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class NativePartTests
{
    /// <summary>When a package gets a new version, what is downloaded has to become that version too.</summary>
    [Fact]
    public void WhatIsDownloadedIsTheVersionOddSnapWasBuiltWith()
    {
        foreach (var part in new[] { NativePart.ModelRunner, NativePart.PictureLibrary })
        {
            var file = new[] { Path.Combine("runtimes", "win-x64", "native"), "" }
                .Select(folder => Path.Combine(AppContext.BaseDirectory, folder, part.FileName)).First(File.Exists);
            if (RuntimeInformation.ProcessArchitecture == Architecture.X64)
                Assert.Equal(part.Here!.Hash, Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(file))), ignoreCase: true);
        }
    }

    [Fact]
    public async Task ThePartComesOutOfThePackageWhole()
    {
        var folder = Directory.CreateTempSubdirectory("oddsnap_part_");
        try
        {
            string path = Path.Combine(folder.FullName, "libSkiaSharp.dll");
            try { await NativePart.PictureLibrary.DownloadAsync(path, CancellationToken.None); }
            catch (System.Net.Http.HttpRequestException) { return; } // no internet here

            Assert.Equal(NativePart.PictureLibrary.Here!.Bytes, new FileInfo(path).Length);
            Assert.Single(folder.GetFiles());
        }
        finally
        {
            folder.Delete(recursive: true);
        }
    }
}
