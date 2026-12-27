using System.Drawing;
using System.Runtime.InteropServices;
using Vortice.D3DCompiler;
using Vortice.Direct3D;
using Vortice.Direct3D11;
using Vortice.DXGI;

namespace OddSnap.Capture;

/// <summary>
/// Turns an HDR picture of a monitor into normal colors on the graphics card, so it is quick enough for
/// recordings too. Paper white stays white, and anything brighter keeps its hue instead of being cut off.
/// </summary>
internal sealed class HdrToneMapper : IDisposable
{
    private const string Shader = """
        cbuffer Settings : register(b0) { float2 Origin; float2 Extent; float White; uint Turns; float2 Unused; };
        Texture2D<float4> Source : register(t0);
        SamplerState Pixels : register(s0);

        void Triangle(uint id : SV_VertexID, out float4 position : SV_Position, out float2 uv : TEXCOORD0)
        {
            uv = float2((id << 1) & 2, id & 2);
            position = float4(uv * float2(2, -2) + float2(-1, 1), 0, 1);
        }

        float4 ToneMap(float4 position : SV_Position, float2 uv : TEXCOORD0) : SV_Target
        {
            float2 at = Origin + uv * Extent;
            if (Turns == 1) at = float2(at.y, 1 - at.x);
            else if (Turns == 2) at = 1 - at;
            else if (Turns == 3) at = float2(1 - at.y, at.x);

            float3 color = Source.SampleLevel(Pixels, at, 0).rgb;
            // Scaling the channels together is what keeps the hue of highlights.
            color = saturate(color / max(White, max(color.r, max(color.g, color.b))));
            float3 encoded = color <= 0.0031308 ? color * 12.92 : 1.055 * pow(max(color, 1e-6), 1 / 2.4) - 0.055;
            return float4(encoded, 1);
        }
        """;

    private static readonly Lazy<(byte[] Vertex, byte[] Pixel)> Compiled = new(() => (
        Compiler.Compile(Shader, "Triangle", "HdrToneMapper", "vs_4_0").ToArray(),
        Compiler.Compile(Shader, "ToneMap", "HdrToneMapper", "ps_4_0").ToArray()));

    private readonly ID3D11Device _device;
    private readonly ID3D11DeviceContext _context;
    private readonly ID3D11Multithread _threads;
    private readonly ID3D11VertexShader _vertex;
    private readonly ID3D11PixelShader _pixel;
    private readonly ID3D11Buffer _settings;
    private readonly ID3D11SamplerState _exact;
    private readonly ID3D11SamplerState _smooth;
    private ID3D11Texture2D? _target;
    private ID3D11RenderTargetView? _targetView;
    private ID3D11Texture2D? _readable;
    private Size _size;

    public HdrToneMapper(ID3D11Device device, ID3D11DeviceContext context)
    {
        _device = device;
        _context = context;
        _threads = context.QueryInterface<ID3D11Multithread>();
        _vertex = device.CreateVertexShader(Compiled.Value.Vertex);
        _pixel = device.CreatePixelShader(Compiled.Value.Pixel);
        _settings = device.CreateBuffer(new BufferDescription((uint)Marshal.SizeOf<Settings>(), BindFlags.ConstantBuffer));
        _exact = CreateSampler(Filter.MinMagMipPoint);
        _smooth = CreateSampler(Filter.MinMagMipLinear);
    }

    /// <param name="source">A picture of the whole monitor, as the panel shows it.</param>
    /// <param name="screen">Where the monitor is on the desktop.</param>
    /// <param name="part">The part of the desktop to read, inside <paramref name="screen"/>.</param>
    /// <param name="white">How bright paper white is on this monitor, in multiples of 80 nits.</param>
    public void Render(ID3D11Texture2D source, ModeRotation rotation, Rectangle screen, Rectangle part, float white,
        IntPtr pixels, int stride)
    {
        Render(source, rotation, screen, part, white);
        Read(pixels, stride);
    }

