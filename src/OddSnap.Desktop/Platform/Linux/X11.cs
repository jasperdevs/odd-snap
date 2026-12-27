using System.Runtime.InteropServices;
using System.Text;

namespace OddSnap.Platform.Linux;

/// <summary>A connection to the X server, for everything Avalonia does not do. Use it only inside of <see cref="Use{T}"/>.</summary>
internal sealed unsafe class X11 : IDisposable
{
    private readonly object _gate = new();
    private readonly Dictionary<string, nint> _atoms = [];

    public nint Display { get; }
    public nint Root { get; }

    private X11(nint display)
    {
        Display = display;
        Root = XDefaultRootWindow(display);
    }

    public static X11? Open()
    {
        try
        {
            var display = XOpenDisplay(null);
            return display == 0 ? null : new X11(display);
        }
        catch (DllNotFoundException)
        {
            return null;
        }
    }

    /// <summary>Only one thread at a time. Windows of others can close at any moment, so errors only mean that something is not there.</summary>
    public T Use<T>(Func<T> work) => Use(work, out _);

    public T Use<T>(Func<T> work, out bool failed)
    {
        // The handler is there once for the whole program.
        lock (Errors)
            lock (_gate)
            {
                _failed = false;
                var before = XSetErrorHandler(&OnError);
                try
                {
                    var result = work();
                    XSync(Display, 0);
                    failed = _failed;
                    return result;
                }
                finally
                {
                    XSetErrorHandler(before);
                }
            }
    }

    public void Use(Action work) => Use(() => { work(); return true; });

    private static readonly object Errors = new();
    private static volatile bool _failed;

    [UnmanagedCallersOnly]
    private static int OnError(nint display, nint error)
    {
        _failed = true;
        return 0;
    }

    public nint Atom(string name)
    {
        if (!_atoms.TryGetValue(name, out var atom))
            _atoms[name] = atom = XInternAtom(Display, name, 0);
        return atom;
    }

    public bool Exists(nint window)
    {
        if (XQueryTree(Display, window, out _, out _, out var children, out _) == 0)
            return false;
        if (children != 0)
            XFree(children);
        return true;
    }

    /// <summary>The numbers in a property of a window. Those of 32 bits come as longs.</summary>
    public long[] GetNumbers(nint window, string property)
    {
        if (XGetWindowProperty(Display, window, Atom(property), 0, 65536, 0, 0, out _, out int format, out var count, out _, out var data) != 0 || data == 0)
            return [];
        try
        {
            if (format != 32)
                return [];
            var values = new long[(int)count];
            Marshal.Copy(data, values, 0, values.Length);
            return values;
        }
        finally
        {
            XFree(data);
        }
    }

    public string? GetText(nint window, string property)
    {
        if (XGetWindowProperty(Display, window, Atom(property), 0, 65536, 0, 0, out _, out int format, out var count, out _, out var data) != 0 || data == 0)
            return null;
        try
        {
            return format == 8 ? Encoding.UTF8.GetString((byte*)data, (int)count) : null;
        }
        finally
        {
            XFree(data);
        }
    }

    public void SetNumbers(nint window, string property, string type, params long[] values)
    {
        fixed (long* data = values)
            XChangeProperty(Display, window, Atom(property), Atom(type), 32, 0, (nint)data, values.Length);
    }

    public void Delete(nint window, string property) => XDeleteProperty(Display, window, Atom(property));

    /// <summary>Asks the window manager for something.</summary>
    public void Send(nint window, string message, params long[] data)
    {
        var e = new XEvent();
        e.Client.Type = ClientMessage;
        e.Client.Window = window;
        e.Client.Message = Atom(message);
        e.Client.Format = 32;
        for (int i = 0; i < data.Length; i++)
            e.Client.Data[i] = data[i];
        const nint substructure = 0x180000;
        XSendEvent(Display, Root, 0, substructure, ref e);
    }

    public Rectangle? GetBounds(nint window)
    {
        if (XGetGeometry(Display, window, out _, out _, out _, out uint width, out uint height, out _, out _) == 0 || XTranslateCoordinates(Display, window, Root, 0, 0, out int x, out int y, out _) == 0)
            return null;
        return new Rectangle(x, y, (int)width, (int)height);
    }

    public byte KeyCode(uint key) => KeySymbols.For(key) is var symbol && symbol != 0 ? XKeysymToKeycode(Display, symbol) : (byte)0;

