using System.Drawing;
using System.Runtime.InteropServices;
using OddSnap.Capture;
using Vortice.Direct3D;
using Vortice.Direct3D11;
using Vortice.DXGI;
using Xunit;
using static Vortice.Direct3D11.D3D11;

namespace OddSnap.Tests;

/// <summary>Runs on Windows' software graphics device, so no HDR monitor or graphics card is needed.</summary>
public sealed class HdrToneMapperTests : IDisposable
{
    private readonly ID3D11Device _device;
    private readonly ID3D11DeviceContext _context;
    private readonly HdrToneMapper _toneMapper;

    public HdrToneMapperTests()
    {
        D3D11CreateDevice(null, DriverType.Warp, DeviceCreationFlags.BgraSupport, [FeatureLevel.Level_11_0], out _device!, out _context!).CheckError();
        _toneMapper = new HdrToneMapper(_device, _context);
    }

    [Theory]
    [InlineData(2.5f, 2.5f, 2.5f, 2.5f, 0xffffffffu)] // Desktop white at 200 nits.
    [InlineData(0.45f, 0.45f, 0.45f, 2.5f, 0xff767676u)] // 18% gray at the same setting.
    [InlineData(0.18f, 0.18f, 0.18f, 1f, 0xff767676u)] // The same gray at 80 nits.
    [InlineData(4f, 2f, -0.1f, 2f, 0xffffbc00u)] // Keeps its hue above paper white.
    [InlineData(12.5f, 12.5f, 12.5f, 2.5f, 0xffffffffu)] // A 1000 nit highlight.
    [InlineData(0f, 0f, 0f, 2.5f, 0xff000000u)]
    public void Issue93_ConvertsDesktopScRgbToOpaqueSrgb(float red, float green, float blue, float white, uint expected)
    {
        var actual = Render([(red, green, blue)], new Size(1, 1), ModeRotation.Identity, new Rectangle(0, 0, 1, 1), new Rectangle(0, 0, 1, 1), white);
        Assert.Equal(expected, Assert.Single(actual));
    }

    [Fact]
    public void ReadsOnlyTheRequestedPartOfAMonitorLeftOfTheMainOne()
    {
        // 4x2 monitor at -4, with a different gray in every pixel.
        var picture = Enumerable.Range(0, 8).Select(i => Gray(i / 8f)).ToArray();
        var actual = Render(picture, new Size(4, 2), ModeRotation.Identity, new Rectangle(-4, 0, 4, 2), new Rectangle(-3, 1, 2, 1), 1f);
        Assert.Equal([Encode(5 / 8f), Encode(6 / 8f)], actual);
    }

    [Theory]
    [InlineData(ModeRotation.Rotate90, new[] { 4, 2, 0, 5, 3, 1 }, 3, 2)]
    [InlineData(ModeRotation.Rotate180, new[] { 5, 4, 3, 2, 1, 0 }, 2, 3)]
    [InlineData(ModeRotation.Rotate270, new[] { 1, 3, 5, 0, 2, 4 }, 3, 2)]
    public void TurnsThePictureOfARotatedMonitorUpright(ModeRotation rotation, int[] expected, int width, int height)
    {
        var picture = Enumerable.Range(0, 6).Select(i => Gray((i + 1) / 8f)).ToArray(); // 2 wide, 3 tall
        var screen = new Rectangle(0, 0, width, height);
        var actual = Render(picture, new Size(2, 3), rotation, screen, screen, 1f);
        Assert.Equal(expected.Select(i => Encode((i + 1) / 8f)), actual);
    }

    [Fact]
    public void FitsAMonitorWithAnotherDisplayScale()
    {
        // Windows describes a 4x4 panel as 2x2 to an app that is not aware of its scale.
        var picture = Enumerable.Range(0, 16).Select(i => Gray(i % 4 < 2 ? 0.25f : 0.75f)).ToArray();
        var screen = new Rectangle(0, 0, 2, 2);
        var actual = Render(picture, new Size(4, 4), ModeRotation.Identity, screen, screen, 1f);
        Assert.Equal([Encode(0.25f), Encode(0.75f), Encode(0.25f), Encode(0.75f)], actual);
    }

    [Fact]
    public void OnlyThePlainDesktopColorSpaceIsNotHdr()
    {
        Assert.False(DesktopMonitors.IsHdr(ColorSpaceType.RgbFullG22NoneP709));
        Assert.True(DesktopMonitors.IsHdr(ColorSpaceType.RgbFullG2084NoneP2020));
    }

    private uint[] Render((float R, float G, float B)[] picture, Size size, ModeRotation rotation, Rectangle screen, Rectangle part, float white)
    {
        var halves = picture.SelectMany(p => new[] { (Half)p.R, (Half)p.G, (Half)p.B, (Half)1 }).ToArray();
        var handle = GCHandle.Alloc(halves, GCHandleType.Pinned);
        try
        {
            using var texture = _device.CreateTexture2D(
                new Texture2DDescription(Format.R16G16B16A16_Float, (uint)size.Width, (uint)size.Height, 1, 1, BindFlags.ShaderResource),
                new SubresourceData(handle.AddrOfPinnedObject(), (uint)size.Width * 8));
            var pixels = new uint[part.Width * part.Height];
            var output = GCHandle.Alloc(pixels, GCHandleType.Pinned);
            try { _toneMapper.Render(texture, rotation, screen, part, white, output.AddrOfPinnedObject(), part.Width * 4); }
            finally { output.Free(); }
            return pixels;
        }
        finally { handle.Free(); }
    }

    private static (float, float, float) Gray(float value) => (value, value, value);

    private static uint Encode(float value)
    {
        uint level = (uint)MathF.Round((value <= 0.0031308f ? value * 12.92f : 1.055f * MathF.Pow(value, 1 / 2.4f) - 0.055f) * 255);
        return 0xff000000 | level << 16 | level << 8 | level;
    }

    public void Dispose()
    {
        _toneMapper.Dispose();
        _context.Dispose();
        _device.Dispose();
    }
}
