using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using SkiaSharp;

namespace System.Drawing
{
    /// <summary>A picture in memory. Like GDI+, colors are stored without their transparency applied, unless the format says so.</summary>
    public abstract class Image : IDisposable
    {
        private SKBitmap? _pixels;

        private protected Image(SKBitmap pixels, PixelFormat format)
        {
            _pixels = pixels;
            PixelFormat = format;
        }

        internal SKBitmap Pixels => _pixels ?? throw new ArgumentException("Parameter is not valid.");

        public int Width => Pixels.Width;
        public int Height => Pixels.Height;
        public Size Size => new(Width, Height);
        public PixelFormat PixelFormat { get; private protected set; }
        public ImageFormat RawFormat { get; internal set; } = ImageFormat.MemoryBmp;
        public float HorizontalResolution { get; private protected set; } = 96;
        public float VerticalResolution { get; private protected set; } = 96;
        public object? Tag { get; set; }

        /// <summary>Where a see-through window that shows this has the glass of the system. Null when it isn't see-through.</summary>
        internal List<OddSnap.Toolkit.GlassArea>? Glass { get; set; }

        public static Image FromFile(string path) => new Bitmap(path);
        public static Image FromStream(IO.Stream stream) => new Bitmap(stream);
        public static Image FromStream(IO.Stream stream, bool useEmbeddedColorManagement, bool validateImageData) => new Bitmap(stream);

        /// <summary>The same memory as an image that can be drawn. Only valid while nothing else draws into it.</summary>
        internal SKImage ToSkImage()
        {
            using var pixmap = Pixels.PeekPixels();
            return SKImage.FromPixels(pixmap.Info, pixmap.GetPixels(), pixmap.RowBytes);
        }

        public object Clone() => new Bitmap(this, PixelFormat);

        public void Save(string path) => Save(path, RawFormat == ImageFormat.MemoryBmp ? ImageFormat.Png : RawFormat);

        public void Save(string path, ImageFormat format)
        {
            using var stream = IO.File.Create(path);
            Save(stream, format);
        }

        public void Save(IO.Stream stream, ImageFormat format) => ImageFiles.Write(Pixels, stream, format, 90);

        public void Save(string path, ImageCodecInfo encoder, EncoderParameters? parameters)
        {
            using var stream = IO.File.Create(path);
            Save(stream, encoder, parameters);
        }

        public void Save(IO.Stream stream, ImageCodecInfo encoder, EncoderParameters? parameters)
        {
            long quality = 90;
            foreach (var parameter in parameters?.Param ?? [])
                if (parameter is not null && parameter.Encoder.Guid == Encoder.Quality.Guid)
                    quality = parameter.Value;
            ImageFiles.Write(Pixels, stream, encoder.Format, (int)quality);
        }

        public void RotateFlip(RotateFlipType type)
        {
            int turns = (int)type & 3;
            bool flip = ((int)type & 4) != 0;
            var from = Pixels;
            bool sideways = (turns & 1) != 0;
            var info = from.Info;
            var to = new SKBitmap(new SKImageInfo(sideways ? info.Height : info.Width, sideways ? info.Width : info.Height, info.ColorType, info.AlphaType));
            var read = System.Runtime.InteropServices.MemoryMarshal.Cast<byte, uint>(from.GetPixelSpan());
            var write = System.Runtime.InteropServices.MemoryMarshal.Cast<byte, uint>(to.GetPixelSpan());
            int fromRow = from.RowBytes / 4, toRow = to.RowBytes / 4, w = from.Width, h = from.Height;
            for (int y = 0; y < h; y++)
            {
                for (int x = 0; x < w; x++)
                {
                    var (tx, ty) = turns switch { 0 => (x, y), 1 => (h - 1 - y, x), 2 => (w - 1 - x, h - 1 - y), _ => (y, w - 1 - x) };
                    if (flip)
                        tx = to.Width - 1 - tx;
                    write[ty * toRow + tx] = read[y * fromRow + x];
                }
            }

            _pixels = to;
            from.Dispose();
        }

        public void Dispose()
        {
            Dispose(true);
            GC.SuppressFinalize(this);
        }

        protected virtual void Dispose(bool disposing)
        {
            _pixels?.Dispose();
            _pixels = null;
        }
    }

