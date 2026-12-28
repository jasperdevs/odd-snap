using System.ComponentModel;
using OddSnap.Models;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class OpenWithTests
{
    private const int Cancelled = unchecked((int)0x800704C7);

    [Fact]
    public void CancellingOpensNoSecondWindow()
    {
        Assert.False(OfficeExportService.ShowOpenWithDialog("a.png", _ => Cancelled, _ => Assert.Fail("A second window was opened.")));
        Assert.False(OfficeExportService.ShowOpenWithDialog("a.png", _ => throw new DllNotFoundException(), _ => throw new Win32Exception(1223)));
    }

    [Fact]
    public void TheOtherWindowIsOnlyForWhenTheFirstDoesNotWork()
    {
        string? other = null;
        Assert.True(OfficeExportService.ShowOpenWithDialog("a.png", _ => 0, path => other = path));
        Assert.Null(other);
        Assert.True(OfficeExportService.ShowOpenWithDialog("a.png", _ => unchecked((int)0x80004005), path => other = path));
        Assert.Equal("a.png", other);
    }

    [Theory]
    [InlineData("{0}")]
    [InlineData("\"{0}\"")]
    [InlineData("  \"{0}\" ")]
    public void AnAppInQuotesIsFound(string written)
    {
        var app = Environment.ProcessPath!;
        var settings = new AppSettings { OpenWithApps = new(StringComparer.OrdinalIgnoreCase) { [".png"] = string.Format(written, app) } };
        Assert.True(OfficeExportService.TryGetConfiguredApp(settings, "png", out var found));
        Assert.Equal(app, found);
    }
}
