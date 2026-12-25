using System.Runtime.InteropServices;
using SkiaSharp;

namespace System.Windows.Media
{
    public readonly record struct PixelFormat(string Name)
    {
        public int BitsPerPixel => 32;
        internal SKAlphaType Alpha => Name switch { "Pbgra32" => SKAlphaType.Premul, "Bgr32" => SKAlphaType.Opaque, _ => SKAlphaType.Unpremul };
    }

    public static class PixelFormats
    {
        public static PixelFormat Bgra32 => new("Bgra32");
        public static PixelFormat Pbgra32 => new("Pbgra32");
        public static PixelFormat Bgr32 => new("Bgr32");
    }
}

namespace System.Windows.Media.Imaging
{
    [Flags]
    public enum BitmapCreateOptions { None = 0, PreservePixelFormat = 1, DelayCreation = 2, IgnoreColorProfile = 4, IgnoreImageCache = 8 }
    public enum BitmapCacheOption { Default, OnDemand = 0, OnLoad = 1, None = 2 }
    public sealed class BitmapPalette;

    public abstract class BitmapSource : ImageSource
    {
        private SKImage? _image;

        /// <summary>Always there once the picture is loaded.</summary>
        internal SKBitmap? Pixels { get; private protected set; }
        public PixelFormat Format { get; private protected set; } = PixelFormats.Pbgra32;
        public double DpiX { get; private protected set; } = 96;
        public double DpiY { get; private protected set; } = 96;
        public int PixelWidth => Pixels?.Width ?? 0;
        public int PixelHeight => Pixels?.Height ?? 0;
        public override double Width => PixelWidth * 96 / DpiX;
        public override double Height => PixelHeight * 96 / DpiY;

        private protected void PixelsChanged()
        {
            // A video writes new pixels many times a second, and each copy is megabytes that only a finalizer would free.
            _image?.Dispose();
            _image = null;
            RaiseChanged();
        }

        internal override void Draw(DrawingContext context, Rect area)
        {
            if (Pixels is null)
                return;
            _image ??= SKImage.FromBitmap(Pixels);
            var scale = context.Canvas.TotalMatrix;
            bool smaller = area.Width * Math.Abs(scale.ScaleX) < PixelWidth || area.Height * Math.Abs(scale.ScaleY) < PixelHeight;
            var sampling = context.Scaling switch
            {
                BitmapScalingMode.NearestNeighbor => new SKSamplingOptions(SKFilterMode.Nearest),
                BitmapScalingMode.HighQuality when !smaller => new SKSamplingOptions(SKCubicResampler.Mitchell),
                _ => new SKSamplingOptions(SKFilterMode.Linear, smaller ? SKMipmapMode.Linear : SKMipmapMode.None)
            };
            using var paint = new SKPaint { IsAntialias = true };
            context.Canvas.DrawImage(_image, DrawingContext.ToSk(area), sampling, paint);
        }

        private sealed class Loaded : BitmapSource
        {
            public Loaded(SKBitmap pixels, PixelFormat format, double dpiX, double dpiY) => (Pixels, Format, DpiX, DpiY) = (pixels, format, dpiX, dpiY);
        }

        internal static BitmapSource From(SKBitmap pixels, PixelFormat format, double dpiX = 96, double dpiY = 96) => new Loaded(pixels, format, dpiX, dpiY);

        internal static SKImageInfo Describe(int width, int height, PixelFormat format) => new(width, height, SKColorType.Bgra8888, format.Alpha);

        public static unsafe BitmapSource Create(int width, int height, double dpiX, double dpiY, PixelFormat format, BitmapPalette? palette, IntPtr buffer, int size, int stride)
        {
            var pixels = new SKBitmap(Describe(width, height, format));
            for (int y = 0; y < height; y++)
                new ReadOnlySpan<byte>((byte*)buffer + (long)y * stride, width * 4).CopyTo(new Span<byte>((byte*)pixels.GetPixels() + (long)y * pixels.RowBytes, width * 4));
            return new Loaded(pixels, format, dpiX, dpiY);
        }

