using System.Collections.Concurrent;
using System.IO;
using System.Runtime.InteropServices;
using Avalonia.Threading;
using OddSnap.Services;
using OddSnap.Toolkit;
using static OddSnap.Platform.Mac.ObjC;
using Monitor = OddSnap.Toolkit.Monitor;
using Screens = OddSnap.Toolkit.Screens;

namespace OddSnap.Platform.Mac;

internal sealed unsafe class MacDesktop : IDesktop
{
    private static double Factor => MacScreen.Factor;
    private static nint App => Send(Class("NSApplication", "AppKit"), "sharedApplication");
    private static nint Workspace => Send(Class("NSWorkspace", "AppKit"), "sharedWorkspace");

    /// <summary>Our own windows by the number that the system knows them by. The app itself knows them by their objects.</summary>
    private readonly ConcurrentDictionary<uint, nint> _own = [];

    public MacDesktop()
    {
        // The most of all screens, so that nothing is lost on any of them.
        Screens.PixelsPerPoint = () => Pool(() => Items(Send(Class("NSScreen", "AppKit"), "screens")).Select(screen => Number(screen, "backingScaleFactor")).Append(1).Max());
        Screens.RefreshRate = _ =>
        {
            var mode = CGDisplayCopyDisplayMode(CGMainDisplayID());
            double rate = mode == 0 ? 0 : CGDisplayModeGetRefreshRate(mode);
            Release(mode);
            return rate > 0 ? (int)Math.Round(rate) : 60;
        };
        System.Windows.HostApp.Platform = builder => Avalonia.AvaloniaNativePlatformExtensions.UseAvaloniaNative(builder).With(new Avalonia.MacOSPlatformOptions { ShowInDock = false });
        System.Windows.HostApp.Start();
        if (Avalonia.Application.Current?.PlatformSettings is { } settings)
            settings.ColorValuesChanged += (_, _) => LookChanged?.Invoke();
    }

    public string Name => "macOS";

    // Monitors and pointer

    public IReadOnlyList<Monitor> Monitors => Screens.All;
    private static Point ToPixels(PointD at) => new((int)Math.Round(at.X * Factor), (int)Math.Round(at.Y * Factor));

    public Point PointerPosition
    {
        get
        {
            var e = CGEventCreate(0);
            var at = CGEventGetLocation(e);
            Release(e);
            return ToPixels(at);
        }
    }

    public void MovePointer(Point position)
    {
        CGWarpMouseCursorPosition(new PointD(position.X / Factor, position.Y / Factor));
        CGAssociateMouseAndMouseCursorPosition(1); // or it stays where it is for a moment
    }

    public Bitmap? GetIcon(string icon, bool filled, float textSize) => MacIcons.Draw(icon, filled, textSize);
    public PointerPicture? GetPointer() => MacScreen.GetPointer(PointerPosition);

    // Pictures

    public bool CanCapture => CGPreflightScreenCaptureAccess() != 0;

    /// <summary>macOS only asks once. After that it is a switch in System Settings, so that is shown.</summary>
    public void AskToCapture() => Pool(() =>
    {
        var asked = Text("AskedForScreen");
        var kept = Send(Class("NSUserDefaults"), "standardUserDefaults");
        if (Send(kept, "objectForKey:", asked) != 0)
            Send(Workspace, "openURL:", Send(Class("NSURL"), "URLWithString:", Text("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")));
        Send(kept, "setObject:forKey:", asked, asked);
        CGRequestScreenCaptureAccess();
    });

    public Bitmap Capture(Rectangle area, bool pointer = false) => MacScreen.Capture(area);
    public Bitmap? CaptureWindow(nint window) => NumberOf(window) is var number && number != 0 ? MacScreen.CaptureWindow(number) : null;
    public IScreenStream OpenStream(Rectangle area, bool pointer) => MacScreen.OpenStream(area, pointer);

    // Windows

