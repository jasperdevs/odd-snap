using System.Collections.Concurrent;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using OddSnap.Toolkit;
using static OddSnap.Platform.Mac.ObjC;

namespace OddSnap.Platform.Mac;

/// <summary>Pictures of the screen and the sound of the Mac, through ScreenCaptureKit.</summary>
internal static unsafe class MacScreen
{
    private const string Kit = "ScreenCaptureKit";
    private const uint Bgra = 0x42475241;
    private static readonly TimeSpan Patience = TimeSpan.FromSeconds(5);
    private static readonly ConcurrentDictionary<uint, bool> Hidden = [];

    /// <summary>How many of our pixels are one point of macOS.</summary>
    public static double Factor => Screens.All[0].Scale;

    private static bool HasScreenshots => OperatingSystem.IsMacOSVersionAtLeast(14);

    public static void Exclude(uint window, bool excluded)
    {
        if (excluded)
            Hidden[window] = true;
        else
            Hidden.TryRemove(window, out _);
    }

    /// <summary>What can be captured now. The caller owns it.</summary>
    private static nint GetContent() => Await(answer => Send(Class("SCShareableContent", Kit), "getShareableContentExcludingDesktopWindows:onScreenWindowsOnly:completionHandler:", 0, 1, answer), Patience);

    private sealed record Part(nint Filter, Area Source, Rectangle Target);

    /// <summary>For every display that shows some of the area: what to read of it, and where that goes in the picture.</summary>
    private static List<Part> Split(nint content, Rectangle area)
    {
        var parts = new List<Part>();
        var hidden = List([.. Items(Send(content, "windows")).Where(window => Hidden.ContainsKey((uint)Send(window, "windowID")))]);
        foreach (var display in Items(Send(content, "displays")))
        {
            var frame = Bounds(display, "frame");
            var pixels = Rectangle.Round(new RectangleF((float)(frame.X * Factor), (float)(frame.Y * Factor), (float)(frame.Width * Factor), (float)(frame.Height * Factor)));
            var shared = Rectangle.Intersect(pixels, area);
            if (shared is not { Width: > 0, Height: > 0 })
                continue;
            var filter = Send(Send(Class("SCContentFilter", Kit), "alloc"), "initWithDisplay:excludingWindows:", display, hidden);
            parts.Add(new Part(filter, new Area((shared.X - pixels.X) / Factor, (shared.Y - pixels.Y) / Factor, shared.Width / Factor, shared.Height / Factor),
                shared with { X = shared.X - area.X, Y = shared.Y - area.Y }));
        }

        return parts;
    }

    private static nint Configure(Size size, Area? source, bool pointer)
    {
        var configuration = New(Class("SCStreamConfiguration", Kit));
        Send(configuration, "setWidth:", size.Width);
        Send(configuration, "setHeight:", size.Height);
        Send(configuration, "setPixelFormat:", (nint)Bgra);
        Send(configuration, "setShowsCursor:", pointer);
        if (source is { } area)
            Send(configuration, "setSourceRect:", area);
        return configuration;
    }

    private static nint Shoot(nint filter, nint configuration)
        => Await(answer => Send(Class("SCScreenshotManager", Kit), "captureImageWithFilter:configuration:completionHandler:", filter, configuration, answer), Patience);

    public static Bitmap Capture(Rectangle area) => Pool(() =>
    {
        var picture = new Bitmap(area.Width, area.Height, PixelFormat.Format32bppArgb);
        if (!HasScreenshots)
        {
            const uint onScreen = 1, bestResolution = 8;
            Draw(CGWindowListCreateImage(new Area(area.X / Factor, area.Y / Factor, area.Width / Factor, area.Height / Factor), onScreen, 0, bestResolution), picture, new Rectangle(0, 0, area.Width, area.Height));
            MakeOpaque(picture);
            return picture;
        }

        var content = GetContent();
        try
        {
            foreach (var part in Split(content, area))
            {
                var configuration = Configure(part.Target.Size, part.Source, pointer: false);
                Draw(Shoot(part.Filter, configuration), picture, part.Target);
                Release(configuration);
                Release(part.Filter);
            }

            MakeOpaque(picture);
            return picture;
        }
        catch
        {
            picture.Dispose();
            throw;
        }
        finally
        {
            Release(content);
        }
    });

