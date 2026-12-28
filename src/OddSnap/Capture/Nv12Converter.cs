using System.Drawing;
using Vortice.D3DCompiler;
using Vortice.Direct3D;
using Vortice.Direct3D11;
using Vortice.DXGI;

namespace OddSnap.Capture;

/// <summary>
/// Turns pictures of the screen into NV12, what encoders work with, on the graphics card. That is a lot less to copy
/// and to hand to FFmpeg than the colors of every pixel. Each picture is read a moment later, once the graphics card
/// is done with it, so recording never waits for a busy one.
/// </summary>
internal sealed class Nv12Converter : IDisposable
{
    /// <summary>How many pictures can be on their way at once.</summary>
    public const int Slots = 3;

    // Colors are stored at half the size. Video players expect each to lie on the left pixel of its pair.
    private const string Shader = """
        Texture2D<float4> Source : register(t0);
        static const float3 Light = float3(0.2126, 0.7152, 0.0722);

        float4 Triangle(uint id : SV_VertexID) : SV_Position
        {
            float2 uv = float2((id << 1) & 2, id & 2);
            return float4(uv * float2(2, -2) + float2(-1, 1), 0, 1);
        }

        float Brightness(float4 position : SV_Position) : SV_Target
        {
            return (16 + 219 * dot(Source.Load(int3(position.xy, 0)).rgb, Light)) / 255;
        }

        float3 Row(int2 at)
        {
            return Source.Load(int3(max(at.x - 1, 0), at.y, 0)).rgb + 2 * Source.Load(int3(at, 0)).rgb + Source.Load(int3(at.x + 1, at.y, 0)).rgb;
        }

        float2 Colors(float4 position : SV_Position) : SV_Target
        {
            int2 at = int2(position.xy) * 2;
            float3 color = (Row(at) + Row(at + int2(0, 1))) / 8;
            float light = dot(color, Light);
            return (128 + 224 * float2((color.b - light) / 1.8556, (color.r - light) / 1.5748)) / 255;
        }
        """;

    private static readonly Lazy<(byte[] Vertex, byte[] Brightness, byte[] Colors)> Compiled = new(() => (
        Compiler.Compile(Shader, "Triangle", nameof(Nv12Converter), "vs_4_0").ToArray(),
        Compiler.Compile(Shader, "Brightness", nameof(Nv12Converter), "ps_4_0").ToArray(),
        Compiler.Compile(Shader, "Colors", nameof(Nv12Converter), "ps_4_0").ToArray()));

    private readonly List<IDisposable> _owned = [];
    private readonly ID3D11DeviceContext _context;
    private readonly ID3D11Multithread _threads;
    private readonly Size _size;
    private readonly ID3D11VertexShader _vertex;
    private readonly ID3D11PixelShader _toBrightness, _toColors;
    private readonly ID3D11Texture2D _brightness, _colors;
    private readonly ID3D11RenderTargetView _brightnessView, _colorsView;
    private readonly Slot[] _slots;
    private int _first, _count;

    /// <summary>Where a picture is copied to, for reading.</summary>
    private sealed class Slot(ID3D11Texture2D brightness, ID3D11Texture2D colors)
    {
        public ID3D11Texture2D Brightness { get; } = brightness;
        public ID3D11Texture2D Colors { get; } = colors;
        /// <summary>The areas as they were before converting. Only there once something is drawn on the pictures.</summary>
        public ID3D11Texture2D? Original { get; set; }
        public IReadOnlyList<Rectangle> Areas { get; set; } = [];
    }

    /// <summary>Does the slowest part of making one, which needs no graphics card.</summary>
    public static void Prepare() => _ = Compiled.Value;

    /// <param name="size">Of the pictures. Both sides are even.</param>
    public Nv12Converter(ID3D11Device device, ID3D11DeviceContext context, Size size)
    {
        Device = device;
        _context = context;
        _size = size;
        var half = new Size(size.Width / 2, size.Height / 2);
        try
        {
            _threads = Own(context.QueryInterface<ID3D11Multithread>());
            _vertex = Own(device.CreateVertexShader(Compiled.Value.Vertex));
            _toBrightness = Own(device.CreatePixelShader(Compiled.Value.Brightness));
            _toColors = Own(device.CreatePixelShader(Compiled.Value.Colors));
            _brightness = Own(device.CreateTexture2D(Describe(Format.R8_UNorm, size, BindFlags.RenderTarget)));
            _colors = Own(device.CreateTexture2D(Describe(Format.R8G8_UNorm, half, BindFlags.RenderTarget)));
            _brightnessView = Own(device.CreateRenderTargetView(_brightness));
            _colorsView = Own(device.CreateRenderTargetView(_colors));
            _slots = Enumerable.Range(0, Slots).Select(_ => new Slot(CreateReadable(Format.R8_UNorm, size), CreateReadable(Format.R8G8_UNorm, half))).ToArray();
        }
        catch
        {
            Dispose();
            throw;
        }
    }

    public ID3D11Device Device { get; }

