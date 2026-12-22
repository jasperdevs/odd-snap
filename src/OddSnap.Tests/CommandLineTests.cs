using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class CommandLineTests
{
    [Theory]
    [InlineData("fullscreen", SingleInstanceActivationRequest.Fullscreen)]
    [InlineData("--window", SingleInstanceActivationRequest.ActiveWindow)]
    [InlineData("/settings", SingleInstanceActivationRequest.OpenSettings)]
    [InlineData("--settings", SingleInstanceActivationRequest.OpenSettings)]
    [InlineData("OCR", SingleInstanceActivationRequest.Text)]
    [InlineData("gif", SingleInstanceActivationRequest.RecordGif)]
    public void AWordAfterTheProgramIsACommand(string word, SingleInstanceActivationRequest expected)
        => Assert.Equal(expected, SingleInstanceActivationService.FromArguments([word]));

    [Fact]
    public void WhatIsNotACommandIsLeftAlone()
    {
        Assert.Null(SingleInstanceActivationService.FromArguments([]));
        Assert.Null(SingleInstanceActivationService.FromArguments(["--post-install"]));
        Assert.Null(SingleInstanceActivationService.FromArguments(["--uninstall"]));
        Assert.Equal(SingleInstanceActivationRequest.Scroll, SingleInstanceActivationService.FromArguments(["--quiet", "scroll"]));
    }

    [Fact]
    public void APictureIsPassedOnWithItsFullPath()
    {
        var picture = SingleInstanceActivationService.PictureFromArguments(["pin", "my shot.PNG"]);
        Assert.Equal(Path.GetFullPath("my shot.PNG"), picture);

        var message = SingleInstanceActivationService.ToMessage(SingleInstanceActivationRequest.PinLast, picture);
        Assert.True(SingleInstanceActivationService.TryReadMessage(message, out var request, out var received));
        Assert.Equal(SingleInstanceActivationRequest.PinLast, request);
        Assert.Equal(picture, received);
    }

    [Fact]
    public void WithoutAPictureNoneIsPassedOn()
    {
        Assert.Null(SingleInstanceActivationService.PictureFromArguments(["fullscreen", "--post-install", "notes.txt"]));
        Assert.True(SingleInstanceActivationService.TryReadMessage("fullscreen", out var request, out var picture));
        Assert.Equal(SingleInstanceActivationRequest.Fullscreen, request);
        Assert.Null(picture);
        Assert.False(SingleInstanceActivationService.TryReadMessage(null, out _, out _));
    }

    [Fact]
    public void EveryCommandReachesTheRunningOddSnapAsItself()
    {
        foreach (var request in Enum.GetValues<SingleInstanceActivationRequest>())
        {
            Assert.True(SingleInstanceActivationService.TryParse(SingleInstanceActivationService.ToMessage(request), out var understood));
            Assert.Equal(request, understood);
        }
    }
}
