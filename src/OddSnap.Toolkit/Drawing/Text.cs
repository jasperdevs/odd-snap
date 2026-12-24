using System.Collections.Concurrent;
using System.Drawing.Text;
using SkiaSharp;
using SkiaSharp.HarfBuzz;

namespace OddSnap.Toolkit
{
    /// <summary>
    /// The fonts the app knows. Elsewhere, the names of Windows' own stand for those of the system: see NativeFonts.
    /// </summary>
    public static class FontLibrary
    {
        private static readonly ConcurrentDictionary<(string Name, bool Bold, bool Italic), SKTypeface?> Cache = new();
        private static readonly ConcurrentDictionary<(string Name, bool Bold, bool Italic), SKTypeface> Registered = new();
        private static readonly ConcurrentDictionary<int, SKTypeface?> Fallbacks = new();

        public static string DefaultFamily { get; set; } = "Segoe UI";

        /// <summary>Stands for the icon fonts of Windows, with icons at the same places. See Fonts/build-icons.py.</summary>
        internal static readonly Lazy<SKTypeface> Icons = new(() => SKTypeface.FromStream(typeof(FontLibrary).Assembly.GetManifestResourceStream("Icons.ttf")));

        /// <summary>Makes a font file available under a name of our choice.</summary>
        public static void Register(string name, Stream file, bool bold = false, bool italic = false)
        {
            var typeface = SKTypeface.FromStream(file) ?? throw new ArgumentException("Not a font file.", nameof(file));
            Registered[(name.ToLowerInvariant(), bold, italic)] = typeface;
            Cache.Clear();
        }

        internal static bool Exists(string name) => Find(name, false, false) is not null;

        internal static SKTypeface? Find(string name, bool bold, bool italic) =>
            Cache.GetOrAdd((name.ToLowerInvariant(), bold, italic), static (key, original) =>
            {
                if (Registered.TryGetValue(key, out var exact) || Registered.TryGetValue((key.Name, key.Bold, false), out exact) ||
                    Registered.TryGetValue((key.Name, false, false), out exact))
                    return exact;
                if (key.Name is "segoe fluent icons" or "segoe mdl2 assets")
                    return Icons.Value;

                if (NativeFonts.For(original) is { } native)
                {
                    var weight = key.Bold ? SKFontStyleWeight.Bold : native.Weight ?? SKFontStyleWeight.Normal;
                    return SKFontManager.Default.MatchFamily(native.Family, new SKFontStyle(weight, SKFontStyleWidth.Normal, key.Italic ? SKFontStyleSlant.Italic : SKFontStyleSlant.Upright)) ?? SKTypeface.Default;
                }

                var style = new SKFontStyle(key.Bold ? SKFontStyleWeight.Bold : SKFontStyleWeight.Normal, SKFontStyleWidth.Normal, key.Italic ? SKFontStyleSlant.Italic : SKFontStyleSlant.Upright);
                var found = SKFontManager.Default.MatchFamily(original, style);
                // Some systems answer with any font at all when they don't have the one asked for.
                return found is not null && found.FamilyName.Equals(original, StringComparison.OrdinalIgnoreCase) ? found : FindByFullName(original, key.Italic);
            }, name);

        /// <summary>"Segoe UI Semibold" is a family to GDI+, and a weight of "Segoe UI" to everyone else.</summary>
        private static SKTypeface? FindByFullName(string name, bool italic)
        {
            foreach (var (word, weight) in new[] { (" Semibold", SKFontStyleWeight.SemiBold), (" Light", SKFontStyleWeight.Light), (" Black", SKFontStyleWeight.Black), (" Medium", SKFontStyleWeight.Medium) })
            {
                if (!name.EndsWith(word, StringComparison.OrdinalIgnoreCase))
                    continue;
                var family = name[..^word.Length];
                var found = SKFontManager.Default.MatchFamily(family, new SKFontStyle(weight, SKFontStyleWidth.Normal, italic ? SKFontStyleSlant.Italic : SKFontStyleSlant.Upright));
                if (found is not null && found.FamilyName.Equals(family, StringComparison.OrdinalIgnoreCase))
                    return found;
            }

            return null;
        }

