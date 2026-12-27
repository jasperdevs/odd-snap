using System.Drawing;
using System.Drawing.Imaging;
using System.Numerics;
using System.Runtime.InteropServices;
using System.Runtime.Intrinsics;

namespace OddSnap.Capture;

/// <summary>
/// One picture of a scrolling capture as lines in the direction it scrolls: its rows, or its columns when the page
/// goes sideways. With a short summary of every line, to compare it quickly.
/// </summary>
internal sealed class ScrollLines
{
    /// <summary>A line is looked at in this many pieces, a bit in a ulong each.</summary>
    public const int Buckets = 48;
    /// <summary>And in larger parts, that find the same line in another picture at once.</summary>
    public const int Parts = 6;
    /// <summary>How much lighter or darker a pixel may be and still count as the same.</summary>
    private const int Tolerance = 6;

    private readonly bool _sideways;
    private readonly int[] _pixels;
    private readonly byte[] _light; // only what is compared: not the edges, where scroll bars are
    private readonly byte[] _shade, _busy;
    private readonly ulong[] _marks;
    private readonly int _left, _width, _bucket;

    public ScrollLines(Size size, bool sideways)
    {
        _sideways = sideways;
        (Width, Count) = sideways ? (size.Height, size.Width) : (size.Width, size.Height);
        _pixels = new int[checked(Width * Count)];
        _left = Math.Min(Width / 5, Math.Max(2, Width / 40));
        _width = Width - _left * 2;
        _bucket = Math.Max(1, _width / Buckets);
        _light = new byte[_width * Count];
        _shade = new byte[Buckets * Count];
        _busy = new byte[Buckets * Count];
        _marks = new ulong[Parts * Count];
        Telling = new ulong[Count];
        Fresh = new ulong[Count];
        Sides = new ulong[Count];
    }

    /// <summary>An empty one of the same kind.</summary>
    public ScrollLines(ScrollLines like) : this(like._sideways ? new Size(like.Count, like.Width) : new Size(like.Width, like.Count), like._sideways) { }

    public int Width { get; }
    public int Count { get; }

    /// <summary>For every line, which pieces show text, lines or pictures, not just a plain color.</summary>
    public ulong[] Telling { get; }

    /// <summary>Those of them that are not the same as in the line above. The side of a box looks the same all the way down.</summary>
    public ulong[] Fresh { get; }

    /// <summary>Which pieces have the side of a shape or a line in them, which is too little to count as telling.</summary>
    public ulong[] Sides { get; }

    public Span<int> Line(int y) => _pixels.AsSpan(y * Width, Width);
    public ReadOnlySpan<ulong> Marks(int y) => _marks.AsSpan(y * Parts, Parts);
    private ReadOnlySpan<byte> Light(int y) => _light.AsSpan(y * _width, _width);

    public bool SameAs(ScrollLines other) => _light.AsSpan().SequenceEqual(other._light);