    public sealed class Bitmap : Image
    {
        public Bitmap(int width, int height) : this(width, height, PixelFormat.Format32bppArgb) { }

        public Bitmap(int width, int height, PixelFormat format) : base(Create(width, height, format), format) { }

        /// <summary>Draws straight into memory that belongs to someone else, who keeps it alive.</summary>
        public Bitmap(int width, int height, int stride, PixelFormat format, IntPtr pixels) : base(Wrap(width, height, stride, format, pixels), format) { }

        public Bitmap(Image source) : this(source, PixelFormat.Format32bppArgb)
        {
        }

        public Bitmap(Image source, Size size) : this(source, size.Width, size.Height) { }

        public Bitmap(Image source, int width, int height) : this(width, height)
        {
            using var graphics = Graphics.FromImage(this);
            graphics.DrawImage(source, new Rectangle(0, 0, width, height));
        }

        internal Bitmap(Image source, PixelFormat format) : base(Convert(source.Pixels, new Rectangle(Point.Empty, source.Size), format), format)
        {
            HorizontalResolution = source.HorizontalResolution;
            VerticalResolution = source.VerticalResolution;
        }

        public Bitmap(string path) : base(ImageFiles.Read(path, out var format), PixelFormat.Format32bppArgb) => RawFormat = format;

        public Bitmap(IO.Stream stream) : base(ImageFiles.Read(stream, out var format), PixelFormat.Format32bppArgb) => RawFormat = format;

        internal Bitmap(SKBitmap pixels, PixelFormat format) : base(pixels, format) { }

        public Bitmap Clone(Rectangle area, PixelFormat format)
        {
            if (area.Width <= 0 || area.Height <= 0)
                throw new ArgumentException("Parameter is not valid.");
            if (!new Rectangle(Point.Empty, Size).Contains(area))
                throw new OutOfMemoryException("Out of memory.");
            return new Bitmap(Convert(Pixels, area, format), format) { HorizontalResolution = HorizontalResolution, VerticalResolution = VerticalResolution };
        }

        public Bitmap Clone(RectangleF area, PixelFormat format) => Clone(Rectangle.Truncate(area), format);

        public void SetResolution(float horizontal, float vertical) => (HorizontalResolution, VerticalResolution) = (horizontal, vertical);

        internal static readonly Dictionary<IntPtr, Bitmap> Icons = [];

        /// <summary>A number for the picture, for making a cursor of it.</summary>
        public IntPtr GetHicon()
        {
            lock (Icons)
            {
                Icons[Icons.Count + 1] = (Bitmap)Clone();
                return Icons.Count;
            }
        }

        public Color GetPixel(int x, int y)
        {
            CheckInside(x, y);
            var color = Pixels.GetPixel(x, y);
            return Color.FromArgb(color.Alpha, color.Red, color.Green, color.Blue);
        }

        public void SetPixel(int x, int y, Color color)
        {
            CheckInside(x, y);
            Pixels.SetPixel(x, y, color.ToSk());
        }

        private void CheckInside(int x, int y)
        {
            if (x < 0 || x >= Width)
                throw new ArgumentOutOfRangeException(nameof(x));
            if (y < 0 || y >= Height)
                throw new ArgumentOutOfRangeException(nameof(y));
        }

        public unsafe BitmapData LockBits(Rectangle area, ImageLockMode mode, PixelFormat format)
        {
            if (area.Width <= 0 || area.Height <= 0 || !new Rectangle(Point.Empty, Size).Contains(area))
                throw new ArgumentException("Parameter is not valid.");

            var data = new BitmapData { Width = area.Width, Height = area.Height, PixelFormat = format, Area = area, Mode = mode };
            // Kept with four bytes for each pixel, also where whoever asks counts on three.
            if (format == PixelFormat && format != PixelFormat.Format24bppRgb)
            {
                data.Stride = Pixels.RowBytes;
                data.Scan0 = (IntPtr)((byte*)Pixels.GetPixels() + (long)area.Y * Pixels.RowBytes + area.X * 4L);
                return data;
            }

            data.Stride = format == PixelFormat.Format24bppRgb ? (area.Width * 3 + 3) & ~3 : area.Width * 4;
            data.Scan0 = Runtime.InteropServices.Marshal.AllocHGlobal(checked(data.Stride * area.Height));
            data.IsCopy = true;
            if ((mode & ImageLockMode.ReadOnly) != 0)
                CopyOut(data);
            return data;
        }

