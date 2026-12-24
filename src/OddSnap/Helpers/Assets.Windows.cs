using System.IO;

namespace OddSnap.Helpers;

/// <summary>The pictures that come with OddSnap.</summary>
internal static class Assets
{
    public static Stream Open(string name)
        => System.Windows.Application.GetResourceStream(new Uri($"pack://application:,,,/OddSnap;component/Assets/{name}"))?.Stream ?? throw new FileNotFoundException(name);
}
