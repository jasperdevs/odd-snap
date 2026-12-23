using System.Text.RegularExpressions;
using System.Xml.Linq;
using OddSnap.Services;
using Windows.ApplicationModel;
using Xunit;

namespace OddSnap.Tests;

public class PackagedAppTests
{
    private const string Package = @"C:\Program Files\WindowsApps\Jasper.OddSnap_1.10.22.0_x64__abc";

    [Theory]
    [InlineData(Package, Package + @"\OddSnap.exe", true)]
    [InlineData(Package + @"\", @"c:\program files\windowsapps\jasper.oddsnap_1.10.22.0_x64__abc\ODDSNAP.EXE", true)]
    // Not in a package at all.
    [InlineData(null, @"C:\Users\me\AppData\Local\JasperDevs.OddSnap\current\OddSnap.exe", false)]
    // The installed or portable one, started from a packaged program: Windows says it is part of that package.
    [InlineData(@"C:\Program Files\WindowsApps\Microsoft.PowerShell_7_x64__abc", @"C:\Users\me\AppData\Local\JasperDevs.OddSnap\current\OddSnap.exe", false)]
    [InlineData(Package, Package + @"2\OddSnap.exe", false)]
    [InlineData(Package, null, false)]
    public void OnlyTheCopyInItsOwnPackageFolderIsPackaged(string? packageFolder, string? exe, bool expected)
        => Assert.Equal(expected, PackagedApp.IsInside(packageFolder, exe));

    // This has to hold when the tests are started from a packaged terminal as well.
    [Fact]
    public void ACopyOutsideAPackageKeepsItsUpdaterAndItsFolders()
    {
        Assert.False(PackagedApp.IsPackaged);
        Assert.False(PackagedApp.StartedWithWindows);
        Assert.DoesNotContain(@"\Packages\", AppStoragePaths.DataDirectory, StringComparison.OrdinalIgnoreCase);
    }

    [Theory]
    [InlineData(StartupTaskState.Enabled, true)]
    [InlineData(StartupTaskState.EnabledByPolicy, true)]
    [InlineData(StartupTaskState.Disabled, false)]
    [InlineData(StartupTaskState.DisabledByUser, false)]
    [InlineData(StartupTaskState.DisabledByPolicy, false)]
    public void StartupStateIsReadAsOnOrOff(StartupTaskState state, bool on) => Assert.Equal(on, PackagedApp.IsOn(state));

    [Fact]
    public void TheManifestAgreesWithTheApp()
    {
        var root = new DirectoryInfo(AppContext.BaseDirectory);
        while (root is not null && !File.Exists(Path.Combine(root.FullName, "OddSnap.sln")))
            root = root.Parent;
        Assert.NotNull(root);
        var manifest = XDocument.Load(Path.Combine(root.FullName, "scripts", "msix", "AppxManifest.xml"));

        var startup = Assert.Single(manifest.Descendants(), element => element.Name.LocalName == "StartupTask");
        Assert.Equal(PackagedApp.StartupTaskId, startup.Attribute("TaskId")?.Value);
        // OddSnap turns it on at its first start, unless the setting is off.
        Assert.Equal("false", startup.Attribute("Enabled")?.Value);

        Assert.Equal(
            CaptureOutputService.PictureExtensions.Order(),
            manifest.Descendants().Where(element => element.Name.LocalName == "FileType").Select(element => element.Value).Order());

        // The name and publisher are only written in identity.json.
        var identity = Assert.Single(manifest.Descendants(), element => element.Name.LocalName == "Identity");
        Assert.All(["Name", "Publisher", "Version"], name => Assert.Matches(new Regex(@"^\{\w+\}$"), identity.Attribute(name)?.Value));
    }
}
