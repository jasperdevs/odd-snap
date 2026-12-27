using Vortice.DXGI;
using static Vortice.DXGI.DXGI;

namespace OddSnap.Services;

internal static partial class VideoEncoders
{
    static partial void FindCards(ref string? cards)
    {
        using var factory = CreateDXGIFactory1<IDXGIFactory1>();
        var found = new List<string>();
        for (uint index = 0; factory.EnumAdapters1(index, out IDXGIAdapter1 adapter).Success; index++)
        {
            using (adapter)
            {
                var description = adapter.Description1;
                if ((description.Flags & AdapterFlags.Software) != 0)
                    continue;
                // The only interface Windows still tells the driver version for.
                adapter.CheckInterfaceSupport(typeof(IDXGIDevice).GUID, out long driver);
                found.Add($"{description.Description} {driver:x}");
            }
        }

        if (found.Count > 0)
            cards = string.Join("; ", found);
    }
}
