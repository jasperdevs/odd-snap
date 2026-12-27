using System.Drawing;
using System.Drawing.Imaging;
using System.Numerics;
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
    private int _firstHeader, _finalFooter; // when those pictures were taken
    private ulong _moving = ScrollMatch.Everything;
    private bool _stoodStill; // the last picture showed something else at the same place

    /// <summary>
    /// Known is a part of the page that was there already, NoMatch one that fits nowhere for sure. Unsure looks as if
    /// nothing moved, but too little stayed to call it the end of the page.
    /// </summary>
    public enum Result { Added, Known, NoChange, Unsure, NoMatch, Full }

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
                    (_position, _first, _final, _firstHeader, _finalFooter) = (0, 0, 0, 0, 0);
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
                    return Result.Unsure;
                position = _position + match.Shift;
                (_header, _footer, _moving) = (match.Header, match.Footer, match.Moving);
            }
            else if (_page.Find(lines, _header, _footer, _moving) is { } known)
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

        // What came in last can still change until it is about to leave the view, where a header may be over it: a picture
        // that loads, or something that floats at the edge and was over it.
        if (position >= _final)
        {
            int from = Math.Max(position, _final + view - Math.Max(_footer, _finalFooter));
            if (moved)
                _page.Renew(_last, _position, lines, position, _moving, position + leaving, Math.Min(from, position + view));
            if (position > _final)
            {
                _page.Write(lines, position, from, Math.Min(position + view, _page.Start + room));
                (_final, _finalFooter) = (position, _footer);
            }
        }

        if (position <= _first)
        {
            int to = Math.Min(position + view, _first + Math.Max(_header, _firstHeader));
            if (moved)
                _page.Renew(_last, _position, lines, position, _moving, Math.Max(position, to), position + view - leaving);
            if (position < _first)
            {
                _page.Write(lines, position, Math.Max(position, _page.End - room), to);
                (_first, _firstHeader) = (position, _header);
            }
        }

        _stoodStill = !moved;
        (_spare, _last, _position) = (_last, lines, position);
        if (Length > before)
            Added++;
        return Length >= room ? Result.Full : Length > before ? Result.Added : moved ? Result.Known : Result.NoChange;
    }

    /// <summary>The whole page. The stitcher keeps nothing of it.</summary>
    public Bitmap Finish()
    {
        // Something may have loaded after the page stopped.
        int view = _last.Count, leaving = view / 3;
        if (_stoodStill && _position == _final)
            _page.Write(_last, _position, _position + leaving, Math.Min(_position + view, _page.End));
        else if (_stoodStill && _position == _first)
            _page.Write(_last, _position, Math.Max(_position, _page.Start), _position + view - leaving);
        return _page.Finish(_sideways == true);
    }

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

    /// <summary>
    /// Takes the lines between two places again where the page itself changed, not only what is over it: the pointer, and
    /// what floats, stay in place on the screen while the page moves.
    /// </summary>
    public void Renew(ScrollLines before, int beforePosition, ScrollLines now, int position, ulong moving, int from, int to)
    {
        (from, to) = (Math.Max(from, Start), Math.Min(to, End));
        ScrollLines? stored = null;
        int hidden = 0; // lines in a row that were hidden or empty before
        for (int at = from; at < to; at++, hidden++)
        {
            var (block, line) = At(at);
            int y = at - position, was = at - beforePosition;
            if (now.Marks(y).SequenceEqual(block.Marks.AsSpan(line * ScrollLines.Parts, ScrollLines.Parts)) || was < 0 || was >= now.Count)
            {
                hidden = -1;
                continue;
            }

            if (stored is null)
            {
                stored = new ScrollLines(now);
                for (int other = from; other < to; other++)
                {
                    var (part, row) = At(other);
                    part.Pixels.AsSpan(row * width, width).CopyTo(stored.Line(other - position));
                }

                stored.Describe();
            }

            ulong changed = now.Differing(y, stored, y, moving);
            // Two pictures in a row show the same there.
            if (changed != 0 && (now.Differing(y, before, was, changed) & changed) == 0)
                Write(now, position, at, at + 1);
            // Or it was hidden below something that is still in that place, or there was nothing yet: not painted, or not loaded.
            bool wasEmpty = (stored.Telling[y] & changed) == 0 && (now.Telling[y] & changed) != 0;
            if (changed == 0 || !wasEmpty && !Stays(was) || Stays(y))
                hidden = -1;
            else if (hidden >= 11) // a few lines can look so by chance
                Write(now, position, hidden == 11 ? at - 11 : at, at + 1);

            // Most of it: at its edges there is also some of the page.
            bool Stays(int row) => (now.Telling[row] & changed) != 0
                && BitOperations.PopCount(now.Differing(row, before, row, changed) & changed) * 2 <= BitOperations.PopCount(changed);
        }
    }

    private (Block Block, int Line) At(int at)
    {
        int number = (at - (at < 0 ? BlockSize - 1 : 0)) / BlockSize;
        return (_blocks[number], at - number * BlockSize);
    }

    /// <summary>Where on the page this picture is, or null when it is nowhere for sure.</summary>
    public int? Find(ScrollLines lines, int header, int footer, ulong moving)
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

        return ScrollMatch.Clearest(lines, header, view - footer, places, Around, moving, minimumOverlap: (view - header - footer) / 4, sure: true)?.Shift;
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
