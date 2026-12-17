using System.Drawing;
using System.Drawing.Imaging;

namespace OddSnap.Capture;

/// <summary>
/// Puts the pictures of a scrolling capture together. Each picture is compared with the one before it, row by
/// row, with some tolerance, so a playing video, an animation or a blinking caret does not break the match.
/// Parts that stay in place, like a fixed header or footer, are left out of the comparison and appear once.
/// A picture is only added when it is clear where it fits: nothing is guessed.
/// </summary>
internal sealed class ScrollStitcher : IDisposable
{
    /// <summary>Taller than this, pictures get too big to save and open.</summary>
    public const int LongestPage = 50_000;

    /// <summary>
    /// How many pixels a page may have. Putting it together needs it in memory twice, which a 32-bit
    /// program has far less room for.
    /// </summary>
    private static readonly long MostPixels = Environment.Is64BitProcess ? 100_000_000 : 24_000_000;

    /// <summary>How tall a page this wide may get: a wide one reaches the memory it may use sooner.</summary>
    internal static int MaxHeightFor(int width, int viewHeight) =>
        (int)Math.Clamp(MostPixels / Math.Max(1, width), viewHeight, LongestPage);

    /// <summary>How tall this page may get.</summary>
    public int MaxHeight { get; }

    private const int Buckets = 48;
    private const int SampleRows = 160;
    private const int MinimumUsefulRows = 6;
    /// <summary>Rows with detail an overlap needs. The edges of a picture can be all there is.</summary>
    private const int MinimumTellingRows = 2;
    private const int Candidates = 24;
    /// <summary>Rows that may still look different where the pictures match, from what changed in between.</summary>
    private const double MaxDifferingRows = 0.2;
    /// <summary>How much better than anywhere else the best place has to be.</summary>
    private const double MinimumLead = 0.01;

    private readonly List<Bitmap> _strips = [];
    private Bitmap _last;
    private RowPrints _lastPrints;
    private RowPrints? _scratch;
    private Bitmap? _footer;
    private int _bottom; // where the part that is added ended in the last picture
    private int _height;
    private int _lastShift;

    public enum Result { Added, NoChange, NoMatch, Full }

    /// <summary>Takes ownership of <paramref name="first"/>.</summary>
    public ScrollStitcher(Bitmap first)
    {
        _last = first;
        _lastPrints = new RowPrints(first.Size);
        _lastPrints.Read(first);
        _height = first.Height;
        MaxHeight = MaxHeightFor(first.Width, first.Height);
    }

    /// <summary>How tall the result is so far.</summary>
    public int Height => _height;

    /// <summary>Pictures added after the first one.</summary>
    public int Added { get; private set; }

    /// <summary>Compares <paramref name="frame"/> with the last picture and adds what is new. Takes ownership of it.</summary>
    public Result Add(Bitmap frame)
    {
        if (frame.Width != _last.Width || frame.Height != _last.Height)
        {
            frame.Dispose();
            return Result.NoMatch;
        }

        var prints = _scratch ??= new RowPrints(frame.Size);
        prints.Read(frame);
        var match = FindShift(_lastPrints, prints, _lastShift);
        if (match is not { } found)
        {
            frame.Dispose();
            return Result.NoMatch;
        }

        if (found.Shift == 0)
        {
            frame.Dispose();
            return Result.NoChange;
        }

        if (_height >= MaxHeight)
        {
            frame.Dispose();
            return Result.Full;
        }

        int bottom = frame.Height - found.Footer;
        if (_strips.Count == 0)
        {
            _strips.Add(Copy(_last, 0, bottom)); // the first picture, without what stays at the bottom
            _bottom = bottom;
        }

        // The page continues right after what was added last, wherever the fixed part at the bottom ends now.
        int start = Math.Max(found.Header, _bottom - found.Shift);
        int rows = Math.Min(bottom - start, MaxHeight - _height);
        if (rows > 0)
        {
            _strips.Add(Copy(frame, start, rows));
            _bottom = start + rows;
        }
        else
        {
            _bottom = Math.Max(found.Header, _bottom - found.Shift);
        }

        _footer?.Dispose();
        _footer = _bottom < frame.Height ? Copy(frame, _bottom, frame.Height - _bottom) : null;
        _height = _strips.Sum(strip => strip.Height) + (_footer?.Height ?? 0);

        _last.Dispose();
        _scratch = _lastPrints;
        (_last, _lastPrints, _lastShift) = (frame, prints, found.Shift);
        Added++;
        return _height >= MaxHeight ? Result.Full : Result.Added;
    }