    /// <summary>What we were given is the object of one of our windows, or the number of any other.</summary>
    private uint NumberOf(nint window)
    {
        if (!IsOurs(window))
            return (uint)window;
        uint number = (uint)Send(window, "windowNumber");
        _own[number] = window;
        return number;
    }

    private static bool IsOurs(nint window) => (ulong)window > uint.MaxValue;

    public IReadOnlyList<DesktopWindow> GetWindows() => Pool(() =>
    {
        const uint onScreenOnly = 1, withoutDesktop = 16;
        var list = CGWindowListCopyWindowInfo(onScreenOnly | withoutDesktop, 0);
        var windows = new List<DesktopWindow>();
        foreach (var window in Items(list))
        {
            nint Get(string key) => Send(window, "objectForKey:", Text(key));
            nint layer = Send(Get("kCGWindowLayer"), "integerValue");
            // Not the menu bar with its symbols, the Dock, and what lies above everything.
            if (layer is < 0 or (>= 20 and <= 25) or >= 1000 || Number(Get("kCGWindowAlpha"), "doubleValue") == 0)
                continue;
            if (CGRectMakeWithDictionaryRepresentation(Get("kCGWindowBounds"), out var area) == 0)
                continue;
            uint number = (uint)Send(Get("kCGWindowNumber"), "integerValue");
            int process = (int)Send(Get("kCGWindowOwnerPID"), "integerValue");
            var bounds = Rectangle.FromLTRB((int)Math.Round(area.X * Factor), (int)Math.Round(area.Y * Factor), (int)Math.Round((area.X + area.Width) * Factor), (int)Math.Round((area.Y + area.Height) * Factor));
            nint handle = process == Environment.ProcessId && _own.TryGetValue(number, out var own) ? own : (nint)number;
            windows.Add(new DesktopWindow(handle, Text(Get("kCGWindowName")) ?? Text(Get("kCGWindowOwnerName")) ?? "", bounds, process));
        }

        Release(list);
        return windows;
    });

    public nint ActiveWindow
    {
        get
        {
            int process = Pool(() => (int)Send(Send(Workspace, "frontmostApplication"), "processIdentifier"));
            return GetWindows().FirstOrDefault(window => window.ProcessId == process)?.Handle ?? 0;
        }
    }

    public void Activate(nint window)
    {
        if (IsOurs(window))
        {
            Send(App, "activateIgnoringOtherApps:", true);
            Send(window, "makeKeyAndOrderFront:", 0);
            return;
        }

        if (GetWindows().FirstOrDefault(other => other.Handle == window) is not { } found)
            return;
        Pool(() =>
        {
            var program = Send(Class("NSRunningApplication", "AppKit"), "runningApplicationWithProcessIdentifier:", found.ProcessId);
            if (program != 0)
                Send(program, "activateWithOptions:", 0);
        });
    }

    public void SetClickThrough(nint window, bool on)
    {
        if (IsOurs(window))
            Send(window, "setIgnoresMouseEvents:", on);
    }

    public bool SetExcludedFromCapture(nint window, bool excluded)
    {
        if (!IsOurs(window))
            return false;
        Send(window, "setSharingType:", excluded ? 0 : 1);
        MacScreen.Exclude(NumberOf(window), excluded);
        return true;
    }

    public IDisposable? Flash(Rectangle area, Point[]? outline, bool isWindow, TimeSpan length, Func<TimeSpan, double> level)
    {
        MacFlash.Show(area, outline, isWindow, length, level);
        return null;
    }

    public void SetAboveEverything(nint window, Rectangle bounds)
    {
        if (!IsOurs(window))
            return;
        const nint aboveMenus = 102, onAllSpaces = 1, stationary = 1 << 4, notInCycle = 1 << 6, overFullScreen = 1 << 8;
        NumberOf(window);
        Send(window, "setLevel:", aboveMenus);
        Send(window, "setCollectionBehavior:", onAllSpaces | stationary | notInCycle | overFullScreen);
        Send(window, "setAnimationBehavior:", 2); // appears at once
    }

