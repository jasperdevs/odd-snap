using System.Drawing;
using System.Windows.Media.Imaging;

namespace OddSnap.Helpers;

public static partial class FluentIcons
{
    public static BitmapSource? RenderWpf(string id, Color color, int size, bool active = false)
        => StreamlineIcons.RenderWpf(id, color, size, active);

    public static System.Windows.Media.ImageSource? GetImage(string id, Color color, bool active = false)
        => StreamlineIcons.GetImage(id, color, active);
}