    /// <summary>The same, but the picture stays on the graphics card.</summary>
    /// <returns>Valid until the next picture.</returns>
    public ID3D11Texture2D Render(ID3D11Texture2D source, ModeRotation rotation, Rectangle screen, Rectangle part, float white)
    {
        EnsureTarget(part.Size);
        var description = source.Description;
        bool sideways = rotation is ModeRotation.Rotate90 or ModeRotation.Rotate270;
        // The sizes differ when this monitor is scaled differently from the main one.
        bool sameSize = description.Width == (sideways ? screen.Height : screen.Width) &&
            description.Height == (sideways ? screen.Width : screen.Height);

        var settings = new Settings
        {
            OriginX = (part.X - screen.X) / (float)screen.Width,
            OriginY = (part.Y - screen.Y) / (float)screen.Height,
            ExtentX = part.Width / (float)screen.Width,
            ExtentY = part.Height / (float)screen.Height,
            White = white,
            Turns = rotation switch { ModeRotation.Rotate90 => 1u, ModeRotation.Rotate180 => 2u, ModeRotation.Rotate270 => 3u, _ => 0u },
        };

        using var view = _device.CreateShaderResourceView(source);
        // Windows' capture service draws with the same device on its own thread, and may not come in between.
        _threads.Enter();
        try
        {
            _context.UpdateSubresource(settings, _settings);
            _context.OMSetRenderTargets(_targetView!);
            _context.RSSetViewport(0, 0, part.Width, part.Height);
            _context.IASetInputLayout(null);
            _context.IASetPrimitiveTopology(PrimitiveTopology.TriangleList);
            _context.VSSetShader(_vertex);
            _context.PSSetShader(_pixel);
            _context.PSSetConstantBuffer(0, _settings);
            _context.PSSetSampler(0, sameSize ? _exact : _smooth);
            _context.PSSetShaderResource(0, view);
            _context.Draw(3, 0);
            _context.PSSetShaderResource(0, null!);
            _context.OMSetRenderTargets((ID3D11RenderTargetView)null!);
        }
        finally { _threads.Leave(); }
        return _target!;
    }

    /// <summary>Reads the last picture.</summary>
    public unsafe void Read(IntPtr pixels, int stride)
    {
        _context.CopyResource(_readable!, _target!);
        var map = _context.Map(_readable!, 0, MapMode.Read, Vortice.Direct3D11.MapFlags.None);
        try
        {
            int rowBytes = _size.Width * 4;
            for (int row = 0; row < _size.Height; row++)
                Buffer.MemoryCopy((byte*)map.DataPointer + row * (long)map.RowPitch, (byte*)pixels + row * (long)stride, rowBytes, rowBytes);
        }
        finally { _context.Unmap(_readable!, 0); }
    }

    private void EnsureTarget(Size size)
    {
        if (_target is not null && _size == size)
            return;

        ReleaseTarget();
        var description = new Texture2DDescription(Format.B8G8R8A8_UNorm, (uint)size.Width, (uint)size.Height, 1, 1, BindFlags.RenderTarget | BindFlags.ShaderResource);
        _target = _device.CreateTexture2D(description);
        _targetView = _device.CreateRenderTargetView(_target);
        description.BindFlags = BindFlags.None;
        description.Usage = ResourceUsage.Staging;
        description.CPUAccessFlags = CpuAccessFlags.Read;
        _readable = _device.CreateTexture2D(description);
        _size = size;
    }

    private ID3D11SamplerState CreateSampler(Filter filter) =>
        _device.CreateSamplerState(new SamplerDescription(filter, TextureAddressMode.Clamp, TextureAddressMode.Clamp, TextureAddressMode.Clamp));

    private void ReleaseTarget()
    {
        _targetView?.Dispose();
        _target?.Dispose();
        _readable?.Dispose();
        _targetView = null;
        _target = null;
        _readable = null;
    }

    public void Dispose()
    {
        ReleaseTarget();
        _smooth.Dispose();
        _exact.Dispose();
        _settings.Dispose();
        _pixel.Dispose();
        _vertex.Dispose();
        _threads.Dispose();
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct Settings
    {
        public float OriginX, OriginY, ExtentX, ExtentY, White;
        public uint Turns;
        public float Unused1, Unused2;
    }
}