    public void SetBelow(nint window, nint other)
    {
        const nint below = -1;
        if (IsOurs(window) && NumberOf(other) is var number && number != 0)
            Send(window, "orderWindow:relativeTo:", below, (nint)number);
    }

    public GlassKind Glass => MacGlass.Kind;
    public bool HasControl(ControlKind kind) => kind != ControlKind.GlassButton || MacGlass.Kind == GlassKind.Liquid;
    public void SetControls(nint window, IReadOnlyList<SystemControl> controls, bool dark) => MacControls.Set(window, controls, dark);
    public void OpenList(ISystemControlOwner owner) => MacControls.Open(owner);
    public void SetGlass(nint window, IReadOnlyList<GlassArea> areas, bool dark) => MacGlass.Set(window, areas, dark);

    public double MenuWidth => MacMenu.Width;

    public bool? IsRightToLeft => MacMenu.IsRightToLeft;

    /// <summary>
    /// AppKit asks for this once, when it starts. It would go by the language of the Mac, but only if that is also one of the
    /// languages that the app bundle lists, and OddSnap can have another one.
    /// </summary>
    public void SetDirection(bool rightToLeft) => Pool(() =>
    {
        var kept = Send(Class("NSUserDefaults"), "standardUserDefaults");
        foreach (string key in (string[])["AppleTextDirection", "NSForceRightToLeftWritingDirection"])
            if (rightToLeft != Is(kept, "boolForKey:", Text(key)))
                Send(kept, "setBool:forKey:", rightToLeft ? 1 : 0, Text(key));
    });
    public void SetMenu(nint window, WindowMenu menu) => MacMenu.Set(window, menu);

    public void SetTallTitleBar(nint window) => Pool(() =>
    {
        // It is a toolbar with nothing in it that makes a title bar tall.
        const nint unified = 3;
        var toolbar = New(Class("NSToolbar", "AppKit"));
        Send(toolbar, "setShowsBaselineSeparator:", false);
        Send(window, "setToolbar:", toolbar);
        Send(window, "setToolbarStyle:", unified);
        Release(toolbar);
    });

    public void AddShadow(nint window) => Pool(() =>
    {
        if (IsOurs(window))
            Send(window, "setHasShadow:", true);
    });

    public void SetOwner(nint window, nint owner)
    {
        const nint inFront = 1;
        if (IsOurs(window) && IsOurs(owner) && Send(window, "isVisible") != 0 && Send(window, "parentWindow") != owner)
            Send(owner, "addChildWindow:ordered:", window, inFront);
    }

    public IReadOnlyList<Rectangle> GetWindowParts(nint window, Point point)
    {
        if (AXIsProcessTrusted() == 0)
            return [];
        return Pool<IReadOnlyList<Rectangle>>(() =>
        {
            var parts = new List<Rectangle>();
            if (GetWindows().FirstOrDefault(other => other.Handle == window) is not { ProcessId: > 0 } found)
                return parts;
            var program = AXUIElementCreateApplication(found.ProcessId);
            AXUIElementSetMessagingTimeout(program, 0.3f);
            if (AXUIElementCopyElementAtPosition(program, (float)(point.X / Factor), (float)(point.Y / Factor), out var element) == 0)
                for (int depth = 0; element != 0 && depth < 40; depth++)
                {
                    if (AreaOf(element) is { Width: > 0, Height: > 0 } area)
                        parts.Insert(0, area);
                    AXUIElementCopyAttributeValue(element, Text("AXParent"), out var parent);
                    Release(element);
                    element = parent;
                }

            Release(program);
            return parts;
        });
    }

    private static Rectangle AreaOf(nint element)
    {
        const int point = 1, size = 2;
        PointD at = default;
        SizeD extent = default;
        if (AXUIElementCopyAttributeValue(element, Text("AXPosition"), out var position) != 0 || AXUIElementCopyAttributeValue(element, Text("AXSize"), out var measure) != 0)
            return default;
        AXValueGetValue(position, point, &at);
        AXValueGetValue(measure, size, &extent);
        Release(position);
        Release(measure);
        return Rectangle.Round(new RectangleF((float)(at.X * Factor), (float)(at.Y * Factor), (float)(extent.Width * Factor), (float)(extent.Height * Factor)));
    }

