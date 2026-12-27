using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;

namespace OddSnap.Capture;

/// <summary>
/// Puts the pictures of a scrolling capture together, whichever way the page moves: down, up, or sideways.
/// Each picture is compared with the one before it, see <see cref="ScrollMatch"/>. When it does not fit there, it is
/// looked up in the whole page so far, so scrolling back to any part of it goes on from there.
/// A picture is only added when it is clear where it fits: nothing is guessed.
/// </summary>
internal sealed class ScrollStitcher : IDisposable
{
    /// <summary>Longer than this, pictures get too big to save and open.</summary>
    public const int LongestPage = 50_000;

    /// <summary>
    /// How many pixels a page may have. Putting it together needs it in memory twice, which a 32-bit
    /// program has far less room for.
    /// </summary>
    private static readonly long MostPixels = Environment.Is64BitProcess ? 100_000_000 : 24_000_000;

    /// <summary>How long a page may get in the direction it scrolls: a wide one reaches the memory it may use sooner.</summary>
    internal static int MaxLengthFor(int across, int view) =>
        (int)Math.Clamp(MostPixels / Math.Max(1, across), view, LongestPage);

    /// <summary>How long this page may get.</summary>
    public int MaxLength => MaxLengthFor(_last.Width, _last.Count);

    private readonly Size _size;
    private ScrollLines _last; // where the page is now
    private ScrollLines? _spare;
    private int _position;
    private ScrollPage _page;
    private bool? _sideways; // not known before the page has moved
    private bool _lost;
    // Where the pictures were that the start and the end of the page come from, and what stays in place there.
    private int _first, _final;
    private int _header, _footer;

    /// <summary>Known is a part of the page that was there already, NoMatch one that fits nowhere for sure.</summary>
    public enum Result { Added, Known, NoChange, NoMatch, Full }

    /// <summary>Takes ownership of <paramref name="first"/>.</summary>
    public ScrollStitcher(Bitmap first)
    {
        using (first)
        {
            _size = first.Size;
            _last = new ScrollLines(_size, sideways: false);
            _last.Read(first);
        }

        _page = new ScrollPage(_last.Width);
        _page.Write(_last, 0, 0, _last.Count);
    }

    /// <summary>How long the result is so far, in the direction it scrolls.</summary>
    public int Length => _page.End - _page.Start;

    /// <summary>Pictures that made the page longer, after the first one.</summary>
    public int Added { get; private set; }

    /// <summary>Finds where <paramref name="frame"/> is on the page and adds what is new. Takes ownership of it.</summary>
    public Result Add(Bitmap frame)
    {
        using (frame)
        {
            if (frame.Size != _size)
                return Result.NoMatch;

            var lines = _spare ?? new ScrollLines(_size, _sideways == true);
            _spare = lines;
            lines.Read(frame);
            if (lines.SameAs(_last))
            {
                _lost = false;
                return Result.NoChange;
            }

            var found = ScrollMatch.Find(_last, lines);
            if (_sideways is null && found is not { Shift: 0 })
            {
                // The first move tells which way the page goes. Fitting both ways would tell nothing.
                var (lastTurned, turned) = (_last.Turned(), lines.Turned());
                if (ScrollMatch.Find(lastTurned, turned, exactly: true) is { Shift: not 0 } across)
                {
                    if (found is not null)
                        return Result.NoMatch;
                    (found, _last, lines) = (across, lastTurned, turned);
                    _page = new ScrollPage(_last.Width);
                    _page.Write(_last, 0, 0, _last.Count);
                    _sideways = true;
                }
                else if (found is not null)
                    _sideways = false;
            }

            int position;
            // Once the place is lost, a picture that only might be the last known place does not find it again.
            if (found is { Unsure: true } && _lost)
                found = null;
            if (found is { } match)
            {
                if (match.Unsure)
                    return Result.NoChange;
                position = _position + match.Shift;
                (_header, _footer) = (match.Header, match.Footer);
            }
            else if (_page.Find(lines, _header, _footer) is { } known)
                position = known;
            else
            {
                _lost = true;
                return Result.NoMatch;
            }

            _lost = false;
            return Place(lines, position);
        }
    }

    private Result Place(ScrollLines lines, int position)
    {
        bool moved = position != _position;
        int view = lines.Count, leaving = view / 3, before = Length;
        int room = MaxLength;
        if (before >= room && (position < _first || position > _final))
            return Result.Full;

        // What came in last is taken again until it is about to leave the view, where a header may be over it. Until
        // then a picture may still be loading, or something that floats at the edge may be over it.
        if (position >= _final)
        {
            int from = Math.Max(position, Math.Min(_final + view - _footer, position + leaving));
            _page.Write(lines, position, from, Math.Min(position + view, _page.Start + room));
            _final = position;
        }

        if (position <= _first)
        {
            int to = Math.Min(position + view, Math.Max(_first + _header, position + view - leaving));
            _page.Write(lines, position, Math.Max(position, _page.End - room), to);
            _first = position;
        }

        (_spare, _last, _position) = (_last, lines, position);
        if (Length > before)
            Added++;
        return Length >= room ? Result.Full : Length > before ? Result.Added : moved ? Result.Known : Result.NoChange;
    }

