using System.Drawing;
using Avalonia.Input;
using Avalonia.Input.Platform;
using Avalonia.Platform.Storage;
using Avalonia.Threading;
using OddSnap.Toolkit;

namespace OddSnap.Toolkit
{
    using System.Windows.Forms;

    /// <summary>
    /// The app counts in real pixels over all monitors. Linux and Windows place windows in the same ones. macOS uses
    /// points, which are larger than a pixel on most of its screens.
    /// </summary>
    internal static class ScreenSpace
    {
        /// <summary>How many of our pixels are one step of the system's window positions.</summary>
        public static double Factor { get; set; } = 1;

        /// <summary>
        /// How many of our pixels are one unit of a window. On a Mac that is the same on every screen, also on one
        /// with fewer pixels than the best of them.
        /// </summary>
        public static double PerUnit(double renderScaling)
        {
            if (Toolkit.Screens.PixelsPerPoint is null)
                return renderScaling > 0 ? renderScaling : 1;
            _ = Toolkit.Screens.All; // finds out the factor
            return Factor;
        }

        public static Avalonia.PixelPoint ToSystem(Point point) => new((int)Math.Round(point.X / Factor), (int)Math.Round(point.Y / Factor));
        public static Point FromSystem(Avalonia.PixelPoint point) => new((int)Math.Round(point.X * Factor), (int)Math.Round(point.Y * Factor));
    }

    internal static class KeyNames
    {
        /// <summary>What Control does on Windows and Linux, Command does on a Mac.</summary>
        public static Keys Modifiers(KeyModifiers modifiers)
        {
            var command = OperatingSystem.IsMacOS() ? KeyModifiers.Meta : KeyModifiers.Control;
            return ((modifiers & KeyModifiers.Shift) != 0 ? Keys.Shift : 0) | ((modifiers & command) != 0 ? Keys.Control : 0) | ((modifiers & KeyModifiers.Alt) != 0 ? Keys.Alt : 0);
        }

        public static Keys ToKeys(Key key) => key switch
        {
            >= Key.A and <= Key.Z => Keys.A + (key - Key.A),
            >= Key.D0 and <= Key.D9 => Keys.D0 + (key - Key.D0),
            >= Key.NumPad0 and <= Key.NumPad9 => Keys.NumPad0 + (key - Key.NumPad0),
            >= Key.F1 and <= Key.F24 => Keys.F1 + (key - Key.F1),
            Key.Back => Keys.Back,
            Key.Tab => Keys.Tab,
            Key.Enter => Keys.Enter,
            Key.Escape => Keys.Escape,
            Key.Space => Keys.Space,
            Key.PageUp => Keys.PageUp,
            Key.PageDown => Keys.PageDown,
            Key.End => Keys.End,
            Key.Home => Keys.Home,
            Key.Left => Keys.Left,
            Key.Up => Keys.Up,
            Key.Right => Keys.Right,
            Key.Down => Keys.Down,
            Key.PrintScreen => Keys.PrintScreen,
            Key.Insert => Keys.Insert,
            Key.Delete => Keys.Delete,
            Key.Pause => Keys.Pause,
            Key.LeftShift or Key.RightShift => Keys.ShiftKey,
            Key.LeftCtrl or Key.RightCtrl => Keys.ControlKey,
            Key.LeftAlt or Key.RightAlt => Keys.Menu,
            Key.LWin => Keys.LWin,
            Key.RWin => Keys.RWin,
            Key.Apps => Keys.Apps,
            Key.CapsLock => Keys.CapsLock,
            Key.NumLock => Keys.NumLock,
            Key.Scroll => Keys.Scroll,
            Key.Multiply => Keys.Multiply,
            Key.Add => Keys.Add,
            Key.Subtract => Keys.Subtract,
            Key.Decimal => Keys.Decimal,
            Key.Divide => Keys.Divide,
            Key.OemSemicolon => Keys.OemSemicolon,
            Key.OemPlus => Keys.Oemplus,
            Key.OemComma => Keys.Oemcomma,
            Key.OemMinus => Keys.OemMinus,
            Key.OemPeriod => Keys.OemPeriod,
            Key.OemQuestion => Keys.OemQuestion,
            Key.OemTilde => Keys.Oemtilde,
            Key.OemOpenBrackets => Keys.OemOpenBrackets,
            Key.OemPipe => Keys.OemPipe,
            Key.OemCloseBrackets => Keys.OemCloseBrackets,
            Key.OemQuotes => Keys.OemQuotes,
            Key.OemBackslash => Keys.OemBackslash,
            _ => Keys.None
        };
    }

    /// <summary>The clipboard belongs to a window in Avalonia, so an unseen one is kept for it.</summary>
    public static class Clipboards
    {
        private static Avalonia.Controls.Window? _window;