    public void Read(Bitmap bitmap)
    {
        var data = bitmap.LockBits(new Rectangle(Point.Empty, bitmap.Size), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        try
        {
            if (!_sideways)
                for (int y = 0; y < Count; y++)
                    Marshal.Copy(data.Scan0 + y * data.Stride, _pixels, y * Width, Width);
            else
            {
                var row = new int[Count];
                for (int x = 0; x < Width; x++)
                {
                    Marshal.Copy(data.Scan0 + x * data.Stride, row, 0, Count);
                    for (int y = 0; y < Count; y++)
                        _pixels[y * Width + x] = row[y];
                }
            }
        }
        finally
        {
            bitmap.UnlockBits(data);
        }

        Describe();
    }

    /// <summary>The same picture for a page that goes the other way.</summary>
    public ScrollLines Turned()
    {
        var turned = new ScrollLines(_sideways ? new Size(Count, Width) : new Size(Width, Count), !_sideways);
        for (int y = 0; y < Count; y++)
            for (int x = 0; x < Width; x++)
                turned._pixels[x * Count + y] = _pixels[y * Width + x];
        turned.Describe();
        return turned;
    }

    /// <summary>Sums up the pixels, once they are there.</summary>
    public void Describe()
    {
        for (int y = 0; y < Count; y++)
        {
            var pixels = _pixels.AsSpan(y * Width + _left, _width);
            var light = _light.AsSpan(y * _width, _width);
            for (int x = 0; x < light.Length; x++)
            {
                int pixel = pixels[x];
                light[x] = (byte)(((pixel & 255) * 29 + (pixel >> 8 & 255) * 150 + (pixel >> 16 & 255) * 77) >> 8);
            }

            ulong telling = 0, fresh = 0, sides = 0;
            var above = y == 0 ? default : _light.AsSpan((y - 1) * _width, _width);
            int previous = light[0];
            for (int b = 0; b < Buckets; b++)
            {
                var (from, to) = Piece(b);
                int sum = 0, detail = 0, sharpest = 0;
                for (int x = from; x < to; x++)
                {
                    sum += light[x];
                    int change = Math.Abs(light[x] - previous);
                    detail += change;
                    sharpest = Math.Max(sharpest, change);
                    previous = light[x];
                }

                int size = Math.Max(1, to - from), at = y * Buckets + b;
                _shade[at] = (byte)(sum / size);
                _busy[at] = (byte)(detail / size);
                if (sharpest >= 20)
                    sides |= 1ul << b;
                // The top or bottom edge of a picture tells where it is as well as text does.
                if (detail > size / 2 || y > 0 && Math.Abs(_shade[at] - _shade[at - Buckets]) > 1)
                {
                    telling |= 1ul << b;
                    if (y > 0 && !light[from..to].SequenceEqual(above[from..to]))
                        fresh |= 1ul << b;
                }
            }

            (Telling[y], Fresh[y], Sides[y]) = (telling, fresh, sides);
            for (int part = 0; part < Parts; part++)
            {
                int from = Piece(part * (Buckets / Parts)).From, to = Piece((part + 1) * (Buckets / Parts) - 1).To;
                ulong mark = 14695981039346656037;
                var bytes = light[from..to];
                for (; bytes.Length >= 8; bytes = bytes[8..])
                    mark = BitOperations.RotateLeft((mark ^ MemoryMarshal.Read<ulong>(bytes)) * 0x9E3779B97F4A7C15, 29);
                foreach (byte one in bytes)
                    mark = (mark ^ one) * 1099511628211;
                _marks[y * Parts + part] = mark ^ (ulong)part << 60;
            }
        }
    }

    /// <summary>The last piece also has what is left over.</summary>
    private (int From, int To) Piece(int b) =>
        (Math.Min(_width, b * _bucket), b == Buckets - 1 ? _width : Math.Min(_width, (b + 1) * _bucket));

    /// <summary>Which pieces of two lines look different. A pixel by itself does not count.</summary>
    public ulong Differing(int y, ScrollLines other, int otherY, ulong pieces)
    {
        var a = Light(y);
        var c = other.Light(otherY);
        if (a.SequenceEqual(c))
            return 0;

        ulong differing = 0;
        for (; pieces != 0; pieces &= pieces - 1)
        {
            int b = BitOperations.TrailingZeroCount(pieces);
            var (from, to) = Piece(b);
            if (a[from..to].SequenceEqual(c[from..to]))
                continue;
            int changed = 0;
            for (int x = from; x < to && changed < 2; x++)
            {
                if (Math.Abs(a[x] - c[x]) > Tolerance)
                    changed++;
            }

            if (changed == 2 || changed == 1 && _bucket < 4)
                differing |= 1ul << b;
        }

        return differing;
    }

    /// <summary>Which pieces of two lines are about as light and have about as much detail.</summary>
    public ulong Alike(int y, ScrollLines other, int otherY)
    {
        ulong alike = 0;
        ref byte shade = ref _shade[y * Buckets], otherShade = ref other._shade[otherY * Buckets];
        ref byte busy = ref _busy[y * Buckets], otherBusy = ref other._busy[otherY * Buckets];
        for (nuint at = 0; at < Buckets; at += 16)
        {
            var one = Apart(Vector128.LoadUnsafe(ref shade, at), Vector128.LoadUnsafe(ref otherShade, at));
            var two = Apart(Vector128.LoadUnsafe(ref busy, at), Vector128.LoadUnsafe(ref otherBusy, at));
            var close = Vector128.LessThanOrEqual(Vector128.Max(one, two), Vector128.Create((byte)8));
            alike |= (ulong)close.ExtractMostSignificantBits() << (int)at;
        }

        return alike;

        static Vector128<byte> Apart(Vector128<byte> a, Vector128<byte> b) => Vector128.Max(a, b) - Vector128.Min(a, b);
    }

    /// <summary>How far apart the pixels of two lines are in all, in these pieces.</summary>
    public int Distance(int y, ScrollLines other, int otherY, ulong pieces)
    {
        var a = Light(y);
        var c = other.Light(otherY);
        int total = 0;
        for (; pieces != 0; pieces &= pieces - 1)
        {
            var (from, to) = Piece(BitOperations.TrailingZeroCount(pieces));
            for (int x = from; x < to; x += 2)
                total += Math.Abs(a[x] - c[x]);
        }

        return total;
    }
}

/// <summary>
/// Finds how far a page moved between two pictures. Lines that are exactly the same in both tell the likely distances,
/// and comparing the pictures there tells which is right. A video, an animation, a blinking caret or a picture that
/// loads may differ, and what stays in place, like a header or a side bar, is left out. The best place has to be
/// clearly better than any other: plain or repeating content could fit in several.
/// </summary>
internal static class ScrollMatch
{
    public const ulong Everything = (1ul << ScrollLines.Buckets) - 1;