        public void UnlockBits(BitmapData data)
        {
            if (!data.IsCopy)
                return;
            if ((data.Mode & ImageLockMode.WriteOnly) != 0)
                CopyIn(data);
            Runtime.InteropServices.Marshal.FreeHGlobal(data.Scan0);
            data.IsCopy = false;
        }

        private unsafe void CopyOut(BitmapData data)
        {
            if (data.PixelFormat != PixelFormat.Format24bppRgb)
            {
                using var pixmap = Pixels.PeekPixels();
                pixmap.ReadPixels(InfoFor(data.Width, data.Height, data.PixelFormat), data.Scan0, data.Stride, data.Area.X, data.Area.Y);
                return;
            }

            for (int y = 0; y < data.Height; y++)
            {
                byte* from = (byte*)Pixels.GetPixels() + (long)(y + data.Area.Y) * Pixels.RowBytes + data.Area.X * 4L;
                byte* to = (byte*)data.Scan0 + (long)y * data.Stride;
                for (int x = 0; x < data.Width; x++, from += 4, to += 3)
                    (to[0], to[1], to[2]) = (from[0], from[1], from[2]);
            }
        }

        private unsafe void CopyIn(BitmapData data)
        {
            if (data.PixelFormat != PixelFormat.Format24bppRgb)
            {
                using var from = new SKPixmap(InfoFor(data.Width, data.Height, data.PixelFormat), data.Scan0, data.Stride);
                from.ReadPixels(Pixels.Info.WithSize(data.Width, data.Height), Pixels.GetAddress(data.Area.X, data.Area.Y), Pixels.RowBytes, 0, 0);
                return;
            }

            for (int y = 0; y < data.Height; y++)
            {
                byte* from = (byte*)data.Scan0 + (long)y * data.Stride;
                byte* to = (byte*)Pixels.GetPixels() + (long)(y + data.Area.Y) * Pixels.RowBytes + data.Area.X * 4L;
                for (int x = 0; x < data.Width; x++, from += 3, to += 4)
                    (to[0], to[1], to[2], to[3]) = (from[0], from[1], from[2], 255);
            }
        }

        private static SKImageInfo InfoFor(int width, int height, PixelFormat format) => new(width, height, SKColorType.Bgra8888, format switch
        {
            PixelFormat.Format32bppArgb => SKAlphaType.Unpremul,
            PixelFormat.Format32bppPArgb => SKAlphaType.Premul,
            PixelFormat.Format24bppRgb or PixelFormat.Format32bppRgb => SKAlphaType.Opaque,
            _ => throw new ArgumentException("Parameter is not valid.")
        });

        private static SKBitmap Create(int width, int height, PixelFormat format)
        {
            if (width <= 0 || height <= 0)
                throw new ArgumentException("Parameter is not valid.");
            var pixels = new SKBitmap();
            if (!pixels.TryAllocPixels(InfoFor(width, height, format)))
                throw new ArgumentException("Parameter is not valid.");
            pixels.Erase(format is PixelFormat.Format24bppRgb or PixelFormat.Format32bppRgb ? SKColors.Black : SKColors.Transparent);
            return pixels;
        }

        private static SKBitmap Wrap(int width, int height, int stride, PixelFormat format, IntPtr memory)
        {
            var pixels = new SKBitmap();
            if (!pixels.InstallPixels(InfoFor(width, height, format), memory, stride))
                throw new ArgumentException("Parameter is not valid.");
            return pixels;
        }

        private static SKBitmap Convert(SKBitmap source, Rectangle area, PixelFormat format)
        {
            var pixels = new SKBitmap();
            var info = InfoFor(area.Width, area.Height, format);
            if (!pixels.TryAllocPixels(info))
                throw new OutOfMemoryException("Out of memory.");
            using var from = source.PeekPixels();
            from.ReadPixels(info, pixels.GetPixels(), pixels.RowBytes, area.X, area.Y);
            return pixels;
        }
    }

