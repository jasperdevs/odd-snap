using System.Windows;
using OddSnap.Models;

namespace OddSnap.UI;

internal static partial class PopupWindowHelper
{
    public static (double targetLeft, double targetTop, double startLeft, double startTop, bool animateLeft) GetPlacement(
        ToastPosition position,
        double actualWidth,
        double actualHeight,
        Rect workArea,
        double edge = 8,
        double stackOffset = 0,
        double offScreenDistance = 10)
    {
        var safeStackOffset = Math.Max(0, stackOffset);
        var stackedEdge = edge + safeStackOffset;
        return position switch
        {
            ToastPosition.Left =>
                (workArea.Left + edge, workArea.Bottom - actualHeight - stackedEdge, workArea.Left - actualWidth - offScreenDistance, workArea.Bottom - actualHeight - stackedEdge, true),
            ToastPosition.TopLeft =>
                (workArea.Left + edge, workArea.Top + stackedEdge, workArea.Left + edge, workArea.Top - actualHeight - offScreenDistance, false),
            ToastPosition.TopRight =>
                (workArea.Right - actualWidth - edge, workArea.Top + stackedEdge, workArea.Right - actualWidth - edge, workArea.Top - actualHeight - offScreenDistance, false),
            _ =>
                (workArea.Right - actualWidth - edge, workArea.Bottom - actualHeight - stackedEdge, workArea.Right + offScreenDistance, workArea.Bottom - actualHeight - stackedEdge, true),
        };
    }

    public static (double exitLeft, double exitTop, bool animateLeft) GetDismissPlacement(
        ToastPosition position,
        double actualWidth,
        double actualHeight,
        Rect workArea,
        double edge = 8,
        double stackOffset = 0,
        double exitDistance = 20)
    {
        var safeStackOffset = Math.Max(0, stackOffset);
        var stackedEdge = edge + safeStackOffset;
        return position switch
        {
            ToastPosition.Left =>
                (workArea.Left - actualWidth - exitDistance, workArea.Bottom - actualHeight - stackedEdge, true),
            ToastPosition.TopLeft =>
                (workArea.Left + edge, workArea.Top - actualHeight - exitDistance - safeStackOffset, false),
            ToastPosition.TopRight =>
                (workArea.Right - actualWidth - edge, workArea.Top - actualHeight - exitDistance - safeStackOffset, false),
            _ =>
                (workArea.Right + exitDistance, workArea.Bottom - actualHeight - stackedEdge, true),
        };
    }

    /// <summary>For a size on that monitor. To place a window, see <see cref="WindowPlacement"/>.</summary>
    internal static Rect PhysicalPixelsToDips(System.Drawing.Rectangle physicalRect, System.Drawing.Point monitorPoint)
    {
        var (scaleX, scaleY) = GetScaleForPoint(monitorPoint);
        return new Rect(
            physicalRect.Left / scaleX,
            physicalRect.Top / scaleY,
            physicalRect.Width / scaleX,
            physicalRect.Height / scaleY);
    }
}
