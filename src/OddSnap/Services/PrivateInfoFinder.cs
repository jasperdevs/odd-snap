using System.Net;
using System.Text.RegularExpressions;

namespace OddSnap.Services;

/// <summary>
/// Recognizes private info by its shape: email addresses, phone, card and bank numbers, IP addresses, passwords
/// and keys. Names and street addresses have no shape, so those still need to be typed in.
/// </summary>
internal static partial class PrivateInfoFinder
{
    /// <summary>Where private info is in a line of recognized text.</summary>
    public static IEnumerable<(int From, int To)> Find(string text)
    {
        foreach (Match match in Email().Matches(text))
            yield return Range(match);

        foreach (Match match in KnownKey().Matches(text))
            yield return Range(match);

        foreach (Match match in Labeled().Matches(text))
            yield return Range(match.Groups["value"]);

        foreach (Match match in LongToken().Matches(text))
        {
            if (LooksRandom(match.Value))
                yield return Range(match);
        }

        foreach (Match match in BankAccount().Matches(text))
        {
            if (match.Value.Count(char.IsAsciiDigit) >= 10)
                yield return Range(match);
        }

        foreach (Match match in Digits().Matches(text))
        {
            if (IsPrivateNumber(match.Value))
                yield return Range(match);
        }

        foreach (Match match in Address().Matches(text))
        {
            if (IsPublicAddress(match.Value))
                yield return Range(match);
        }
    }

    private static (int, int) Range(System.Text.RegularExpressions.Capture match) => (match.Index, match.Index + match.Length);

    private static bool IsPrivateNumber(string value)
    {
        string digits = string.Concat(value.Where(char.IsAsciiDigit));
        if (digits.Length is >= 13 and <= 19)
            return PassesCardCheck(digits);
        if (SocialSecurity().IsMatch(value))
            return true;
        if (digits.Length is < 8 or > 15 || Date().IsMatch(value))
            return false;

        // A plain number can be anything. A phone number is written in groups, or starts with its country.
        var groups = value.Split([' ', '-', '.', '(', ')', '/', '–'], StringSplitOptions.RemoveEmptyEntries);
        return value.StartsWith('+') || digits.Length >= 9 && groups.Length is >= 3 and <= 6 && groups[0].Length <= 5 && groups.Skip(1).All(group => group.Length is >= 2 and <= 5) &&
            (value.Contains('(') || value.Contains('-') || value.Contains('.') || value.Contains(' ') && digits[0] == '0' || groups.Length == 3 && groups[2].Length == 4);
    }

    /// <summary>The check digit every payment card has.</summary>
    internal static bool PassesCardCheck(string digits)
    {
        int sum = 0;
        for (int i = 0; i < digits.Length; i++)
        {
            int digit = digits[digits.Length - 1 - i] - '0';
            if (i % 2 == 1 && (digit *= 2) > 9)
                digit -= 9;
            sum += digit;
        }

        return sum % 10 == 0 && digits.Distinct().Count() > 1;
    }

    /// <summary>Upper and lower case and digits all mixed up, unlike a word, a file name or a number.</summary>
    private static bool LooksRandom(string value)
    {
        int changes = 0;
        for (int i = 1; i < value.Length; i++)
        {
            if (Kind(value[i]) != Kind(value[i - 1]))
                changes++;
        }

        return value.Any(char.IsAsciiLetterUpper) && value.Any(char.IsAsciiLetterLower) && value.Count(char.IsAsciiDigit) >= 2 && changes >= value.Length / 4;

        static int Kind(char c) => char.IsAsciiDigit(c) ? 0 : char.IsAsciiLetterUpper(c) ? 1 : char.IsAsciiLetterLower(c) ? 2 : 3;
    }

    private static bool IsPublicAddress(string value)
    {
        if (!IPAddress.TryParse(value, out var address))
            return false;
        var parts = address.GetAddressBytes();
        // Home networks all use the same addresses, and 1.2.3.4 is usually a version.
        return parts[0] is not (0 or 10 or 127 or >= 224) && !(parts[0] == 192 && parts[1] == 168) && !(parts[0] == 172 && parts[1] is >= 16 and <= 31) && value.Length >= 11;
    }

    // Recognition reads @ as a similar symbol now and then, and puts spaces around it.
    [GeneratedRegex(@"[\w.+%-]+\s?(?:@|©|®|\(a\))\s?[\w-]+(?:\s?\.\s?[\w-]+)*\s?\.\s?[a-z]{2,}", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant, 250)]
    private static partial Regex Email();

    [GeneratedRegex(@"(?:(?<![a-z0-9])(?:sk|pk|rk|ghp|gho|ghu|ghs|github_pat|glpat|xox[abeprs]|hf|npm|dop_v1|whsec|shpat)\s?[-_]\s?|\bAKIA|\bASIA|\bAIza|\bya29\.|\beyJ)[A-Za-z0-9_.\-]{8,}", RegexOptions.CultureInvariant, 250)]
    private static partial Regex KnownKey();

    [GeneratedRegex(@"\b(?:password|passcode|passwort|contraseña|mot de passe|pin(?: code)?|secret|api[ _-]?key|access[ _-]?key|token|otp|cvv|cvc|security code|phone|tel|telephone|mobile|cell)\b\s*[:=]\s*(?<value>\S+(?:[ -]\d+)*)", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant, 250)]
    private static partial Regex Labeled();

    [GeneratedRegex(@"(?<![\w./\\-])[A-Za-z0-9_\-]{24,}(?![\w./\\-])", RegexOptions.CultureInvariant, 250)]
    private static partial Regex LongToken();

    [GeneratedRegex(@"\b[A-Z]{2}\d{2}(?:\s?[A-Z0-9]{4}){3,7}(?:\s?[A-Z0-9]{1,3})?\b", RegexOptions.CultureInvariant, 250)]
    private static partial Regex BankAccount();

    [GeneratedRegex(@"(?<![\w.,:/-])\+?\(?\d[\d ().\-–/]{6,26}\d(?![\w:%/]|[.,-]\d)", RegexOptions.CultureInvariant, 250)]
    private static partial Regex Digits();

    [GeneratedRegex(@"(?<![\w.])\d{1,3}(?:\.\d{1,3}){3}(?![\w.])", RegexOptions.CultureInvariant, 250)]
    private static partial Regex Address();

    [GeneratedRegex(@"^\d{3}-\d{2}-\d{4}$", RegexOptions.CultureInvariant, 250)]
    private static partial Regex SocialSecurity();

    [GeneratedRegex(@"^\d{1,4}[-./]\d{1,2}[-./]\d{1,4}(?:[ -]+\d.*)?$", RegexOptions.CultureInvariant, 250)]
    private static partial Regex Date();
}