    internal static class SkiaConversions
    {
        public static SKColor ToSk(this Color color) => new(color.R, color.G, color.B, color.A);
        public static SKRect ToSk(this RectangleF rect) => new(rect.Left, rect.Top, rect.Right, rect.Bottom);
        public static SKRect ToSk(this Rectangle rect) => new(rect.Left, rect.Top, rect.Right, rect.Bottom);
        public static SKRectI ToSkI(this Rectangle rect) => new(rect.Left, rect.Top, rect.Right, rect.Bottom);
        public static SKPoint ToSk(this PointF point) => new(point.X, point.Y);
        public static SKImageInfo WithSize(this SKImageInfo info, int width, int height) => new(width, height, info.ColorType, info.AlphaType);
    }
}

namespace System.Drawing.Imaging
{
    public sealed class BitmapData
    {
        public int Width { get; set; }
        public int Height { get; set; }
        public int Stride { get; set; }
        public PixelFormat PixelFormat { get; set; }
        public IntPtr Scan0 { get; set; }
        internal Rectangle Area { get; init; }
        internal ImageLockMode Mode { get; init; }
        internal bool IsCopy { get; set; }
    }

    public sealed class ImageFormat(Guid guid)
    {
        public Guid Guid { get; } = guid;
        public static ImageFormat MemoryBmp { get; } = new(new Guid("b96b3caa-0728-11d3-9d7b-0000f81ef32e"));
        public static ImageFormat Bmp { get; } = new(new Guid("b96b3cab-0728-11d3-9d7b-0000f81ef32e"));
        public static ImageFormat Jpeg { get; } = new(new Guid("b96b3cae-0728-11d3-9d7b-0000f81ef32e"));
        public static ImageFormat Png { get; } = new(new Guid("b96b3caf-0728-11d3-9d7b-0000f81ef32e"));
        public static ImageFormat Gif { get; } = new(new Guid("b96b3cb0-0728-11d3-9d7b-0000f81ef32e"));
        public override bool Equals(object? other) => other is ImageFormat format && format.Guid == Guid;
        public override int GetHashCode() => Guid.GetHashCode();
    }

    public sealed class ImageCodecInfo
    {
        internal ImageCodecInfo(string mimeType, ImageFormat format) => (MimeType, Format) = (mimeType, format);
        public string MimeType { get; }
        public Guid FormatID => Format.Guid;
        internal ImageFormat Format { get; }

        public static ImageCodecInfo[] GetImageEncoders() =>
        [
            new("image/bmp", ImageFormat.Bmp), new("image/jpeg", ImageFormat.Jpeg), new("image/png", ImageFormat.Png)
        ];
    }

    public sealed class Encoder(Guid guid)
    {
        public Guid Guid { get; } = guid;
        public static readonly Encoder Quality = new(new Guid("1d5be4b5-fa4a-452d-9cdd-5db35105e7eb"));
    }

    public sealed class EncoderParameter(Encoder encoder, long value) : IDisposable
    {
        public Encoder Encoder { get; } = encoder;
        internal long Value { get; } = value;
        public void Dispose() { }
    }

    public sealed class EncoderParameters(int count) : IDisposable
    {
        public EncoderParameters() : this(1) { }
        public EncoderParameter[] Param { get; set; } = new EncoderParameter[count];
        public void Dispose() { }
    }

    /// <summary>Five rows of five. A color is a row that is multiplied by it, with one as its last number.</summary>
    public sealed class ColorMatrix
    {
        private readonly float[] _values = new float[25];

        public ColorMatrix()
        {
            for (int i = 0; i < 5; i++)
                this[i, i] = 1;
        }

        public ColorMatrix(float[][] rows)
        {
            for (int row = 0; row < 5; row++)
                for (int column = 0; column < 5; column++)
                    this[row, column] = rows[row][column];
        }

        public float this[int row, int column]
        {
            get => _values[row * 5 + column];
            set => _values[row * 5 + column] = value;
        }

