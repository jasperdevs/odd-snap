using Avalonia.Threading;
using OddSnap.Services;
using Tmds.DBus.Protocol;

namespace OddSnap.Platform.Linux;

/// <summary>
/// The shortcuts of KDE, the way its own programs use them: with the keys chosen in OddSnap, and also listed in the
/// settings of KDE. The portal would open those settings every time OddSnap starts.
/// </summary>
internal sealed class KdeShortcuts(DBusConnection bus)
{
    private const string Service = "org.kde.kglobalaccel", Type = "org.kde.KGlobalAccel", Path = "/kglobalaccel", Program = "oddsnap";

    public static bool IsHere => (Environment.GetEnvironmentVariable("XDG_CURRENT_DESKTOP") ?? "").Contains("KDE", StringComparison.OrdinalIgnoreCase);

    private readonly Dictionary<string, Action> _pressed = [];
    private bool _watches;

    /// <summary>Null when something else has these keys.</summary>
    public IDisposable? Add(uint modifiers, uint key, Action pressed, string name, string description)
    {
        if (ToKey(modifiers, key) is not { } keys || !Portal.Wait(() => Register(name, description, keys), TimeSpan.FromSeconds(3)))
            return null;
        _pressed[name] = pressed;
        return new Undo(() =>
        {
            _pressed.Remove(name);
            Portal.Wait(() => Unregister(name), TimeSpan.FromSeconds(1));
        });
    }

    private async Task<bool> Register(string name, string description, int keys)
    {
        string[] action = [Program, name, "OddSnap", description];
        await bus.CallMethodAsync(Compose("doRegister", "as", action));
        int[][] given = await bus.CallMethodAsync(Compose("setShortcutKeys", "asa(ai)u", action, keys), static (message, _) =>
        {
            var reader = message.GetBodyReader();
            var list = new List<int[]>();
            var end = reader.ReadArrayStart(DBusType.Struct);
            while (reader.HasNext(end))
            {
                reader.AlignStruct();
                list.Add(reader.ReadArrayOfInt32());
            }

            return list.ToArray();
        }, null);
        if (!given.Any(sequence => sequence.FirstOrDefault() == keys))
        {
            await Unregister(name);
            return false;
        }

        if (!_watches)
        {
            _watches = true;
            await bus.WatchSignalAsync(Service, "/component/" + Program, "org.kde.kglobalaccel.Component", "globalShortcutPressed", static (message, _) =>
            {
                var reader = message.GetBodyReader();
                reader.ReadString();
                return reader.ReadString();
            }, (Notification<string> id) => Dispatcher.UIThread.Post(() =>
            {
                if (id.HasValue && _pressed.TryGetValue(id.Value, out var pressed))
                    pressed();
            }), ObserverFlags.None, false);
        }

        return true;
    }

    private async Task<bool> Unregister(string name)
    {
        await bus.CallMethodAsync(Compose("unregister", "ss", [Program, name], isList: false));
        return true;
    }

    private MessageBuffer Compose(string method, string signature, string[] texts, int? keys = null, bool isList = true)
    {
        using var writer = bus.GetMessageWriter();
        writer.WriteMethodCallHeader(Service, Path, Type, method, signature);
        if (isList)
            writer.WriteArray(texts);
        else
            foreach (string text in texts)
                writer.WriteString(text);
        if (keys is { } value)
        {
            // Up to four keys after each other. We only have one.
            var list = writer.WriteArrayStart(DBusType.Struct);
            writer.WriteStructureStart();
            writer.WriteArray(new[] { value, 0, 0, 0 });
            writer.WriteArrayEnd(list);
            const uint isPresent = 2, notTheOldOne = 4;
            writer.WriteUInt32(isPresent | notTheOldOne);
        }

        return writer.CreateMessage();
    }

    /// <summary>As Qt numbers them. Null for keys that it has no number for.</summary>
    internal static int? ToKey(uint modifiers, uint key)
    {
        const int special = 0x01000000, keypad = 0x20000000;
        int? number = key switch
        {
            >= 'A' and <= 'Z' or >= '0' and <= '9' or 0x20 => (int)key,
            >= 0x60 and <= 0x69 => keypad | (int)('0' + key - 0x60),
            >= 0x70 and <= 0x87 => special | (int)(0x30 + key - 0x70),
            0x1B => special,
            0x09 => special | 0x01,
            0x08 => special | 0x03,
            0x0D => special | 0x04,
            0x2D => special | 0x06,
            0x2E => special | 0x07,
            0x13 => special | 0x08,
            0x2C => special | 0x09,
            0x24 => special | 0x10,
            0x23 => special | 0x11,
            >= 0x25 and <= 0x28 => special | (int)(0x12 + key - 0x25),
            0x21 => special | 0x16,
            0x22 => special | 0x17,
            0x91 => special | 0x26,
            0xBA => ';',
            0xBB => '=',
            0xBC => ',',
            0xBD => '-',
            0xBE => '.',
            0xBF => '/',
            0xC0 => '`',
            0xDB => '[',
            0xDC => '\\',
            0xDD => ']',
            0xDE => '\'',
            _ => null
        };
        return number | ((modifiers & 4) != 0 ? 0x02000000 : 0) | ((modifiers & 2) != 0 ? 0x04000000 : 0) | ((modifiers & 1) != 0 ? 0x08000000 : 0) | ((modifiers & 8) != 0 ? 0x10000000 : 0);
    }
}
