using System.Windows;
using OddSnap.Models;

namespace OddSnap.Helpers;

public static partial class ToastButtonLayout
{
    public static (System.Windows.HorizontalAlignment horizontal, System.Windows.VerticalAlignment vertical, Thickness margin) ToPlacement(
        ToastButtonSlot slot,
        double inset = 8)
    {
        return slot switch
        {
            ToastButtonSlot.TopLeft => (System.Windows.HorizontalAlignment.Left, System.Windows.VerticalAlignment.Top, new Thickness(inset, inset, 0, 0)),
            ToastButtonSlot.TopInnerLeft => (System.Windows.HorizontalAlignment.Left, System.Windows.VerticalAlignment.Top, new Thickness(inset + 40, inset, 0, 0)),
            ToastButtonSlot.TopInnerRight => (System.Windows.HorizontalAlignment.Right, System.Windows.VerticalAlignment.Top, new Thickness(0, inset, inset + 40, 0)),
            ToastButtonSlot.TopCenter => (System.Windows.HorizontalAlignment.Center, System.Windows.VerticalAlignment.Top, new Thickness(0, inset, 0, 0)),
            ToastButtonSlot.BottomCenter => (System.Windows.HorizontalAlignment.Center, System.Windows.VerticalAlignment.Bottom, new Thickness(0, 0, 0, inset)),
            ToastButtonSlot.TopRight => (System.Windows.HorizontalAlignment.Right, System.Windows.VerticalAlignment.Top, new Thickness(0, inset, inset, 0)),
            ToastButtonSlot.BottomLeft => (System.Windows.HorizontalAlignment.Left, System.Windows.VerticalAlignment.Bottom, new Thickness(inset, 0, 0, inset)),
            ToastButtonSlot.BottomInnerLeft => (System.Windows.HorizontalAlignment.Left, System.Windows.VerticalAlignment.Bottom, new Thickness(inset + 40, 0, 0, inset)),
            ToastButtonSlot.BottomInnerRight => (System.Windows.HorizontalAlignment.Right, System.Windows.VerticalAlignment.Bottom, new Thickness(0, 0, inset + 40, inset)),
            _ => (System.Windows.HorizontalAlignment.Right, System.Windows.VerticalAlignment.Bottom, new Thickness(0, 0, inset, inset))
        };
    }
}