        private static IClipboard Clipboard => (_window ??= new Avalonia.Controls.Window()).Clipboard ?? throw new PlatformNotSupportedException("This system has no clipboard.");
        private static IStorageProvider Storage => (_window ??= new Avalonia.Controls.Window()).StorageProvider;

        public static Task SetText(string text) => Clipboard.SetTextAsync(text);
        public static Task<string?> GetText() => Clipboard.TryGetTextAsync();

        /// <summary>The picture, and the file it is saved in: some programs paste one, some the other.</summary>
        public static async Task Set(Bitmap? picture, string? text = null, params string[] files)
        {
            var data = new DataTransfer();
            var item = new DataTransferItem();
            if (picture is not null)
                item.SetBitmap(ToAvalonia(picture));
            if (text is not null)
                item.SetText(text);
            data.Add(item);
            foreach (var path in files)
                if (await Storage.TryGetFileFromPathAsync(path) is { } file)
                    data.Add(DataTransferItem.CreateFile(file));
            await Clipboard.SetDataAsync(data);
            await Clipboard.FlushAsync();
        }

        public static async Task<Bitmap?> GetPicture() => await Clipboard.TryGetBitmapAsync() is { } picture ? FromAvalonia(picture) : null;
        public static async Task<string[]> GetFiles() => ToPaths(await Clipboard.TryGetFilesAsync());

        /// <summary>
        /// The files, and whether <see cref="GetPicture"/> has a picture to get. Only the list of formats is asked for:
        /// the picture itself can be large, and comes from a program that may take its time.
        /// </summary>
        public static async Task<(string[] Files, bool HasPicture)> GetOffer()
        {
            using var data = await Clipboard.TryGetDataAsync();
            return data is null ? ([], false) : (ToPaths(await data.TryGetFilesAsync()), data.GetItems(DataFormat.Bitmap).Any());
        }

        private static string[] ToPaths(IStorageItem[]? files) => files?.Select(file => file.Path.LocalPath).ToArray() ?? [];

        /// <summary>For code that can't wait: keeps the app running meanwhile.</summary>
        public static T Wait<T>(Func<Task<T>> start) => Dispatcher.UIThread.Invoke(() =>
        {
            var task = start();
            if (!task.IsCompleted)
            {
                var frame = new DispatcherFrame();
                task.ContinueWith(_ => frame.Continue = false, TaskScheduler.Default);
                Dispatcher.UIThread.PushFrame(frame);
            }

            return task.GetAwaiter().GetResult();
        });

        public static Avalonia.Media.Imaging.Bitmap ToAvalonia(Bitmap picture)
        {
            var data = picture.LockBits(new Rectangle(Point.Empty, picture.Size), System.Drawing.Imaging.ImageLockMode.ReadOnly, System.Drawing.Imaging.PixelFormat.Format32bppPArgb);
            try
            {
                return new Avalonia.Media.Imaging.Bitmap(Avalonia.Platform.PixelFormats.Bgra8888, Avalonia.Platform.AlphaFormat.Premul, data.Scan0, new Avalonia.PixelSize(picture.Width, picture.Height), new Avalonia.Vector(96, 96), data.Stride);
            }
            finally
            {
                picture.UnlockBits(data);
            }
        }

        /// <summary>A copy. The picture itself is left open: what this app copied is still in the clipboard.</summary>
        public static Bitmap FromAvalonia(Avalonia.Media.Imaging.Bitmap picture)
        {
            if (picture.Format == Avalonia.Platform.PixelFormats.Bgra8888 && picture.AlphaFormat is { } alpha)
            {
                var size = picture.PixelSize;
                using var copy = new Bitmap(size.Width, size.Height, alpha switch
                {
                    Avalonia.Platform.AlphaFormat.Premul => System.Drawing.Imaging.PixelFormat.Format32bppPArgb,
                    Avalonia.Platform.AlphaFormat.Opaque => System.Drawing.Imaging.PixelFormat.Format32bppRgb,
                    _ => System.Drawing.Imaging.PixelFormat.Format32bppArgb
                });
                picture.CopyPixels(new Avalonia.PixelRect(size), copy.Pixels.GetPixels(), copy.Pixels.ByteCount, copy.Pixels.RowBytes);
                GC.KeepAlive(picture); // its finalizer would free the pixels while they are copied
                return new Bitmap(copy, System.Drawing.Imaging.PixelFormat.Format32bppArgb);
            }

            using var stream = new MemoryStream();
            picture.Save(stream, new Avalonia.Media.Imaging.PngBitmapEncoderOptions());
            stream.Position = 0;
            return new Bitmap(stream);
        }
    }
}

