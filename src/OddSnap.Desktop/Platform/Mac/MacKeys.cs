using System.Runtime.InteropServices;

namespace OddSnap.Platform.Mac;

/// <summary>The keys as Windows numbers them, which is how shortcuts are saved, and as a Mac does.</summary>
internal static unsafe class MacKeys
{
    private static readonly Dictionary<uint, ushort> Fixed = new()
    {
        [0x08] = 51,
        [0x09] = 48,
        [0x0D] = 36,
        [0x10] = 56,
        [0x11] = 55,
        [0x12] = 58,
        [0x14] = 57,
        [0x1B] = 53,
        [0x20] = 49,
        [0x21] = 116,
        [0x22] = 121,
        [0x23] = 119,
        [0x24] = 115,
        [0x25] = 123,
        [0x26] = 126,
        [0x27] = 124,
        [0x28] = 125,
        [0x2D] = 114,
        [0x2E] = 117,
        [0x5B] = 59,
        [0x5C] = 62,
        // Keyboards for Windows have these where a Mac has F13 to F15.
        [0x2C] = 105,
        [0x91] = 107,
        [0x13] = 113,
        [0x60] = 82,
        [0x61] = 83,
        [0x62] = 84,
        [0x63] = 85,
        [0x64] = 86,
        [0x65] = 87,
        [0x66] = 88,
        [0x67] = 89,
        [0x68] = 91,
        [0x69] = 92,
        [0x6A] = 67,
        [0x6B] = 69,
        [0x6D] = 78,
        [0x6E] = 65,
        [0x6F] = 75,
        [0x70] = 122,
        [0x71] = 120,
        [0x72] = 99,
        [0x73] = 118,
        [0x74] = 96,
        [0x75] = 97,
        [0x76] = 98,
        [0x77] = 100,
        [0x78] = 101,
        [0x79] = 109,
        [0x7A] = 103,
        [0x7B] = 111,
        [0x7C] = 105,
        [0x7D] = 107,
        [0x7E] = 113,
        [0x7F] = 106,
        [0x80] = 64,
        [0x81] = 79,
        [0x82] = 80
    };

    /// <summary>Where these are on an American keyboard.</summary>
    private static readonly Dictionary<char, ushort> American = "asdfhgzxcv\0bqweryt123465=97-80]ou[ip\0lj'k;\\,/nm.".Select((character, code) => (character, code: (ushort)code))
        .Where(entry => entry.character != '\0').Append(('`', (ushort)50)).ToDictionary(entry => entry.Item1, entry => entry.Item2);

    private static readonly Dictionary<uint, char> Signs = new()
    {
        [0xBA] = ';',
        [0xBB] = '=',
        [0xBC] = ',',
        [0xBD] = '-',
        [0xBE] = '.',
        [0xBF] = '/',
        [0xC0] = '`',
        [0xDB] = '[',
        [0xDC] = '\\',
        [0xDD] = ']',
        [0xDE] = '\''
    };

    private static char ToCharacter(uint key) => key is >= 'A' and <= 'Z' ? (char)(key + 32) : key is >= '0' and <= '9' ? (char)key : Signs.GetValueOrDefault(key);

    /// <summary>The key with this letter on the keyboard in use, which is somewhere else on a French one than on an American one.</summary>
    public static ushort? ToCode(uint key)
    {
        if (Fixed.TryGetValue(key, out ushort code))
            return code;
        char character = ToCharacter(key);
        if (character == '\0')
            return null;
        for (ushort candidate = 0; candidate <= 50; candidate++)
            if (Translate(candidate) == character)
                return candidate;
        return American.TryGetValue(character, out code) ? code : null;
    }

    public static uint ToKey(ushort code)
    {
        foreach (var (key, value) in Fixed)
            if (value == code && key is not (0x2C or 0x91 or 0x13))
                return key;
        char character = Translate(code) ?? American.FirstOrDefault(entry => entry.Value == code).Key;
        return character switch
        {
            >= 'a' and <= 'z' => (uint)character - 32,
            >= '0' and <= '9' => character,
            _ => Signs.FirstOrDefault(entry => entry.Value == character && character != '\0').Key
        };
    }

    private static char? Translate(ushort code)
    {
        var source = TISCopyCurrentASCIICapableKeyboardLayoutInputSource();
        if (source == 0)
            return null;
        try
        {
            var property = *(nint*)NativeLibrary.GetExport(NativeLibrary.Load(Carbon), "kTISPropertyUnicodeKeyLayoutData");
            var data = TISGetInputSourceProperty(source, property);
            if (data == 0)
                return null;
            uint dead = 0;
            nuint length;
            char typed;
            const ushort display = 3;
            const uint noDeadKeys = 1;
            return UCKeyTranslate(CFDataGetBytePtr(data), code, display, 0, LMGetKbdType(), noDeadKeys, &dead, 1, &length, &typed) == 0 && length == 1 ? char.ToLowerInvariant(typed) : null;
        }
        finally
        {
            ObjC.Release(source);
        }
    }

    private const string Carbon = "/System/Library/Frameworks/Carbon.framework/Carbon", CoreFoundation = "/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation";
    [DllImport(Carbon)] private static extern nint TISCopyCurrentASCIICapableKeyboardLayoutInputSource();
    [DllImport(Carbon)] private static extern nint TISGetInputSourceProperty(nint source, nint property);
    [DllImport(Carbon)] private static extern byte LMGetKbdType();
    [DllImport(Carbon)] private static extern int UCKeyTranslate(nint layout, ushort code, ushort action, uint modifiers, uint keyboard, uint options, uint* dead, nuint room, nuint* length, char* text);
    [DllImport(CoreFoundation)] private static extern nint CFDataGetBytePtr(nint data);
}
