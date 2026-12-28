using System.Collections.Concurrent;
using System.Runtime.InteropServices;
using Avalonia.Threading;
using Microsoft.Win32.SafeHandles;
using OddSnap.Services;
using Tmds.DBus.Protocol;
using Message = Tmds.DBus.Protocol.Message;

namespace OddSnap.Platform.Linux;

/// <summary>
/// What a desktop offers every program in the same way, whichever one it is: its look, and on Wayland also pictures of
/// the screen and shortcuts, which the user is asked about there. See https://flatpak.github.io/xdg-desktop-portal.
/// </summary>
internal sealed class Portal
{
    private const string Service = "org.freedesktop.portal.Desktop", Root = "/org/freedesktop/portal/desktop", Prefix = "org.freedesktop.portal.", Id = "com.jasperdevs.oddsnap";

    private readonly DBusConnection _bus;
    private int _token;

    private Portal(DBusConnection bus) => _bus = bus;

    /// <summary>Null without a session bus, like in a bare window manager.</summary>
    public static Portal? Open() => Wait(async () =>
    {
        if (DBusAddress.Session is not { Length: > 0 } address)
            return null;
        var bus = new DBusConnection(address);
        await bus.ConnectAsync();
        var portal = new Portal(bus);
        try
        {
            // Otherwise the portal has to guess which program is asking.
            await portal.Call("org.freedesktop.host.portal.Registry", "Register", "sa{sv}", (ref MessageWriter writer) =>
            {
                writer.WriteString(Id);
                writer.WriteDictionary(new Dictionary<string, VariantValue>());
            });
        }
        catch (DBusExceptionBase)
        {
            // Older portals don't have it.
        }

        return portal;
    }, TimeSpan.FromSeconds(3));

    /// <summary>The bus answers on a thread of its own, so waiting for it never blocks what is being waited for.</summary>
    public static T? Wait<T>(Func<Task<T>> work, TimeSpan timeout)
    {
        try
        {
            var task = Task.Run(work);
            return task.Wait(timeout) ? task.Result : default;
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("linux.bus", (ex.InnerException ?? ex).Message);
            return default;
        }
    }

    /// <summary>For questions to the user, which can take a while. Our own windows go on in the meantime.</summary>
    private static T? WaitForUser<T>(Func<Task<T>> work, TimeSpan timeout)
    {
        if (!Dispatcher.UIThread.CheckAccess())
            return Wait(work, timeout);
        var task = Task.Run(work);
        // Most of the time it needs no answer and is quick.
        if (Task.WaitAny([task], TimeSpan.FromSeconds(0.3)) < 0)
        {
            var frame = new DispatcherFrame();
            Task.WhenAny(task, Task.Delay(timeout)).ContinueWith(_ => Dispatcher.UIThread.Post(() => frame.Continue = false), TaskScheduler.Default);
            Dispatcher.UIThread.PushFrame(frame);
        }

        return Wait(() => task, TimeSpan.FromSeconds(1));
    }

    private delegate void Write(ref MessageWriter writer);

    private MessageBuffer Compose(string service, string path, string type, string method, string? signature, Write? write)
    {
        var writer = _bus.GetMessageWriter();
        try
        {
            writer.WriteMethodCallHeader(service, path, type, method, signature);
            write?.Invoke(ref writer);
            return writer.CreateMessage();
        }
        finally
        {
            writer.Dispose();
        }
    }

    private Task Call(string type, string method, string? signature, Write? write) => _bus.CallMethodAsync(Compose(Service, Root, type, method, signature, write));

    // Look

    public VariantValue? ReadSetting(string group, string name) => Wait<VariantValue?>(async () =>
    {
        try
        {
            var value = await _bus.CallMethodAsync(Compose(Service, Root, Prefix + "Settings", "Read", "ss", (ref MessageWriter writer) =>
            {
                writer.WriteString(group);
                writer.WriteString(name);
            }), static (message, _) => message.GetBodyReader().ReadVariantValue(), null);
            // An old mistake that has to stay: it is in one more box than it should be.
            return value.Type == VariantValueType.Variant ? value.GetVariantValue() : value;
        }
        catch (DBusErrorReplyException)
        {
            return null; // it does not know this setting
        }
    }, TimeSpan.FromSeconds(1));