    // Keys and mouse

    private readonly ConcurrentDictionary<uint, Action> _hotkeys = [];
    private static MacDesktop? _listening;
    private uint _lastHotkey;

    [StructLayout(LayoutKind.Sequential)]
    private record struct HotkeyId(uint Signature, uint Id);

    [StructLayout(LayoutKind.Sequential)]
    private record struct EventType(uint Class, uint Kind);

    public IDisposable? RegisterHotkey(uint modifiers, uint key, Action pressed, string? name = null)
    {
        if (MacKeys.ToCode(key) is not { } code)
            return null;
        return Dispatcher.UIThread.CheckAccess() ? Register() : Dispatcher.UIThread.Invoke(Register);

        IDisposable? Register()
        {
            const uint keyboard = 0x6B657962, hotkeyPressed = 5, ours = 0x4F446453;
            if (_listening is null)
            {
                _listening = this;
                var type = new EventType(keyboard, hotkeyPressed);
                InstallEventHandler(GetApplicationEventTarget(), &OnHotkey, 1, &type, 0, 0);
            }

            // What is Ctrl on Windows is Command here, and what is the Windows key is Control.
            uint held = ((modifiers & 1) != 0 ? 0x800u : 0) | ((modifiers & 2) != 0 ? 0x100u : 0) | ((modifiers & 4) != 0 ? 0x200u : 0) | ((modifiers & 8) != 0 ? 0x1000u : 0);
            uint id = ++_lastHotkey;
            if (RegisterEventHotKey(code, held, new HotkeyId(ours, id), GetApplicationEventTarget(), 0, out var hotkey) != 0)
                return null;
            _hotkeys[id] = pressed;
            return new Undo(() =>
            {
                _hotkeys.TryRemove(id, out _);
                if (Dispatcher.UIThread.CheckAccess())
                    UnregisterEventHotKey(hotkey);
                else
                    Dispatcher.UIThread.Post(() => UnregisterEventHotKey(hotkey));
            });
        }
    }

    [UnmanagedCallersOnly]
    private static int OnHotkey(nint next, nint e, nint data)
    {
        const uint directObject = 0x2D2D2D2D, hotkeyType = 0x686B6964;
        HotkeyId id;
        if (GetEventParameter(e, directObject, hotkeyType, 0, (nuint)sizeof(HotkeyId), 0, &id) == 0 && _listening!._hotkeys.TryGetValue(id.Id, out var pressed))
            try
            {
                pressed();
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogError("mac.hotkey", ex);
            }

        return 0;
    }

    public IDisposable? WatchInput(Action<Point, MouseButtons, bool> mouse, Action<uint, uint, string?> key)
    {
        // Clicks may always be watched. For keys the user has to allow it, and is asked about it here.
        CGRequestListenEventAccess();
        const ulong events = 1 << 1 | 1 << 2 | 1 << 3 | 1 << 4 | 1 << 10;
        var monitor = Dispatcher.UIThread.Invoke(() => Retain(Send(Class("NSEvent", "AppKit"), "addGlobalMonitorForEventsMatchingMask:handler:", (nint)events, Block((e, _) =>
        {
            nint type = Send(e, "type");
            if (type != 10)
            {
                mouse(PointerPosition, type is 1 or 2 ? MouseButtons.Left : MouseButtons.Right, type is 1 or 3);
                return;
            }

            nuint held = (nuint)Send(e, "modifierFlags");
            uint modifiers = ((held & 1 << 19) != 0 ? 1u : 0) | ((held & 1 << 20) != 0 ? 2u : 0) | ((held & 1 << 17) != 0 ? 4u : 0) | ((held & 1 << 18) != 0 ? 8u : 0);
            string? text = Text(Send(e, "characters"));
            // Keys that type nothing have signs of their own there.
            key(modifiers, MacKeys.ToKey((ushort)Send(e, "keyCode")), text is [> ' ' and not (>= '\uF700' and <= '\uF8FF') and not '\x7F', ..] ? text : null);
        }, once: false))));
        return monitor == 0 ? null : new Undo(() => Dispatcher.UIThread.Post(() =>
        {
            Send(Class("NSEvent"), "removeMonitor:", monitor);
            Release(monitor);
        }));
    }