    /// <param name="Shift">How far the content moved up, or to the left. Less than zero the other way.</param>
    /// <param name="Header">Lines at the start that stayed in place.</param>
    /// <param name="Footer">Lines at the end that stayed in place.</param>
    /// <param name="Unsure">Too little stayed to be sure that it did not move.</param>
    /// <param name="Moving">The pieces across that moved: all but the side bars.</param>
    public readonly record struct Match(int Shift, int Header, int Footer, ulong Moving, bool Unsure = false);

    /// <summary>Line y of a picture against line y + shift of another one.</summary>
    public readonly record struct Place(ScrollLines Other, int Shift);

    /// <param name="exactly">Only where lines are exactly the same.</param>
    public static Match? Find(ScrollLines before, ScrollLines after, bool exactly = false)
    {
        int count = after.Count;
        var changed = new ulong[count];
        for (int y = 0; y < count; y++)
            changed[y] = before.Differing(y, after, y, Everything);

        // What stayed in place at both ends. Plain space after it may be a part of it or of the page.
        int header = 0, footer = 0, top = 0, bottom = count;
        for (; header < count / 3 && changed[header] == 0; header++)
            if (after.Telling[header] != 0)
                top = header + 1;
        for (; footer < count / 3 && changed[count - 1 - footer] == 0; footer++)
            if (after.Telling[count - 1 - footer] != 0)
                bottom = count - footer - 1;

        // Side bars stay in place too: columns that show something, and show the same as before.
        var shown = new int[ScrollLines.Buckets];
        var stayed = new int[ScrollLines.Buckets];
        for (int y = top; y < bottom; y++)
        {
            ulong telling = before.Telling[y] | after.Telling[y];
            for (ulong bits = telling; bits != 0; bits &= bits - 1)
            {
                int b = BitOperations.TrailingZeroCount(bits);
                shown[b]++;
                if ((changed[y] >> b & 1) == 0)
                    stayed[b]++;
            }
        }

        ulong moving = Everything;
        for (int b = 0; b < ScrollLines.Buckets; b++)
            if (shown[b] >= 4 && stayed[b] >= shown[b] * 0.95)
                moving &= ~(1ul << b);

        int content = bottom - top;
        int minimumOverlap = Math.Max(12, content / 10);
        var votes = new Votes(after, top, bottom, -content, content);
        for (int y = top; y < bottom; y++)
            votes.Count(before.Marks(y), y);
        var shifts = votes.Best(12);
        if (!shifts.Contains(0))
            shifts.Add(0);

        Place At(int shift) => new(before, shift);
        bool canMove = BitOperations.PopCount(moving) >= 4;
        if (canMove && Moved(top, bottom, (top, bottom)) is { } moved)
            return moved;
        // The plain space was a part of the header, then.
        if (canMove && (header > top || footer > count - bottom) && Moved(header, count - footer, (header, count - footer)) is { } below)
            return below;
        if (Clearest(after, 0, count, shifts, At, Everything, minimumOverlap, before: (0, count)) is { Shift: 0 })
        {
            // A header and side bars say nothing about the rest. That has to have stayed too, or it may have moved.
            var areas = ChangedAreas(after, top, bottom, At(0), moving, (top, bottom));
            var rest = Compare(after, top, bottom, At(0), moving, (top, bottom), areas);
            bool sure = rest is null ? areas.Count == 0 : rest.Value.Share <= MostDiffering && (areas.Count == 0 || rest.Value.Information >= 60);
            if (sure || areas.Count > 0 && rest is null || rest is { } some && (some.Share <= MostDiffering || some.Pieces <= 40))
                return new(0, header, footer, moving, Unsure: !sure);
        }

        // A browser that can't keep up leaves the edge empty for a moment. Then only what is there counts.
        var (paintedBefore, painted) = (Painted(before, top, bottom), Painted(after, top, bottom));
        if (Math.Min(paintedBefore.To - paintedBefore.From, painted.To - painted.From) <= content - 24
            && canMove && Moved(painted.From, painted.To, paintedBefore, sure: true) is { } filled)
            return filled;
        if (canMove && FindShapes(before, after, top, bottom, moving) is { } shapes)
            return new(shapes, header, footer, moving);
        // Between two pixels, or with other smoothing, nothing is exactly the same any more.
        if (canMove && !exactly && FindBlurred(before, after, top, bottom, moving) is { } blurred)
            return new(blurred, header, footer, moving, Unsure: blurred == 0);
        return null;

        Match? Moved(int from, int to, (int, int) other, bool sure = false) =>
            Clearest(after, from, to, shifts, At, moving, minimumOverlap, other, sure) is { Shift: not 0 } place ? new(place.Shift, header, footer, moving) : null;
    }