    public void Dispose()
    {
        lock (_gate)
            XCloseDisplay(Display);
    }

    // Structures

    public const int KeyPress = 2, KeyRelease = 3, ClientMessage = 33, GenericEvent = 35;

    [StructLayout(LayoutKind.Explicit, Size = 136)]
    public struct WindowAttributes
    {
        /// <summary>2 when the window is on the screen.</summary>
        [FieldOffset(92)] public int MapState;
    }

    /// <summary>What a new window is like.</summary>
    [StructLayout(LayoutKind.Explicit, Size = 112)]
    public struct NewWindow
    {
        [FieldOffset(8)] public nuint Background;
        [FieldOffset(24)] public nuint Border;
        [FieldOffset(88)] public int IsFree;
        [FieldOffset(96)] public nint Colors;
    }

    [StructLayout(LayoutKind.Explicit, Size = 64)]
    public struct VisualInfo
    {
        [FieldOffset(0)] public nint Visual;
    }

    [StructLayout(LayoutKind.Explicit, Size = 192)]
    public struct XEvent
    {
        [FieldOffset(0)] public int Type;
        [FieldOffset(0)] public KeyEvent Key;
        [FieldOffset(0)] public ClientEvent Client;
        [FieldOffset(0)] public GenericCookie Cookie;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct KeyEvent
    {
        public int Type;
        public nuint Serial;
        public int SendEvent;
        public nint Display, Window, Root, Subwindow, Time;
        public int X, Y, RootX, RootY;
        public uint State, KeyCode;
        public int SameScreen;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct ClientEvent
    {
        public int Type;
        public nuint Serial;
        public int SendEvent;
        public nint Display, Window, Message;
        public int Format;
        public fixed long Data[5];
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct GenericCookie
    {
        public int Type;
        public nuint Serial;
        public int SendEvent;
        public nint Display;
        public int Extension, EventType;
        public uint Cookie;
        public nint Data;
    }

    /// <summary>XIRawEvent: a key or button in any program.</summary>
    [StructLayout(LayoutKind.Sequential)]
    public struct RawInput
    {
        public int Type;
        public nuint Serial;
        public int SendEvent;
        public nint Display;
        public int Extension, EventType;
        public nint Time;
        public int Device, Source, Detail, Flags;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct EventMask
    {
        public int Device, Length;
        public nint Mask;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct Image
    {
        public int Width, Height, XOffset, Format;
        public nint Data;
        public int ByteOrder, BitmapUnit, BitmapBitOrder, BitmapPad, Depth, BytesPerLine, BitsPerPixel;
        public nuint RedMask, GreenMask, BlueMask;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct SharedMemory
    {
        public nuint Segment;
        public int Id;
        public nint Address;
        public int ReadOnly;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct MonitorInfo
    {
        public nint Name;
        public int Primary, Automatic, Outputs, X, Y, Width, Height, WidthMm, HeightMm;
        public nint OutputIds;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct CursorImage
    {
        public short X, Y;
        public ushort Width, Height, HotX, HotY;
        public nuint Serial;
        public nuint* Pixels;
        public nint Atom, Name;
    }

    // Functions

    private const string Lib = "libX11.so.6", Fixes = "libXfixes.so.3", Randr = "libXrandr.so.2", Ext = "libXext.so.6", Test = "libXtst.so.6", Input = "libXi.so.6", Composite = "libXcomposite.so.1", Pointers = "libXcursor.so.1";

    [DllImport(Lib)] private static extern nint XOpenDisplay(string? name);
    [DllImport(Lib)] private static extern int XCloseDisplay(nint display);
    [DllImport(Lib)] private static extern nint XDefaultRootWindow(nint display);
    [DllImport(Lib)] private static extern delegate* unmanaged<nint, nint, int> XSetErrorHandler(delegate* unmanaged<nint, nint, int> handler);
    [DllImport(Lib)] private static extern nint XInternAtom(nint display, string name, int onlyIfExists);
    [DllImport(Lib)] private static extern int XGetWindowProperty(nint display, nint window, nint property, nint offset, nint length, int delete, nint type, out nint actualType, out int format, out nuint count, out nuint left, out nint data);
    [DllImport(Lib)] private static extern int XChangeProperty(nint display, nint window, nint property, nint type, int format, int mode, nint data, int count);
    [DllImport(Lib)] private static extern int XSendEvent(nint display, nint window, int propagate, nint mask, ref XEvent e);
    [DllImport(Lib)] public static extern nint XGetSelectionOwner(nint display, nint selection);
    [DllImport(Lib)] public static extern int XFree(nint data);
    [DllImport(Lib)] public static extern int XSync(nint display, int discard);
    [DllImport(Lib)] public static extern int XRaiseWindow(nint display, nint window);
    [DllImport(Lib)] public static extern int XDeleteProperty(nint display, nint window, nint property);
    [DllImport(Lib)] public static extern int XMapWindow(nint display, nint window);
    [DllImport(Lib)] public static extern int XUnmapWindow(nint display, nint window);
    [DllImport(Lib)] public static extern int XGetWindowAttributes(nint display, nint window, out WindowAttributes attributes);
    [DllImport(Lib)] public static extern int XChangeWindowAttributes(nint display, nint window, nuint which, int[] attributes);
    [DllImport(Lib)] public static extern int XDefaultScreen(nint display);
    [DllImport(Lib)] public static extern int XMatchVisualInfo(nint display, int screen, int depth, int kind, out VisualInfo visual);
    [DllImport(Lib)] public static extern nint XCreateColormap(nint display, nint window, nint visual, int allocate);
    [DllImport(Lib)] public static extern nint XCreateWindow(nint display, nint parent, int x, int y, uint width, uint height, uint border, int depth, uint kind, nint visual, nuint which, NewWindow* attributes);
    [DllImport(Lib)] public static extern int XSetWindowBackground(nint display, nint window, nuint color);
    [DllImport(Lib)] public static extern int XClearWindow(nint display, nint window);
    [DllImport(Lib)] public static extern nint XPolygonRegion(short* points, int count, int rule);
    [DllImport(Lib)] public static extern int XDestroyRegion(nint region);
    [DllImport(Ext)] public static extern void XShapeCombineRegion(nint display, nint window, int kind, int x, int y, nint region, int operation);
    [DllImport(Lib)] public static extern int XFlush(nint display);
    [DllImport(Lib)] public static extern int XPending(nint display);
    [DllImport(Lib)] public static extern int XNextEvent(nint display, out XEvent e);
    [DllImport(Lib)] public static extern int XConnectionNumber(nint display);
    [DllImport(Lib)] public static extern int XGetGeometry(nint display, nint window, out nint root, out int x, out int y, out uint width, out uint height, out uint border, out uint depth);
    [DllImport(Lib)] public static extern int XTranslateCoordinates(nint display, nint from, nint to, int x, int y, out int toX, out int toY, out nint child);
    [DllImport(Lib)] public static extern int XQueryTree(nint display, nint window, out nint root, out nint parent, out nint children, out uint count);
    [DllImport(Lib)] public static extern int XQueryPointer(nint display, nint window, out nint root, out nint child, out int rootX, out int rootY, out int x, out int y, out uint mask);
    [DllImport(Lib)] public static extern int XWarpPointer(nint display, nint from, nint to, int fromX, int fromY, uint width, uint height, int x, int y);
    [DllImport(Lib)] public static extern int XQueryKeymap(nint display, byte* keys);
    [DllImport(Lib)] public static extern byte XKeysymToKeycode(nint display, nint symbol);
    [DllImport(Lib)] public static extern nint XkbKeycodeToKeysym(nint display, byte code, int group, int level);
    [DllImport(Lib)] public static extern int XGrabKey(nint display, int code, uint modifiers, nint window, int ownerEvents, int pointerMode, int keyboardMode);
    [DllImport(Lib)] public static extern int XUngrabKey(nint display, int code, uint modifiers, nint window);
    [DllImport(Lib)] public static extern Image* XGetImage(nint display, nint drawable, int x, int y, uint width, uint height, nuint planes, int format);
    [DllImport(Lib)] public static extern int XDestroyImage(Image* image);
    [DllImport(Lib)] public static extern int XFreePixmap(nint display, nint pixmap);
    [DllImport(Lib)] public static extern nint XDefaultVisual(nint display, int screen);
    [DllImport(Lib)] public static extern int XDefaultDepth(nint display, int screen);
    [DllImport(Lib)] public static extern int XGetEventData(nint display, ref XEvent e);
    [DllImport(Lib)] public static extern void XFreeEventData(nint display, ref XEvent e);
    [DllImport(Lib)] public static extern int XQueryExtension(nint display, string name, out int opcode, out int firstEvent, out int firstError);
    [DllImport(Fixes)] public static extern CursorImage* XFixesGetCursorImage(nint display);
    [DllImport(Fixes)] public static extern nint XFixesCreateRegion(nint display, nint rectangles, int count);
    [DllImport(Fixes)] public static extern void XFixesDestroyRegion(nint display, nint region);
    [DllImport(Fixes)] public static extern void XFixesSetWindowShapeRegion(nint display, nint window, int kind, int x, int y, nint region);
    [DllImport(Randr)] public static extern MonitorInfo* XRRGetMonitors(nint display, nint window, int active, out int count);
    [DllImport(Randr)] public static extern void XRRFreeMonitors(MonitorInfo* monitors);
    [DllImport(Randr)] public static extern nint XRRGetScreenInfo(nint display, nint window);
    [DllImport(Randr)] public static extern short XRRConfigCurrentRate(nint info);
    [DllImport(Randr)] public static extern void XRRFreeScreenConfigInfo(nint info);
    [DllImport(Ext)] public static extern int XShmQueryExtension(nint display);
    [DllImport(Ext)] public static extern Image* XShmCreateImage(nint display, nint visual, uint depth, int format, nint data, SharedMemory* memory, uint width, uint height);
    [DllImport(Ext)] public static extern int XShmAttach(nint display, SharedMemory* memory);
    [DllImport(Ext)] public static extern int XShmDetach(nint display, SharedMemory* memory);
    [DllImport(Ext)] public static extern int XShmGetImage(nint display, nint drawable, Image* image, int x, int y, nuint planes);
    [DllImport(Test)] public static extern int XTestFakeButtonEvent(nint display, uint button, int press, nuint delay);
    [DllImport(Input)] public static extern int XISelectEvents(nint display, nint window, EventMask* masks, int count);
    [DllImport(Input)] public static extern int XIQueryVersion(nint display, ref int major, ref int minor);
    [DllImport(Composite)] public static extern nint XCompositeNameWindowPixmap(nint display, nint window);
    [DllImport(Pointers)] public static extern int XcursorSetTheme(nint display, string theme);
    [DllImport(Pointers)] public static extern int XcursorSetDefaultSize(nint display, int size);
    [DllImport(Lib)] public static extern int XSetInputFocus(nint display, nint window, int revertTo, nint time);
    [DllImport("libc", SetLastError = true)] public static extern int shmget(int key, nuint size, int flags);
    [DllImport("libc", SetLastError = true)] public static extern nint shmat(int id, nint address, int flags);
    [DllImport("libc")] public static extern int shmdt(nint address);
    [DllImport("libc")] public static extern int shmctl(int id, int command, nint buffer);
    [DllImport("libc")] private static extern int poll(PollRequest* requests, nuint count, int timeout);

    private struct PollRequest
    {
        public int File;
        public short Wanted, Got;
    }

    /// <summary>Waits until the server has something to say, without keeping anyone else from using the connection.</summary>
    public static bool WaitForInput(int file, int milliseconds)
    {
        var request = new PollRequest { File = file, Wanted = 1 };
        return poll(&request, 1, milliseconds) > 0;
    }
}

/// <summary>The keys as Windows numbers them, which is how shortcuts are saved, and as X names them.</summary>
internal static class KeySymbols
{
    private static readonly (uint Key, nint Symbol)[] Table =
    [
        (0x08, 0xFF08), (0x09, 0xFF09), (0x0D, 0xFF0D), (0x10, 0xFFE1), (0x11, 0xFFE3), (0x12, 0xFFE9), (0x13, 0xFF13), (0x14, 0xFFE5), (0x1B, 0xFF1B), (0x20, 0x20),
        (0x21, 0xFF55), (0x22, 0xFF56), (0x23, 0xFF57), (0x24, 0xFF50), (0x25, 0xFF51), (0x26, 0xFF52), (0x27, 0xFF53), (0x28, 0xFF54), (0x2C, 0xFF61), (0x2D, 0xFF63), (0x2E, 0xFFFF),
        (0x5B, 0xFFEB), (0x5C, 0xFFEC), (0x5D, 0xFF67), (0x6A, 0xFFAA), (0x6B, 0xFFAB), (0x6D, 0xFFAD), (0x6E, 0xFFAE), (0x6F, 0xFFAF), (0x90, 0xFF7F), (0x91, 0xFF14),
        (0xA0, 0xFFE1), (0xA1, 0xFFE2), (0xA2, 0xFFE3), (0xA3, 0xFFE4), (0xA4, 0xFFE9), (0xA5, 0xFFEA),
        (0xBA, ';'), (0xBB, '='), (0xBC, ','), (0xBD, '-'), (0xBE, '.'), (0xBF, '/'), (0xC0, '`'), (0xDB, '['), (0xDC, '\\'), (0xDD, ']'), (0xDE, '\''), (0xE2, '<'),
        (0xAD, 0x1008FF12), (0xAE, 0x1008FF11), (0xAF, 0x1008FF13), (0xB0, 0x1008FF17), (0xB1, 0x1008FF16), (0xB3, 0x1008FF14)
    ];

    public static nint For(uint key) => key switch
    {
        >= 'A' and <= 'Z' => (nint)(key + 32),
        >= '0' and <= '9' => (nint)key,
        >= 0x60 and <= 0x69 => (nint)(0xFFB0 + key - 0x60),
        >= 0x70 and <= 0x87 => (nint)(0xFFBE + key - 0x70),
        _ => Array.Find(Table, entry => entry.Key == key).Symbol
    };

    public static uint ToKey(nint symbol) => symbol switch
    {
        >= 'a' and <= 'z' => (uint)symbol - 32,
        >= '0' and <= '9' => (uint)symbol,
        >= 0xFFB0 and <= 0xFFB9 => (uint)(symbol - 0xFFB0 + 0x60),
        >= 0xFFBE and <= 0xFFD5 => (uint)(symbol - 0xFFBE + 0x70),
        0xFF8D => 0x0D, // Enter next to the numbers
        0xFE20 => 0x09, // Tab with Shift
        _ => Array.Find(Table, entry => entry.Symbol == symbol).Key
    };

    /// <summary>What the key types, or null.</summary>
    public static string? ToText(nint symbol) => symbol switch
    {
        > 0x20 and <= 0x7E or >= 0xA1 and <= 0xFF => ((char)symbol).ToString(),
        >= 0xFFB0 and <= 0xFFB9 => ((char)(symbol - 0xFFB0 + '0')).ToString(),
        >= 0x1000100 and <= 0x110FFFF => char.ConvertFromUtf32((int)(symbol - 0x1000000)),
        _ => null
    };

    /// <summary>As the shortcuts portal writes them, like CTRL+SHIFT+Print.</summary>
    public static string? ToTrigger(uint modifiers, uint key)
    {
        string? name = key switch
        {
            >= 'A' and <= 'Z' => ((char)(key + 32)).ToString(),
            >= '0' and <= '9' => ((char)key).ToString(),
            >= 0x70 and <= 0x87 => "F" + (key - 0x6F),
            >= 0x60 and <= 0x69 => "KP_" + (key - 0x60),
            0x08 => "BackSpace",
            0x09 => "Tab",
            0x0D => "Return",
            0x13 => "Pause",
            0x1B => "Escape",
            0x20 => "space",
            0x21 => "Page_Up",
            0x22 => "Page_Down",
            0x23 => "End",
            0x24 => "Home",
            0x25 => "Left",
            0x26 => "Up",
            0x27 => "Right",
            0x28 => "Down",
            0x2C => "Print",
            0x2D => "Insert",
            0x2E => "Delete",
            0x91 => "Scroll_Lock",
            0xBA => "semicolon",
            0xBB => "equal",
            0xBC => "comma",
            0xBD => "minus",
            0xBE => "period",
            0xBF => "slash",
            0xC0 => "grave",
            0xDB => "bracketleft",
            0xDC => "backslash",
            0xDD => "bracketright",
            0xDE => "apostrophe",
            _ => null
        };
        return name is null ? null : ((modifiers & 2) != 0 ? "CTRL+" : "") + ((modifiers & 1) != 0 ? "ALT+" : "") + ((modifiers & 4) != 0 ? "SHIFT+" : "") + ((modifiers & 8) != 0 ? "LOGO+" : "") + name;
    }
}