    public bool IsKeyDown(uint key)
    {
        const int anyDevice = 0;
        if (key is 1 or 2 or 4)
            return CGEventSourceButtonState(anyDevice, key == 1 ? 0u : key == 2 ? 1u : 2u) != 0;
        bool Down(ushort code) => CGEventSourceKeyState(anyDevice, code) != 0;
        return key switch { 0x10 => Down(56) || Down(60), 0x11 => Down(55) || Down(54), 0x12 => Down(58) || Down(61), 0x5B or 0x5C => Down(59) || Down(62), _ => MacKeys.ToCode(key) is { } code && Down(code) };
    }

    public bool CanScrollWheel => true;

    private bool _askedToScroll;

    public void ScrollWheel(int amount, bool sideways = false)
    {
        // A notch moves most programs on Windows by 100 pixels. macOS asks the first time, and ignores it until it is allowed.
        const uint pixels = 0;
        if (CGPreflightPostEventAccess() == 0)
        {
            if (!_askedToScroll)
                CGRequestPostEventAccess();
            _askedToScroll = true;
            return;
        }

        int moved = (int)Math.Round(amount * 100 / 120.0);
        var e = CGEventCreateScrollWheelEvent2(0, pixels, 2, sideways ? 0 : moved, sideways ? moved : 0, 0);
        CGEventPost(0, e);
        Release(e);
    }

    // Everything else

    public IDisposable KeepAwake(string reason) => Pool(() =>
    {
        const uint on = 255;
        IOPMAssertionCreateWithName(Text("PreventUserIdleDisplaySleep"), on, Text(reason), out uint assertion);
        return new Undo(() => IOPMAssertionRelease(assertion));
    });

    public void ShowInFolder(string path) => Pool(() =>
    {
        var files = Send(Class("NSArray", "Foundation"), "arrayWithObject:", ObjC.File(path));
        Send(Send(Class("NSWorkspace", "AppKit"), "sharedWorkspace"), "activateFileViewerSelectingURLs:", files);
    });

    public void MoveToTrash(string path) => Pool(() =>
    {
        nint error = 0;
        if (!Is(Send(Class("NSFileManager", "Foundation"), "defaultManager"), "trashItemAtURL:resultingItemURL:error:", ObjC.File(path), 0, (nint)(&error)))
            throw new IOException(Problem(error));
    });

    public void Notify(string title, string text) => Pool(() =>
    {
        // Only a program in a bundle has notifications.
        if (Send(Send(Class("NSBundle", "Foundation"), "mainBundle"), "bundleIdentifier") == 0)
            return;
        var center = Send(Class("UNUserNotificationCenter", "UserNotifications"), "currentNotificationCenter");
        const nint alerts = 1 << 2;
        Send(center, "requestAuthorizationWithOptions:completionHandler:", alerts, Block((allowed, _) => Pool(() =>
        {
            if ((byte)allowed == 0)
                return;
            var content = New(Class("UNMutableNotificationContent"));
            Send(content, "setTitle:", Text(title));
            Send(content, "setBody:", Text(text));
            var request = Send(Class("UNNotificationRequest"), "requestWithIdentifier:content:trigger:", Text(Guid.NewGuid().ToString()), content, 0);
            Send(center, "addNotificationRequest:withCompletionHandler:", request, 0);
            Release(content);
        })));
    });

