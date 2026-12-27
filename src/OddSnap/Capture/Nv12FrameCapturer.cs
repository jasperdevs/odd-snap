using System.Drawing;
using System.Drawing.Imaging;
using OddSnap.Native;
using OddSnap.Services;
using Vortice.Direct3D11;

namespace OddSnap.Capture;

public static partial class ScreenCapture
{
    /// <summary>Whether pictures of this region can be converted on the graphics card.</summary>
    internal static bool CanConvertToNv12(Rectangle region)
        => region.Width % 2 == 0 && region.Height % 2 == 0 && ScreenRegionStream.IsOnOneMonitor(region);

    /// <summary>
    /// Pictures as NV12, in the order they were taken. What can't be converted on the graphics card, for example while
    /// the PC is locked or after the driver crashed, is copied and converted the slow way, so the video never notices.
    /// </summary>
    internal sealed partial class RecordingFrameCapturer
    {
        private readonly Queue<Taken> _taken = new();
        private Nv12Converter? _converter;
        private ID3D11Device? _brokenDevice; // not tried again
        private long _lostFrame = -1; // the newest picture, when it was lost on the card
        private Marks _lastMarks;
        private byte[] _bgra = [];
        private byte[] _spare = [];
        private byte[] _area = [];

        /// <param name="Pixels">Null when it is still on the graphics card.</param>
        /// <param name="Marks">What is drawn on it when it is read.</param>
        private readonly record struct Taken(long Frame, byte[]? Pixels, Marks Marks);

        /// <summary>What was on top of the picture when it was taken.</summary>
        internal readonly record struct Marks(ScreenPointer.State? Pointer, RecordingInputOverlay.Moment? Input)
        {
            /// <summary>What to redraw: apart from each other, and with even edges like the colors.</summary>
            public List<Rectangle> GetAreas(Size picture)
            {
                var areas = new List<Rectangle>();
                if (Pointer is { } pointer)
                    Add(ScreenPointer.GetArea(pointer));
                foreach (var area in Input?.GetAreas() ?? [])
                    Add(area);
                return areas;

                void Add(Rectangle area)
                {
                    area = Rectangle.Intersect(Rectangle.FromLTRB(area.Left & ~1, area.Top & ~1, (area.Right + 1) & ~1, (area.Bottom + 1) & ~1), new Rectangle(Point.Empty, picture));
                    if (area.IsEmpty)
                        return;
                    while (areas.FindIndex(other => Grow(other, picture).IntersectsWith(area)) is >= 0 and var index)
                    {
                        area = Rectangle.Union(area, areas[index]);
                        areas.RemoveAt(index);
                    }
                    areas.Add(area);
                }
            }

            /// <param name="picture">A part of the whole picture.</param>
            /// <param name="corner">Where in the whole picture it starts.</param>
            public void Draw(Bitmap picture, Point corner)
            {
                using var graphics = Graphics.FromImage(picture);
                if (Input is not null)
                {
                    graphics.TranslateTransform(-corner.X, -corner.Y);
                    RecordingInputOverlay.Draw(graphics, Input);
                }

                if (Pointer is not { } pointer)
                    return;
                IntPtr hdc = graphics.GetHdc();
                try { ScreenPointer.Draw(hdc, pointer, new Point(pointer.At.X - corner.X, pointer.At.Y - corner.Y)); }
                finally { graphics.ReleaseHdc(hdc); }
            }

            /// <summary>Draws on a part of a picture that was already converted.</summary>
            /// <param name="pixels">What was there before, one row every <paramref name="stride"/> bytes.</param>
            /// <param name="scratch">Kept for the next time.</param>
            public unsafe void Redraw(Rectangle area, IntPtr pixels, int stride, byte[] nv12, Size picture, ref byte[] scratch)
            {
                // What the graphics card hands out can't be drawn on.
                int rowBytes = area.Width * 4;
                if (scratch.Length < rowBytes * area.Height)
                    scratch = new byte[rowBytes * area.Height];
                for (int row = 0; row < area.Height; row++)
                    new ReadOnlySpan<byte>((byte*)pixels + row * (long)stride, rowBytes).CopyTo(scratch.AsSpan(row * rowBytes));

                // At the edge of the picture there is nothing next to it.
                int left = area.X == 0 ? 0 : 2, right = area.Right == picture.Width ? 0 : 2;
                var inner = Rectangle.FromLTRB(area.Left + left, area.Top, area.Right - right, area.Bottom);
                fixed (byte* copy = scratch)
                {
                    using (var part = new Bitmap(area.Width, area.Height, rowBytes, PixelFormat.Format32bppArgb, (IntPtr)copy))
                        Draw(part, area.Location);
                    Nv12Pixels.Convert((IntPtr)copy, rowBytes, area, inner, nv12, picture);
                }
            }

            /// <summary>An area and the pixels next to it, which its colors at the edge are mixed with.</summary>
            public static Rectangle Grow(Rectangle area, Size picture)
                => Rectangle.Intersect(Rectangle.Inflate(area, 2, 0), new Rectangle(Point.Empty, picture));
        }

        /// <summary>False when a picture has to be read first.</summary>
        public bool HasRoomForNv12 => _taken.Count < Nv12Converter.Slots;