    /// <summary>What an app may see without being allowed to capture the screen: its own windows and the wallpaper.</summary>
    internal static Bitmap CaptureOwnWindows(Rectangle area) => Pool(() =>
    {
        const uint onScreen = 1, bestResolution = 8;
        return ToBitmap(CGWindowListCreateImage(new Area(area.X / Factor, area.Y / Factor, area.Width / Factor, area.Height / Factor), onScreen, 0, bestResolution));
    });

    /// <summary>One window with its see-through corners, whatever is in front of it.</summary>
    public static Bitmap? CaptureWindow(uint window) => Pool(() =>
    {
        if (!HasScreenshots)
        {
            const uint includingWindow = 8, withoutShadow = 1, bestResolution = 8;
            var image = CGWindowListCreateImage(new Area(double.PositiveInfinity, double.PositiveInfinity, 0, 0), includingWindow, window, withoutShadow | bestResolution);
            return image == 0 ? null : ToBitmap(image);
        }

        var content = GetContent();
        try
        {
            var found = Items(Send(content, "windows")).FirstOrDefault(one => (uint)Send(one, "windowID") == window);
            if (found == 0)
                return null;
            var frame = Bounds(found, "frame");
            var filter = Send(Send(Class("SCContentFilter", Kit), "alloc"), "initWithDesktopIndependentWindow:", found);
            var configuration = Configure(new Size((int)Math.Round(frame.Width * Factor), (int)Math.Round(frame.Height * Factor)), null, pointer: false);
            Send(configuration, "setIgnoreShadowsSingleWindow:", true);
            var picture = ToBitmap(Shoot(filter, configuration));
            Release(configuration);
            Release(filter);
            return picture;
        }
        finally
        {
            Release(content);
        }
    });

    // From the pictures of macOS to ours

    /// <summary>Takes over the picture of macOS, and gives it back.</summary>
    private static Bitmap ToBitmap(nint image)
    {
        var picture = new Bitmap((int)CGImageGetWidth(image), (int)CGImageGetHeight(image), PixelFormat.Format32bppArgb);
        Draw(image, picture, new Rectangle(0, 0, picture.Width, picture.Height));
        return picture;
    }

    private static void Draw(nint image, Bitmap target, Rectangle area)
    {
        if (image == 0)
            throw new InvalidOperationException("macOS did not give a picture of the screen.");
        var data = target.LockBits(area, ImageLockMode.ReadWrite, PixelFormat.Format32bppArgb);
        // In the colors of the image itself, so that nothing is converted.
        var space = CGImageGetColorSpace(image);
        bool ownSpace = space == 0 || CGColorSpaceGetModel(space) != 1;
        if (ownSpace)
            space = CGColorSpaceCreateDeviceRGB();
        const uint premultipliedFirst = 2, littleEndian = 2 << 12;
        var context = CGBitmapContextCreate(data.Scan0, (nuint)area.Width, (nuint)area.Height, 8, (nuint)data.Stride, space, premultipliedFirst | littleEndian);
        CGContextSetBlendMode(context, 17); // replaces what is there
        CGContextDrawImage(context, new Area(0, 0, area.Width, area.Height), image);
        CGContextRelease(context);
        if (ownSpace)
            Release(space);
        Release(image);
        for (int y = 0; y < area.Height; y++)
        {
            var row = (uint*)(data.Scan0 + y * data.Stride);
            for (int x = 0; x < area.Width; x++)
            {
                uint color = row[x], alpha = color >> 24;
                if (alpha is not (0 or 255))
                    row[x] = alpha << 24 | Math.Min(255, (color >> 16 & 255) * 255 / alpha) << 16 | Math.Min(255, (color >> 8 & 255) * 255 / alpha) << 8 | Math.Min(255, (color & 255) * 255 / alpha);
            }
        }

        target.UnlockBits(data);
    }

