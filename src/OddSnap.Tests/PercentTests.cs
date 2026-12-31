using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class PercentTests
{
    [Fact]
    public void EveryPercentIsShownAsItself()
    {
        for (int percent = 0; percent <= 100; percent++)
        {
            Assert.Equal(percent, Percent.Of(percent / 100d));
            Assert.Equal(percent, Percent.Of(percent * 0.01));
        }
    }

    [Theory]
    [InlineData(0.999, 99)]
    [InlineData(1.2, 100)]
    [InlineData(-0.1, 0)]
    public void ItIsDoneOnlyAtTheEnd(double done, int percent) => Assert.Equal(percent, Percent.Of(done));
}
