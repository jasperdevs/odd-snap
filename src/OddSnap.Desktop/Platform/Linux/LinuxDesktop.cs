using System.Collections.Concurrent;
using System.Diagnostics;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using OddSnap.Services;
using OddSnap.Toolkit;
using static OddSnap.Platform.Linux.X11;
using Monitor = OddSnap.Toolkit.Monitor;
using Screens = OddSnap.Toolkit.Screens;

namespace OddSnap.Platform.Linux;

/// <summary>
/// Linux, with X or with Wayland. On Wayland a program can only see itself, so there the portal of the desktop makes
/// the pictures and has the shortcuts. The windows of OddSnap are X windows on both.
/// </summary>
internal sealed unsafe class LinuxDesktop : IDesktop
{
    private readonly X11 _x = X11.Open() ?? throw new InvalidOperationException("OddSnap needs X or Xwayland, and neither is running.");
    private readonly Portal? _portal = Portal.Open();
    private readonly bool _isWayland = Environment.GetEnvironmentVariable("WAYLAND_DISPLAY") is { Length: > 0 } || Environment.GetEnvironmentVariable("XDG_SESSION_TYPE") == "wayland";
    private readonly XInput _input;
    private readonly PortalShortcuts _shortcuts;

    public LinuxDesktop()
    {
#pragma warning disable AVALONIA_X11_FORCE_CSD // for WindowFrame; look at it again with a new version of Avalonia
        System.Windows.HostApp.Platform = builder => Avalonia.AvaloniaX11PlatformExtensions.UseX11(builder).With(new Avalonia.X11PlatformOptions { WmClass = "OddSnap", ForceDrawnDecorations = true }).AfterSetup(_ => CosmicCursor.Follow());
#pragma warning restore AVALONIA_X11_FORCE_CSD
        _input = new XInput();
        _shortcuts = new PortalShortcuts(_portal);
        _isGnome = new(IsGnome);
        if (_isWayland && KdeShortcuts.IsHere)
            _kdePictures = _portal?.OpenKdePictures();
        BlendsWindows = _x.Use(() => XGetSelectionOwner(_x.Display, _x.Atom("_NET_WM_CM_S0")) != 0);
        Screens.RefreshRate = _ => _x.Use(() =>
        {
            var info = XRRGetScreenInfo(_x.Display, _x.Root);
            if (info == 0)
                return 60;
            int rate = XRRConfigCurrentRate(info);
            XRRFreeScreenConfigInfo(info);
            return rate > 0 ? rate : 60;
        });
        _portal?.WatchSettings((group, name) =>
        {
            if (group == "org.freedesktop.appearance" || name is "enable-animations")
                LookChanged?.Invoke();
        });
    }

    public string Name => "Linux";

    // Monitors and pointer

    public IReadOnlyList<Monitor> Monitors => Screens.All;
    private Rectangle Everything => Monitors.Select(monitor => monitor.Bounds).Aggregate(Rectangle.Union);

    /// <summary>Somebody has to put the windows together. On X that is a program of its own, which not every desktop has.</summary>
    public bool BlendsWindows { get; }

    public Point PointerPosition => _x.Use(() =>
    {
        XQueryPointer(_x.Display, _x.Root, out _, out _, out int x, out int y, out _, out _, out _);
        return new Point(x, y);
    });

    public void MovePointer(Point position) => _x.Use(() => XWarpPointer(_x.Display, 0, _x.Root, 0, 0, 0, 0, position.X, position.Y));