    private static void MakeOpaque(Bitmap picture)
    {
        var data = picture.LockBits(new Rectangle(0, 0, picture.Width, picture.Height), ImageLockMode.ReadWrite, PixelFormat.Format32bppArgb);
        for (int y = 0; y < picture.Height; y++)
        {
            var row = (uint*)(data.Scan0 + y * data.Stride);
            for (int x = 0; x < picture.Width; x++)
                row[x] |= 0xFF000000;
        }

        picture.UnlockBits(data);
    }

    public static PointerPicture? GetPointer(Point position) => Pool(() =>
    {
        var cursor = Send(Class("NSCursor", "AppKit"), "currentSystemCursor");
        var image = cursor == 0 ? 0 : Send(cursor, "image");
        if (image == 0)
            return null;
        // The largest version it has, for the size that it has on the screen.
        var spot = Place(cursor, "hotSpot");
        var size = Place(image, "size");
        var pixels = Send(image, "CGImageForProposedRect:context:hints:", 0, 0, 0);
        if (pixels == 0)
            return null;
        var picture = new Bitmap((int)Math.Round(size.X * Factor), (int)Math.Round(size.Y * Factor), PixelFormat.Format32bppArgb);
        Draw(Retain(pixels), picture, new Rectangle(0, 0, picture.Width, picture.Height));
        return new PointerPicture(picture, new Point((int)Math.Round(spot.X * Factor), (int)Math.Round(spot.Y * Factor)), position);
    });

    // Many pictures, and sound

    private delegate void Received(nint sample);
    private static readonly ConcurrentDictionary<nint, Received> Receivers = [];
    private static readonly Lazy<nint> ReceiverClass = new(() => DefineClass("OddSnapStreamOutput", "stream:didOutputSampleBuffer:ofType:", (nint)(delegate* unmanaged<nint, nint, nint, nint, nint, void>)&Receive, "v@:@@q"));

    [UnmanagedCallersOnly]
    private static void Receive(nint self, nint selector, nint stream, nint sample, nint kind)
    {
        try
        {
            if (Receivers.TryGetValue(self, out var received))
                received(sample);
        }
        catch (Exception ex)
        {
            Services.AppDiagnostics.LogError("mac.stream", ex);
        }
    }

    /// <summary>A running stream of ScreenCaptureKit.</summary>
    private sealed class Stream : IDisposable
    {
        private readonly nint _stream, _receiver, _queue;

        public Stream(nint filter, nint configuration, nint kind, Received received)
        {
            _receiver = New(ReceiverClass.Value);
            Receivers[_receiver] = received;
            _queue = dispatch_queue_create("com.jasperdevs.oddsnap.stream", 0);
            _stream = Send(Send(Class("SCStream", Kit), "alloc"), "initWithFilter:configuration:delegate:", filter, configuration, 0);
            nint error = 0;
            if (!Is(_stream, "addStreamOutput:type:sampleHandlerQueue:error:", _receiver, kind, _queue, (nint)(&error)))
                throw new InvalidOperationException(Problem(error));
            AwaitDone(answer => Send(_stream, "startCaptureWithCompletionHandler:", answer), Patience);
        }

        public void Dispose()
        {
            try
            {
                AwaitDone(answer => Send(_stream, "stopCaptureWithCompletionHandler:", answer), Patience);
            }
            catch (Exception ex) when (ex is TimeoutException or AggregateException or InvalidOperationException)
            {
                // The user can also stop it in the menu bar.
            }

            Receivers.TryRemove(_receiver, out _);
            Release(_stream);
            Release(_receiver);
            dispatch_release(_queue);
        }
    }

    public static IScreenStream OpenStream(Rectangle area, bool pointer) => new ScreenStream(area, pointer);