    public void WatchSettings(Action<string, string> changed) => Wait(async () => await _bus.WatchSignalAsync(Service, Root, Prefix + "Settings", "SettingChanged",
        static (message, _) =>
        {
            var reader = message.GetBodyReader();
            return (reader.ReadString(), reader.ReadString());
        },
        (Notification<(string Group, string Name)> setting) =>
        {
            if (setting.HasValue)
                changed(setting.Value.Group, setting.Value.Name);
        }, ObserverFlags.None, false), TimeSpan.FromSeconds(1));

    // Requests that the user may have to answer

    private async Task<Dictionary<string, VariantValue>?> Request(string type, string method, string signature, Write before, Dictionary<string, VariantValue> options, CancellationToken cancellation)
    {
        string token = "oddsnap" + Interlocked.Increment(ref _token);
        string path = $"{Root}/request/{_bus.UniqueName![1..].Replace('.', '_')}/{token}";
        options["handle_token"] = token;
        var answer = new TaskCompletionSource<(uint Code, Dictionary<string, VariantValue> Results)>(TaskCreationOptions.RunContinuationsAsynchronously);
        // Before asking, because the answer can be there right away.
        using var watching = await _bus.WatchSignalAsync(Service, path, Prefix + "Request", "Response", static (message, _) =>
        {
            var reader = message.GetBodyReader();
            return (reader.ReadUInt32(), reader.ReadDictionaryOfStringToVariantValue());
        }, (Notification<(uint, Dictionary<string, VariantValue>)> response) =>
        {
            if (response.HasValue)
                answer.TrySetResult(response.Value);
            else if (response.IsCompletion)
                answer.TrySetException(response.Exception);
        }, ObserverFlags.EmitOnReaderFailed | ObserverFlags.EmitOnConnectionClosed, false);
        await Call(Prefix + type, method, signature, (ref MessageWriter writer) =>
        {
            before(ref writer);
            writer.WriteDictionary(options);
        });
        var (code, results) = await answer.Task.WaitAsync(cancellation);
        return code == 0 ? results : null;
    }

    /// <summary>Whether the user was already asked about pictures of the screen, and said yes or no.</summary>
    public bool HasAnswerForScreenshots() => Wait(async () =>
    {
        const string store = "org.freedesktop.impl.portal.PermissionStore";
        try
        {
            return await _bus.CallMethodAsync(Compose(store, "/org/freedesktop/impl/portal/PermissionStore", store, "Lookup", "ss", static (ref MessageWriter writer) =>
            {
                writer.WriteString("screenshot");
                writer.WriteString("screenshot");
            }), static (message, _) =>
            {
                var reader = message.GetBodyReader();
                var end = reader.ReadDictionaryStart();
                while (reader.HasNext(end))
                {
                    string program = reader.ReadString();
                    if (reader.ReadArrayOfString() is ["yes" or "no", ..] && program == Id)
                        return true;
                }
                return false;
            }, null);
        }
        catch (DBusErrorReplyException)
        {
            return false; // nobody was asked yet
        }
    }, TimeSpan.FromSeconds(1));

    /// <summary>A picture of everything, as a file. Null when the user said no.</summary>
    public string? TakeScreenshot() => WaitForUser(async () =>
    {
        using var timeout = new CancellationTokenSource(TimeSpan.FromMinutes(1));
        var results = await Request("Screenshot", "Screenshot", "sa{sv}", (ref MessageWriter writer) => writer.WriteString(""), new() { ["interactive"] = false }, timeout.Token);
        return results is not null && results.TryGetValue("uri", out var uri) ? ToPath(uri.GetString()) : null;
    }, TimeSpan.FromMinutes(1));

    /// <summary>COSMIC writes four slashes, "file:////tmp/a.png", which <see cref="Uri"/> takes for a computer in the network.</summary>
    internal static string ToPath(string uri)
    {
        const string scheme = "file://";
        if (!uri.StartsWith(scheme, StringComparison.OrdinalIgnoreCase))
            return uri;
        int start = uri.IndexOf('/', scheme.Length); // after the name of the computer, which is mostly left out
        return start < 0 ? uri : "/" + Uri.UnescapeDataString(uri[start..]).TrimStart('/');
    }