namespace System.Windows.Forms
{
    using Point = System.Drawing.Point;
    using Size = System.Drawing.Size;

    public sealed class Cursor : IDisposable
    {
        private readonly StandardCursorType _type;
        private readonly Lazy<Avalonia.Input.Cursor>? _own;

        internal Cursor(StandardCursorType type) => _type = type;
        public Cursor(Bitmap picture, Point hotSpot) => _own = new(() => new Avalonia.Input.Cursor(Clipboards.ToAvalonia(picture), new Avalonia.PixelPoint(hotSpot.X, hotSpot.Y)));

        /// <summary>A picture from <see cref="Bitmap.GetHicon"/>. It points with its middle.</summary>
        public Cursor(IntPtr icon) : this(Bitmap.Icons[icon], new Point(Bitmap.Icons[icon].Width / 2, Bitmap.Icons[icon].Height / 2)) { }

        internal Avalonia.Input.Cursor Avalonia => _own?.Value ?? SystemCursors.Get(_type);

        public static Point Position
        {
            get => Desktop.Current.PointerPosition;
            set => Desktop.Current.MovePointer(value);
        }

        public void Dispose()
        {
            if (_own is { IsValueCreated: true })
                _own.Value.Dispose();
        }
    }

    public static class Cursors
    {
        public static Cursor Default { get; } = new(StandardCursorType.Arrow);
        public static Cursor Arrow => Default;
        public static Cursor Cross { get; } = new(StandardCursorType.Cross);
        public static Cursor Hand { get; } = new(StandardCursorType.Hand);
        public static Cursor IBeam { get; } = new(StandardCursorType.Ibeam);
        public static Cursor No { get; } = new(StandardCursorType.No);
        public static Cursor WaitCursor { get; } = new(StandardCursorType.Wait);
        public static Cursor SizeAll { get; } = new(StandardCursorType.SizeAll);
        public static Cursor SizeNS { get; } = new(StandardCursorType.SizeNorthSouth);
        public static Cursor SizeWE { get; } = new(StandardCursorType.SizeWestEast);
        public static Cursor SizeNWSE { get; } = new(StandardCursorType.TopLeftCorner);
        public static Cursor SizeNESW { get; } = new(StandardCursorType.TopRightCorner);
    }

    public sealed class Screen
    {
        internal Screen(OddSnap.Toolkit.Monitor monitor) => Monitor = monitor;

        internal OddSnap.Toolkit.Monitor Monitor { get; }
        public Rectangle Bounds => Monitor.Bounds;
        public Rectangle WorkingArea => Monitor.WorkingArea;
        public bool Primary => Monitor.IsPrimary;
        public string DeviceName => Monitor.Name;

        public static Screen[] AllScreens => Desktop.Current.Monitors.Select(monitor => new Screen(monitor)).ToArray();
        public static Screen? PrimaryScreen => AllScreens.OrderByDescending(screen => screen.Primary).FirstOrDefault();
        public static Screen FromHandle(nint window) => FromRectangle(OwnWindows.BoundsOf(window) ?? Desktop.Current.GetWindows().FirstOrDefault(other => other.Handle == window)?.Bounds ?? default);
        public static Screen FromControl(Control control) => FromRectangle(control.RectangleToScreen(control.ClientRectangle));

        public static Screen FromPoint(Point point) => AllScreens.MinBy(screen =>
        {
            var area = screen.Bounds;
            long x = Math.Max(0, Math.Max(area.Left - point.X, point.X - area.Right + 1)), y = Math.Max(0, Math.Max(area.Top - point.Y, point.Y - area.Bottom + 1));
            return x * x + y * y;
        })!;

        public static Screen FromRectangle(Rectangle area)
        {
            var best = AllScreens.MaxBy(screen =>
            {
                var shared = Rectangle.Intersect(screen.Bounds, area);
                return (long)shared.Width * shared.Height;
            })!;
            return best.Bounds.IntersectsWith(area) ? best : FromPoint(new Point(area.X + area.Width / 2, area.Y + area.Height / 2));
        }
    }

    public static class SystemInformation
    {
        public static Rectangle VirtualScreen => Screen.AllScreens.Select(screen => screen.Bounds).Aggregate(Rectangle.Union);
        public static Size DragSize => new(4, 4);
        public static Size DoubleClickSize => new(4, 4);
        public static int DoubleClickTime => 500;
        public static int MouseWheelScrollLines => 3;
        public static bool HighContrast => false;
        public static int CaptionHeight => OperatingSystem.IsLinux() ? (int)WindowFrame.BarHeight : 28;
        public static Size FrameBorderSize => Size.Empty;
        public static Size Border3DSize => Size.Empty;
    }
}