        /// <summary>A font that has this character, for text the chosen one can't show.</summary>
        internal static SKTypeface? FindFor(int character) =>
            Fallbacks.GetOrAdd(character, static character => SKFontManager.Default.MatchCharacter(character));

        internal static IEnumerable<string> Families() =>
            SKFontManager.Default.FontFamilies.Concat(Registered.Keys.Select(key => key.Name)).Distinct(StringComparer.OrdinalIgnoreCase).Order(StringComparer.OrdinalIgnoreCase);
    }

    /// <summary>Text that is split into pieces with one font each, and measured.</summary>
    internal sealed class TextLine
    {
        /// <summary>The letters of a language that joins them or changes their order.</summary>
        private sealed record Joined(ushort[] Letters, SKPoint[] Places);
        private readonly record struct Piece(string Text, SKFont Font, float Width, Joined? Joined);

        /// <summary>From left to right.</summary>
        private readonly List<Piece> _pieces = [];

        public float Width { get; private set; }

        public TextLine(string text, SKFont font)
        {
            if (ReadingOrder.IsPlain(text))
                Fill(text, font, rightToLeft: false);
            else
                foreach (var piece in ReadingOrder.Of(text, rightToLeft: false))
                    Fill(text.Substring(piece.Start, piece.Length), font, piece.RightToLeft);
        }

        /// <summary>For text that all reads the same way, see <see cref="ReadingOrder"/>.</summary>
        public TextLine(string text, SKFont font, bool rightToLeft) => Fill(text, font, rightToLeft);

        private void Fill(string text, SKFont font, bool rightToLeft)
        {
            int start = 0, first = _pieces.Count;
            SKTypeface? current = null;
            for (int i = 0; i < text.Length;)
            {
                int length = char.IsSurrogatePair(text, i) ? 2 : 1;
                int character = length == 2 ? char.ConvertToUtf32(text, i) : text[i];
                var typeface = Choose(character, font.Typeface, current);
                if (current is not null && typeface.Handle != current.Handle)
                {
                    Add(text[start..i], font, current, rightToLeft);
                    start = i;
                }

                current = typeface;
                i += length;
            }

            if (current is not null)
                Add(text[start..], font, current, rightToLeft);
            if (rightToLeft)
                _pieces.Reverse(first, _pieces.Count - first);
        }

        private static readonly ConcurrentDictionary<(IntPtr, int), bool> Known = new();

        private static bool Has(SKTypeface typeface, int character) => Known.GetOrAdd((typeface.Handle, character), _ =>
        {
            using var font = new SKFont(typeface);
            return font.ContainsGlyph(character);
        });

        private static SKTypeface Choose(int character, SKTypeface wanted, SKTypeface? current)
        {
            // Marks, joiners and variation selectors stay with the character before them.
            if (current is not null && (character is 0x200D or (>= 0xFE00 and <= 0xFE0F) or (>= 0x1F3FB and <= 0x1F3FF) ||
                System.Globalization.CharUnicodeInfo.GetUnicodeCategory(character) is System.Globalization.UnicodeCategory.NonSpacingMark or System.Globalization.UnicodeCategory.EnclosingMark))
                return current;
            if (character < 32 || Has(wanted, character))
                return wanted;
            return current is not null && Has(current, character) ? current : FontLibrary.FindFor(character) ?? wanted;
        }

        // Making one of these reads the whole font.
        [ThreadStatic] private static Dictionary<IntPtr, SKShaper>? _shapers;

        private static (Joined, float Width) Join(string text, SKFont font, bool rightToLeft)
        {
            if (!(_shapers ??= []).TryGetValue(font.Typeface.Handle, out var shaper))
                _shapers[font.Typeface.Handle] = shaper = new SKShaper(font.Typeface);
            using var buffer = new HarfBuzzSharp.Buffer();
            buffer.AddUtf16(text);
            buffer.Direction = rightToLeft ? HarfBuzzSharp.Direction.RightToLeft : HarfBuzzSharp.Direction.LeftToRight;
            buffer.GuessSegmentProperties();
            var result = shaper.Shape(buffer, font);
            return (new Joined(Array.ConvertAll(result.Codepoints, letter => (ushort)letter), result.Points), result.Width);
        }