    /// <summary>The whole page. The stitcher keeps nothing of it.</summary>
    public Bitmap Finish()
    {
        if (_strips.Count == 0)
            return new Bitmap(_last);

        var pieces = _footer is null ? _strips : [.. _strips, _footer];
        var page = new Bitmap(_last.Width, Math.Min(MaxHeight, pieces.Sum(piece => piece.Height)), PixelFormat.Format32bppArgb);
        using var g = Graphics.FromImage(page);
        g.CompositingMode = System.Drawing.Drawing2D.CompositingMode.SourceCopy;
        int top = 0;
        foreach (var piece in pieces)
        {
            g.DrawImageUnscaled(piece, 0, top);
            top += piece.Height;
            piece.Dispose(); // so the page is never in memory twice for long
        }

        _strips.Clear();
        _footer = null;
        return page;
    }

    /// <summary>
    /// How far the content moved up between two pictures, and how much at the top and bottom stayed in place.
    /// Null when it can't be told.
    /// </summary>
    internal static (int Shift, int Header, int Footer)? FindShift(RowPrints before, RowPrints after, int expected = 0)
    {
        int height = before.Height;
        var everything = Sample(after, 0, height);
        if (Difference(before, after, everything, shift: 0, bottom: height) is <= MaxDifferingRows)
            return (0, 0, 0); // at most a caret or a video changed

        // Parts that stayed in place, like a fixed header or footer, or plain space of the page itself.
        // They are left out of the comparison; Add makes sure nothing of the page is lost either way.
        int header = 0;
        while (header < height / 3 && before.Same(header, after, header))
            header++;
        int footer = 0;
        while (footer < height / 3 && before.Same(height - 1 - footer, after, height - 1 - footer))
            footer++;

        int top = header, bottom = height - footer;
        int content = bottom - top;
        int minimumOverlap = Math.Max(8, content / 5);
        var rows = Sample(after, top, bottom);
        if (rows.Count < MinimumUsefulRows)
            return null;

        // Where most columns agree makes a short list. Columns that keep changing, like a video, disagree everywhere.
        var scores = new List<(int Shift, double Score, int Agreed)>();
        for (int shift = 1; shift <= content - minimumOverlap; shift++)
        {
            int compared = 0, agreed = 0;
            foreach (int row in rows)
            {
                // Row "row" of the new picture showed at "row + shift" in the one before.
                if (row + shift >= bottom)
                    continue;
                compared++;
                agreed += before.MatchingBuckets(row + shift, after, row);
            }

            if (compared >= MinimumUsefulRows)
                scores.Add((shift, (double)agreed / compared - Math.Abs(shift - expected) * 1e-6, agreed));
        }

        // Then the actual pixels decide, and settle what the tolerance left a row off. The best place has to be
        // clearly better than any other: plain or repeating content could fit in several.
        // The best agreeing, and the most agreeing in all: a sliver of overlap agrees easily, a big one is surer.
        // Scrolling usually keeps its pace, so the last distance is always tried too.
        var candidates = scores.OrderByDescending(score => score.Score).Take(Candidates / 2)
            .Concat(scores.OrderByDescending(score => score.Agreed).Take(Candidates / 2)).Select(score => score.Shift).Append(expected)
            .SelectMany(shift => new[] { shift - 1, shift, shift + 1 })
            .Where(shift => shift >= 1 && shift <= content - minimumOverlap).Distinct().ToList();
        // Each with its own columns finds the likely place. Then all are judged on that place's columns, or one
        // that set more aside would look better than it is.
        var leaders = candidates.Select(shift => (Shift: shift, Difference: Difference(before, after, rows, shift, bottom)))
            .Where(tried => tried.Difference is not null).OrderBy(tried => tried.Difference).ToList();
        if (leaders.Count == 0 || SteadyColumns(before, after, rows, leaders[0].Shift, bottom) is not { } steady)
            return null;
        var tried = candidates.Select(shift => (Shift: shift, Difference: Difference(before, after, rows, shift, bottom, steady)))
            .Where(tried => tried.Difference is not null).Select(tried => (tried.Shift, Difference: tried.Difference!.Value)).ToList();
        if (tried.Count == 0)
            return null;
        // Only places nearly as good as the best need the closer look.
        double close = tried.Min(tried => tried.Difference) + 0.02;
        tried = [.. tried.Select(tried => tried.Difference > close ? tried : (tried.Shift, Difference(before, after, rows, tried.Shift, bottom, steady, fine: true)!.Value))];
        var best = tried.MinBy(tried => tried.Difference);
        double runnerUp = tried.Where(other => Math.Abs(other.Shift - best.Shift) > 2).Select(other => other.Difference).DefaultIfEmpty(1).Min();
        bool clear = runnerUp - best.Difference >= Math.Max(MinimumLead, best.Difference * 2);
        return best.Difference <= MaxDifferingRows && clear ? (best.Shift, header, footer) : null;
    }