    public PointerPicture? GetPointer()
    {
        return _x.Use(() =>
        {
            // Wayland only shows the one over the windows of X. Over a native Wayland surface
            // XWayland still knows the shape from the last X window, which would be a wrong
            // ghost cursor, so there is no pointer to stamp there.
            if (_isWayland)
            {
                XQueryPointer(_x.Display, _x.Root, out _, out nint child, out _, out _, out _, out _, out _);
                if (child == 0)
                    return null;
            }
            var image = XFixesGetCursorImage(_x.Display);
            if (image == null || (image->Width <= 1 && image->Height <= 1))
            {
                if (image != null)
                    XFree((nint)image);
                return null;
            }
            try
            {
                var picture = new Bitmap(image->Width, image->Height, PixelFormat.Format32bppArgb);
                var data = picture.LockBits(new Rectangle(0, 0, picture.Width, picture.Height), ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
                for (int y = 0; y < image->Height; y++)
                    for (int x = 0; x < image->Width; x++)
                    {
                        uint color = (uint)image->Pixels[y * image->Width + x], alpha = color >> 24;
                        // Its colors are already multiplied by how see-through they are.
                        uint Full(int shift) => alpha == 0 ? 0 : Math.Min(255, (color >> shift & 255) * 255 / alpha) << shift;
                        ((uint*)(data.Scan0 + y * data.Stride))[x] = alpha << 24 | Full(16) | Full(8) | Full(0);
                    }
                picture.UnlockBits(data);
                return new PointerPicture(picture, new Point(image->HotX, image->HotY), new Point(image->X, image->Y));
            }
            finally
            {
                XFree((nint)image);
            }
        });
    }

    // Pictures

    private bool _mayCapture, _isAsking;

    /// <summary>GNOME only asks its user when the program that wants a picture has the window in front, and otherwise says no.</summary>
    public bool CanCapture => _mayCapture |= !_isWayland || _portal is null || _kdePictures is not null || !_isGnome.Value || _portal.HasAnswerForScreenshots();

    /// <summary>So there has to be a window of OddSnap first. It stays there while GNOME asks.</summary>
    public void AskToCapture()
    {
        if (_isAsking)
            return;
        _isAsking = true;
        try
        {
            // It may know this program by another name, or a window of ours is in front already.
            if (TryPicture() || CanCapture)
                return;
            UI.ThemedConfirmDialog.Ask("Allow screenshots", "GNOME asks once whether OddSnap may take pictures of the screen.", "Next", "Cancel", () =>
            {
                TryPicture();
                _mayCapture = true;
            });
            // The capture goes on from here, and GNOME fades the question out first.
            var fading = new Avalonia.Threading.DispatcherFrame();
            Avalonia.Threading.DispatcherTimer.RunOnce(() => fading.Continue = false, TimeSpan.FromSeconds(0.4));
            Avalonia.Threading.Dispatcher.UIThread.PushFrame(fading);
        }
        finally
        {
            _isAsking = false;
        }
    }

    private bool TryPicture()
    {
        if (_portal!.TakeScreenshot() is not { } path)
            return false;
        File.Delete(path);
        return _mayCapture = true;
    }

    private readonly KdePictures? _kdePictures;

    private readonly object _stillGate = new();
    private bool _stillCursorDeclined;
    private readonly HashSet<string> _stillDeclinedAreas = [];
    private int _stillFailures;

    public CaptureResult Capture(Rectangle area, bool pointer = false)
    {
        if (!_isWayland)
        {
            using var reader = new XReader(area, Everything);
            var picture = new Bitmap(area.Width, area.Height, PixelFormat.Format32bppArgb);
            reader.CopyTo(picture);
            return new CaptureResult(picture, false);
        }

        if (_kdePictures?.Capture(area, pointer, Monitors) is { } fromKde)
            return new CaptureResult(fromKde, pointer);
        if (pointer && !global::OddSnap.Capture.ScreenCapture.ScrollingFrame && CaptureWithCursor(area) is { } withCursor)
            return withCursor;
        if (_portal?.TakeScreenshot() is not { } path)
            throw new InvalidOperationException("The desktop did not let OddSnap take a picture of the screen. Allow it in the settings of your system and try again.");
        try
        {
            using var all = new Bitmap(path);
            var everything = Everything;
            var picture = new Bitmap(area.Width, area.Height, PixelFormat.Format32bppArgb);
            using var graphics = Graphics.FromImage(picture);
            graphics.Clear(Color.Black);
            // With scaling, it can have more or fewer pixels than what the windows of X count in.
            if (all.Size != everything.Size)
                graphics.InterpolationMode = System.Drawing.Drawing2D.InterpolationMode.HighQualityBicubic;
            graphics.DrawImage(all, new Rectangle(everything.X - area.X, everything.Y - area.Y, everything.Width, everything.Height));
            return new CaptureResult(picture, false);
        }
        finally
        {
            try { File.Delete(path); } catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { }
        }
    }

    /// <summary>One picture with the cursor burned in by the desktop. Null goes on without a cursor, like before.</summary>
    private CaptureResult? CaptureWithCursor(Rectangle area)
    {
        lock (_stillGate)
        {
            // A cast prepared for a recording belongs to the recording and is never touched here.
            // Only an already saved permission is used, so a picture does not ask for a missing one.
            if (_stillCursorDeclined || _stillDeclinedAreas.Contains(MonitorKey(area)) || _portal is null)
                return null;
            lock (_sharedGate)
            {
                // Claimed atomically with the check, so a recording starting now waits for its ask on _stillGate below.
                if (_shared is not null || _recordingStreams != 0)
                    return null;
                _recordingStreams++;
            }
            Portal.Screencast? cast = null;
            Bitmap? picture = null;
            try
            {
                if (!PipeWireStream.IsInstalled)
                {
                    _stillCursorDeclined = true;
                    AppDiagnostics.LogWarning("linux.cursor", "Pictures with a cursor on Wayland need GStreamer (gst-launch-1.0).");
                    return null;
                }
                cast = PipeWireStream.Ask(_portal, true, picture: true);
                // A recording may have started while asking. This cast is then not ours to use.
                // Our own claim above accounts for one of the counted streams.
                lock (_sharedGate)
                {
                    if (_shared is not null || _recordingStreams > 1)
                        return null; // the finally closes this cast
                }
                if (!cast.HasPointer)
                {
                    // The portal does not burn the cursor in (it already warned once). Asking again this session would not change that.
                    _stillCursorDeclined = true;
                    return null;
                }
                using var stream = PipeWireStream.Open(cast, area, Monitors, TimeSpan.FromSeconds(5), protectPermission: true);
                cast = null; // the stream owns the session from here on
                picture = new Bitmap(area.Width, area.Height, PixelFormat.Format32bppArgb);
                using (var graphics = Graphics.FromImage(picture))
                    graphics.Clear(Color.Black);
                stream.CopyTo(picture);
                if (stream.HasTransparency)
                    FillTransparentBlack(picture, stream.FilledArea);
                _stillFailures = 0;
                var result = new CaptureResult(picture, true);
                picture = null;
                return result;
            }
            catch (Exception ex)
            {
                // Open already closed its cast when it failed. A picture without a cursor is worth more than a failed picture.
                // No saved permission is the expected state before the first recording, not a failure.
                cast = null;
                picture?.Dispose();
                if (ex is PipeWireStream.MonitorMismatchException)
                {
                    // Only these monitors are declined. Others may still match the saved permission.
                    _stillDeclinedAreas.Add(MonitorKey(area));
                    AppDiagnostics.LogWarning("linux.cursor", ex.Message);
                }
                else if (ex is not PipeWireStream.NoSavedPermissionException)
                {
                    if (++_stillFailures >= 3)
                        _stillCursorDeclined = true;
                    AppDiagnostics.LogWarning("linux.cursor", ex.Message);
                }
                return null;
            }
            finally
            {
                cast?.Remote.Dispose();
                cast?.Close();
                lock (_sharedGate) _recordingStreams--;
            }
        }
    }

    /// <summary>The monitors an area touches, as one stable key for the per-area decline.</summary>
    private string MonitorKey(Rectangle area)
        => string.Join(";", Monitors.Where(monitor => monitor.Bounds.IntersectsWith(area)).Select(monitor => $"{monitor.Bounds.X},{monitor.Bounds.Y},{monitor.Bounds.Width},{monitor.Bounds.Height}"));

    /// <summary>A permission granted for a recording also counts for pictures from here on.</summary>
    private void ResetStillDecline()
    {
        lock (_stillGate)
        {
            _stillCursorDeclined = false;
            _stillFailures = 0;
            _stillDeclinedAreas.Clear();
        }
    }

    /// <summary>Gaps between monitors come through see-through. In a picture they are black, like everywhere outside of monitors.</summary>
    private static void FillTransparentBlack(Bitmap picture, Rectangle area)
    {
        var data = picture.LockBits(new Rectangle(Point.Empty, picture.Size), System.Drawing.Imaging.ImageLockMode.ReadWrite, System.Drawing.Imaging.PixelFormat.Format32bppArgb);
        try
        {
            var inside = Rectangle.Intersect(area, new Rectangle(Point.Empty, picture.Size));
            for (int y = inside.Top; y < inside.Bottom; y++)
            {
                var row = (uint*)(data.Scan0 + y * data.Stride);
                for (int x = inside.Left; x < inside.Right; x++)
                    if (row[x] >> 24 != 255)
                        row[x] = row[x] >> 24 == 0 ? 0xFF000000u : row[x] | 0xFF000000;
            }
        }
        finally
        {
            picture.UnlockBits(data);
        }
    }

    public Bitmap? CaptureWindow(nint window)
    {
        if (_isWayland)
            return null;
        try
        {
            return _x.Use(() =>
            {
                if (_x.GetBounds(window) is not { } bounds)
                    return null;
                var frame = FrameOf(window);
                if (frame != window && _x.GetBounds(frame) is { } around)
                    bounds = around;
                // Only there while a compositor puts the desktop together. Without one a window has nothing behind it.
                var pixmap = XCompositeNameWindowPixmap(_x.Display, frame);
                XSync(_x.Display, 0);
                if (pixmap == 0)
                    return null;
                try
                {
                    var image = XGetImage(_x.Display, pixmap, 0, 0, (uint)bounds.Width, (uint)bounds.Height, nuint.MaxValue, 2);
                    if (image == null)
                        return null;
                    var picture = new Bitmap(bounds.Width, bounds.Height, PixelFormat.Format32bppArgb);
                    Copy(image, picture, new Point(0, 0), keepAlpha: image->Depth == 32);
                    XDestroyImage(image);
                    // Its own shadow is part of the window, but not of what one sees as the window.
                    var shadow = _x.GetNumbers(window, "_GTK_FRAME_EXTENTS");
                    if (shadow.Length != 4 || shadow.Sum() == 0)
                        return picture;
                    using (picture)
                        return picture.Clone(new Rectangle((int)shadow[0], (int)shadow[2], bounds.Width - (int)(shadow[0] + shadow[1]), bounds.Height - (int)(shadow[2] + shadow[3])), PixelFormat.Format32bppArgb);
                }
                finally
                {
                    XFreePixmap(_x.Display, pixmap);
                }
            });
        }
        catch (DllNotFoundException)
        {
            return null;
        }
    }

    /// <summary>Copies what X read. Those are nearly always the bytes we want, except on monitors with 10 bits per color.</summary>
    private static void Copy(X11.Image* image, Bitmap target, Point at, bool keepAlpha)
    {
        if (image->BitsPerPixel != 32)
            throw new NotSupportedException($"The screen has {image->BitsPerPixel} bits per pixel, and OddSnap can only read 32.");
        int left = Math.Max(0, at.X), top = Math.Max(0, at.Y), right = Math.Min(target.Width, at.X + image->Width), bottom = Math.Min(target.Height, at.Y + image->Height);
        if (right <= left || bottom <= top)
            return;
        var data = target.LockBits(new Rectangle(0, 0, target.Width, target.Height), ImageLockMode.ReadWrite, PixelFormat.Format32bppArgb);
        bool deep = image->Depth == 30;
        bool swapped = image->RedMask == 0xFF;
        Parallel.For(top, bottom, y =>
        {
            var from = (uint*)(image->Data + (y - at.Y) * (nint)image->BytesPerLine) + (left - at.X);
            var to = (uint*)(data.Scan0 + y * (nint)data.Stride) + left;
            int count = right - left;
            if (deep)
                for (int x = 0; x < count; x++)
                    to[x] = 0xFF000000 | (from[x] >> 22 & 255) << 16 | (from[x] >> 12 & 255) << 8 | from[x] >> 2 & 255;
            else if (swapped)
                for (int x = 0; x < count; x++)
                    to[x] = 0xFF000000 | (from[x] & 255) << 16 | from[x] & 0xFF00 | from[x] >> 16 & 255;
            else if (!keepAlpha)
                for (int x = 0; x < count; x++)
                    to[x] = from[x] | 0xFF000000;
            else
                for (int x = 0; x < count; x++)
                {
                    uint color = from[x], alpha = color >> 24;
                    to[x] = alpha is 255 or 0 ? alpha == 0 ? 0 : color
                        : alpha << 24 | Math.Min(255, (color >> 16 & 255) * 255 / alpha) << 16 | Math.Min(255, (color >> 8 & 255) * 255 / alpha) << 8 | Math.Min(255, (color & 255) * 255 / alpha);
                }
        });
        target.UnlockBits(data);
    }

    private Portal.Screencast? _shared;

    /// <summary>Guards _shared, _prepareGeneration and _recordingStreams together, so snapshot, publish and cancel cannot interleave.</summary>
    private readonly object _sharedGate = new();

    /// <summary>How many recordings are being prepared or are open. A picture never starts its own cast next to one. Guarded by _sharedGate.</summary>
    private int _recordingStreams;

    /// <summary>Counts the cancellations, so a prepare that was cancelled while asking does not publish its cast. Guarded by _sharedGate.</summary>
    private int _prepareGeneration;

    private IScreenStream WrapRecording(IScreenStream stream)
        => new TrackedStream(stream, () => { lock (_sharedGate) _recordingStreams--; });

    private sealed class TrackedStream(IScreenStream inner, Action release) : IScreenStream
    {
        private int _released;

        public bool HasPointer => inner.HasPointer;

        public void CopyTo(Bitmap target) => inner.CopyTo(target);

        public void Dispose()
        {
            if (Interlocked.Exchange(ref _released, 1) == 0)
            {
                try { inner.Dispose(); }
                finally { release(); }
            }
        }
    }

    private Portal.Screencast AskToRecord(bool pointer) => PipeWireStream.Ask(_portal ?? throw new InvalidOperationException("Recording needs the desktop portal of your system."), pointer);

    public void PrepareRecording(bool pointer)
    {
        if (!_isWayland || !(_kdePictures is null || PipeWireStream.IsInstalled))
        {
            CancelRecording();
            return;
        }
        int generation;
        lock (_sharedGate)
        {
            // Ours is now the newest preparation: an older one still asking will find itself cancelled.
            generation = ++_prepareGeneration;
            if (_shared is { } old)
            {
                _shared = null;
                old.Remote.Dispose();
                old.Close();
            }
            _recordingStreams++;
        }
        Portal.Screencast prepared;
        try
        {
            // Under the same gate as a picture's cast, so the two never ask at the same time.
            lock (_stillGate)
                prepared = AskToRecord(pointer);
        }
        catch
        {
            lock (_sharedGate) _recordingStreams--;
            ResetStillDecline();
            throw;
        }
        bool cancelled;
        lock (_sharedGate)
        {
            _recordingStreams--;
            cancelled = generation != _prepareGeneration;
            if (!cancelled)
                _shared = prepared; // from here on the prepared cast in _shared guards pictures
        }
        if (cancelled)
        {
            // Cancelled while asking. This cast belongs to nobody now, but the answer may have been saved.
            prepared.Remote.Dispose();
            prepared.Close();
        }
        ResetStillDecline();
    }

    public void CancelRecording()
    {
        Portal.Screencast? unused;
        lock (_sharedGate)
        {
            _prepareGeneration++;
            unused = _shared;
            _shared = null;
        }
        unused?.Remote.Dispose();
        unused?.Close();
    }

    public IScreenStream OpenStream(Rectangle area, bool pointer)
    {
        if (!_isWayland)
            return new XReader(area, Everything);
        // Counted from the start, so a picture never slips in between taking the cast and opening the stream.
        lock (_sharedGate) _recordingStreams++;
        try
        {
            return OpenStreamCounted(area, pointer);
        }
        catch
        {
            lock (_sharedGate) _recordingStreams--;
            throw;
        }
    }

    private IScreenStream OpenStreamCounted(Rectangle area, bool pointer)
    {
        if (_kdePictures is not null && !PipeWireStream.IsInstalled && _kdePictures.OpenStream(area, pointer, Monitors) is { } pictures)
            return WrapRecording(pictures);
        Portal.Screencast? shared;
        lock (_sharedGate)
        {
            shared = _shared;
            _shared = null;
        }
        if (shared is null)
        {
            // Under the same gate as a picture's cast, so the two never ask at the same time.
            // A preparation may have published while waiting for that gate, so look again inside it.
            lock (_stillGate)
            {
                lock (_sharedGate)
                {
                    shared = _shared;
                    _shared = null;
                }
                shared ??= AskToRecord(pointer);
            }
        }
        if (_kdePictures is null)
            return WrapRecording(PipeWireStream.Open(shared, area, Monitors, TimeSpan.FromSeconds(8)));
        try
        {
            return WrapRecording(PipeWireStream.Open(shared, area, Monitors, TimeSpan.FromSeconds(3)));
        }
        catch (InvalidOperationException ex) when (_kdePictures.OpenStream(area, pointer, Monitors) is { } instead)
        {
            AppDiagnostics.LogWarning("linux.pipewire", ex.Message);
            return WrapRecording(instead);
        }
    }

    /// <summary>Reads an area of the screen again and again, through memory that is shared with the server where possible.</summary>
    private sealed class XReader : IScreenStream
    {
        private static readonly nuint AllPlanes = nuint.MaxValue;
        private const int ZPixmap = 2;

        private readonly X11 _x = X11.Open()!;
        private readonly Rectangle _area, _visible;
        private X11.Image* _image;
        private SharedMemory* _memory;

        public XReader(Rectangle area, Rectangle everything)
        {
            _area = area;
            _visible = Rectangle.Intersect(area, everything);
            if (_visible is { Width: > 0, Height: > 0 })
                _x.Use(Share);
        }

        public bool HasPointer => false;

        private void Share()
        {
            try
            {
                if (XShmQueryExtension(_x.Display) == 0)
                    return;
            }
            catch (DllNotFoundException)
            {
                return;
            }

            _memory = (SharedMemory*)System.Runtime.InteropServices.NativeMemory.AllocZeroed((nuint)sizeof(SharedMemory));
            _image = XShmCreateImage(_x.Display, XDefaultVisual(_x.Display, 0), (uint)XDefaultDepth(_x.Display, 0), ZPixmap, 0, _memory, (uint)_visible.Width, (uint)_visible.Height);
            if (_image != null)
            {
                _memory->Id = shmget(0, (nuint)_image->BytesPerLine * (nuint)_image->Height, 0x200 | 0x180);
                _memory->Address = _memory->Id < 0 ? -1 : shmat(_memory->Id, 0, 0);
                if (_memory->Address != -1)
                {
                    _image->Data = _memory->Address;
                    if (XShmAttach(_x.Display, _memory) != 0 && XSync(_x.Display, 0) >= 0)
                    {
                        // It goes away by itself once nobody uses it.
                        shmctl(_memory->Id, 0, 0);
                        return;
                    }
                }
            }

            Unshare();
        }

        private void Unshare()
        {
            if (_memory == null)
                return;
            if (_image != null)
            {
                if (_image->Data != 0)
                    XShmDetach(_x.Display, _memory);
                _image->Data = 0;
                XDestroyImage(_image);
                _image = null;
            }

            if (_memory->Address is not (0 or -1))
                shmdt(_memory->Address);
            System.Runtime.InteropServices.NativeMemory.Free(_memory);
            _memory = null;
        }

        public void CopyTo(Bitmap target)
        {
            if (_visible != _area)
                using (var graphics = Graphics.FromImage(target))
                    graphics.Clear(Color.Black);
            if (_visible is not { Width: > 0, Height: > 0 })
                return;
            var at = new Point(_visible.X - _area.X, _visible.Y - _area.Y);
            if (_image != null)
            {
                bool read = _x.Use(() => XShmGetImage(_x.Display, _x.Root, _image, _visible.X, _visible.Y, AllPlanes) != 0, out bool failed);
                if (read && !failed)
                {
                    Copy(_image, target, at, keepAlpha: false);
                    return;
                }

                // Through a network there is no shared memory, and that only shows now.
                _x.Use(Unshare);
            }

            nint image = _x.Use(() => (nint)XGetImage(_x.Display, _x.Root, _visible.X, _visible.Y, (uint)_visible.Width, (uint)_visible.Height, AllPlanes, ZPixmap));
            if (image == 0)
                throw new InvalidOperationException("The screen could not be read.");
            Copy((X11.Image*)image, target, at, keepAlpha: false);
            _x.Use(() => XDestroyImage((X11.Image*)image));
        }

        public void Dispose()
        {
            _x.Use(Unshare);
            _x.Dispose();
        }
    }

    // Windows

    private nint FrameOf(nint window)
    {
        for (int depth = 0; depth < 10; depth++)
        {
            if (XQueryTree(_x.Display, window, out var root, out var parent, out var children, out _) == 0)
                break;
            if (children != 0)
                XFree(children);
            if (parent == root || parent == 0)
                break;
            window = parent;
        }

        return window;
    }

    public IReadOnlyList<DesktopWindow> GetWindows() => _x.Use(() =>
    {
        var found = new List<DesktopWindow>();
        var all = _x.GetNumbers(_x.Root, "_NET_CLIENT_LIST_STACKING");
        // Not every window manager has that list, or has it from the start.
        if (all.Length == 0)
            all = _x.GetNumbers(_x.Root, "_NET_CLIENT_LIST");
        long desktop = _x.GetNumbers(_x.Root, "_NET_CURRENT_DESKTOP").FirstOrDefault();
        nint hidden = _x.Atom("_NET_WM_STATE_HIDDEN"), desktopType = _x.Atom("_NET_WM_WINDOW_TYPE_DESKTOP");
        foreach (nint window in all.Reverse())
        {
            if (_x.GetNumbers(window, "_NET_WM_STATE").Contains(hidden) || _x.GetNumbers(window, "_NET_WM_WINDOW_TYPE").Contains(desktopType)
                || _x.GetNumbers(window, "_NET_WM_DESKTOP") is [var on, ..] && on != desktop && (uint)on != uint.MaxValue
                || _x.GetBounds(window) is not { } bounds)
                continue;
            // The title bar is around it, and a shadow that the program draws itself is inside of it.
            if (_x.GetNumbers(window, "_NET_FRAME_EXTENTS") is [var left, var right, var top, var bottom])
                bounds = Rectangle.FromLTRB(bounds.Left - (int)left, bounds.Top - (int)top, bounds.Right + (int)right, bounds.Bottom + (int)bottom);
            if (_x.GetNumbers(window, "_GTK_FRAME_EXTENTS") is [var shadowLeft, var shadowRight, var shadowTop, var shadowBottom])
                bounds = Rectangle.FromLTRB(bounds.Left + (int)shadowLeft, bounds.Top + (int)shadowTop, bounds.Right - (int)shadowRight, bounds.Bottom - (int)shadowBottom);
            found.Add(new DesktopWindow(window, _x.GetText(window, "_NET_WM_NAME") ?? _x.GetText(window, "WM_NAME") ?? "", bounds, (int)_x.GetNumbers(window, "_NET_WM_PID").FirstOrDefault()));
        }

        return found;
    });

    public nint ActiveWindow => _x.Use(() => (nint)_x.GetNumbers(_x.Root, "_NET_ACTIVE_WINDOW").FirstOrDefault());
    public void Activate(nint window) => _x.Use(() =>
    {
        // The window manager doesn't give the keyboard to a free one.
        const int revertToParent = 2;
        if (_free.Contains(window))
            XSetInputFocus(_x.Display, window, revertToParent, 0);
        else
            _x.Send(window, "_NET_ACTIVE_WINDOW", 2, 0, 0);
    });

    public void SetClickThrough(nint window, bool on) => _x.Use(() =>
    {
        const int input = 2;
        var nothing = on ? XFixesCreateRegion(_x.Display, 0, 0) : 0;
        XFixesSetWindowShapeRegion(_x.Display, window, input, 0, 0, nothing);
        if (on)
            XFixesDestroyRegion(_x.Display, nothing);
    });

    public bool TipsTakeTheMouse => CosmicShortcuts.IsHere;

    public bool SetExcludedFromCapture(nint window, bool excluded) => false;

    public IDisposable? MakeInvisible(IReadOnlyList<nint> windows)
    {
        if (!BlendsWindows)
        {
            foreach (var window in windows)
                Shape(window, []);
            return new Undo(() =>
            {
                foreach (var window in windows)
                    Shape(window, _shapes.GetValueOrDefault(window));
            });
        }

        const string opacity = "_NET_WM_WINDOW_OPACITY";
        var before = _x.Use(() => windows.Where(_x.Exists).Select(window =>
        {
            var value = _x.GetNumbers(window, opacity);
            _x.SetNumbers(window, opacity, "CARDINAL", 0);
            return (Window: window, Value: value);
        }).ToList());
        return new Undo(() => _x.Use(() =>
        {
            foreach (var (window, value) in before.Where(entry => _x.Exists(entry.Window)))
                if (value.Length > 0)
                    _x.SetNumbers(window, opacity, "CARDINAL", value);
                else
                    _x.Delete(window, opacity);
        }));
    }

    public IDisposable? Flash(Rectangle area, Point[]? outline, bool isWindow, TimeSpan length, Func<TimeSpan, double> level)
        => BlendsWindows ? new LinuxFlash(area, outline, length, level) : null;

    private readonly List<nint> _free = [];
    private readonly HashSet<nint> _low = [];

    /// <summary>The window manager leaves it alone. Otherwise it would move it away from the panels, or to the middle.</summary>
    public void SetFree(nint window) => _x.Use(() =>
    {
        const int overrideRedirect = 1 << 9;
        var attributes = new int[28];
        attributes[22] = 1;
        _free.RemoveAll(free => !_x.Exists(free));
        if (_free.Contains(window))
            return;
        _free.Add(window);
        XChangeWindowAttributes(_x.Display, window, overrideRedirect, attributes);
    });

    /// <summary>
    /// KDE gives the mouse to the window on top, even where that one lets it through, and nobody has it any more when that
    /// one goes away. Like the toolbar does as soon as an area is dragged.
    /// </summary>
    public bool KeepsWindowsForMouse => _isWayland && KdeShortcuts.IsHere && _x.Use(() =>
    {
        const uint anyButton = 0x700;
        XQueryPointer(_x.Display, _x.Root, out _, out _, out _, out _, out _, out _, out uint state);
        return (state & anyButton) != 0;
    });

    public void SetBelow(nint window, nint other) => _x.Use(() =>
    {
        // Not below the other one itself, which the window manager may have put behind the windows of other apps.
        _free.RemoveAll(free => !_x.Exists(free));
        _low.IntersectWith(_free);
        _low.Add(window);
        XRaiseWindow(_x.Display, window);
        foreach (nint free in _free.Where(free => !_low.Contains(free)))
            XRaiseWindow(_x.Display, free);
        if (_isGnome.Value && !_showsAgain)
        {
            // It keeps them in the order they appeared in, whatever they ask for. So those on top appear once more.
            _showsAgain = true;
            Avalonia.Threading.Dispatcher.UIThread.Post(ShowUpperOnesAgain);
        }

        if (BlendsWindows && !_free.Contains(other))
            KeepClear(window, other);
    });

    /// <summary>
    /// A window that takes the keyboard belongs to the window manager, and those are always below the free ones. So this one
    /// gets a hole for it.
    /// </summary>
    private void KeepClear(nint window, nint other)
    {
        // One as large as the screen is see-through itself, and the pane would be all hole.
        if (Form.FromHandle(window) is not { } pane || Form.FromHandle(other) is not { } bar || bar.Bounds.Contains(pane.Bounds))
            return;
        void Cut(object? sender, EventArgs e)
        {
            if (!pane.IsDisposed && !bar.IsDisposed)
                SetShape(window, [.. Around(Rectangle.Inflate(bar.Bounds, -1, -1), Helpers.WindowsDockRenderer.SurfaceRadius, pane.Bounds)]);
        }

        Cut(null, EventArgs.Empty);
        bar.LocationChanged += Cut;
        bar.SizeChanged += Cut;
    }

    /// <summary>All of the area but a hole with round corners, counted from its top left.</summary>
    internal static IEnumerable<Rectangle> Around(Rectangle hole, int radius, Rectangle area)
    {
        var parts = new List<Rectangle> { Rectangle.FromLTRB(area.Left, area.Top, area.Right, hole.Top), Rectangle.FromLTRB(area.Left, hole.Bottom, area.Right, area.Bottom) };
        void Beside(int top, int bottom, int inset)
        {
            parts.Add(Rectangle.FromLTRB(area.Left, top, hole.Left + inset, bottom));
            parts.Add(Rectangle.FromLTRB(hole.Right - inset, top, area.Right, bottom));
        }

        for (int row = 0; row < radius; row++)
        {
            double up = radius - row - 0.5;
            int inset = (int)Math.Round(radius - Math.Sqrt(radius * radius - up * up));
            Beside(hole.Top + row, hole.Top + row + 1, inset);
            Beside(hole.Bottom - row - 1, hole.Bottom - row, inset);
        }

        Beside(hole.Top + radius, hole.Bottom - radius, 0);
        return parts.Select(part => Rectangle.Intersect(part, area)).Where(part => part is { Width: > 0, Height: > 0 }).Select(part => part with { X = part.X - area.X, Y = part.Y - area.Y });
    }

    private bool _showsAgain;

    private void ShowUpperOnesAgain() => _x.Use(() =>
    {
        _showsAgain = false;
        foreach (nint free in _free.Where(free => !_low.Contains(free) && _x.Exists(free)))
            if (XGetWindowAttributes(_x.Display, free, out var attributes) != 0 && attributes.MapState == 2)
            {
                XUnmapWindow(_x.Display, free);
                XMapWindow(_x.Display, free);
            }
    });

    /// <summary>GNOME and the desktops that use its window manager.</summary>
    private readonly Lazy<bool> _isGnome;

    private bool IsGnome() => _x.Use(() => _x.GetNumbers(_x.Root, "_NET_SUPPORTING_WM_CHECK") is [var manager, ..] && _x.GetText((nint)manager, "_NET_WM_NAME") is { } name
        && (name.Contains("GNOME", StringComparison.OrdinalIgnoreCase) || name.Contains("Mutter", StringComparison.OrdinalIgnoreCase)));

    /// <summary>
    /// A window as large as a monitor goes above the panels only as a full screen one. As a tool window it also comes
    /// without the animation that other windows get, which would be in the way of a capture.
    /// </summary>
    public void SetAboveEverything(nint window, Rectangle bounds)
    {
        if (_x.Use(() => _free.Contains(window) && XRaiseWindow(_x.Display, window) != 0))
            return;
        var monitors = _x.Use(() =>
        {
            var list = new List<Rectangle>();
            var all = XRRGetMonitors(_x.Display, _x.Root, 1, out int count);
            for (int i = 0; all != null && i < count; i++)
                list.Add(new Rectangle(all[i].X, all[i].Y, all[i].Width, all[i].Height));
            if (all != null)
                XRRFreeMonitors(all);
            return list;
        });
        _x.Use(() =>
        {
            var covered = monitors.Where(bounds.Contains).ToList();
            // On Wayland KDE says that a full screen window can be on several monitors, and then puts it on one.
            bool stretches = covered.Count > 1 && _isWayland && KdeShortcuts.IsHere;
            // GNOME only gives the whole screen to normal windows.
            _x.SetNumbers(window, "_NET_WM_WINDOW_TYPE", "ATOM", _x.Atom(stretches ? "_KDE_NET_WM_WINDOW_TYPE_CRITICAL_NOTIFICATION"
                : covered.Count > 0 && _isGnome.Value ? "_NET_WM_WINDOW_TYPE_NORMAL" : "_NET_WM_WINDOW_TYPE_UTILITY"));
            if (covered.Count == 0 || stretches)
                return;
            long Index(Func<Rectangle, int> edge) => monitors.IndexOf(covered.MinBy(edge));
            long[] around = [Index(area => area.Top), Index(area => -area.Bottom), Index(area => area.Left), Index(area => -area.Right)];
            long fullscreen = _x.Atom("_NET_WM_STATE_FULLSCREEN"), above = _x.Atom("_NET_WM_STATE_ABOVE");
            // Before it is shown the window manager reads the properties, and after that it wants to be asked.
            _x.SetNumbers(window, "_NET_WM_FULLSCREEN_MONITORS", "CARDINAL", around);
            // It takes them away when a window is hidden, so the one about the taskbar has to come back too.
            long[] hidden = Form.FromHandle(window) is { ShowInTaskbar: false } ? [_x.Atom("_NET_WM_STATE_SKIP_TASKBAR"), _x.Atom("_NET_WM_STATE_SKIP_PAGER")] : [];
            _x.SetNumbers(window, "_NET_WM_STATE", "ATOM", [.. _x.GetNumbers(window, "_NET_WM_STATE").Union([above, fullscreen, .. hidden])]);
            _x.Send(window, "_NET_WM_STATE", 1, fullscreen, 0, 1);
            // XFCE puts it over the others that are above everything only when this comes last.
            _x.Send(window, "_NET_WM_STATE", 0, above, 0, 1);
            _x.Send(window, "_NET_WM_STATE", 1, above, 0, 1);
            _x.Send(window, "_NET_WM_FULLSCREEN_MONITORS", [.. around, 1]);
        });
    }

    private readonly System.Collections.Concurrent.ConcurrentDictionary<nint, IReadOnlyList<Rectangle>> _shapes = [];

    public void SetShape(nint window, IReadOnlyList<Rectangle> parts)
    {
        _shapes[window] = parts;
        Shape(window, parts);
    }

    /// <summary>Only these parts of it are there. All of it again with null.</summary>
    private void Shape(nint window, IReadOnlyList<Rectangle>? parts) => _x.Use(() =>
    {
        const int bounding = 0;
        if (!_x.Exists(window))
            return;
        if (parts is null)
        {
            XFixesSetWindowShapeRegion(_x.Display, window, bounding, 0, 0, 0);
            return;
        }

        short[] areas = [.. parts.SelectMany(part => new[] { (short)part.X, (short)part.Y, (short)part.Width, (short)part.Height })];
        fixed (short* first = areas)
        {
            var region = XFixesCreateRegion(_x.Display, (nint)first, parts.Count);
            XFixesSetWindowShapeRegion(_x.Display, window, bounding, 0, 0, region);
            XFixesDestroyRegion(_x.Display, region);
        }
    });

    public void SetOwner(nint window, nint owner) => _x.Use(() => _x.SetNumbers(window, "WM_TRANSIENT_FOR", "WINDOW", owner));

    public IReadOnlyList<Rectangle> GetWindowParts(nint window, Point point)
        => _isWayland || _portal is null || GetWindows().FirstOrDefault(other => other.Handle == window) is not { ProcessId: > 0 } found ? [] : _portal.GetParts(found.ProcessId, point);

    // Keys and mouse

    public IDisposable? RegisterHotkey(uint modifiers, uint key, Action pressed, string? name = null)
        => _isWayland ? name is null ? null : _shortcuts.Add(modifiers, key, pressed, name) : _input.Grab(modifiers, key, pressed);

    public IDisposable? WatchInput(Action<Point, MouseButtons, bool> mouse, Action<uint, uint, string?> key) => _isWayland ? null : _input.Watch(mouse, key);

    public bool IsKeyDown(uint key) => _x.Use(() =>
    {
        const uint left = 1, right = 2, middle = 4;
        if (key is left or right or middle)
        {
            XQueryPointer(_x.Display, _x.Root, out _, out _, out _, out _, out _, out _, out uint mask);
            return (mask & (key == left ? 0x100u : key == right ? 0x400u : 0x200u)) != 0;
        }

        var keys = stackalloc byte[32];
        XQueryKeymap(_x.Display, keys);
        bool Down(uint one) => _x.KeyCode(one) is var code && code != 0 && IsSet(code);
        bool IsSet(byte code) => (keys[code / 8] & 1 << code % 8) != 0;
        return key switch { 0x10 => Down(0xA0) || Down(0xA1), 0x11 => Down(0xA2) || Down(0xA3), 0x12 => Down(0xA4) || Down(0xA5), _ => Down(key) };
    });

    /// <summary>Wayland lets no program scroll another one.</summary>
    public bool CanScrollWheel => !_isWayland;

    private int _turned;

    public void ScrollWheel(int amount) => _x.Use(() =>
    {
        const int notch = 120;
        _turned = Math.Sign(_turned) == -Math.Sign(amount) ? amount : _turned + amount;
        uint button = amount > 0 ? 4u : 5u;
        for (; Math.Abs(_turned) >= notch; _turned -= Math.Sign(_turned) * notch)
        {
            XTestFakeButtonEvent(_x.Display, button, 1, 0);
            XTestFakeButtonEvent(_x.Display, button, 0, 0);
        }

        XFlush(_x.Display);
    });

    // Everything else

    public IDisposable KeepAwake(string reason) => _portal?.KeepAwake(reason) ?? new Undo(() => { });

    public void Notify(string title, string text) => _portal?.Notify(title, text);

    /// <summary>As https://specifications.freedesktop.org/trash-spec describes it.</summary>
    public void ShowInFolder(string path)
    {
        // Not every file manager can select a file for others.
        if (_portal?.ShowInFolder(path) != true)
            Process.Start(new ProcessStartInfo(Path.GetDirectoryName(Path.GetFullPath(path))!) { UseShellExecute = true })?.Dispose();
    }

    public void MoveToTrash(string path)
    {
        string home = Environment.GetEnvironmentVariable("XDG_DATA_HOME") is { Length: > 0 } data ? data : Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), ".local", "share");
        string trash = Path.Combine(home, "Trash");
        MoveToTrash(path, trash, DateTime.Now);
    }

    internal static void MoveToTrash(string path, string trash, DateTime now)
    {
        string files = Directory.CreateDirectory(Path.Combine(trash, "files")).FullName, info = Directory.CreateDirectory(Path.Combine(trash, "info")).FullName;
        string name = Path.GetFileNameWithoutExtension(path), extension = Path.GetExtension(path);
        for (int number = 1; ; number++)
        {
            string free = number == 1 ? name + extension : $"{name} {number}{extension}", note = Path.Combine(info, free + ".trashinfo");
            try
            {
                // Making the note reserves the name, also from other programs.
                using var writer = new StreamWriter(new FileStream(note, FileMode.CreateNew));
                writer.Write($"[Trash Info]\nPath={string.Join('/', Path.GetFullPath(path).Split('/').Select(Uri.EscapeDataString))}\nDeletionDate={now:yyyy-MM-ddTHH:mm:ss}\n");
            }
            catch (IOException) when (File.Exists(note))
            {
                continue;
            }

            try
            {
                File.Move(path, Path.Combine(files, free));
                return;
            }
            catch
            {
                File.Delete(note);
                throw;
            }
        }
    }

    // Look

    public void SetShadow(nint window, int width) => _x.Use(() => _x.SetNumbers(window, "_GTK_FRAME_EXTENTS", "CARDINAL", width, width, width, width));

    /// <summary>GNOME only has the one for closing, and people can change that. Its setting is also there on other desktops, where nobody means it.</summary>
    public string WindowButtons => GnomeShortcuts.IsHere && _portal?.ReadSetting("org.gnome.desktop.wm.preferences", "button-layout") is { Type: Tmds.DBus.Protocol.VariantValueType.String } order && order.GetString().Contains(':')
        ? order.GetString() : ":minimize,maximize,close";

    public bool IsDark
    {
        get
        {
            uint? scheme = _portal?.ReadSetting("org.freedesktop.appearance", "color-scheme")?.GetUInt32(); // 1 dark, 2 light, 0 not said
            if (scheme is 1 or 2)
                return scheme == 1;
            // XFCE only knows the name of its theme.
            string? theme = (Environment.GetEnvironmentVariable("XDG_CURRENT_DESKTOP") ?? "").Contains("XFCE", StringComparison.OrdinalIgnoreCase) ? Read("xfconf-query", "-c", "xsettings", "-p", "/Net/ThemeName")
                : scheme is null ? Read("gsettings", "get", "org.gnome.desktop.interface", "gtk-theme") : null;
            return theme?.Contains("dark", StringComparison.OrdinalIgnoreCase) == true;
        }
    }

    public Color? Accent
    {
        get
        {
            if (_portal?.ReadSetting("org.freedesktop.appearance", "accent-color") is not { Count: 3 } parts)
                return null;
            double Part(int index) => parts.GetItem(index).GetDouble();
            // Outside of 0 to 1 means that there is none.
            if (Enumerable.Range(0, 3).Any(index => Part(index) is < 0 or > 1))
                return null;
            return Color.FromArgb((int)Math.Round(Part(0) * 255), (int)Math.Round(Part(1) * 255), (int)Math.Round(Part(2) * 255));
        }
    }

    public bool ReducesMotion => _portal?.ReadSetting("org.gnome.desktop.interface", "enable-animations") is { Type: Tmds.DBus.Protocol.VariantValueType.Bool } animations && !animations.GetBool();

    public event Action? LookChanged;

    /// <summary>Without the files it shares with other programs, and without what is only reserved.</summary>
    public long MemoryInUse => File.ReadLines("/proc/self/status").FirstOrDefault(line => line.StartsWith("RssAnon:", StringComparison.Ordinal)) is { } line
        && long.TryParse(line.AsSpan(8).Trim(" \tkB"), out long kilobytes) ? kilobytes * 1024 : Environment.WorkingSet;

    public void GiveBackMemory()
    {
        try
        {
            malloc_trim(0);
        }
        catch (EntryPointNotFoundException)
        {
            // only the C library of GNU has it
        }
    }

    [DllImport("libc")] private static extern int malloc_trim(nint keep);

    public string? WallpaperPath
    {
        get
        {
            string home = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
            string kde = Path.Combine(home, ".config", "plasma-org.kde.plasma.desktop-appletsrc");
            string? found = (Environment.GetEnvironmentVariable("XDG_CURRENT_DESKTOP") ?? "").Contains("KDE", StringComparison.OrdinalIgnoreCase) && File.Exists(kde)
                ? File.ReadLines(kde).FirstOrDefault(line => line.StartsWith("Image=", StringComparison.Ordinal))?["Image=".Length..]
                : Read("gsettings", "get", "org.gnome.desktop.background", IsDark ? "picture-uri-dark" : "picture-uri")?.Trim().Trim('\'');
            if (string.IsNullOrEmpty(found))
                return null;
            string path = Portal.ToPath(found);
            return File.Exists(path) ? path : null;
        }
    }

    internal static string? Read(string program, params string[] arguments)
    {
        try
        {
            using var process = Process.Start(new ProcessStartInfo(program, arguments) { RedirectStandardOutput = true, RedirectStandardError = true });
            var text = process!.StandardOutput.ReadToEndAsync();
            if (process.WaitForExit(1000))
                return process.ExitCode == 0 ? text.Result : null;
            process.Kill();
            return null;
        }
        catch (System.ComponentModel.Win32Exception)
        {
            return null;
        }
    }
}

