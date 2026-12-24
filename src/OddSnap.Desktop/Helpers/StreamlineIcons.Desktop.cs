using System.Windows;
using System.Windows.Media;
using OddSnap.Toolkit;

namespace OddSnap.Helpers;

public static partial class StreamlineIcons
{
    static partial void FindInSystem(string id, bool active, SolidColorBrush brush, bool forWindow, ref Drawing? drawing)
    {
        using var small = Desktop.Current.GetIcon(id, active, 8);
        if (small is not null)
            drawing = new IconDrawing(id, active, brush, new Rect(0, 0, ViewBoxSize, ViewBoxSize), forWindow ? IconDrawing.WindowDetail : 1);
    }
}