    /// <summary>
    /// Up to <see cref="SampleRows"/> rows between top and bottom: every row with detail first, since a picture's
    /// edge may be a single row, then others evenly spread.
    /// </summary>
    private static List<int> Sample(RowPrints prints, int top, int bottom)
    {
        var detailed = Enumerable.Range(top, Math.Max(0, bottom - top)).Where(row => prints.HasDetail(row)).ToList();
        if (detailed.Count >= SampleRows)
            return [.. Enumerable.Range(0, SampleRows).Select(i => detailed[i * detailed.Count / SampleRows])];

        var plain = Enumerable.Range(top, Math.Max(0, bottom - top)).Except(detailed).ToList();
        int more = Math.Min(plain.Count, SampleRows - detailed.Count);
        return [.. detailed.Concat(Enumerable.Range(0, more).Select(i => plain[i * plain.Count / more])).Order()];
    }

    /// <summary>
    /// The share of rows that look different at this shift, leaving out columns that keep changing.
    /// Most columns have to stay: a part that keeps changing is fine, a different place on the page is not.
    /// Null when that is not the case.
    /// </summary>
    private static double? Difference(RowPrints before, RowPrints after, List<int> rows, int shift, int bottom, bool[]? steady = null, bool fine = false)
    {
        steady ??= SteadyColumns(before, after, rows, shift, bottom);
        var compared = rows.Where(row => row + shift < bottom).ToList();
        if (steady is null || compared.Count < MinimumUsefulRows)
            return null;
        int steadyCount = steady.Count(value => value);

        // The overlap has to show something in the columns that are used: empty space fits anywhere, and empty
        // columns agree whether the page moved or not. A place shown by a few rows is less certain than by many.
        int telling = compared.Count(row => after.HasDetail(row, steady) && before.HasDetail(row + shift, steady));
        if (telling < MinimumTellingRows)
            return null;
        double uncertainty = 0.5 / telling;

        // A row differs when more than a few of its pixels clearly changed: a caret or smoothing doesn't count.
        int allowed = Math.Max(2, steadyCount * after.BucketWidth / 200); // every other pixel is looked at
        int differing = compared.Count(row => before.ChangedPixels(row + shift, after, row, steady, allowed + 1) > allowed);
        // Setting columns aside costs a little, so a wrong place can't win by ignoring half the picture.
        double setAside = (double)(Buckets - steadyCount) / Buckets * 0.1;
        double result = (double)differing / compared.Count + uncertainty + setAside;
        if (!fine)
            return result;

        // How much the pixels differ in all decides between neighbors that both pass: on smooth content they
        // can be equally few rows apart.
        double total = (double)compared.Sum(row => before.TotalDifference(row + shift, after, row, steady)) / (compared.Count * steadyCount * after.BucketWidth * 3);
        return result + total * 1e-6;
    }