/// <summary>Keys and clicks from the whole desktop, on a connection of its own that a thread listens to.</summary>
internal sealed unsafe class XInput
{
    private const uint Lock = 2, NumLock = 16;
    private static readonly uint[] Locks = [0, Lock, NumLock, Lock | NumLock];

    private readonly Lazy<X11> _connection;
    private readonly ConcurrentDictionary<(byte Code, uint Modifiers), Action> _grabs = [];
    private sealed record Watcher(Action<Point, MouseButtons, bool> Mouse, Action<uint, uint, string?> Key);
    private volatile Watcher? _watcher;
    private int _inputOpcode;

    public XInput() => _connection = new(() =>
    {
        var x = X11.Open()!;
        new Thread(() => Listen(x)) { IsBackground = true, Name = "X input" }.Start();
        return x;
    });

    private static uint ToX(uint modifiers) => ((modifiers & 1) != 0 ? 8u : 0) | ((modifiers & 2) != 0 ? 4u : 0) | ((modifiers & 4) != 0 ? 1u : 0) | ((modifiers & 8) != 0 ? 64u : 0);

    public IDisposable? Grab(uint modifiers, uint key, Action pressed)
    {
        var x = _connection.Value;
        byte code = x.Use(() => x.KeyCode(key));
        var id = (code, ToX(modifiers));
        if (code == 0 || !_grabs.TryAdd(id, pressed))
            return null;
        var release = new Undo(() =>
        {
            _grabs.TryRemove(id, out _);
            x.Use(() => Array.ForEach(Locks, locks => XUngrabKey(x.Display, code, id.Item2 | locks, x.Root)));
        });
        // Caps Lock and Num Lock count as held keys too.
        x.Use(() =>
        {
            Array.ForEach(Locks, locks => XGrabKey(x.Display, code, id.Item2 | locks, x.Root, 0, 1, 1));
            return true;
        }, out bool taken);
        if (!taken)
            return release;
        release.Dispose();
        return null;
    }