    /// <summary>
    /// For plain shapes without text or pictures: only their edges tell where they are, and their sides that nothing
    /// was left out in between. All of it has to fit.
    /// </summary>
    private static int? FindShapes(ScrollLines before, ScrollLines after, int top, int bottom, ulong pieces)
    {
        var (edges, edgesBefore) = (Edges(after), Edges(before));
        if (edges.Count > 80 || edgesBefore.Count > 80)
            return null;
        var shifts = edges.SelectMany(y => edgesBefore.Where(was => after.Differing(y, before, was, pieces) == 0).Select(was => was - y))
            .GroupBy(shift => shift).OrderByDescending(same => same.Count()).Take(12).Select(same => same.Key).ToList();
        return shifts.Count == 0 ? null : Clearest(after, top, bottom, shifts, shift => new(before, shift), pieces, (bottom - top) / 3, (top, bottom), shapes: true)?.Shift is { } found and not 0 ? found : null;

        List<int> Edges(ScrollLines lines) => [.. Enumerable.Range(top, bottom - top).Where(y => (lines.Fresh[y] & pieces) != 0)];
    }

    private static (int From, int To) Painted(ScrollLines lines, int top, int bottom)
    {
        while (top < bottom && lines.Telling[top] == 0)
            top++;
        while (bottom > top && lines.Telling[bottom - 1] == 0)
            bottom--;
        return (top, bottom);
    }