    /// <summary>
    /// The columns that agree at this shift: most of them have to. A part that keeps changing, like a video, is
    /// set aside, with a column on each side that may hold some of it. Null when too little agrees.
    /// </summary>
    private static bool[]? SteadyColumns(RowPrints before, RowPrints after, List<int> rows, int shift, int bottom)
    {
        var compared = rows.Where(row => row + shift < bottom).ToList();
        if (compared.Count < MinimumUsefulRows)
            return null;

        var steady = new bool[Buckets];
        for (int b = 0; b < Buckets; b++)
            steady[b] = compared.Count(row => before.BucketMatches(row + shift, after, row, b)) >= compared.Count * 0.9;
        var changing = steady.Select(value => !value).ToArray();
        for (int b = 0; b < Buckets; b++)
        {
            if ((b > 0 && changing[b - 1]) || (b < Buckets - 1 && changing[b + 1]))
                steady[b] = false;
        }

        return steady.Count(value => value) >= Buckets / 2 ? steady : null;
    }

    private static Bitmap Copy(Bitmap source, int top, int rows) =>
        source.Clone(new Rectangle(0, top, source.Width, rows), PixelFormat.Format32bppArgb);

    public void Dispose()
    {
        _last.Dispose();
        _footer?.Dispose();
        foreach (var strip in _strips)
            strip.Dispose();
        _strips.Clear();
    }

    /// <summary>
    /// A short summary of every row: how bright each of a few columns is, and how much detail it has. Leaves out
    /// the edges, where scroll bars are.
    /// </summary>
    internal sealed class RowPrints
    {
        private readonly int[] _light;
        private readonly int[] _detail;
        private readonly byte[] _pixels;
        private readonly int _stride, _left, _width, _bucket;

        public RowPrints(Size size)
        {
            Height = size.Height;
            _stride = checked(size.Width * 4);
            _pixels = new byte[checked(_stride * Height)];
            _left = Math.Min(size.Width / 5, Math.Max(2, size.Width / 40)); // scroll bars
            _width = size.Width - _left * 2;
            _bucket = Math.Max(1, _width / Buckets);
            _light = new int[Height * Buckets];
            _detail = new int[Height * Buckets];
        }

        public int Height { get; }