    private sealed class ScreenStream : IScreenStream
    {
        private readonly List<Stream> _streams = [];
        private readonly object _gate = new();
        private readonly Bitmap _latest;
        private readonly CountdownEvent _first;

        public ScreenStream(Rectangle area, bool pointer)
        {
            HasPointer = pointer;
            _latest = new Bitmap(area.Width, area.Height, PixelFormat.Format32bppArgb);
            using (var graphics = Graphics.FromImage(_latest))
                graphics.Clear(Color.Black);
            var opening = Pool(() =>
            {
                var content = GetContent();
                try
                {
                    return Split(content, area);
                }
                finally
                {
                    Release(content);
                }
            });
            _first = new CountdownEvent(Math.Max(1, opening.Count));
            try
            {
                Pool(() =>
                {
                    foreach (var part in opening)
                    {
                        bool isFirst = true;
                        var configuration = Configure(part.Target.Size, part.Source, pointer);
                        Send(configuration, "setMinimumFrameInterval:", new Time(1, 60, 1, 0));
                        Send(configuration, "setQueueDepth:", 5);
                        _streams.Add(new Stream(part.Filter, configuration, 0, sample =>
                        {
                            // Without a picture it only says that nothing has changed.
                            var pixels = CMSampleBufferGetImageBuffer(sample);
                            if (pixels == 0)
                                return;
                            Take(pixels, part.Target);
                            if (isFirst)
                                _first.Signal();
                            isFirst = false;
                        }));
                        Release(configuration);
                        Release(part.Filter);
                    }
                });
                _first.Wait(TimeSpan.FromSeconds(3));
            }
            catch
            {
                Dispose();
                throw;
            }
        }

        public bool HasPointer { get; }