        /// <summary>Makes everything ready before the recording starts, so the first picture does not wait for it.</summary>
        private void PrepareToConvert()
        {
            ID3D11Device? device = null;
            try
            {
                Nv12Converter.Prepare();
                if (_stream.GetPictureOnCard() is not var (card, context, _))
                    return;
                device = card;
                MakeConverter(card, context);
            }
            catch (Exception ex)
            {
                GiveUpOn(device, ex);
            }
        }

        private void MakeConverter(ID3D11Device device, ID3D11DeviceContext context)
        {
            ScreenRegionStream.Synthetic?.OnConvert?.Invoke();
            _converter = new Nv12Converter(device, context, _region.Size);
        }

        internal bool HasConverter => _converter is not null;

        /// <summary>Takes the newest picture again when the graphics card lost it. For the end of a recording.</summary>
        public void TakeLostNv12()
        {
            if (_lostFrame >= 0)
                TakeNv12(_lostFrame, always: true, null);
        }

        /// <summary>Takes a picture. <see cref="TryReadNv12"/> hands it over later.</summary>
        /// <param name="always">Also when it is the same as the one before.</param>
        /// <param name="preview">Gets the picture right away.</param>
        /// <returns>False when nothing changed.</returns>
        public bool TakeNv12(long frame, bool always, Action<Bitmap>? preview)
        {
            ThrowIfDisposed();
            bool covered = _stream.Update();
            var marks = new Marks(_includeCursor ? ScreenPointer.Observe(_region) : null, _input?.Observe(_region));
            // A click or key looks different every time.
            if (!always && _lostFrame < 0 && covered && !_stream.Changed && marks.Input is null && marks == _lastMarks)
                return false;

            if (preview is not null || !covered || !TryTakeOnCard(frame, marks))
                _taken.Enqueue(new Taken(frame, TakeSlowly(covered, preview), marks));
            _lostFrame = -1;
            _lastMarks = marks;
            return true;
        }

        private bool TryTakeOnCard(long frame, Marks marks)
        {
            if (_stream.GetPictureOnCard() is not var (device, context, texture) || device == _brokenDevice)
                return false;

            try
            {
                if (_converter is not null && _converter.Device != device)
                    DropConverter();
                if (_converter is null)
                    MakeConverter(device, context);
                ScreenRegionStream.Synthetic?.OnConvert?.Invoke();
                _converter!.Add(texture, Array.ConvertAll([.. marks.GetAreas(_region.Size)], area => Marks.Grow(area, _region.Size)));
            }
            catch (Exception ex)
            {
                GiveUpOn(device, ex);
                return false;
            }

            _taken.Enqueue(new Taken(frame, null, marks));
            return true;
        }

        private unsafe byte[] TakeSlowly(bool covered, Action<Bitmap>? preview)
        {
            int stride = checked(_region.Width * 4), length = Nv12Pixels.GetLength(_region.Size);
            if (_bgra.Length == 0)
                _bgra = new byte[checked(stride * _region.Height)];
            byte[] nv12 = _spare.Length == length ? _spare : new byte[length];
            _spare = [];
            fixed (byte* pixels = _bgra)
            {
                using (var picture = new Bitmap(_region.Width, _region.Height, stride, PixelFormat.Format32bppArgb, (IntPtr)pixels))
                {
                    CaptureCurrentFrame(picture, covered);
                    preview?.Invoke(picture);
                }

                var whole = new Rectangle(Point.Empty, _region.Size);
                Nv12Pixels.Convert((IntPtr)pixels, stride, whole, whole, nv12, _region.Size);
            }

            if (preview is not null)
                _bgra = []; // usually the only one
            return nv12;
        }

        /// <summary>Reads the oldest picture that was taken.</summary>
        /// <param name="buffer">Gets the picture. It is replaced when it has another size.</param>
        /// <param name="wait">Wait until it is ready.</param>
        /// <returns>False when there is none, or none that is ready.</returns>
        public bool TryReadNv12(ref byte[] buffer, bool wait, out long frame)
        {
            frame = -1;
            if (!_taken.TryPeek(out var oldest))
                return false;

            if (oldest.Pixels is not null)
            {
                (_spare, buffer) = (buffer, oldest.Pixels);
            }
            else
            {
                int length = Nv12Pixels.GetLength(_region.Size);
                if (buffer.Length != length)
                    buffer = new byte[length];
                byte[] nv12 = buffer;
                try
                {
                    ScreenRegionStream.Synthetic?.OnConvert?.Invoke();
                    if (!_converter!.TryRead(nv12, wait, (area, pixels, stride) => oldest.Marks.Redraw(area, pixels, stride, nv12, _region.Size, ref _area)))
                        return false;
                }
                catch (Exception ex)
                {
                    GiveUpOn(_converter!.Device, ex);
                    return TryReadNv12(ref buffer, wait, out frame);
                }
            }

            frame = oldest.Frame;
            _taken.Dequeue();
            return true;
        }

        /// <summary>The pictures on the card are lost. From here on they are converted the slow way.</summary>
        private void GiveUpOn(ID3D11Device? device, Exception ex)
        {
            AppDiagnostics.LogWarning("recording.convert", ex.Message, ex);
            _brokenDevice = device;
            DropConverter();
        }

        private void DropConverter()
        {
            _converter?.Dispose();
            _converter = null;
            for (int left = _taken.Count; left > 0; left--)
            {
                var picture = _taken.Dequeue();
                if (picture.Pixels is not null)
                    _taken.Enqueue(picture);
                // An older one is not missed: what came after it is still there.
                _lostFrame = picture.Pixels is null ? picture.Frame : -1;
            }
        }
    }
}