        public float Matrix00 { get => this[0, 0]; set => this[0, 0] = value; }
        public float Matrix11 { get => this[1, 1]; set => this[1, 1] = value; }
        public float Matrix22 { get => this[2, 2]; set => this[2, 2] = value; }
        public float Matrix33 { get => this[3, 3]; set => this[3, 3] = value; }
        public float Matrix40 { get => this[4, 0]; set => this[4, 0] = value; }
        public float Matrix41 { get => this[4, 1]; set => this[4, 1] = value; }
        public float Matrix42 { get => this[4, 2]; set => this[4, 2] = value; }
        public float Matrix44 { get => this[4, 4]; set => this[4, 4] = value; }
        public float Matrix43 { get => this[4, 3]; set => this[4, 3] = value; }

        internal SKColorFilter ToFilter()
        {
            var values = new float[20];
            for (int to = 0; to < 4; to++)
                for (int from = 0; from < 5; from++)
                    values[to * 5 + from] = this[from, to];
            return SKColorFilter.CreateColorMatrix(values);
        }
    }

    public sealed class ImageAttributes : IDisposable
    {
        internal ColorMatrix? Matrix { get; private set; }
        internal WrapMode? Wrap { get; private set; }

        public void SetColorMatrix(ColorMatrix matrix) => Matrix = matrix;
        public void SetColorMatrix(ColorMatrix matrix, ColorMatrixFlag flags) => Matrix = matrix;
        public void SetColorMatrix(ColorMatrix matrix, ColorMatrixFlag flags, ColorAdjustType type) => Matrix = matrix;
        public void ClearColorMatrix() => Matrix = null;
        public void SetWrapMode(WrapMode mode) => Wrap = mode;
        public void Dispose() { }
    }

    internal static class ImageFiles
    {
        public static SKBitmap Read(string path, out ImageFormat format)
        {
            using var stream = IO.File.OpenRead(path);
            return Read(stream, out format);
        }

        public static SKBitmap Read(IO.Stream stream, out ImageFormat format)
        {
            using var data = SKData.Create(stream);
            using var codec = data is null ? null : SKCodec.Create(data);
            if (codec is null)
                throw new ArgumentException("Parameter is not valid.");

            format = codec.EncodedFormat switch
            {
                SKEncodedImageFormat.Jpeg => ImageFormat.Jpeg,
                SKEncodedImageFormat.Bmp => ImageFormat.Bmp,
                SKEncodedImageFormat.Gif => ImageFormat.Gif,
                _ => ImageFormat.Png
            };
            var pixels = new SKBitmap(new SKImageInfo(codec.Info.Width, codec.Info.Height, SKColorType.Bgra8888, SKAlphaType.Unpremul));
            if (codec.GetPixels(pixels.Info, pixels.GetPixels()) is SKCodecResult.Success or SKCodecResult.IncompleteInput)
                return pixels;

            pixels.Dispose();
            throw new ArgumentException("Parameter is not valid.");
        }

        public static void Write(SKBitmap pixels, IO.Stream stream, ImageFormat format, int quality)
        {
            if (format.Equals(ImageFormat.Bmp))
            {
                WriteBmp(pixels, stream);
                return;
            }

            using var pixmap = pixels.PeekPixels();
            using var data = format.Equals(ImageFormat.Jpeg)
                ? pixmap.Encode(SKEncodedImageFormat.Jpeg, quality)
                : pixmap.Encode(SKEncodedImageFormat.Png, 100);
            if (data is null)
                throw new Runtime.InteropServices.ExternalException("A generic error occurred in GDI+.");
            data.SaveTo(stream);
        }

        private static void WriteBmp(SKBitmap pixels, IO.Stream stream)
        {
            int row = pixels.Width * 4, size = row * pixels.Height;
            using var writer = new IO.BinaryWriter(stream, System.Text.Encoding.ASCII, leaveOpen: true);
            writer.Write((byte)'B');
            writer.Write((byte)'M');
            writer.Write(54 + size);
            writer.Write(0);
            writer.Write(54);
            writer.Write(40);
            writer.Write(pixels.Width);
            writer.Write(pixels.Height);
            writer.Write((short)1);
            writer.Write((short)32);
            writer.Write(0);
            writer.Write(size);
            writer.Write(3780);
            writer.Write(3780);
            writer.Write(0L);
            var all = pixels.GetPixelSpan();
            for (int y = pixels.Height - 1; y >= 0; y--)
                writer.Write(all.Slice(y * pixels.RowBytes, row));
        }
    }
}