    /// <summary>Counts for how many lines each place would be right. A line that is in the picture many times says little.</summary>
    public sealed class Votes
    {
        private readonly Dictionary<ulong, List<int>> _lines = [];
        private readonly float[] _votes;
        private readonly int _lowest;

        public Votes(ScrollLines lines, int top, int bottom, int lowest, int highest)
        {
            _lowest = lowest;
            _votes = new float[highest - lowest + 1];
            for (int y = top; y < bottom; y++)
                foreach (ulong mark in lines.Marks(y))
                {
                    if (!_lines.TryGetValue(mark, out var same))
                        _lines[mark] = same = [];
                    same.Add(y);
                }
        }

        public void Count(ReadOnlySpan<ulong> marks, int at)
        {
            foreach (ulong mark in marks)
            {
                if (!_lines.TryGetValue(mark, out var same) || same.Count > 40)
                    continue;
                foreach (int y in same)
                {
                    int index = at - y - _lowest;
                    if (index >= 0 && index < _votes.Length)
                        _votes[index] += 1f / same.Count;
                }
            }
        }

        public List<int> Best(int count) =>
            [.. _votes.Select((votes, i) => (votes, i)).Where(place => place.votes > 0).OrderByDescending(place => place.votes).Take(count).Select(place => place.i + _lowest)];
    }

    /// <summary>A part of a picture that changed as a whole, like a video, or a picture that has loaded.</summary>
    /// <param name="Small">Only as big as a caret. Numbers are too, so there may not be many.</param>
    private readonly record struct Area(int From, int To, ulong Pieces, bool Small);

    private readonly record struct Fit(int Lines, int Differing, int Pieces, int Information, int Overlap, int Fresh)
    {
        public double Share => (double)Differing / Math.Max(1, Lines);
    }

    /// <summary>The place where the lines between top and bottom clearly fit best.</summary>
    /// <param name="before">The lines of the other picture that may be used. Without it, it is looked up in the whole page: there are
    /// many places then, so it has to fit better.</param>
    /// <param name="sure">Whether it takes as much to be sure as with a sliver.</param>
    /// <param name="shapes">Sides of shapes count as well, and everything has to fit. An edge is only a line, so a lead of a few is enough.</param>
    public static Place? Clearest(ScrollLines lines, int top, int bottom, List<int> shifts, Func<int, Place> at, ulong pieces, int minimumOverlap, (int Top, int Bottom)? before = null, bool sure = false, bool shapes = false)
    {
        if (shapes)
            return Best([]);
        // First everything counts. Then what changed as a whole is left out. Not at once: a wrong place in a table
        // could be made to fit that way.
        return Best([]) ?? shifts.Select(shift => (Shift: shift, Areas: ChangedAreas(lines, top, bottom, at(shift), pieces, before)))
            .Where(tried => tried.Areas.Count > 0 && tried.Areas.Count <= (tried.Shift == 0 || before is null ? 2 : 8)
                && tried.Areas.Sum(area => (area.To - area.From) * BitOperations.PopCount(area.Pieces & pieces)) <= (bottom - top) * BitOperations.PopCount(pieces) / 2)
            .Select(tried => (tried.Areas, Fit: Compare(lines, top, bottom, at(tried.Shift), pieces, before, tried.Areas)))
            .Where(tried => tried.Fit is { } fit && Enough(fit, tried.Areas)).OrderBy(tried => tried.Fit!.Value.Share).Take(2)
            .Select(tried => Best(tried.Areas)).FirstOrDefault(place => place is not null);

        // A few edges of shapes fit in many places, so there has to be more, or all of it has to fit.
        // A sliver has to show more than one that says little, like a short word or a bracket.
        bool Enough(Fit fit, List<Area> without) => fit.Overlap >= minimumOverlap && fit.Lines - fit.Differing >= 8 && (shapes || fit.Fresh >= 8)
            && without.Count(area => area.Small) is var small && (small == 0 || small <= 2 && fit.Overlap >= (bottom - top) / 2)
            && fit.Share <= (shapes ? 0 : without.Count > 0 ? MostDiffering / 2 : before is null ? 0.1 : MostDiffering)
            && fit.Information >= (sure || fit.Overlap < (bottom - top) / 4 ? 300 : without.Count > 0 && fit.Overlap < (bottom - top) / 2 ? 150 : 60);

        // All are judged on the same parts, or one that left more out would look better than it is.
        Place? Best(List<Area> without)
        {
            var fits = shifts.Select(shift => (Shift: shift, Fit: Compare(lines, top, bottom, at(shift), pieces, before, without, shapes)))
                .Where(tried => tried.Fit is not null).Select(tried => (tried.Shift, Fit: tried.Fit!.Value)).ToList();
            if (shapes)
                fits.RemoveAll(tried => tried.Fit.Overlap < minimumOverlap);
            if (fits.Count == 0)
                return null;
            var (shift, best) = fits.MinBy(tried => tried.Fit.Share);
            if (!Enough(best, without))
                return null;

            foreach (var other in fits)
            {
                double lead = other.Fit.Share - best.Share;
                if (Math.Abs(other.Shift - shift) > 1 && (shapes ? other.Fit.Differing < 2 : lead * best.Lines < 8 || lead < best.Share))
                    return null;
            }

            return new(at(shift).Other, shift);
        }
    }

