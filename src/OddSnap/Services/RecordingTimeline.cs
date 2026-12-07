namespace OddSnap.Services;

/// <summary>One stretch of a recording and what happens to it.</summary>
internal readonly record struct RecordingPart(TimeSpan From, TimeSpan To, double Speed = 1, bool Removed = false)
{
    public TimeSpan Length => To - From;
}

/// <summary>
/// What to keep of a recording, and how fast to play it. Parts cover the whole recording without gaps, and times
/// always refer to the recording as it was made. Never changed in place, so undo can go back to an earlier one.
/// </summary>
internal sealed record RecordingTimeline(TimeSpan Duration, TimeSpan Start, TimeSpan End, IReadOnlyList<RecordingPart> Parts)
{
    public static readonly TimeSpan Shortest = TimeSpan.FromSeconds(0.1);

    /// <summary>What can be chosen. One and a half is for talking, the fast ones for waiting.</summary>
    public static readonly double[] Speeds = [0.5, 1, 1.25, 1.5, 2, 4, 8];

    public static RecordingTimeline Whole(TimeSpan duration) => new(duration, TimeSpan.Zero, duration, [new RecordingPart(TimeSpan.Zero, duration)]);

    /// <summary>What will be in the result, in order.</summary>
    public IReadOnlyList<RecordingPart> Kept
    {
        get
        {
            var kept = new List<RecordingPart>();
            foreach (var part in Parts)
            {
                var cut = part with { From = Max(part.From, Start), To = Min(part.To, End) };
                if (part.Removed || cut.Length <= TimeSpan.Zero)
                    continue;
                // Neighbors that are treated the same need no seam.
                if (kept.Count > 0 && kept[^1].To == cut.From && kept[^1].Speed == cut.Speed)
                    kept[^1] = kept[^1] with { To = cut.To };
                else
                    kept.Add(cut);
            }

            return kept;
        }
    }

    public TimeSpan ResultLength => Kept.Aggregate(TimeSpan.Zero, (sum, part) => sum + part.Length / part.Speed);

    public bool IsWhole => Kept is [{ Speed: 1 } only] && only.Length >= Duration - TimeSpan.FromMilliseconds(20);

    /// <summary>True when only the start or end was cut, which is much faster to save.</summary>
    public bool OnlyEndsCut => Kept is [{ Speed: 1 }];

    public int IndexAt(TimeSpan time)
    {
        for (int i = 0; i < Parts.Count - 1; i++)
        {
            if (time < Parts[i].To)
                return i;
        }

        return Parts.Count - 1;
    }

    public bool CanSplitAt(TimeSpan time) => Parts[IndexAt(time)] is var part && time - part.From >= Shortest && part.To - time >= Shortest;

    public RecordingTimeline SplitAt(TimeSpan time)
    {
        if (!CanSplitAt(time))
            return this;
        int index = IndexAt(time);
        var parts = Parts.ToList();
        parts[index] = parts[index] with { To = time };
        parts.Insert(index + 1, Parts[index] with { From = time });
        return this with { Parts = parts };
    }

    public RecordingTimeline WithPart(int index, double? speed = null, bool? removed = null)
    {
        var parts = Parts.ToList();
        parts[index] = parts[index] with { Speed = speed ?? parts[index].Speed, Removed = removed ?? parts[index].Removed };
        var next = this with { Parts = parts };
        // Something has to be left.
        return next.Kept.Count == 0 ? this : next;
    }

    /// <summary>Moves the seam after part <paramref name="index"/>.</summary>
    public RecordingTimeline MoveSeam(int index, TimeSpan time)
    {
        var parts = Parts.ToList();
        time = Max(parts[index].From + Shortest, Min(parts[index + 1].To - Shortest, time));
        parts[index] = parts[index] with { To = time };
        parts[index + 1] = parts[index + 1] with { From = time };
        return this with { Parts = parts };
    }

    /// <summary>Makes two parts one again. The first one decides what happens to it.</summary>
    public RecordingTimeline RemoveSeam(int index)
    {
        var parts = Parts.ToList();
        parts[index] = parts[index] with { To = parts[index + 1].To };
        parts.RemoveAt(index + 1);
        return this with { Parts = parts };
    }

    public RecordingTimeline WithStart(TimeSpan time) => this with { Start = Max(TimeSpan.Zero, Min(time, Max(TimeSpan.Zero, End - Shortest))) };

    public RecordingTimeline WithEnd(TimeSpan time) => this with { End = Min(Duration, Max(time, Min(Duration, Start + Shortest))) };

    /// <summary>When a moment of the recording comes in the result. What was removed is at the seam.</summary>
    public TimeSpan ToResult(TimeSpan time)
    {
        var result = TimeSpan.Zero;
        foreach (var part in Kept)
        {
            if (time <= part.From)
                break;
            result += (Min(time, part.To) - part.From) / part.Speed;
        }

        return result;
    }

    /// <summary>The next moment that is kept, starting at <paramref name="time"/>, or null at the end.</summary>
    public (TimeSpan Time, double Speed)? NextKept(TimeSpan time)
    {
        foreach (var part in Kept)
        {
            if (time < part.To)
                return (Max(time, part.From), part.Speed);
        }

        return null;
    }

    private static TimeSpan Max(TimeSpan a, TimeSpan b) => a > b ? a : b;
    private static TimeSpan Min(TimeSpan a, TimeSpan b) => a < b ? a : b;
}
