using System.ComponentModel;
using System.Drawing;

namespace System.Windows.Forms;

using Point = System.Drawing.Point;
using Size = System.Drawing.Size;

[Flags]
public enum MouseButtons { None = 0, Left = 0x100000, Right = 0x200000, Middle = 0x400000, XButton1 = 0x800000, XButton2 = 0x1000000 }
public enum FormBorderStyle { None, FixedSingle, Fixed3D, FixedDialog, Sizable, FixedToolWindow, SizableToolWindow }
public enum FormStartPosition { Manual, CenterScreen, WindowsDefaultLocation, WindowsDefaultBounds, CenterParent }
public enum FormWindowState { Normal, Minimized, Maximized }
public enum BorderStyle { None, FixedSingle, Fixed3D }
public enum ScrollBars { None, Horizontal, Vertical, Both }
public enum DockStyle { None, Top, Bottom, Left, Right, Fill }
public enum DialogResult { None, OK, Cancel, Abort, Retry, Ignore, Yes, No }
public enum AutoScaleMode { None, Font, Dpi, Inherit }
public enum CloseReason { None, WindowsShutDown, MdiFormClosing, UserClosing, TaskManagerClosing, FormOwnerClosing, ApplicationExitCall }
public enum FlatStyle { Flat, Popup, Standard, System }
public enum AccessibleRole { None = 0, ToolBar = 22, PushButton = 43 }
public enum AccessibleNavigation { Up = 1, Down, Left, Right, Next, Previous, FirstChild, LastChild }
public enum ToolStripItemImageScaling { None, SizeToFit }
public enum ToolStripDropDownCloseReason { AppFocusChange, AppClicked, ItemClicked, Keyboard, CloseCalled }

[Flags] public enum AccessibleStates { None = 0, Pressed = 8 }
[Flags] public enum DragDropEffects { None = 0, Copy = 1, Move = 2, Link = 4 }

[Flags]
public enum ControlStyles
{
    UserPaint = 2, Opaque = 4, ResizeRedraw = 16, Selectable = 512, SupportsTransparentBackColor = 2048,
    AllPaintingInWmPaint = 8192, DoubleBuffer = 65536, OptimizedDoubleBuffer = 131072
}

[Flags]
public enum TextFormatFlags
{
    Default = 0, Left = 0, Top = 0, HorizontalCenter = 1, Right = 2, VerticalCenter = 4, Bottom = 8, WordBreak = 16,
    SingleLine = 32, NoClipping = 256, NoPrefix = 2048, EndEllipsis = 32768, RightToLeft = 131072, NoPadding = 268435456
}

/// <summary>The numbers are those of Windows: settings files have them.</summary>
[Flags]
public enum Keys
{
    None = 0, KeyCode = 65535, Modifiers = -65536, Shift = 65536, Control = 131072, Alt = 262144,
    LButton = 1, RButton = 2, MButton = 4, Back = 8, Tab = 9, Enter = 13, Return = 13, ShiftKey = 16, ControlKey = 17, Menu = 18, Pause = 19,
    CapsLock = 20, Escape = 27, Space = 32, PageUp = 33, PageDown = 34, End = 35, Home = 36, Left = 37, Up = 38, Right = 39, Down = 40,
    PrintScreen = 44, Insert = 45, Delete = 46,
    D0 = 48, D1, D2, D3, D4, D5, D6, D7, D8, D9,
    A = 65, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    LWin = 91, RWin = 92, Apps = 93,
    NumPad0 = 96, NumPad1, NumPad2, NumPad3, NumPad4, NumPad5, NumPad6, NumPad7, NumPad8, NumPad9,
    Multiply = 106, Add = 107, Subtract = 109, Decimal = 110, Divide = 111,
    F1 = 112, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12, F13, F14, F15, F16, F17, F18, F19, F20, F21, F22, F23, F24,
    NumLock = 144, Scroll = 145, LShiftKey = 160, RShiftKey, LControlKey, RControlKey, LMenu, RMenu,
    OemSemicolon = 186, Oemplus = 187, Oemcomma = 188, OemMinus = 189, OemPeriod = 190, OemQuestion = 191, Oemtilde = 192,
    OemOpenBrackets = 219, OemPipe = 220, OemCloseBrackets = 221, OemQuotes = 222, OemBackslash = 226
}

