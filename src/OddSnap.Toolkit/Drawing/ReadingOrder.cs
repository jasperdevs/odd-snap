using System.Globalization;

namespace OddSnap.Toolkit;

/// <summary>
/// The order in which the pieces of a line are drawn when there is Arabic or Hebrew in it: those read from right to
/// left, and numbers and other languages inside of them don't. The algorithm of Unicode (UAX 9) without its isolates.
/// </summary>
internal static class ReadingOrder
{
    public readonly record struct Piece(int Start, int Length, bool RightToLeft);

    private enum Kind : byte { Left, Right, Arabic, Number, ArabicNumber, Sign, Unit, Separator, Mark, Neutral }

    private static bool IsControl(char c) => c is '\u200E' or '\u200F' or >= '\u202A' and <= '\u202E' or >= '\u2066' and <= '\u2069';

    /// <summary>All of it reads from left to right, as most text does.</summary>
    public static bool IsPlain(string text)
    {
        foreach (char c in text)
            if (c is >= '\u0590' and <= '\u08FF' or >= '\uFB1D' and <= '\uFDFF' or >= '\uFE70' and <= '\uFEFE' or >= '\uD802' and <= '\uD803' or >= '\uD83A' and <= '\uD83B' || IsControl(c))
                return false;
        return true;
    }

    /// <summary>The pieces of the line from left to right, each with the letters in the order of the text.</summary>
    /// <param name="rightToLeft">How the language around it reads.</param>
    public static List<Piece> Of(string text, bool rightToLeft)
    {
        // What only says how to read is not drawn, and gets into no piece.
        byte around = rightToLeft ? (byte)1 : (byte)0, level = around;
        var places = new List<int>(text.Length);
        var kinds = new List<Kind>(text.Length);
        var levels = new List<byte>(text.Length);
        var outside = new Stack<byte>();
        for (int i = 0; i < text.Length; i++)
        {
            char c = text[i];
            if (c is '\u202A' or '\u202B' or '\u202D' or '\u202E')
            {
                outside.Push(level);
                bool left = c is '\u202A' or '\u202D';
                level = (byte)(left ? level + 2 & ~1 : level + 1 | 1);
            }
            else if (c == '\u202C')
                level = outside.TryPop(out byte before) ? before : level;
            else if (!IsControl(c))
            {
                places.Add(i);
                kinds.Add(char.IsLowSurrogate(c) && kinds.Count > 0 ? kinds[^1] : KindOf(text, i));
                levels.Add(level);
            }
            else if (c is '\u200E' or '\u200F')
            {
                // A mark of a direction has it, without being seen.
                places.Add(~i);
                kinds.Add(c == '\u200E' ? Kind.Left : Kind.Right);
                levels.Add(level);
            }
        }

        for (int start = 0, end; start < kinds.Count; start = end)
        {
            for (end = start; end < kinds.Count && levels[end] == levels[start]; end++) { }
            byte own = levels[start], before = start == 0 ? around : levels[start - 1], after = end == kinds.Count ? around : levels[end];
            Settle(kinds, levels, start, end, Math.Max(own, before) % 2 == 0 ? Kind.Left : Kind.Right, Math.Max(own, after) % 2 == 0 ? Kind.Left : Kind.Right);
        }

        // Spaces at the end of the line stay at its end.
        for (int i = kinds.Count - 1; i >= 0 && (places[i] < 0 || char.IsWhiteSpace(text[places[i]])); i--)
            levels[i] = around;

        var pieces = new List<(Piece Piece, byte Level)>();
        for (int i = 0; i < places.Count; i++)
        {
            if (places[i] < 0)
                continue;
            if (pieces.Count > 0 && pieces[^1] is var (last, same) && same == levels[i] && last.Start + last.Length == places[i])
                pieces[^1] = (last with { Length = last.Length + 1 }, same);
            else
                pieces.Add((new Piece(places[i], 1, levels[i] % 2 == 1), levels[i]));
        }

        for (int deep = pieces.Count == 0 ? 0 : pieces.Max(piece => piece.Level); deep > 0; deep--)
            for (int start = 0, end; start < pieces.Count; start = end + 1)
            {
                for (end = start; end < pieces.Count && pieces[end].Level >= deep; end++) { }
                pieces.Reverse(start, end - start);
            }

        return pieces.ConvertAll(piece => piece.Piece);
    }

