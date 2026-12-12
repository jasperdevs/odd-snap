using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class AppStoragePathsTests
{
    // 0.10 gave the portable copy a folder of its own, and everyone who updated a portable copy lost their settings and history.
    [Theory]
    [InlineData("OddSnap", true)]
    [InlineData("Yoink", true)]
    [InlineData(null, false)]
    public void PortableCopiesKeepTheDataEarlierVersionsLeft(string? folder, bool keeps)
    {
        var appData = Directory.CreateDirectory(Path.Combine(Path.GetTempPath(), $"oddsnap-appdata-{Guid.NewGuid():N}")).FullName;
        try
        {
            if (folder is not null)
                File.WriteAllText(Path.Combine(Directory.CreateDirectory(Path.Combine(appData, folder)).FullName, "settings.json"), "{}");
            Directory.CreateDirectory(Path.Combine(appData, "Something else"));

            Assert.Equal(keeps, AppStoragePaths.HasDataFromEarlierVersions(appData));
        }
        finally
        {
            Directory.Delete(appData, recursive: true);
        }
    }
}