    public IDisposable? Watch(Action<Point, MouseButtons, bool> mouse, Action<uint, uint, string?> key)
    {
        try
        {
            var x = _connection.Value;
            int major = 2, minor = 0;
            if (!x.Use(() => XQueryExtension(x.Display, "XInputExtension", out _inputOpcode, out _, out _) != 0 && XIQueryVersion(x.Display, ref major, ref minor) == 0))
                return null;
            _watcher = new Watcher(mouse, key);
            Select(x, 1 << 13 | 1 << 14 | 1 << 15 | 1 << 16);
            return new Undo(() =>
            {
                _watcher = null;
                Select(x, 0);
            });
        }
        catch (DllNotFoundException)
        {
            return null;
        }
    }

    /// <summary>Raw key and button events of the root window: they come whichever program has them.</summary>
    private static void Select(X11 x, int events) => x.Use(() =>
    {
        const int allMasters = 1;
        int wanted = events;
        var mask = new EventMask { Device = allMasters, Length = 4, Mask = (nint)(&wanted) };
        XISelectEvents(x.Display, x.Root, &mask, 1);
    });

    private void Listen(X11 x)
    {
        int file = XConnectionNumber(x.Display);
        while (true)
        {
            // Answers to others can bring events along, and then nothing new arrives here. So it also looks by itself.
            WaitForInput(file, _grabs.IsEmpty && _watcher is null ? 1000 : 50);
            var calls = x.Use(() =>
            {
                List<Action>? found = null;
                while (XPending(x.Display) > 0)
                {
                    XNextEvent(x.Display, out var e);
                    if (Read(x, ref e) is { } call)
                        (found ??= []).Add(call);
                }

                return found;
            });
            // Not while the connection is in use.
            foreach (var call in calls ?? [])
                call();
        }
    }