    /// <summary>What reads the same way all along: the rules W1 to W7, N1, N2, I1 and I2.</summary>
    private static void Settle(List<Kind> kinds, List<byte> levels, int start, int end, Kind before, Kind after)
    {
        var last = before;
        for (int i = start; i < end; i++)
            last = kinds[i] = kinds[i] == Kind.Mark ? last : kinds[i];

        last = before;
        for (int i = start; i < end; i++)
        {
            if (kinds[i] is Kind.Left or Kind.Right or Kind.Arabic)
                last = kinds[i];
            else if (kinds[i] == Kind.Number && last == Kind.Arabic)
                kinds[i] = Kind.ArabicNumber;
        }

        for (int i = start; i < end; i++)
            if (kinds[i] == Kind.Arabic)
                kinds[i] = Kind.Right;

        for (int i = start + 1; i < end - 1; i++)
            if (kinds[i - 1] == kinds[i + 1] && (kinds[i] == Kind.Separator && kinds[i - 1] is Kind.Number or Kind.ArabicNumber || kinds[i] == Kind.Sign && kinds[i - 1] == Kind.Number))
                kinds[i] = kinds[i - 1];

        for (int i = start, stop; i < end; i = stop + 1)
        {
            for (stop = i; stop < end && kinds[stop] == Kind.Unit; stop++) { }
            bool isPart = stop > i && (i > start && kinds[i - 1] == Kind.Number || stop < end && kinds[stop] == Kind.Number);
            for (int j = i; j < stop; j++)
                kinds[j] = isPart ? Kind.Number : Kind.Neutral;
        }

        last = before;
        for (int i = start; i < end; i++)
        {
            if (kinds[i] is Kind.Left or Kind.Right)
                last = kinds[i];
            else if (kinds[i] == Kind.Number && last == Kind.Left)
                kinds[i] = Kind.Left;
            else if (kinds[i] is Kind.Sign or Kind.Separator)
                kinds[i] = Kind.Neutral;
        }

        static Kind Side(Kind kind) => kind == Kind.Left ? Kind.Left : Kind.Right;
        bool left = levels[start] % 2 == 0;
        for (int i = start, stop; i < end; i = stop + 1)
        {
            for (stop = i; stop < end && kinds[stop] == Kind.Neutral; stop++) { }
            Kind one = i > start ? Side(kinds[i - 1]) : before, other = stop < end ? Side(kinds[stop]) : after, own = one == other ? one : left ? Kind.Left : Kind.Right;
            for (int j = i; j < stop; j++)
                kinds[j] = own;
        }

        for (int i = start; i < end; i++)
            levels[i] += (byte)(left ? kinds[i] switch { Kind.Left => 0, Kind.Right => 1, _ => 2 } : kinds[i] == Kind.Right ? 0 : 1);
    }

    private static Kind KindOf(string text, int index)
    {
        int c = char.IsSurrogatePair(text, index) ? char.ConvertToUtf32(text, index) : text[index];
        switch (c)
        {
            case >= '0' and <= '9' or >= 0x6F0 and <= 0x6F9: return Kind.Number;
            case >= 0x660 and <= 0x669 or 0x66B or 0x66C or >= 0x600 and <= 0x605 or 0x6DD: return Kind.ArabicNumber;
            case '+' or '-' or 0x2212: return Kind.Sign;
            case ',' or '.' or '/' or ':' or 0xA0 or 0x202F or 0x60C: return Kind.Separator;
            case '#' or '$' or '%' or >= 0xA2 and <= 0xA5 or 0xB0 or 0xB1 or 0x66A or >= 0x2030 and <= 0x2034 or >= 0x20A0 and <= 0x20CF: return Kind.Unit;
        }

        var category = CharUnicodeInfo.GetUnicodeCategory(c);
        if (category is UnicodeCategory.NonSpacingMark or UnicodeCategory.EnclosingMark or UnicodeCategory.Format)
            return Kind.Mark;
        return c switch
        {
            >= 0x590 and <= 0x5FF or >= 0x7C0 and <= 0x85F or >= 0xFB1D and <= 0xFB4F or >= 0x10800 and <= 0x10FFF or >= 0x1E800 and <= 0x1EFFF => Kind.Right,
            >= 0x600 and <= 0x7BF or >= 0x860 and <= 0x8FF or >= 0xFB50 and <= 0xFDFF or >= 0xFE70 and <= 0xFEFE => Kind.Arabic,
            _ => category <= UnicodeCategory.OtherLetter || category is UnicodeCategory.SpacingCombiningMark or UnicodeCategory.DecimalDigitNumber or UnicodeCategory.LetterNumber or UnicodeCategory.PrivateUse ? Kind.Left : Kind.Neutral
        };
    }
}