public struct Padding(int left, int top, int right, int bottom)
{
    public Padding(int all) : this(all, all, all, all) { }
    public static readonly Padding Empty = new(0);
    public int Left { get; set; } = left;
    public int Top { get; set; } = top;
    public int Right { get; set; } = right;
    public int Bottom { get; set; } = bottom;
    public readonly int Horizontal => Left + Right;
    public readonly int Vertical => Top + Bottom;
}

public struct Message
{
    public IntPtr HWnd { get; set; }
    public int Msg { get; set; }
    public IntPtr WParam { get; set; }
    public IntPtr LParam { get; set; }
    public IntPtr Result { get; set; }
}

public class CreateParams
{
    public int Style { get; set; }
    public int ExStyle { get; set; }
    public int ClassStyle { get; set; }
    public IntPtr Parent { get; set; }
}

public interface IWin32Window
{
    IntPtr Handle { get; }
}

public class MouseEventArgs(MouseButtons button, int clicks, int x, int y, int delta) : EventArgs
{
    public MouseButtons Button { get; } = button;
    public int Clicks { get; } = clicks;
    public int X { get; } = x;
    public int Y { get; } = y;
    public int Delta { get; } = delta;
    public Point Location => new(X, Y);
}

public sealed class HandledMouseEventArgs(MouseButtons button, int clicks, int x, int y, int delta) : MouseEventArgs(button, clicks, x, y, delta)
{
    public bool Handled { get; set; }
}

public class KeyEventArgs(Keys keyData) : EventArgs
{
    public Keys KeyData { get; } = keyData;
    public Keys KeyCode => KeyData & Keys.KeyCode;
    public int KeyValue => (int)KeyCode;
    public Keys Modifiers => KeyData & Keys.Modifiers;
    public bool Shift => (KeyData & Keys.Shift) != 0;
    public bool Control => (KeyData & Keys.Control) != 0;
    public bool Alt => (KeyData & Keys.Alt) != 0;
    public bool Handled { get; set; }

    private bool _suppress;
    public bool SuppressKeyPress
    {
        get => _suppress;
        set => (_suppress, Handled) = (value, value);
    }
}

public class KeyPressEventArgs(char key) : EventArgs
{
    public char KeyChar { get; set; } = key;
    public bool Handled { get; set; }
}

public class PaintEventArgs(Graphics graphics, Rectangle clip) : EventArgs, IDisposable
{
    public Graphics Graphics { get; } = graphics;
    public Rectangle ClipRectangle { get; } = clip;
    public void Dispose() { }
}

public class LayoutEventArgs : EventArgs;
public class ControlEventArgs(Control control) : EventArgs { public Control Control { get; } = control; }
public class FormClosedEventArgs(CloseReason reason) : EventArgs { public CloseReason CloseReason { get; } = reason; }
public class FormClosingEventArgs(CloseReason reason, bool cancel) : CancelEventArgs(cancel) { public CloseReason CloseReason { get; } = reason; }
public class ToolStripDropDownClosingEventArgs(ToolStripDropDownCloseReason reason) : CancelEventArgs { public ToolStripDropDownCloseReason CloseReason { get; } = reason; }
public class ToolStripDropDownClosedEventArgs(ToolStripDropDownCloseReason reason) : EventArgs { public ToolStripDropDownCloseReason CloseReason { get; } = reason; }

public delegate void MouseEventHandler(object? sender, MouseEventArgs e);
public delegate void KeyEventHandler(object? sender, KeyEventArgs e);
public delegate void KeyPressEventHandler(object? sender, KeyPressEventArgs e);
public delegate void PaintEventHandler(object? sender, PaintEventArgs e);
public delegate void FormClosedEventHandler(object? sender, FormClosedEventArgs e);
public delegate void FormClosingEventHandler(object? sender, FormClosingEventArgs e);
public delegate void ToolStripDropDownClosingEventHandler(object? sender, ToolStripDropDownClosingEventArgs e);
public delegate void ToolStripDropDownClosedEventHandler(object? sender, ToolStripDropDownClosedEventArgs e);

public class DragEventArgs(IDataObject? data, int x, int y) : EventArgs
{
    public IDataObject? Data { get; } = data;
    public int X { get; } = x;
    public int Y { get; } = y;
    public DragDropEffects AllowedEffect => DragDropEffects.Copy;
    public DragDropEffects Effect { get; set; }
}

public interface IDataObject
{
    bool GetDataPresent(string format);
    object? GetData(string format);
}

public static class DataFormats
{
    public const string Bitmap = "Bitmap", Dib = "DeviceIndependentBitmap", FileDrop = "FileDrop", Text = "Text", UnicodeText = "UnicodeText";
}

