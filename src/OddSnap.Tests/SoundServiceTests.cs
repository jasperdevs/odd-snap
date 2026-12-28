using OddSnap.Models;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public class SoundServiceTests
{
    [Fact]
    public void AtVolume_MakesASoundQuieterAndKeepsItsLength()
    {
        var sound = SoundPackSynth.Render(SoundPack.Default, SoundEvent.Capture);
        var half = SoundService.AtVolume(sound, 50);

        Assert.Same(sound, SoundService.AtVolume(sound, 100));
        Assert.Equal(SoundService.GetLength(sound), SoundService.GetLength(half));
        Assert.InRange((double)Loudest(half) / Loudest(sound), 0.24, 0.26); // about half as loud to ears
        Assert.Equal(0, Loudest(SoundService.AtVolume(sound, 0)));

        static int Loudest(byte[] wav)
        {
            using var reader = new NAudio.Wave.WaveFileReader(new System.IO.MemoryStream(wav));
            var bytes = new byte[reader.Length];
            reader.ReadExactly(bytes);
            return Enumerable.Range(0, bytes.Length / 2).Max(i => Math.Abs((int)BitConverter.ToInt16(bytes, i * 2)));
        }
    }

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
