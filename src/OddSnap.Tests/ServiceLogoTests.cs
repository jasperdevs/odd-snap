using OddSnap.Models;
using OddSnap.Services;
using OddSnap.UI;
using Xunit;

namespace OddSnap.Tests;

public sealed class ServiceLogoTests
{
    [Fact]
    public void EveryServiceHasItsLogo()
    {
        _ = System.IO.Packaging.PackUriHelper.UriSchemePack; // the logos are inside the app
        var files = Enum.GetValues<UploadDestination>().Select(UploadService.GetUploadsLogoPath)
            .Concat(Enum.GetValues<AiChatProvider>().Select(OpenInAiMenu.GetLogoFile))
            .Where(file => !string.IsNullOrEmpty(file))
            .Distinct()
            .ToList();

        Assert.True(files.Count > 15);
        Assert.Equal([], files.Where(file => ServiceLogo.Get(file) is null));
    }
}