public class AccessibleObject
{
    public virtual string? Name { get; set; }
    public virtual string? KeyboardShortcut => null;
    public virtual string? DefaultAction => null;
    public virtual Rectangle Bounds => Rectangle.Empty;
    public virtual AccessibleRole Role => AccessibleRole.None;
    public virtual AccessibleStates State => AccessibleStates.None;
    public virtual AccessibleObject? Parent => null;
    public virtual int GetChildCount() => 0;
    public virtual AccessibleObject? GetChild(int index) => null;
    public virtual AccessibleObject? HitTest(int x, int y) => null;
    public virtual AccessibleObject? Navigate(AccessibleNavigation direction) => null;
    public virtual void DoDefaultAction() { }
}

public static class TextRenderer
{
    public static Size MeasureText(string? text, Font font) => MeasureText(text, font, Size.Empty, TextFormatFlags.Default);
    public static Size MeasureText(Graphics graphics, string? text, Font font) => MeasureText(text, font);
    public static Size MeasureText(string? text, Font font, Size room) => MeasureText(text, font, room, TextFormatFlags.Default);
    public static Size MeasureText(Graphics graphics, string? text, Font font, Size room, TextFormatFlags flags) => MeasureText(text, font, room, flags);

    public static Size MeasureText(string? text, Font font, Size room, TextFormatFlags flags)
    {
        if (string.IsNullOrEmpty(text))
            return Size.Empty;
        var side = Side(font, flags);
        var width = (flags & TextFormatFlags.WordBreak) != 0 && room.Width > 0 ? Math.Max(1, room.Width - side.Left - side.Right) : 0;
        var size = Lay(text, font, new RectangleF(0, 0, width, 0), flags).Size;
        return new Size((int)Math.Ceiling(size.Width) + side.Left + side.Right, (int)Math.Ceiling(size.Height));
    }

    public static void DrawText(Graphics graphics, string? text, Font font, Point at, Color color) =>
        DrawText(graphics, text, font, new Rectangle(at, MeasureText(text, font)), color, TextFormatFlags.Default);

    public static void DrawText(Graphics graphics, string? text, Font font, Rectangle area, Color color, TextFormatFlags flags)
    {
        if (string.IsNullOrEmpty(text) || area.Width <= 0 || area.Height <= 0)
            return;
        var side = Side(font, flags);
        var room = Rectangle.FromLTRB(area.Left + side.Left, area.Top, Math.Max(area.Left + side.Left + 1, area.Right - side.Right), area.Bottom);
        // Windows doesn't know see-through text here.
        graphics.DrawTextLines(Lay(text, font, room, flags), font, Color.FromArgb(255, color), (flags & TextFormatFlags.NoClipping) != 0 ? null : area);
    }

    private static (int Left, int Right) Side(Font font, TextFormatFlags flags) =>
        (flags & TextFormatFlags.NoPadding) != 0 ? (0, 0) : ((int)Math.Ceiling(font.LineHeight / 6), (int)Math.Ceiling(font.LineHeight / 4));

    private static TextLayout Lay(string text, Font font, RectangleF area, TextFormatFlags flags)
    {
        if ((flags & TextFormatFlags.NoPrefix) == 0 && text.Contains('&'))
            text = text.Replace("&&", "\0").Replace("&", "").Replace("\0", "&");
        if ((flags & TextFormatFlags.SingleLine) != 0)
            text = text.ReplaceLineEndings(" ");
        if ((flags & TextFormatFlags.RightToLeft) != 0)
            text = $"\u202B{text}\u202C"; // around it, how it reads
        using var format = new StringFormat(StringFormat.GenericTypographic)
        {
            Alignment = (flags & TextFormatFlags.HorizontalCenter) != 0 ? StringAlignment.Center : (flags & TextFormatFlags.Right) != 0 ? StringAlignment.Far : StringAlignment.Near,
            LineAlignment = (flags & TextFormatFlags.VerticalCenter) != 0 ? StringAlignment.Center : (flags & TextFormatFlags.Bottom) != 0 ? StringAlignment.Far : StringAlignment.Near,
            Trimming = (flags & TextFormatFlags.EndEllipsis) != 0 ? StringTrimming.EllipsisCharacter : StringTrimming.None,
            FormatFlags = (flags & TextFormatFlags.WordBreak) != 0 ? 0 : StringFormatFlags.NoWrap
        };
        return new TextLayout(text, font, area, format);
    }
}
