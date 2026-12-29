using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

/// <summary>With a pretend sound: nothing is heard.</summary>
public sealed class SoundQueueTests
{
    private static readonly TimeSpan Patience = TimeSpan.FromSeconds(20);
    private static Lazy<byte[]> Sound(byte name) => new([name]);

    [Fact]
    public void ClosingStopsALongSoundAndForgetsTheRest()
    {
        using var started = new ManualResetEventSlim();
        var played = new List<byte>();
        var queue = new SoundQueue((wav, stop) =>
        {
            played.Add(wav[0]);
            started.Set();
            Assert.True(SpinWait.SpinUntil(stop, Patience));
        });
        queue.Add(Sound(1), toTheEnd: true);
        Assert.True(started.Wait(Patience, TestContext.Current.CancellationToken));
        queue.Add(Sound(2));
        queue.Add(Sound(3));

        Assert.True(queue.Close(Patience));
        queue.Add(Sound(4));
        Assert.Equal([1], played);
    }

    [Fact]
    public void ASoundThatWillNotStopCanStillAskAfterClosing()
    {
        using var started = new ManualResetEventSlim();
        using var goOn = new ManualResetEventSlim();
        using var asked = new ManualResetEventSlim();
        Exception? problem = null;
        var queue = new SoundQueue((_, stop) =>
        {
            started.Set();
            goOn.Wait(Patience, TestContext.Current.CancellationToken);
            problem = Record.Exception(() => Assert.True(stop()));
            asked.Set();
        });
        queue.Add(Sound(1));
        Assert.True(started.Wait(Patience, TestContext.Current.CancellationToken));

        Assert.False(queue.Close(TimeSpan.FromMilliseconds(50)));
        goOn.Set();
        Assert.True(asked.Wait(Patience, TestContext.Current.CancellationToken));
        Assert.Null(problem);
        Assert.True(queue.Close(Patience)); // the thread ended by itself: nothing was thrown outside of a sound
    }

    /// <summary>As when a recording of the desktop sound starts right after a capture.</summary>
    [Fact]
    public void SilencingStopsWhatPlaysAndForgetsWhatWaits()
    {
        using var started = new ManualResetEventSlim();
        using var last = new ManualResetEventSlim();
        bool silenced = false;
        var played = new List<byte>();
        SoundQueue? queue = null;
        queue = new SoundQueue((wav, stop) =>
        {
            played.Add(wav[0]);
            if (wav[0] == 5)
            {
                last.Set();
                return;
            }
            started.Set();
            Assert.True(SpinWait.SpinUntil(() => queue!.MustStop && stop(), Patience));
        }, () => Volatile.Read(ref silenced));
        queue.Add(Sound(1), toTheEnd: true);
        Assert.True(started.Wait(Patience, TestContext.Current.CancellationToken));
        queue.Add(Sound(2));
        Volatile.Write(ref silenced, true);
        Assert.True(queue.Silence(Patience));
        queue.Add(Sound(3));

        Volatile.Write(ref silenced, false);
        queue.Add(Sound(5));
        Assert.True(last.Wait(Patience, TestContext.Current.CancellationToken));
        Assert.True(queue.Close(Patience));
        Assert.Equal([1, 5], played);
    }

    [Theory]
    [InlineData(false)]
    [InlineData(true)]
    public void AWaitingSoundTakesOverUnlessThisOneIsTheUsersOwn(bool toTheEnd)
    {
        using var started = new ManualResetEventSlim();
        using var added = new ManualResetEventSlim();
        using var second = new ManualResetEventSlim();
        bool before = true, after = toTheEnd;
        var queue = new SoundQueue((wav, stop) =>
        {
            if (wav[0] == 2)
            {
                second.Set();
                return;
            }
            before = stop();
            started.Set();
            added.Wait(Patience, TestContext.Current.CancellationToken);
            after = stop();
        });
        queue.Add(Sound(1), toTheEnd);
        Assert.True(started.Wait(Patience, TestContext.Current.CancellationToken));
        queue.Add(Sound(2));
        added.Set();

        Assert.True(second.Wait(Patience, TestContext.Current.CancellationToken));
        Assert.False(before);
        Assert.Equal(!toTheEnd, after);
        Assert.True(queue.Close(Patience));
    }
}