        private void Add(string text, SKFont font, SKTypeface typeface, bool rightToLeft)
        {
            var own = typeface.Handle == font.Typeface.Handle ? font : new SKFont(typeface, font.Size) { Edging = font.Edging, Hinting = font.Hinting, Subpixel = font.Subpixel };
            // Latin, Greek, Cyrillic and Chinese are one character after the other. The rest has to be joined and reordered.
            bool joins = (rightToLeft || text.AsSpan().IndexOfAnyInRange('\u0300', '\u036F') >= 0 || text.AsSpan().IndexOfAnyInRange('\u0590', '\u1FFF') >= 0 || text.Any(char.IsSurrogate)) &&
                typeface.GlyphCount > 0; // where nothing is installed for a language, there is nothing to join
            var (joined, width) = joins ? Join(text, own, rightToLeft) : (null, own.MeasureText(text));
            _pieces.Add(new Piece(text, own, width, joined));
            Width += width;
        }

        public void Draw(SKCanvas canvas, float x, float baseline, SKPaint paint, float detail = 1)
        {
            foreach (var piece in _pieces)
            {
                if (DrawnBySystem(canvas, piece, x, baseline, paint, detail))
                {
                }
                else if (piece.Joined is { } joined)
                {
                    using var builder = new SKTextBlobBuilder();
                    builder.AddPositionedRun(joined.Letters, piece.Font, joined.Places);
                    using var letters = builder.Build();
                    if (letters is not null)
                        canvas.DrawText(letters, x, baseline, paint);
                }
                else
                    canvas.DrawText(piece.Text, x, baseline, SKTextAlign.Left, piece.Font, paint);
                x += piece.Width;
            }
        }

        /// <summary>An icon, when the system has its own for it.</summary>
        private static bool DrawnBySystem(SKCanvas canvas, Piece piece, float x, float baseline, SKPaint paint, float detail)
        {
            if (piece.Text.Length != 1 || !FontLibrary.Icons.IsValueCreated || piece.Font.Typeface.Handle != FontLibrary.Icons.Value.Handle)
                return false;
            var metrics = piece.Font.Metrics;
            // Next to text of 14 the app has icons of 16, which is as large as those of a Mac are next to 13. Those that
            // it names itself have a margin, and are 20 there.
            return SystemIcons.Draw(canvas, piece.Text, false, piece.Font.Size * (piece.Text[0] > '\uF500' ? 0.67f : 0.84f), new SKPoint(x + piece.Width / 2, baseline + (metrics.Ascent + metrics.Descent) / 2), paint, detail);
        }

        public void AddTo(SKPath path, float x, float baseline)
        {
            foreach (var piece in _pieces)
            {
                if (piece.Joined is { } joined)
                {
                    foreach (var (letter, place) in joined.Letters.Zip(joined.Places))
                        using (var outline = piece.Font.GetGlyphPath(letter))
                            if (outline is not null)
                                path.AddPath(outline, x + place.X, baseline + place.Y);
                }
                else
                {
                    using var outline = piece.Font.GetTextPath(piece.Text, new SKPoint(x, baseline));
                    path.AddPath(outline);
                }

                x += piece.Width;
            }
        }
    }
}

namespace System.Drawing
{
    using OddSnap.Toolkit;

    public sealed class FontFamily : IDisposable
    {
        public FontFamily(string name)
        {
            if (!FontLibrary.Exists(name))
                throw new ArgumentException($"Font '{name}' cannot be found.");
            Name = name;
        }

        internal FontFamily(string name, bool known) => Name = name;

        public string Name { get; }
        public static FontFamily GenericSansSerif => new(FontLibrary.DefaultFamily, known: true);
        public static FontFamily[] Families => FontLibrary.Families().Select(name => new FontFamily(name, known: true)).ToArray();
        public bool IsStyleAvailable(FontStyle style) => true;