    /// <summary>Lines that may still look different at the right place: a caret, what the pointer is on, a part not painted yet.</summary>
    private const double MostDiffering = 0.35;

    private static (int From, int To) Overlap(int top, int bottom, Place place, (int Top, int Bottom)? before)
    {
        var (first, last) = before ?? (0, place.Other.Count);
        return (Math.Max(top, first - place.Shift), Math.Min(bottom, last - place.Shift));
    }

    private static Fit? Compare(ScrollLines lines, int top, int bottom, Place place, ulong pieces, (int Top, int Bottom)? before, List<Area> without, bool shapes = false)
    {
        var (from, to) = Overlap(top, bottom, place, before);
        if (to - from < 8)
            return null;

        int compared = 0, differing = 0, differingPieces = 0, information = 0, fresh = 0;
        for (int y = from; y < to; y++)
        {
            ulong used = pieces;
            foreach (var area in without)
                if (y >= area.From && y < area.To)
                    used &= ~area.Pieces;
            ulong telling = (lines.Telling[y] | place.Other.Telling[y + place.Shift] | (shapes ? lines.Sides[y] | place.Other.Sides[y + place.Shift] : 0)) & used;
            if (telling == 0)
                continue;
            compared++;
            ulong differs = lines.Differing(y, place.Other, y + place.Shift, used);
            if (differs == 0)
            {
                information += BitOperations.PopCount(lines.Fresh[y] & used);
                fresh += (lines.Fresh[y] & used) != 0 ? 1 : 0;
            }
            else
                differing++;
            differingPieces += BitOperations.PopCount(differs);
        }

        return compared < 8 ? null : new Fit(compared, differing, differingPieces, information, to - from, fresh);
    }

    /// <summary>
    /// Solid parts that differ at this place. Text that differs has space between its lines: that is another part of
    /// the page, not one that changed.
    /// </summary>
    private static List<Area> ChangedAreas(ScrollLines lines, int top, int bottom, Place place, ulong pieces, (int Top, int Bottom)? before)
    {
        var areas = new List<Area>();
        var (from, to) = Overlap(top, bottom, place, before);
        int count = to - from;
        if (count < 8)
            return areas;

        var differing = new ulong[count];
        var apart = new int[ScrollLines.Buckets];
        for (int i = 0; i < count; i++)
        {
            differing[i] = lines.Differing(from + i, place.Other, from + i + place.Shift, pieces);
            for (ulong bits = differing[i]; bits != 0; bits &= bits - 1)
                apart[BitOperations.TrailingZeroCount(bits)]++;
        }

        for (int b = 0; b < ScrollLines.Buckets; b++)
        {
            ulong columns = 0;
            for (; b < ScrollLines.Buckets && apart[b] >= 10; b++)
                columns |= 1ul << b;
            if (columns == 0)
                continue;
            for (int i = 0; i < count; i++)
            {
                if ((differing[i] & columns) == 0)
                    continue;
                int start = i, last = i, hits = 0;
                for (; i < count && i - last <= 3; i++)
                    if ((differing[i] & columns) != 0)
                    {
                        last = i;
                        hits++;
                    }
                bool small = hits < 24;
                if (!small || hits >= 10 && BitOperations.PopCount(columns) <= 3)
                    areas.Add(new(from + start - 1, from + last + 2, columns | columns << 1 | columns >> 1, small));
            }
        }

        return areas;
    }