        public static BitmapSource Create(int width, int height, double dpiX, double dpiY, PixelFormat format, BitmapPalette? palette, Array pixels, int stride) =>
            Pinned(pixels, 0, address => Create(width, height, dpiX, dpiY, format, palette, address, stride * height, stride));

        private protected static T Pinned<T>(Array pixels, int offset, Func<IntPtr, T> use)
        {
            var pin = GCHandle.Alloc(pixels, GCHandleType.Pinned);
            try
            {
                return use(Marshal.UnsafeAddrOfPinnedArrayElement(pixels, offset));
            }
            finally
            {
                pin.Free();
            }
        }

        public void CopyPixels(Int32Rect area, IntPtr buffer, int size, int stride)
        {
            if (area.IsEmpty)
                area = new Int32Rect(0, 0, PixelWidth, PixelHeight);
            using var map = Pixels!.PeekPixels();
            if (!map.ReadPixels(Describe(area.Width, area.Height, Format), buffer, stride, area.X, area.Y))
                throw new ArgumentException("The area is not inside the picture.");
        }

        public void CopyPixels(Array pixels, int stride, int offset) => Pinned(pixels, offset, address =>
        {
            CopyPixels(Int32Rect.Empty, address, stride * PixelHeight, stride);
            return 0;
        });
    }

    /// <summary>Reads pictures, smaller right away when that is asked for.</summary>
    internal static class PictureReader
    {
        public static SKBitmap Read(IO.Stream stream, int width = 0, int height = 0)
        {
            using var data = SKData.Create(stream);
            using var codec = SKCodec.Create(data) ?? throw new NotSupportedException("OddSnap can't read this picture.");
            var size = codec.Info;
            double scale = Math.Max(width / (double)size.Width, height / (double)size.Height);
            // JPEG can be read at an eighth of its size and so on, which is much faster.
            var read = scale is > 0 and < 1 ? codec.GetScaledDimensions((float)scale) : new SKSizeI(size.Width, size.Height);
            var pixels = new SKBitmap(new SKImageInfo(read.Width, read.Height, SKColorType.Bgra8888, SKAlphaType.Premul));
            if (codec.GetPixels(pixels.Info, pixels.GetPixels()) is not (SKCodecResult.Success or SKCodecResult.IncompleteInput))
            {
                pixels.Dispose();
                throw new NotSupportedException("The picture is damaged.");
            }

            if (scale > 0)
            {
                var wanted = new SKImageInfo(Math.Max(1, width > 0 ? width : (int)Math.Round(size.Width * scale)), Math.Max(1, height > 0 ? height : (int)Math.Round(size.Height * scale)), SKColorType.Bgra8888, SKAlphaType.Premul);
                if (wanted.Width != pixels.Width || wanted.Height != pixels.Height)
                    pixels = Replace(pixels, pixels.Resize(wanted, new SKSamplingOptions(SKFilterMode.Linear, SKMipmapMode.Linear)));
            }

            return pixels;
        }

        private static SKBitmap Replace(SKBitmap old, SKBitmap now)
        {
            old.Dispose();
            return now;
        }

        public static IO.Stream Open(Uri uri) => uri.IsAbsoluteUri && uri.IsFile ? IO.File.OpenRead(uri.LocalPath) : AppResources.Open(uri);
    }

    /// <summary>Files that are part of the app: "pack://application:,,,/Assets/logo.png".</summary>
    public static class AppResources
    {
        internal static IO.Stream Open(Uri uri)
        {
            string path = uri.IsAbsoluteUri ? uri.AbsolutePath : uri.OriginalString;
            path = path.TrimStart('/');
            int component = path.IndexOf(";component/", StringComparison.Ordinal);
            if (component >= 0)
                path = path[(component + 11)..];
            return Markup.XamlReader.AppAssembly?.GetManifestResourceStream(Uri.UnescapeDataString(path)) ?? throw new IO.FileNotFoundException("The app has no such file.", path);
        }
    }