        internal SKTypeface Typeface(FontStyle style)
        {
            bool bold = (style & FontStyle.Bold) != 0, italic = (style & FontStyle.Italic) != 0;
            return FontLibrary.Find(Name, bold, italic) ?? FontLibrary.Find(FontLibrary.DefaultFamily, bold, italic) ?? SKTypeface.Default;
        }

        public int GetEmHeight(FontStyle style) => Typeface(style).UnitsPerEm;
        public int GetCellAscent(FontStyle style) => FontMetricsOf(Typeface(style)).Ascent;
        public int GetCellDescent(FontStyle style) => FontMetricsOf(Typeface(style)).Descent;
        public int GetLineSpacing(FontStyle style) => FontMetricsOf(Typeface(style)).Line;

        private static readonly Collections.Concurrent.ConcurrentDictionary<IntPtr, (int Ascent, int Descent, int Line)> Metrics = new();

        /// <summary>From the same two tables GDI+ uses. What Skia says differs per system.</summary>
        internal static (int Ascent, int Descent, int Line) FontMetricsOf(SKTypeface typeface) => Metrics.GetOrAdd(typeface.Handle, _ =>
        {
            const uint Os2 = 0x4F532F32, Hhea = 0x68686561;
            if (typeface.TryGetTableData(Os2, out var os2) && os2.Length >= 78 && typeface.TryGetTableData(Hhea, out var hhea) && hhea.Length >= 10)
            {
                int ascent = Buffers.Binary.BinaryPrimitives.ReadUInt16BigEndian(os2.AsSpan(74));
                int descent = Buffers.Binary.BinaryPrimitives.ReadUInt16BigEndian(os2.AsSpan(76));
                int height = Buffers.Binary.BinaryPrimitives.ReadInt16BigEndian(hhea.AsSpan(4)) - Buffers.Binary.BinaryPrimitives.ReadInt16BigEndian(hhea.AsSpan(6)) +
                             Buffers.Binary.BinaryPrimitives.ReadInt16BigEndian(hhea.AsSpan(8));
                return (ascent, descent, Math.Max(ascent + descent, height));
            }

            using var font = new SKFont(typeface, typeface.UnitsPerEm);
            var metrics = font.Metrics;
            return ((int)-metrics.Ascent, (int)metrics.Descent, (int)(metrics.Descent - metrics.Ascent + metrics.Leading));
        });

        public void Dispose() { }
        public override string ToString() => $"[FontFamily: Name={Name}]";
    }

    public sealed class Font : IDisposable
    {
        public Font(string family, float size) : this(family, size, FontStyle.Regular, GraphicsUnit.Point) { }
        public Font(string family, float size, FontStyle style) : this(family, size, style, GraphicsUnit.Point) { }
        public Font(string family, float size, GraphicsUnit unit) : this(family, size, FontStyle.Regular, unit) { }
        public Font(string family, float size, FontStyle style, GraphicsUnit unit) : this(FontLibrary.Exists(family) ? new FontFamily(family) : FontFamily.GenericSansSerif, size, style, unit) { }
        public Font(FontFamily family, float size) : this(family, size, FontStyle.Regular, GraphicsUnit.Point) { }
        public Font(FontFamily family, float size, FontStyle style) : this(family, size, style, GraphicsUnit.Point) { }
        public Font(FontFamily family, float size, GraphicsUnit unit) : this(family, size, FontStyle.Regular, unit) { }