    /// <param name="picture">BGRA. It may change as soon as this returns.</param>
    /// <param name="areas">What <see cref="TryRead"/> needs the original colors of.</param>
    public void Add(ID3D11Texture2D picture, IReadOnlyList<Rectangle> areas)
    {
        if (_count == Slots)
            throw new InvalidOperationException("Every slot is taken.");

        var slot = _slots[(_first + _count) % Slots];
        using var view = Device.CreateShaderResourceView(picture);
        // Windows' capture service draws with the same device on its own thread, and may not come in between.
        _threads.Enter();
        try
        {
            _context.IASetInputLayout(null);
            _context.IASetPrimitiveTopology(PrimitiveTopology.TriangleList);
            _context.VSSetShader(_vertex);
            _context.PSSetShaderResource(0, view);
            Draw(_toBrightness, _brightnessView, _size.Width, _size.Height);
            Draw(_toColors, _colorsView, _size.Width / 2, _size.Height / 2);
            _context.PSSetShaderResource(0, null!);
            _context.OMSetRenderTargets((ID3D11RenderTargetView)null!);

            slot.Areas = areas;
            if (areas.Count > 0)
                slot.Original ??= CreateReadable(Format.B8G8R8A8_UNorm, _size);
            foreach (var area in areas)
            {
                _context.CopySubresourceRegion(slot.Original!, 0, (uint)area.X, (uint)area.Y, 0, picture, 0,
                    new Vortice.Mathematics.Box(area.X, area.Y, 0, area.Right, area.Bottom, 1));
            }

            _context.CopyResource(slot.Brightness, _brightness);
            _context.CopyResource(slot.Colors, _colors);
            _context.Flush(); // or the graphics card would only start when the picture is asked for
        }
        finally { _threads.Leave(); }
        _count++;
    }

    /// <summary>Reads the oldest picture.</summary>
    /// <param name="wait">Wait for the graphics card, instead of giving up when it is still busy with the picture.</param>
    /// <param name="useArea">Gets each area as BGRA, and how many bytes a row takes. Only valid during the call.</param>
    /// <returns>False when it is not ready.</returns>
    public unsafe bool TryRead(byte[] nv12, bool wait, Action<Rectangle, IntPtr, int>? useArea = null)
    {
        if (_count == 0)
            return false;

        // The colors are copied last, so the rest is there when they are.
        var slot = _slots[_first];
        var result = _context.Map(slot.Colors, 0, MapMode.Read, wait ? Vortice.Direct3D11.MapFlags.None : Vortice.Direct3D11.MapFlags.DoNotWait, out var colors);
        if (result == Vortice.DXGI.ResultCode.WasStillDrawing)
            return false;
        result.CheckError();

        try
        {
            int pixels = _size.Width * _size.Height;
            CopyRows(colors, nv12.AsSpan(pixels, pixels / 2), _size.Width);
            CopyRows(_context.Map(slot.Brightness, 0, MapMode.Read, Vortice.Direct3D11.MapFlags.None), nv12.AsSpan(0, pixels), _size.Width);
            _context.Unmap(slot.Brightness, 0);
            if (slot.Areas.Count > 0 && useArea is not null)
            {
                var original = _context.Map(slot.Original!, 0, MapMode.Read, Vortice.Direct3D11.MapFlags.None);
                try
                {
                    foreach (var area in slot.Areas)
                        useArea(area, (IntPtr)((byte*)original.DataPointer + area.Y * (long)original.RowPitch + area.X * 4), (int)original.RowPitch);
                }
                finally { _context.Unmap(slot.Original!, 0); }
            }
        }
        finally { _context.Unmap(slot.Colors, 0); }

        _first = (_first + 1) % Slots;
        _count--;
        return true;
    }

    private void Draw(ID3D11PixelShader shader, ID3D11RenderTargetView target, int width, int height)
    {
        _context.OMSetRenderTargets(target);
        _context.RSSetViewport(0, 0, width, height);
        _context.PSSetShader(shader);
        _context.Draw(3, 0);
    }

    private static unsafe void CopyRows(MappedSubresource from, Span<byte> to, int rowBytes)
    {
        for (int row = 0; row * rowBytes < to.Length; row++)
            new ReadOnlySpan<byte>((byte*)from.DataPointer + row * (long)from.RowPitch, rowBytes).CopyTo(to[(row * rowBytes)..]);
    }

    private static Texture2DDescription Describe(Format format, Size size, BindFlags use) => new(format, (uint)size.Width, (uint)size.Height, 1, 1, use);

    private ID3D11Texture2D CreateReadable(Format format, Size size)
    {
        var description = Describe(format, size, BindFlags.None);
        description.Usage = ResourceUsage.Staging;
        description.CPUAccessFlags = CpuAccessFlags.Read;
        return Own(Device.CreateTexture2D(description));
    }

    private T Own<T>(T resource) where T : IDisposable
    {
        _owned.Add(resource);
        return resource;
    }

    public void Dispose()
    {
        foreach (var resource in _owned)
            resource.Dispose();
        _owned.Clear();
    }
}