    /// <summary>The whole page. The stitcher keeps nothing of it.</summary>
    public Bitmap Finish() => _page.Finish(_sideways == true);

    public void Dispose() => _page.Clear();
}

/// <summary>The page of a scrolling capture as far as it was seen. It can grow at both ends.</summary>
internal sealed class ScrollPage(int width)
{
    private const int BlockSize = 128;

    private sealed class Block(int width)
    {
        public readonly int[] Pixels = new int[BlockSize * width];
        public readonly ulong[] Marks = new ulong[BlockSize * ScrollLines.Parts];
    }

    private readonly Dictionary<int, Block> _blocks = [];

    public int Start { get; private set; }
    public int End { get; private set; }

    /// <summary>Takes the lines between two places on the page from a picture that begins at <paramref name="position"/>.</summary>
    public void Write(ScrollLines lines, int position, int from, int to)
    {
        for (int at = from; at < to; at++)
        {
            int number = Math.DivRem(at, BlockSize, out int line);
            if (line < 0)
                (number, line) = (number - 1, line + BlockSize);
            if (!_blocks.TryGetValue(number, out var block))
                _blocks[number] = block = new Block(width);
            lines.Line(at - position).CopyTo(block.Pixels.AsSpan(line * width));
            lines.Marks(at - position).CopyTo(block.Marks.AsSpan(line * ScrollLines.Parts));
        }

        if (from < to)
            (Start, End) = Start == End ? (from, to) : (Math.Min(Start, from), Math.Max(End, to));
    }

    private (Block Block, int Line) At(int at)
    {
        int number = (at - (at < 0 ? BlockSize - 1 : 0)) / BlockSize;
        return (_blocks[number], at - number * BlockSize);
    }

    /// <summary>Where on the page this picture is, or null when it is nowhere for sure.</summary>
    public int? Find(ScrollLines lines, int header, int footer)
    {
        int view = lines.Count;
        var votes = new ScrollMatch.Votes(lines, header, view - footer, Start - view, End);
        for (int at = Start; at < End; at++)
        {
            var (block, line) = At(at);
            votes.Count(block.Marks.AsSpan(line * ScrollLines.Parts, ScrollLines.Parts), at);
        }

        // The likely places are compared for real, each with the part of the page around it.
        var places = votes.Best(8);
        var parts = new Dictionary<int, ScrollLines>();
        ScrollMatch.Place Around(int position)
        {
            int start = Math.Clamp(position, Start, End - view);
            if (!parts.TryGetValue(start, out var part))
            {
                parts[start] = part = new ScrollLines(lines);
                for (int y = 0; y < view; y++)
                {
                    var (block, line) = At(start + y);
                    block.Pixels.AsSpan(line * width, width).CopyTo(part.Line(y));
                }

                part.Describe();
            }

            return new(part, position - start);
        }

        return ScrollMatch.Clearest(lines, header, view - footer, places, Around, ScrollMatch.Everything, minimumOverlap: (view - header - footer) / 4)?.Shift;
    }

    public Bitmap Finish(bool sideways)
    {
        int length = End - Start;
        var page = sideways ? new Bitmap(length, width, PixelFormat.Format32bppArgb) : new Bitmap(width, length, PixelFormat.Format32bppArgb);
        var data = page.LockBits(new Rectangle(Point.Empty, page.Size), ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
        try
        {
            foreach (int number in _blocks.Keys.Order().ToList())
            {
                var pixels = _blocks[number].Pixels;
                int from = Math.Max(Start, number * BlockSize), to = Math.Min(End, (number + 1) * BlockSize);
                int skip = from - number * BlockSize, count = to - from;
                if (!sideways)
                    for (int i = 0; i < count; i++)
                        Marshal.Copy(pixels, (skip + i) * width, data.Scan0 + (nint)(from - Start + i) * data.Stride, width);
                else
                {
                    var row = new int[count];
                    for (int y = 0; y < width; y++)
                    {
                        for (int i = 0; i < count; i++)
                            row[i] = pixels[(skip + i) * width + y];
                        Marshal.Copy(row, 0, data.Scan0 + (nint)y * data.Stride + (from - Start) * 4, count);
                    }
                }

                _blocks.Remove(number); // so the page is never in memory twice for long
            }
        }
        finally
        {
            page.UnlockBits(data);
        }

        return page;
    }

    public void Clear() => _blocks.Clear();
}