        public Font(FontFamily family, float size, FontStyle style, GraphicsUnit unit)
        {
            if (!(size > 0) || float.IsInfinity(size))
                throw new ArgumentException($"Value of '{size}' is not valid for 'emSize'.");
            FontFamily = family;
            Size = size;
            Style = style;
            Unit = unit;
            Pixels = unit switch { GraphicsUnit.Point => size * 96 / 72, GraphicsUnit.Inch => size * 96, GraphicsUnit.Millimeter => size * 96 / 25.4f, _ => size };
            var typeface = family.Typeface(style);
            Skia = new SKFont(typeface, Pixels)
            {
                Subpixel = true,
                LinearMetrics = true,
                Hinting = SKFontHinting.None,
                Edging = SKFontEdging.Antialias,
                // When the family has no such face, it is made from the plain one, as in GDI+.
                Embolden = Bold && typeface.FontWeight < 600,
                SkewX = Italic && !typeface.IsItalic ? -0.25f : 0
            };
            var (ascent, _, line) = FontFamily.FontMetricsOf(typeface);
            Ascent = Pixels * ascent / typeface.UnitsPerEm;
            LineHeight = Pixels * line / typeface.UnitsPerEm;
        }

        public Font(Font other, FontStyle style) : this(other.FontFamily, other.Size, style, other.Unit) { }

        internal SKFont Skia { get; }
        internal float Pixels { get; }
        internal float Ascent { get; }
        internal float LineHeight { get; }

        public FontFamily FontFamily { get; }
        public string Name => FontFamily.Name;
        public float Size { get; }
        public float SizeInPoints => Pixels * 72 / 96;
        public FontStyle Style { get; }
        public GraphicsUnit Unit { get; }
        public bool Bold => (Style & FontStyle.Bold) != 0;
        public bool Italic => (Style & FontStyle.Italic) != 0;
        public bool Underline => (Style & FontStyle.Underline) != 0;
        public bool Strikeout => (Style & FontStyle.Strikeout) != 0;
        public int Height => (int)Math.Ceiling(LineHeight);
        public float GetHeight() => LineHeight;
        public float GetHeight(Graphics graphics) => LineHeight;
        public void Dispose() => Skia.Dispose();
    }

    public static class SystemFonts
    {
        public static Font DefaultFont { get; } = new(FontFamily.GenericSansSerif, 9f);
        public static Font MessageBoxFont => DefaultFont;
        public static Font MenuFont => DefaultFont;
    }

    public struct CharacterRange(int first, int length)
    {
        public int First { get; set; } = first;
        public int Length { get; set; } = length;
    }

    public sealed class StringFormat : IDisposable
    {
        public StringFormat() { }
        public StringFormat(StringFormatFlags flags) => FormatFlags = flags;

        public StringFormat(StringFormat other)
        {
            Alignment = other.Alignment;
            LineAlignment = other.LineAlignment;
            Trimming = other.Trimming;
            FormatFlags = other.FormatFlags;
            Typographic = other.Typographic;
            Ranges = other.Ranges;
        }

        /// <summary>Without the room GDI+ otherwise leaves on both sides of the text.</summary>
        internal bool Typographic { get; private init; }
        internal CharacterRange[] Ranges { get; private set; } = [];

        public StringAlignment Alignment { get; set; }
        public StringAlignment LineAlignment { get; set; }
        public StringTrimming Trimming { get; set; } = StringTrimming.Character;
        public StringFormatFlags FormatFlags { get; set; }

        public static StringFormat GenericDefault => new();
        public static StringFormat GenericTypographic => new()
        {
            Typographic = true,
            Trimming = StringTrimming.None,
            FormatFlags = StringFormatFlags.FitBlackBox | StringFormatFlags.LineLimit | StringFormatFlags.NoClip
        };

        public void SetMeasurableCharacterRanges(CharacterRange[] ranges) => Ranges = ranges;
        public void Dispose() { }
    }

    /// <summary>Where every line of a text goes.</summary>
    internal sealed class TextLayout
    {
        internal readonly record struct Line(string Text, int Start, float X, float Top, float Width);

        public List<Line> Lines { get; } = [];
        public SizeF Size { get; }