        public void Read(Bitmap bitmap)
        {
            if (bitmap.Width != _stride / 4 || bitmap.Height != Height)
                throw new ArgumentException("Frame size changed.", nameof(bitmap));

            var data = bitmap.LockBits(new Rectangle(Point.Empty, bitmap.Size), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
            try
            {
                if (data.Stride == _stride)
                    System.Runtime.InteropServices.Marshal.Copy(data.Scan0, _pixels, 0, _pixels.Length);
                else
                    for (int y = 0; y < Height; y++)
                        System.Runtime.InteropServices.Marshal.Copy(data.Scan0 + y * data.Stride, _pixels, y * _stride, _stride);
            }
            finally
            {
                bitmap.UnlockBits(data);
            }

            for (int y = 0; y < Height; y++)
            {
                int row = y * _stride + _left * 4;
                int previous = Light(row);
                int x = 0;
                for (int b = 0; b < Buckets; b++)
                {
                    // The last bucket also holds any remainder. Keep differences across boundaries.
                    int end = b == Buckets - 1 ? _width : Math.Min(_width, (b + 1) * _bucket);
                    int sum = 0, detail = 0;
                    for (; x < end; x++)
                    {
                        int light = Light(row + x * 4);
                        sum += light;
                        detail += Math.Abs(light - previous);
                        previous = light;
                    }

                    _light[y * Buckets + b] = sum;
                    _detail[y * Buckets + b] = detail;
                }
            }
        }

        private int Light(int at) => (_pixels[at] * 29 + _pixels[at + 1] * 150 + _pixels[at + 2] * 77) >> 8;

        /// <summary>Text, lines or pictures, not just a plain color.</summary>
        public bool HasDetail(int y) => HasDetail(y, null);

        /// <summary>
        /// The same, only in the columns that are steady. A row that differs a lot from the one above counts too:
        /// the top or bottom edge of a picture tells where it is as well as text does.
        /// </summary>
        public bool HasDetail(int y, bool[]? steady)
        {
            int across = 0, down = 0, width = 0;
            for (int b = 0; b < Buckets; b++)
            {
                if (steady is not null && !steady[b])
                    continue;
                across += _detail[y * Buckets + b];
                if (y > 0)
                    down += Math.Abs(_light[y * Buckets + b] - _light[(y - 1) * Buckets + b]);
                width += _bucket;
            }

            return width > 0 && (across > width / 2 || down > width * 2);
        }

        /// <summary>Exactly the same row.</summary>
        public bool Same(int y, RowPrints other, int otherY) =>
            _pixels.AsSpan(y * _stride + _left * 4, _width * 4).SequenceEqual(other._pixels.AsSpan(otherY * other._stride + other._left * 4, _width * 4));

        /// <summary>Whether one column of two rows looks the same.</summary>
        public bool BucketMatches(int y, RowPrints other, int otherY, int b)
        {
            int i = y * Buckets + b, j = otherY * Buckets + b;
            return Math.Abs(_light[i] - other._light[j]) <= _bucket * 6 && Math.Abs(_detail[i] - other._detail[j]) <= _bucket * 8;
        }

        /// <summary>How many columns of two rows look the same.</summary>
        public int MatchingBuckets(int y, RowPrints other, int otherY)
        {
            int matching = 0;
            for (int b = 0; b < Buckets; b++)
            {
                if (BucketMatches(y, other, otherY, b))
                    matching++;
            }

            return matching;
        }

        public int BucketWidth => _bucket;

        /// <summary>All the differences of two rows added up, in the steady columns.</summary>
        public long TotalDifference(int y, RowPrints other, int otherY, bool[] steady)
        {
            long total = 0;
            int a = y * _stride + _left * 4, b = otherY * other._stride + other._left * 4;
            for (int x = 0; x < _width; x += 2)
            {
                if (!steady[Math.Min(Buckets - 1, x / _bucket)])
                    continue;
                int at = x * 4;
                total += Math.Abs(_pixels[a + at] - other._pixels[b + at]) + Math.Abs(_pixels[a + at + 1] - other._pixels[b + at + 1]) + Math.Abs(_pixels[a + at + 2] - other._pixels[b + at + 2]);
            }

            return total;
        }

        /// <summary>How many pixels of two rows clearly differ, in the steady columns. Stops counting at <paramref name="enough"/>.</summary>
        public int ChangedPixels(int y, RowPrints other, int otherY, bool[] steady, int enough)
        {
            int changed = 0;
            int a = y * _stride + _left * 4, b = otherY * other._stride + other._left * 4;
            for (int x = 0; x < _width && changed < enough; x += 2)
            {
                if (!steady[Math.Min(Buckets - 1, x / _bucket)])
                    continue;
                int at = x * 4;
                int difference = Math.Abs(_pixels[a + at] - other._pixels[b + at]) + Math.Abs(_pixels[a + at + 1] - other._pixels[b + at + 1]) + Math.Abs(_pixels[a + at + 2] - other._pixels[b + at + 2]);
                if (difference > 60)
                    changed++;
            }

            return changed;
        }
    }
}