    /// <summary>The same number as in Activity Monitor.</summary>
    public long MemoryInUse
    {
        get
        {
            // The last two are what is in memory now, and what of it is only there for this program.
            var usage = stackalloc ulong[16];
            return proc_pid_rusage(Environment.ProcessId, 0, usage) == 0 ? (long)usage[9] : Environment.WorkingSet;
        }
    }

    public void GiveBackMemory() => malloc_zone_pressure_relief(0, 0);

    [DllImport("/usr/lib/libSystem.B.dylib")] private static extern int proc_pid_rusage(int process, int version, ulong* usage);
    [DllImport("/usr/lib/libSystem.B.dylib")] private static extern nuint malloc_zone_pressure_relief(nint zone, nuint goal);

    private static string? WallpaperFile
    {
        get
        {
            var screen = Send(Class("NSScreen", "AppKit"), "mainScreen");
            var url = screen == 0 ? 0 : Send(Workspace, "desktopImageURLForScreen:", screen);
            return url == 0 ? null : Text(Send(url, "path"));
        }
    }

    public bool CanReadWallpaper => Pool(() => WallpaperFile is { } path && (path.StartsWith("/System/", StringComparison.Ordinal) || path.StartsWith("/Library/", StringComparison.Ordinal)));

    public string? WallpaperPath => Pool(() =>
    {
        string? path = WallpaperFile;
        if (path is null || !System.IO.File.Exists(path))
            return null;
        if (Path.GetExtension(path).ToLowerInvariant() is not (".heic" or ".madesktop" or ".tiff" or ".tif"))
            return path;
        // Those come with macOS, and only macOS can read them.
        string copy = Path.Combine(Path.GetTempPath(), $"oddsnap-wallpaper-{(uint)string.GetHashCode(path + System.IO.File.GetLastWriteTimeUtc(path).Ticks, StringComparison.Ordinal)}.jpg");
        if (System.IO.File.Exists(copy))
            return copy;
        using var process = System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo("/usr/bin/sips", ["-s", "format", "jpeg", path, "--out", copy]) { RedirectStandardOutput = true, RedirectStandardError = true });
        return process is not null && process.WaitForExit(5000) && process.ExitCode == 0 && System.IO.File.Exists(copy) ? copy : null;
    });

    // Look

    public bool ReducesMotion => Is(Workspace, "accessibilityDisplayShouldReduceMotion");
    public bool IsDark => Pool(() => Text(Send(Send(Class("NSUserDefaults", "Foundation"), "standardUserDefaults"), "stringForKey:", Text("AppleInterfaceStyle"))) == "Dark");

    public Color? Accent => Pool<Color?>(() =>
    {
        var color = Send(Send(Class("NSColor", "AppKit"), "controlAccentColor"), "colorUsingColorSpace:", Send(Class("NSColorSpace", "AppKit"), "sRGBColorSpace"));
        if (color == 0)
            return null;
        int Part(string name) => (int)Math.Round(Math.Clamp(Number(color, name), 0, 1) * 255);
        return Color.FromArgb(Part("redComponent"), Part("greenComponent"), Part("blueComponent"));
    });

    public event Action? LookChanged;

    private const string Quartz = "/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices", Carbon = "/System/Library/Frameworks/Carbon.framework/Carbon", Power = "/System/Library/Frameworks/IOKit.framework/IOKit";
    [DllImport(Quartz)] private static extern uint CGMainDisplayID();
    [DllImport(Quartz)] private static extern nint CGDisplayCopyDisplayMode(uint display);
    [DllImport(Quartz)] private static extern double CGDisplayModeGetRefreshRate(nint mode);
    [DllImport(Quartz)] private static extern nint CGEventCreate(nint source);
    [DllImport(Quartz)] private static extern PointD CGEventGetLocation(nint e);
    [DllImport(Quartz)] private static extern int CGWarpMouseCursorPosition(PointD position);
    [DllImport(Quartz)] private static extern int CGAssociateMouseAndMouseCursorPosition(int connected);
    [DllImport(Quartz)] private static extern byte CGPreflightScreenCaptureAccess();
    [DllImport(Quartz)] private static extern byte CGRequestScreenCaptureAccess();
    [DllImport(Quartz)] private static extern byte CGRequestListenEventAccess();
    [DllImport(Quartz)] private static extern nint CGWindowListCopyWindowInfo(uint option, uint window);
    [DllImport(Quartz)] private static extern byte CGRectMakeWithDictionaryRepresentation(nint dictionary, out Area area);
    [DllImport(Quartz)] private static extern byte CGEventSourceKeyState(int source, ushort key);
    [DllImport(Quartz)] private static extern byte CGEventSourceButtonState(int source, uint button);
    [DllImport(Quartz)] private static extern nint CGEventCreateScrollWheelEvent2(nint source, uint units, uint wheels, int first, int second, int third);
    [DllImport(Quartz)] private static extern void CGEventPost(uint where, nint e);
    [DllImport(Quartz)] private static extern byte CGPreflightPostEventAccess();
    [DllImport(Quartz)] private static extern byte CGRequestPostEventAccess();
    [DllImport(Quartz)] private static extern byte AXIsProcessTrusted();
    [DllImport(Quartz)] private static extern nint AXUIElementCreateApplication(int process);
    [DllImport(Quartz)] private static extern int AXUIElementSetMessagingTimeout(nint element, float seconds);
    [DllImport(Quartz)] private static extern int AXUIElementCopyElementAtPosition(nint program, float x, float y, out nint element);
    [DllImport(Quartz)] private static extern int AXUIElementCopyAttributeValue(nint element, nint attribute, out nint value);
    [DllImport(Quartz)] private static extern byte AXValueGetValue(nint value, int type, void* result);
    [DllImport(Carbon)] private static extern nint GetApplicationEventTarget();
    [DllImport(Carbon)] private static extern int InstallEventHandler(nint target, delegate* unmanaged<nint, nint, nint, int> handler, nuint count, EventType* types, nint data, nint reference);
    [DllImport(Carbon)] private static extern int GetEventParameter(nint e, uint name, uint type, nint actualType, nuint size, nint actualSize, void* data);
    [DllImport(Carbon)] private static extern int RegisterEventHotKey(uint code, uint modifiers, HotkeyId id, nint target, uint options, out nint hotkey);
    [DllImport(Carbon)] private static extern int UnregisterEventHotKey(nint hotkey);
    [DllImport(Power)] private static extern int IOPMAssertionCreateWithName(nint type, uint level, nint reason, out uint assertion);
    [DllImport(Power)] private static extern int IOPMAssertionRelease(uint assertion);
}