        public TextLayout(string text, Font font, RectangleF area, StringFormat? format)
        {
            bool typographic = format?.Typographic ?? false;
            var flags = format?.FormatFlags ?? 0;
            float side = typographic ? 0 : font.Pixels / 6;
            float room = area.Width > 0 && (flags & StringFormatFlags.NoWrap) == 0 ? area.Width - side * 2 : float.PositiveInfinity;
            float most = area.Width > 0 ? area.Width - side * 2 : float.PositiveInfinity;
            bool trailing = (flags & StringFormatFlags.MeasureTrailingSpaces) != 0;

            var pieces = new List<(string Text, int Start)>();
            int at = 0;
            foreach (var paragraph in text.Split('\n'))
            {
                Break(paragraph.TrimEnd('\r'), at, font, room, pieces);
                at += paragraph.Length + 1;
            }

            if (pieces.Count > 1 && pieces[^1].Text.Length == 0)
                pieces.RemoveAt(pieces.Count - 1);

            float widest = 0;
            var widths = new float[pieces.Count];
            for (int i = 0; i < pieces.Count; i++)
            {
                if (format?.Trimming is StringTrimming.EllipsisCharacter or StringTrimming.EllipsisWord or StringTrimming.EllipsisPath && WidthOf(pieces[i].Text, font, false) > most)
                    pieces[i] = (Shorten(pieces[i].Text, font, most), pieces[i].Start);
                widths[i] = WidthOf(pieces[i].Text, font, trailing);
                widest = Math.Max(widest, widths[i]);
            }

            float height = pieces.Count * font.LineHeight;
            float top = (format?.LineAlignment ?? StringAlignment.Near) switch
            {
                StringAlignment.Center => area.Y + (area.Height - height) / 2,
                StringAlignment.Far => area.Y + area.Height - height,
                _ => area.Y
            };
            for (int i = 0; i < pieces.Count; i++)
            {
                float x = (format?.Alignment ?? StringAlignment.Near) switch
                {
                    StringAlignment.Center => area.X + (area.Width - widths[i]) / 2,
                    StringAlignment.Far => area.X + area.Width - widths[i] - side,
                    _ => area.X + side
                };
                Lines.Add(new Line(pieces[i].Text, pieces[i].Start, x, top + i * font.LineHeight, widths[i]));
            }

            // GDI+ asks for 3% more than it draws, and some room below.
            Size = text.Length == 0 ? SizeF.Empty : typographic ? new SizeF(widest, height) : new SizeF(widest * 1.03f + side * 2, height + font.Pixels / 8);
        }

        internal static float WidthOf(string text, Font font, bool trailing) => text.Length == 0 ? 0 : new TextLine(trailing ? text : text.TrimEnd(' '), font.Skia).Width;

        private static string Shorten(string text, Font font, float room)
        {
            int low = 0, high = text.Length;
            while (low < high)
            {
                int middle = (low + high + 1) / 2;
                if (WidthOf(text[..middle].TrimEnd() + "…", font, false) <= room)
                    low = middle;
                else
                    high = middle - 1;
            }

            if (low > 0 && char.IsHighSurrogate(text[low - 1]))
                low--;
            return text[..low].TrimEnd() + "…";
        }

        private static void Break(string text, int start, Font font, float room, List<(string, int)> lines)
        {
            while (true)
            {
                if (float.IsInfinity(room) || WidthOf(text, font, false) <= room)
                {
                    lines.Add((text, start));
                    return;
                }

                int low = 1, high = text.Length;
                while (low < high)
                {
                    int middle = (low + high + 1) / 2;
                    if (WidthOf(text[..middle], font, false) <= room)
                        low = middle;
                    else
                        high = middle - 1;
                }

                int end = low;
                if (low < text.Length && text[low] != ' ')
                {
                    int space = text.LastIndexOf(' ', low - 1);
                    if (space > 0)
                        end = space + 1;
                    else if (char.IsHighSurrogate(text[low - 1]) && low > 1)
                        end = low - 1;
                }

                while (end < text.Length && text[end] == ' ')
                    end++;
                lines.Add((text[..end], start));
                if (end >= text.Length)
                    return;
                text = text[end..];
                start += end;
            }
        }
    }
}

namespace System.Drawing.Text
{
    public sealed class InstalledFontCollection : IDisposable
    {
        public FontFamily[] Families => FontFamily.Families;
        public void Dispose() { }
    }
}
