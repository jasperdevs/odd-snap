using System.Drawing.Imaging;
using System.IO;
using System.IO.Pipes;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;
using OddSnap.Services;
using OddSnap.Toolkit;
using Tmds.DBus.Protocol;
using Monitor = OddSnap.Toolkit.Monitor;

namespace OddSnap.Platform.Linux;

/// <summary>
/// Pictures of the screen from KDE itself, like its own screenshot program takes them. The portal of KDE always draws the
/// pointer into them, and goes through a file.
/// </summary>
internal sealed class KdePictures
{
    private const string Type = "org.kde.KWin.ScreenShot2";
    private readonly DBusConnection _bus;

    /// <param name="bus">Ahead of the first picture, because KDE takes a moment to notice what programs there are.</param>
    public KdePictures(DBusConnection bus)
    {
        _bus = bus;
        try
        {
            UninstallService.LetKdeGivePictures(Type);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            AppDiagnostics.LogWarning("linux.kde-pictures", ex.Message);
        }
    }

    /// <summary>Null when KDE can't or does not let OddSnap.</summary>
    public Bitmap? Capture(Rectangle area, bool pointer, IEnumerable<Monitor> monitors)
    {
        var picture = new Bitmap(area.Width, area.Height, PixelFormat.Format32bppArgb);
        using var graphics = Graphics.FromImage(picture);
        graphics.Clear(Color.Black);
        foreach (var monitor in monitors.Where(monitor => monitor.Bounds.IntersectsWith(area)))
        {
            using var shown = Portal.Wait(() => Capture(monitor.Name, pointer), TimeSpan.FromSeconds(3));
            if (shown is null)
            {
                picture.Dispose();
                return null;
            }

            // With scaling, it can have more or fewer pixels than what the windows of X count in.
            if (shown.Size != monitor.Bounds.Size)
                graphics.InterpolationMode = System.Drawing.Drawing2D.InterpolationMode.HighQualityBicubic;
            graphics.DrawImage(shown, monitor.Bounds with { X = monitor.Bounds.X - area.X, Y = monitor.Bounds.Y - area.Y });
        }

        return picture;
    }

    /// <summary>One picture after the other, for recordings where PipeWire is missing or stays silent. Null when KDE does not let OddSnap.</summary>
    public IScreenStream? OpenStream(Rectangle area, bool pointer, IReadOnlyList<Monitor> monitors)
    {
        using var first = Capture(area, pointer, monitors);
        return first is null ? null : new Stream(this, area, pointer, monitors);
    }

    private sealed class Stream(KdePictures pictures, Rectangle area, bool pointer, IReadOnlyList<Monitor> monitors) : IScreenStream
    {
        public bool HasPointer => true;

        public unsafe void CopyTo(Bitmap target)
        {
            using var picture = pictures.Capture(area, pointer, monitors) ?? throw new OperationCanceledException("The desktop stopped sharing the screen."); // the recording ends and is kept
            var all = new Rectangle(Point.Empty, area.Size);
            var from = picture.LockBits(all, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
            var to = target.LockBits(all, ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
            for (int y = 0; y < all.Height; y++)
                new ReadOnlySpan<byte>((byte*)from.Scan0 + (long)y * from.Stride, all.Width * 4).CopyTo(new Span<byte>((byte*)to.Scan0 + (long)y * to.Stride, all.Width * 4));
            target.UnlockBits(to);
            picture.UnlockBits(from);
        }

        public void Dispose() { }
    }

    private async Task<Bitmap?> Capture(string monitor, bool pointer)
    {
        using var pipe = new AnonymousPipeServerStream(PipeDirection.In, HandleInheritability.None);
        // It is closed once it is sent, and KDE closes the one it got when everything is written.
        var end = new SafeFileHandle(pipe.ClientSafePipeHandle.DangerousGetHandle(), ownsHandle: false);
        var results = await _bus.CallMethodAsync(Compose(monitor, pointer, end), static (message, _) => message.GetBodyReader().ReadDictionaryOfStringToVariantValue(), null);
        pipe.DisposeLocalCopyOfClientHandle();
        int width = (int)results["width"].GetUInt32(), height = (int)results["height"].GetUInt32(), stride = (int)results["stride"].GetUInt32();
        byte[] pixels = new byte[checked(stride * height)];
        await pipe.ReadExactlyAsync(pixels);
        return Read(pixels, width, height, stride, results["format"].GetUInt32());
    }

    private MessageBuffer Compose(string monitor, bool pointer, SafeHandle end)
    {
        using var writer = _bus.GetMessageWriter();
        writer.WriteMethodCallHeader("org.kde.KWin", "/org/kde/KWin/ScreenShot2", Type, "CaptureScreen", "sa{sv}h");
        writer.WriteString(monitor);
        writer.WriteDictionary(new Dictionary<string, VariantValue> { ["include-cursor"] = pointer, ["native-resolution"] = true, ["hide-caller-windows"] = false });
        writer.WriteHandle(end);
        return writer.CreateMessage();
    }

    /// <summary>Null when the colors are kept in a way that is not known here.</summary>
    /// <param name="format">A number of QImage. The screen has nothing see-through, so only the order of the colors matters.</param>
    internal static Bitmap? Read(byte[] pixels, int width, int height, int stride, uint format)
    {
        const uint rgb32 = 4, argb32Premultiplied = 6, rgbx8888 = 16, rgba8888Premultiplied = 18;
        bool redFirst = format is >= rgbx8888 and <= rgba8888Premultiplied;
        if (!redFirst && format is not (>= rgb32 and <= argb32Premultiplied))
            return null;
        var picture = new Bitmap(width, height, PixelFormat.Format32bppArgb);
        var data = picture.LockBits(new Rectangle(0, 0, width, height), ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
        for (int y = 0; y < height; y++)
        {
            var row = MemoryMarshal.Cast<byte, int>(pixels.AsSpan(y * stride, width * 4));
            for (int x = 0; x < row.Length; x++)
            {
                int color = row[x];
                row[x] = unchecked((int)0xFF000000) | (redFirst ? color >> 16 & 0xFF | color & 0xFF00 | (color & 0xFF) << 16 : color);
            }

            Marshal.Copy(pixels, y * stride, data.Scan0 + y * data.Stride, width * 4);
        }

        picture.UnlockBits(data);
        return picture;
    }
}