    private async Task<string?> OpenSession(string type, Dictionary<string, VariantValue> options, CancellationToken cancellation)
    {
        options["session_handle_token"] = "oddsnap" + Interlocked.Increment(ref _token);
        var results = await Request(type, "CreateSession", "a{sv}", static (ref MessageWriter _) => { }, options, cancellation);
        if (results is null || !results.TryGetValue("session_handle", out var session))
            return null;
        return session.Type == VariantValueType.ObjectPath ? session.GetObjectPathAsString() : session.GetString();
    }

    private void CloseSession(string session) => _ = _bus.CallMethodAsync(Compose(Service, session, Prefix + "Session", "Close", null, null));

    /// <summary>One monitor of a <see cref="Screencast"/>. The desktop counts in its own units.</summary>
    public sealed record SharedMonitor(uint Node, Point Position, Size Size);

    public sealed record Screencast(SafeFileHandle Remote, IReadOnlyList<SharedMonitor> Monitors, bool HasPointer, Action Close);

    /// <summary>The cursor modes the ScreenCast portal offers (1 hidden, 2 embedded, 4 metadata).</summary>
    private async Task<uint?> CursorModes()
    {
        var value = await _bus.CallMethodAsync(Compose(Service, Root, "org.freedesktop.DBus.Properties", "Get", "ss", static (ref MessageWriter writer) =>
        {
            writer.WriteString(Prefix + "ScreenCast");
            writer.WriteString("AvailableCursorModes");
        }), static (message, _) => message.GetBodyReader().ReadVariantValue(), null);
        var inner = value.Type == VariantValueType.Variant ? value.GetVariantValue() : value;
        return inner.Type == VariantValueType.UInt32 ? inner.GetUInt32() : null;
    }

    /// <summary>
    /// Which cursor mode to ask for (1 hidden, 2 embedded, 4 metadata). Without a cursor wish it is always
    /// hidden, even if a portal offered only embedded. With one, the first offered preference wins.
    /// </summary>
    internal static uint ChooseCursorMode(bool pointer, uint? available)
    {
        if (!pointer)
            return 1u;
        if (available is not { } modes)
            return 2u;
        foreach (uint wanted in new uint[] { 2, 1, 4 })
            if ((modes & wanted) != 0)
                return wanted;
        return 1u; // advertises nothing usable here: hidden is the base mode every portal answers to
    }

    private uint? _cursorModes;
    private bool _cursorModesRead, _cursorModeWarned;
    private DateTime _cursorModesRetryAfter;

