using OddSnap.Models;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public class SoundServiceTests
{
    [Fact]
    public void GetLevels_ShowsHowLoudEachPartIs()
    {
        var previousPack = SoundService.CurrentPack;
        try
        {
            foreach (var pack in Enum.GetValues<SoundPack>())
            {
                SoundService.SetPack(pack);
                var sound = SoundService.GetCaptureSound(null);
                var levels = SoundService.GetLevels(sound, 24);

                Assert.Equal(24, levels.Length);
                Assert.Equal(1, levels.Max(), 6);
                Assert.All(levels, level => Assert.InRange(level, 0, 1));
                Assert.InRange(SoundService.GetLength(sound).TotalSeconds, 0.02, 5);
            }
        }
        finally
        {
            SoundService.SetPack(previousPack);
        }
    }
}