    private (uint Key, nint Time) _released;

    private Action? Read(X11 x, ref XEvent e)
    {
        if (e.Type == KeyRelease)
        {
            _released = (e.Key.KeyCode, e.Key.Time);
            return null;
        }

        // A key that is held repeats: it is let go and pressed again at the same moment.
        if (e.Type == KeyPress && _released == (e.Key.KeyCode, e.Key.Time))
            return null;
        if (e.Type == KeyPress)
            return _grabs.GetValueOrDefault(((byte)e.Key.KeyCode, e.Key.State & (1 | 4 | 8 | 64)));
        if (e.Type != GenericEvent || e.Cookie.Extension != _inputOpcode || _watcher is not { } watcher || XGetEventData(x.Display, ref e) == 0)
            return null;
        try
        {
            var raw = *(RawInput*)e.Cookie.Data;
            const int keyPress = 13, buttonPress = 15, buttonRelease = 16;
            XQueryPointer(x.Display, x.Root, out _, out _, out int left, out int top, out _, out _, out uint state);
            if (raw.EventType is buttonPress or buttonRelease)
            {
                var button = raw.Detail switch { 1 => MouseButtons.Left, 2 => MouseButtons.Middle, 3 => MouseButtons.Right, _ => MouseButtons.None };
                if (button == MouseButtons.None)
                    return null; // the wheel is buttons too
                bool down = raw.EventType == buttonPress;
                return () => watcher.Mouse(new Point(left, top), button, down);
            }

            if (raw.EventType != keyPress)
                return null;
            uint modifiers = ((state & 8) != 0 ? 1u : 0) | ((state & 4) != 0 ? 2u : 0) | ((state & 1) != 0 ? 4u : 0) | ((state & 64) != 0 ? 8u : 0);
            int group = (int)(state >> 13 & 3);
            nint plain = XkbKeycodeToKeysym(x.Display, (byte)raw.Detail, group, 0), shifted = XkbKeycodeToKeysym(x.Display, (byte)raw.Detail, group, (state & 1) != 0 ? 1 : 0);
            uint key = KeySymbols.ToKey(plain);
            if (key == 0)
                key = KeySymbols.ToKey(XkbKeycodeToKeysym(x.Display, (byte)raw.Detail, 0, 0));
            string? text = KeySymbols.ToText(shifted);
            if (text is not null && (state & Lock) != 0 && char.IsLetter(text, 0))
                text = (state & 1) != 0 ? text.ToLowerInvariant() : text.ToUpperInvariant();
            return () => watcher.Key(modifiers, key, text);
        }
        finally
        {
            XFreeEventData(x.Display, ref e);
        }
    }
}