    /// <summary>
    /// For pictures that are smoothed in another way. The distance with the least difference wins,
    /// when no other comes near.
    /// </summary>
    private static int? FindBlurred(ScrollLines before, ScrollLines after, int top, int bottom, ulong pieces)
    {
        int content = bottom - top;
        var rows = Enumerable.Range(top, content).Where(y => (after.Telling[y] & pieces) != 0).ToList();
        if (rows.Count < 24)
            return null;
        int step = Math.Max(1, rows.Count / 160);
        rows = [.. rows.Where((_, i) => i % step == 0)];

        var scores = new List<(int Shift, double Score)>();
        int most = content - content / 4;
        for (int shift = -most; shift <= most; shift++)
        {
            int good = 0, all = 0;
            foreach (int y in rows)
            {
                if (y + shift < top || y + shift >= bottom)
                    continue;
                ulong telling = (after.Telling[y] | before.Telling[y + shift]) & pieces;
                all += BitOperations.PopCount(telling);
                good += BitOperations.PopCount(telling & after.Alike(y, before, y + shift));
            }

            if (all > 60)
                scores.Add((shift, (double)good / all));
        }

        var shifts = scores.OrderByDescending(score => score.Score).Take(12).SelectMany(score => new[] { score.Shift - 1, score.Shift, score.Shift + 1 })
            .Where(shift => Math.Abs(shift) <= most).Distinct().ToList();
        if (shifts.Count == 0)
            return null;

        double Average(int shift)
        {
            long total = 0;
            int lines = 0;
            foreach (int y in rows)
                if (y + shift >= top && y + shift < bottom)
                {
                    total += after.Distance(y, before, y + shift, pieces);
                    lines++;
                }

            return lines < 16 ? double.MaxValue : (double)total / lines;
        }

        var tried = shifts.Append(0).Select(shift => (Shift: shift, Difference: Average(shift))).Where(one => one.Difference < double.MaxValue).ToList();
        if (tried.Count == 0)
            return null;
        // Less sure than with lines that are the same, so nothing else may come close, as another row of a table would.
        var best = tried.MinBy(one => one.Difference);
        if (Math.Abs(best.Shift) > content / 2 || tried.Any(one => Math.Abs(one.Shift - best.Shift) > 2 && one.Difference < best.Difference * 2.2))
            return null;

        // Where many parts are exactly the same, the others are not smoothed: they are something else. And nearly every
        // line has to fit much better here than elsewhere, not just the ones of a big picture.
        int same = 0, shown = 0, fitting = 0, compared = 0;
        foreach (int y in rows)
        {
            if (y + best.Shift < top || y + best.Shift >= bottom)
                continue;
            ulong telling = after.Telling[y] & pieces;
            shown += BitOperations.PopCount(telling);
            same += BitOperations.PopCount(telling & ~after.Differing(y, before, y + best.Shift, telling));

            long elsewhere = 0;
            int places = 0;
            for (int other = top + (y + best.Shift - top) % 37; other < bottom; other += 37)
                if (Math.Abs(other - y - best.Shift) > 2)
                {
                    elsewhere += after.Distance(y, before, other, pieces);
                    places++;
                }

            compared++;
            if (places > 0 && after.Distance(y, before, y + best.Shift, pieces) < elsewhere * 0.6 / places)
                fitting++;
        }

        if (same > shown * 0.4 || fitting < compared * 0.75)
            return null;
        return best.Shift;
    }
}