        private void Take(nint pixels, Rectangle target)
        {
            const ulong readOnly = 1;
            CVPixelBufferLockBaseAddress(pixels, readOnly);
            var from = CVPixelBufferGetBaseAddress(pixels);
            nint stride = (nint)CVPixelBufferGetBytesPerRow(pixels);
            int width = Math.Min(target.Width, (int)CVPixelBufferGetWidth(pixels)), height = Math.Min(target.Height, (int)CVPixelBufferGetHeight(pixels));
            lock (_gate)
            {
                var data = _latest.LockBits(target, ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
                for (int y = 0; y < height; y++)
                {
                    var source = (uint*)(from + y * stride);
                    var row = (uint*)(data.Scan0 + y * (nint)data.Stride);
                    for (int x = 0; x < width; x++)
                        row[x] = source[x] | 0xFF000000;
                }

                _latest.UnlockBits(data);
            }

            CVPixelBufferUnlockBaseAddress(pixels, readOnly);
        }

        public void CopyTo(Bitmap target)
        {
            lock (_gate)
            {
                var area = new Rectangle(0, 0, Math.Min(target.Width, _latest.Width), Math.Min(target.Height, _latest.Height));
                var from = _latest.LockBits(area, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
                var to = target.LockBits(area, ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
                for (int y = 0; y < area.Height; y++)
                    Buffer.MemoryCopy((void*)(from.Scan0 + y * from.Stride), (void*)(to.Scan0 + y * to.Stride), area.Width * 4, area.Width * 4);
                target.UnlockBits(to);
                _latest.UnlockBits(from);
            }
        }

        public void Dispose()
        {
            foreach (var stream in _streams)
                stream.Dispose();
            _streams.Clear();
            lock (_gate)
                _latest.Dispose();
        }
    }

    /// <summary>Everything that the Mac plays, except for what OddSnap plays itself.</summary>
    /// <param name="received">Gets the samples of the left and the right side.</param>
    public static IDisposable OpenSound(int rate, Action<nint, nint, int> received) => Pool(() =>
    {
        var content = GetContent();
        try
        {
            // There is only sound together with a display, so this one is made as small and slow as possible.
            var display = Items(Send(content, "displays")).First();
            var filter = Send(Send(Class("SCContentFilter", Kit), "alloc"), "initWithDisplay:excludingWindows:", display, List());
            var configuration = Configure(new Size(2, 2), null, pointer: false);
            Send(configuration, "setMinimumFrameInterval:", new Time(1, 1, 1, 0));
            Send(configuration, "setCapturesAudio:", true);
            Send(configuration, "setExcludesCurrentProcessAudio:", true);
            Send(configuration, "setSampleRate:", rate);
            Send(configuration, "setChannelCount:", 2);
            const nint audio = 1;
            var stream = new Stream(filter, configuration, audio, sample =>
            {
                int count = (int)CMSampleBufferGetNumSamples(sample);
                if (count == 0)
                    return;
                var buffers = new SoundBuffers();
                if (CMSampleBufferGetAudioBufferListWithRetainedBlockBuffer(sample, 0, &buffers, (nuint)sizeof(SoundBuffers), 0, 0, 0, out var block) != 0)
                    return;
                received(buffers.First.Data, buffers.Count > 1 ? buffers.Second.Data : buffers.First.Data, count);
                Release(block);
            });
            Release(configuration);
            Release(filter);
            return stream;
        }
        finally
        {
            Release(content);
        }
    });

    [StructLayout(LayoutKind.Sequential)]
    private struct SoundBuffer
    {
        public uint Channels, Size;
        public nint Data;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct SoundBuffers
    {
        public uint Count;
        public SoundBuffer First, Second;
    }

    private const string Graphics_ = "/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics", Video = "/System/Library/Frameworks/CoreVideo.framework/CoreVideo", Media = "/System/Library/Frameworks/CoreMedia.framework/CoreMedia";
    [DllImport(Graphics_)] private static extern nint CGWindowListCreateImage(Area area, uint option, uint window, uint options);
    [DllImport(Graphics_)] private static extern nuint CGImageGetWidth(nint image);
    [DllImport(Graphics_)] private static extern nuint CGImageGetHeight(nint image);
    [DllImport(Graphics_)] private static extern nint CGImageGetColorSpace(nint image);
    [DllImport(Graphics_)] private static extern int CGColorSpaceGetModel(nint space);
    [DllImport(Graphics_)] private static extern nint CGColorSpaceCreateDeviceRGB();
    [DllImport(Graphics_)] private static extern nint CGBitmapContextCreate(nint data, nuint width, nuint height, nuint bits, nuint stride, nint space, uint format);
    [DllImport(Graphics_)] private static extern void CGContextSetBlendMode(nint context, int mode);
    [DllImport(Graphics_)] private static extern void CGContextDrawImage(nint context, Area area, nint image);
    [DllImport(Graphics_)] private static extern void CGContextRelease(nint context);
    [DllImport(Media)] private static extern nint CMSampleBufferGetImageBuffer(nint sample);
    [DllImport(Media)] private static extern nint CMSampleBufferGetNumSamples(nint sample);
    [DllImport(Media)] private static extern int CMSampleBufferGetAudioBufferListWithRetainedBlockBuffer(nint sample, nint needed, SoundBuffers* buffers, nuint size, nint allocator, nint blockAllocator, uint flags, out nint block);
    [DllImport(Video)] private static extern int CVPixelBufferLockBaseAddress(nint pixels, ulong flags);
    [DllImport(Video)] private static extern int CVPixelBufferUnlockBaseAddress(nint pixels, ulong flags);
    [DllImport(Video)] private static extern nint CVPixelBufferGetBaseAddress(nint pixels);
    [DllImport(Video)] private static extern nuint CVPixelBufferGetBytesPerRow(nint pixels);
    [DllImport(Video)] private static extern nuint CVPixelBufferGetWidth(nint pixels);
    [DllImport(Video)] private static extern nuint CVPixelBufferGetHeight(nint pixels);
    [DllImport("/usr/lib/libSystem.B.dylib")] private static extern nint dispatch_queue_create(string name, nint attributes);
    [DllImport("/usr/lib/libSystem.B.dylib")] private static extern void dispatch_release(nint queue);
}