/// <summary>Collects the shortcuts, because Wayland desktops want to hear all of them at once.</summary>
internal sealed class PortalShortcuts(Portal? portal)
{
    private readonly Dictionary<string, (uint Modifiers, uint Key, Action Pressed)> _all = [];
    private System.Threading.Timer? _soon;
    private KdeShortcuts? _kde;

    public IDisposable? Add(uint modifiers, uint key, Action pressed, string name)
    {
        if (portal is null)
            return null;
        if (KdeShortcuts.IsHere)
            return (_kde ??= portal.OpenKdeShortcuts()).Add(modifiers, key, pressed, name, Describe(name));
        lock (_all)
        {
            _all[name] = (modifiers, key, pressed);
            BindSoon();
        }

        return new Undo(() =>
        {
            lock (_all)
            {
                _all.Remove(name);
                BindSoon();
            }
        });
    }

    private void BindSoon()
    {
        _soon ??= new System.Threading.Timer(_ => Bind());
        _soon.Change(500, Timeout.Infinite);
    }

    private void Bind()
    {
        List<(string, string, string?, Action)> list;
        lock (_all)
            list = _all.Select(entry => (entry.Key, Describe(entry.Key), KeySymbols.ToTrigger(entry.Value.Modifiers, entry.Value.Key), entry.Value.Pressed)).ToList();
        // A copy from a build folder must not take over what belongs to the installed one.
        Func<IReadOnlyList<(string, string, string)>, bool>? set = UninstallService.IsDevelopmentCopy ? null
            : GnomeShortcuts.IsHere ? GnomeShortcuts.Set
            : CosmicShortcuts.IsHere ? CosmicShortcuts.Set
            : null;
        if (set is not null && !portal!.HasShortcuts)
        {
            if (!portal.ListenForShortcuts(list) || !set([.. list.Where(shortcut => shortcut.Item3 is not null).Select(shortcut => (shortcut.Item1, shortcut.Item2, shortcut.Item3!))]))
                AppDiagnostics.LogWarning("linux.shortcuts", "The settings of the desktop did not take the shortcuts.");
            return;
        }

        set?.Invoke([]); // from before the desktop was updated
        if (list.Count > 0 && !portal!.BindShortcuts(list))
            AppDiagnostics.LogWarning("linux.shortcuts", "The desktop did not take the shortcuts.");
    }

    private static string Describe(string name) => LocalizationService.Translate(name switch
    {
        "capture" => "Capture",
        "ocr" => "Text capture",
        "picker" => "Color picker",
        "scan" => "Scan code",
        "ruler" => "Ruler",
        "sticker" => "Sticker",
        "gif" => "Record",
        "fullscreen" => "Fullscreen",
        "active-window" => "Active window",
        "scroll-capture" => "Scroll capture",
        "ai-redirect" => "AI redirect",
        "center" => "Center",
        "freeform" => "Freeform select",
        "last-region" => "Last region",
        "pin-last" => "Pin last capture",
        "recent" => "Recent captures",
        "record-gif" => "Record GIF",
        "toolbar" => "Capture toolbar",
        "copy-only" => "Copy only",
        _ => name
    });
}