    /// <summary>
    /// The screen as a stream of PipeWire. The user chooses the monitors the first time, and <paramref name="permission"/>
    /// keeps that answer for the next one.
    /// </summary>
    public (Screencast Cast, string? Permission)? OpenScreencast(bool pointer, string? permission)
    {
        var opened = WaitForUser<(Screencast, string?)?>(async () =>
        {
            using var timeout = new CancellationTokenSource(TimeSpan.FromMinutes(2));
            if (!_cursorModesRead && DateTime.UtcNow >= _cursorModesRetryAfter)
            {
                try
                {
                    _cursorModes = await CursorModes().WaitAsync(TimeSpan.FromSeconds(5), timeout.Token);
                    _cursorModesRead = true;
                }
                catch (DBusErrorReplyException ex) when (ex.ErrorName is "org.freedesktop.DBus.Error.UnknownProperty" or "org.freedesktop.DBus.Error.UnknownInterface" or "org.freedesktop.DBus.Error.UnknownMethod")
                { _cursorModes = null; _cursorModesRead = true; } // definitively not there on this portal
                catch (Exception)
                {
                    _cursorModes = null; // not an answer: wait a while before paying for the question again
                    _cursorModesRetryAfter = DateTime.UtcNow.AddSeconds(30);
                }
            }
            if (await OpenSession("ScreenCast", [], timeout.Token) is not { } session)
                return null;
            uint cursorMode = ChooseCursorMode(pointer, _cursorModes);
            if (pointer && cursorMode != 2u && !_cursorModeWarned)
            {
                _cursorModeWarned = true;
                AppDiagnostics.LogWarning("linux.cursor", "The desktop portal does not offer the cursor embedded in a screencast. Pictures and recordings go on without it.");
            }
            var options = new Dictionary<string, VariantValue> { ["types"] = 1u, ["multiple"] = true, ["cursor_mode"] = cursorMode, ["persist_mode"] = 2u };
            if (permission is not null)
                options["restore_token"] = permission;
            if (await Request("ScreenCast", "SelectSources", "oa{sv}", (ref MessageWriter writer) => writer.WriteObjectPath(session), options, timeout.Token) is null
                || await Request("ScreenCast", "Start", "osa{sv}", (ref MessageWriter writer) =>
                {
                    writer.WriteObjectPath(session);
                    writer.WriteString("");
                }, [], timeout.Token) is not { } started || !started.TryGetValue("streams", out var streams) || streams.Count == 0)
            {
                CloseSession(session);
                return null;
            }

            var monitors = Enumerable.Range(0, streams.Count).Select(streams.GetItem).Select(stream =>
            {
                var about = stream.GetItem(1).GetDictionary<string, VariantValue>();
                (int, int) Pair(string name) => about.TryGetValue(name, out var value) ? (value.GetItem(0).GetInt32(), value.GetItem(1).GetInt32()) : (0, 0);
                var ((x, y), (width, height)) = (Pair("position"), Pair("size"));
                return new SharedMonitor(stream.GetItem(0).GetUInt32(), new Point(x, y), new Size(width, height));
            }).ToList();
            var remote = await _bus.CallMethodAsync(Compose(Service, Root, Prefix + "ScreenCast", "OpenPipeWireRemote", "oa{sv}", (ref MessageWriter writer) =>
            {
                writer.WriteObjectPath(session);
                writer.WriteDictionary(new Dictionary<string, VariantValue>());
            }), static (message, _) => message.GetBodyReader().ReadHandle<SafeFileHandle>()!, null);
            return (new Screencast(remote, monitors, cursorMode == 2u, () => CloseSession(session)),
                started.TryGetValue("restore_token", out var token) ? token.GetString() : null);
        }, TimeSpan.FromMinutes(2));
        return opened;
    }

    // Shortcuts

    public KdeShortcuts OpenKdeShortcuts() => new(_bus);
    public KdePictures OpenKdePictures() => new(_bus);

    private readonly ConcurrentDictionary<string, Action> _shortcuts = [];
    private string? _shortcutSession;
    private bool _watchesShortcuts;

    /// <summary>What we are called on the bus, for <see cref="ListenForShortcuts"/>.</summary>
    public const string Name = "com.jasperdevs.oddsnap", Place = "/com/jasperdevs/oddsnap";

    /// <summary>GNOME has it since version 48.</summary>
    public bool HasShortcuts => Wait<bool?>(async () =>
    {
        try
        {
            await _bus.CallMethodAsync(Compose(Service, Root, "org.freedesktop.DBus.Properties", "Get", "ss", (ref MessageWriter writer) =>
            {
                writer.WriteString(Prefix + "GlobalShortcuts");
                writer.WriteString("version");
            }));
            return true;
        }
        catch (DBusExceptionBase)
        {
            return false;
        }
    }, TimeSpan.FromSeconds(5)) == true;

    private sealed class Listener(ConcurrentDictionary<string, Action> shortcuts) : IPathMethodHandler
    {
        public string Path => Place;
        public bool HandlesChildPaths => false;

        public ValueTask HandleMethodAsync(MethodContext context)
        {
            if (context.Request.InterfaceAsString == Name && context.Request.MemberAsString == "Press" && context.Request.SignatureAsString == "s")
            {
                string id = context.Request.GetBodyReader().ReadString();
                using var answer = context.CreateReplyWriter(null);
                context.Reply(answer.CreateMessage());
                if (shortcuts.TryGetValue(id, out var pressed))
                    pressed();
            }

            return default;
        }
    }

    /// <summary>For desktops that can only run a command: they call us with the name of the shortcut.</summary>
    public bool ListenForShortcuts(IReadOnlyList<(string Id, string Description, string? Trigger, Action Pressed)> shortcuts) => Wait(async () =>
    {
        _shortcuts.Clear();
        foreach (var shortcut in shortcuts)
            _shortcuts[shortcut.Id] = shortcut.Pressed;
        if (_listens)
            return true;
        _listens = true;
        _bus.AddMethodHandler(new Listener(_shortcuts));
        return await _bus.TryRequestNameAsync(Name, RequestNameOptions.None);
    }, TimeSpan.FromSeconds(5));