/// <summary>The share menu of macOS, at the button that was clicked.</summary>
internal static class ShareMenu
{
    public static void Show(string path) => Pool(() =>
    {
        // The previews don't take the keyboard, so the window is the one below the mouse.
        nint app = Send(Class("NSApplication", "AppKit"), "sharedApplication"), windows = Class("NSWindow", "AppKit");
        var mouse = Place(Class("NSEvent", "AppKit"), "mouseLocation");
        var window = Items(Send(app, "windows")).FirstOrDefault(one => Is(one, "isVisible") && Bounds(one, "frame") is var frame && mouse.X >= frame.X && mouse.Y >= frame.Y && mouse.X < frame.X + frame.Width && mouse.Y < frame.Y + frame.Height);
        if (window == 0)
            window = Send(app, "keyWindow");
        if (window == 0 || windows == 0)
            throw new InvalidOperationException("There is no window to open the share menu from.");
        var view = Send(window, "contentView");
        var at = Place(window, "mouseLocationOutsideOfEventStream");
        double y = Is(view, "isFlipped") ? Bounds(view, "bounds").Height - at.Y : at.Y;
        var picker = Send(Send(Class("NSSharingServicePicker", "AppKit"), "alloc"), "initWithItems:", List(ObjC.File(path)));
        const nint below = 1;
        Send(picker, "showRelativeToRect:ofView:preferredEdge:", new Area(at.X, y, 1, 1), view, below);
        Send(picker, "autorelease");
    });
}