    public sealed class BitmapImage : BitmapSource
    {
        public BitmapImage() { }

        public BitmapImage(Uri uri)
        {
            UriSource = uri;
            EndInit();
        }

        public Uri? UriSource { get; set; }
        public IO.Stream? StreamSource { get; set; }
        public int DecodePixelWidth { get; set; }
        public int DecodePixelHeight { get; set; }
        public BitmapCacheOption CacheOption { get; set; }
        public BitmapCreateOptions CreateOptions { get; set; }

        public void BeginInit() { }

        public void EndInit()
        {
            if (StreamSource is not null)
            {
                Pixels = PictureReader.Read(StreamSource, DecodePixelWidth, DecodePixelHeight);
                return;
            }

            using var stream = PictureReader.Open(UriSource ?? throw new InvalidOperationException("There is no picture to read."));
            Pixels = PictureReader.Read(stream, DecodePixelWidth, DecodePixelHeight);
        }
    }

    public sealed class BitmapFrame : BitmapSource
    {
        private BitmapFrame(SKBitmap pixels, PixelFormat format) => (Pixels, Format) = (pixels, format);
        public static BitmapFrame Create(BitmapSource source) => new(source.Pixels!, source.Format);

        public static BitmapFrame Create(Uri uri, BitmapCreateOptions options, BitmapCacheOption cache)
        {
            using var stream = PictureReader.Open(uri);
            return Create(stream);
        }

        internal static BitmapFrame Create(IO.Stream stream) => new(PictureReader.Read(stream), PixelFormats.Pbgra32);
    }

    public sealed class BitmapDecoder
    {
        private BitmapDecoder(BitmapFrame frame) => Frames = [frame];
        public IList<BitmapFrame> Frames { get; }
        public static BitmapDecoder Create(IO.Stream stream, BitmapCreateOptions options, BitmapCacheOption cache) => new(BitmapFrame.Create(stream));
    }

    public abstract class BitmapEncoder
    {
        public IList<BitmapFrame> Frames { get; } = [];
        private protected abstract SKEncodedImageFormat Format { get; }

        public void Save(IO.Stream stream)
        {
            using var data = Frames[0].Pixels!.Encode(Format, 100);
            data.SaveTo(stream);
        }
    }

    public sealed class PngBitmapEncoder : BitmapEncoder
    {
        private protected override SKEncodedImageFormat Format => SKEncodedImageFormat.Png;
    }

    public sealed class FormatConvertedBitmap : BitmapSource
    {
        public FormatConvertedBitmap(BitmapSource source, PixelFormat format, BitmapPalette? palette, double alphaThreshold)
        {
            (Format, DpiX, DpiY) = (format, source.DpiX, source.DpiY);
            Pixels = new SKBitmap(Describe(source.PixelWidth, source.PixelHeight, format));
            using var map = source.Pixels!.PeekPixels();
            map.ReadPixels(Pixels.Info, Pixels.GetPixels(), Pixels.RowBytes);
        }
    }

    public sealed class WriteableBitmap : BitmapSource
    {
        public WriteableBitmap(int width, int height, double dpiX, double dpiY, PixelFormat format, BitmapPalette? palette)
        {
            (Format, DpiX, DpiY) = (format, dpiX, dpiY);
            Pixels = new SKBitmap(Describe(width, height, format));
            Pixels.Erase(SKColors.Transparent);
        }

        public void WritePixels(Int32Rect area, Array pixels, int stride, int offset)
        {
            Pinned(pixels, offset, address =>
            {
                unsafe
                {
                    for (int y = 0; y < area.Height; y++)
                        new ReadOnlySpan<byte>((byte*)address + (long)y * stride, area.Width * 4)
                            .CopyTo(new Span<byte>((byte*)Pixels!.GetPixels() + (long)(area.Y + y) * Pixels.RowBytes + area.X * 4, area.Width * 4));
                }

                return 0;
            });
            PixelsChanged();
        }
    }
}