    private bool _listens;

    /// <summary>
    /// Tells the desktop all shortcuts at once, because it shows the user a list of them. It decides which keys they get.
    /// </summary>
    public bool BindShortcuts(IReadOnlyList<(string Id, string Description, string? Trigger, Action Pressed)> shortcuts) => Wait(async () =>
    {
        using var timeout = new CancellationTokenSource(TimeSpan.FromMinutes(5));
        if (!_watchesShortcuts)
        {
            _watchesShortcuts = true;
            await _bus.WatchSignalAsync(Service, Root, Prefix + "GlobalShortcuts", "Activated", static (message, _) =>
            {
                var reader = message.GetBodyReader();
                reader.ReadObjectPathAsString();
                return reader.ReadString();
            }, (Notification<string> id) =>
            {
                if (id.HasValue && _shortcuts.TryGetValue(id.Value, out var pressed))
                    pressed();
            }, ObserverFlags.None, false);
        }

        _shortcuts.Clear();
        foreach (var shortcut in shortcuts)
            _shortcuts[shortcut.Id] = shortcut.Pressed;
        if (_shortcutSession is { } old)
            CloseSession(old);
        if (await OpenSession("GlobalShortcuts", [], timeout.Token) is not { } session)
            return false;
        _shortcutSession = session;
        return await Request("GlobalShortcuts", "BindShortcuts", "oa(sa{sv})sa{sv}", (ref MessageWriter writer) =>
        {
            writer.WriteObjectPath(session);
            var list = writer.WriteArrayStart(DBusType.Struct);
            foreach (var shortcut in shortcuts)
            {
                writer.WriteStructureStart();
                writer.WriteString(shortcut.Id);
                var about = new Dictionary<string, VariantValue> { ["description"] = shortcut.Description };
                if (shortcut.Trigger is not null)
                    about["preferred_trigger"] = shortcut.Trigger;
                writer.WriteDictionary(about);
            }

            writer.WriteArrayEnd(list);
            writer.WriteString("");
        }, [], timeout.Token) is not null;
    }, TimeSpan.FromMinutes(5));

    // Smaller things

    /// <summary>A message without a sound.</summary>
    public void Notify(string title, string text) => Wait(async () =>
    {
        await _bus.CallMethodAsync(Compose("org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "Notify", "susssasa{sv}i", (ref MessageWriter writer) =>
        {
            writer.WriteString("OddSnap");
            writer.WriteUInt32(0);
            writer.WriteString(Id);
            writer.WriteString(title);
            // It may contain markup there.
            writer.WriteString(System.Security.SecurityElement.Escape(text));
            writer.WriteArray(Array.Empty<string>());
            writer.WriteDictionary(new Dictionary<string, VariantValue> { ["suppress-sound"] = true, ["desktop-entry"] = "com.jasperdevs.oddsnap", ["transient"] = true });
            writer.WriteInt32(-1);
        }));
        return true;
    }, TimeSpan.FromSeconds(2));

    /// <summary>With the file selected. False when the file manager can't do that.</summary>
    public bool ShowInFolder(string path) => Wait(async () =>
    {
        await _bus.CallMethodAsync(Compose("org.freedesktop.FileManager1", "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1", "ShowItems", "ass", (ref MessageWriter writer) =>
        {
            writer.WriteArray(new[] { new Uri(Path.GetFullPath(path)).AbsoluteUri });
            writer.WriteString("");
        }));
        return true;
    }, TimeSpan.FromSeconds(5));

    /// <summary>The screen stays on until the result is disposed.</summary>
    public IDisposable? KeepAwake(string reason) => Wait<IDisposable?>(async () =>
    {
        var cookie = await _bus.CallMethodAsync(Compose("org.freedesktop.ScreenSaver", "/org/freedesktop/ScreenSaver", "org.freedesktop.ScreenSaver", "Inhibit", "ss", (ref MessageWriter writer) =>
        {
            writer.WriteString("OddSnap");
            writer.WriteString(reason);
        }), static (message, _) => message.GetBodyReader().ReadUInt32(), null);
        return new Undo(() => _ = _bus.CallMethodAsync(Compose("org.freedesktop.ScreenSaver", "/org/freedesktop/ScreenSaver", "org.freedesktop.ScreenSaver", "UnInhibit", "u", (ref MessageWriter writer) => writer.WriteUInt32(cookie))));
    }, TimeSpan.FromSeconds(2));

    // What programs say they consist of, for people who can't see them

    private DBusConnection? _accessibility;

    /// <summary>The parts of the window of this program around a point of the screen, the largest first.</summary>
    public IReadOnlyList<Rectangle> GetParts(int process, Point point) => Wait<IReadOnlyList<Rectangle>>(async () =>
    {
        const string accessible = "org.a11y.atspi.Accessible", component = "org.a11y.atspi.Component", registry = "org.a11y.atspi.Registry", root = "/org/a11y/atspi/accessible/root";
        if (_accessibility is null)
        {
            string address = await _bus.CallMethodAsync(Compose("org.a11y.Bus", "/org/a11y/bus", "org.a11y.Bus", "GetAddress", null, null), static (message, _) => message.GetBodyReader().ReadString(), null);
            var bus = new DBusConnection(address);
            await bus.ConnectAsync();
            _accessibility = bus;
        }

        var other = _accessibility;
        Task<T> Ask<T>(string service, string path, string type, string method, string? signature, Write? write, MessageValueReader<T> read)
        {
            var writer = other.GetMessageWriter();
            try
            {
                writer.WriteMethodCallHeader(service, path, type, method, signature);
                write?.Invoke(ref writer);
                return other.CallMethodAsync(writer.CreateMessage(), read, null);
            }
            finally
            {
                writer.Dispose();
            }
        }

        static (string, string) ReadPart(Message message, object? _)
        {
            var reader = message.GetBodyReader();
            reader.AlignStruct();
            return (reader.ReadString(), reader.ReadObjectPathAsString());
        }

        Task<List<(string Service, string Path)>> Children(string service, string path) => Ask(service, path, accessible, "GetChildren", null, null, static (message, _) =>
        {
            var reader = message.GetBodyReader();
            var children = new List<(string, string)>();
            var end = reader.ReadArrayStart(DBusType.Struct);
            while (reader.HasNext(end))
            {
                reader.AlignStruct();
                children.Add((reader.ReadString(), reader.ReadObjectPathAsString()));
            }

            return children;
        });

        Task<Rectangle> Area(string service, string path) => Ask(service, path, component, "GetExtents", "u", static (ref MessageWriter writer) => writer.WriteUInt32(0), static (message, _) =>
        {
            var reader = message.GetBodyReader();
            reader.AlignStruct();
            return new Rectangle(reader.ReadInt32(), reader.ReadInt32(), reader.ReadInt32(), reader.ReadInt32());
        });

        var parts = new List<Rectangle>();
        foreach (var program in await Children(registry, root))
        {
            uint owner = await Ask("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "GetConnectionUnixProcessID", "s", (ref MessageWriter writer) => writer.WriteString(program.Service), static (message, _) => message.GetBodyReader().ReadUInt32());
            if (owner != process)
                continue;
            foreach (var window in await Children(program.Service, program.Path))
            {
                if (!(await Area(window.Service, window.Path)).Contains(point))
                    continue;
                var current = window;
                for (int depth = 0; depth < 40; depth++)
                {
                    var next = await Ask(current.Service, current.Path, component, "GetAccessibleAtPoint", "iiu", (ref MessageWriter writer) =>
                    {
                        writer.WriteInt32(point.X);
                        writer.WriteInt32(point.Y);
                        writer.WriteUInt32(0);
                    }, new MessageValueReader<(string, string)>(ReadPart));
                    if (next.Item2.EndsWith("/null", StringComparison.Ordinal) || next == current)
                        break;
                    current = next;
                    if (await Area(current.Service, current.Path) is { Width: > 0, Height: > 0 } area && area.Contains(point))
                        parts.Add(area);
                }

                return parts;
            }
        }

        return parts;
    }, TimeSpan.FromMilliseconds(400)) ?? [];
}
