using System.Windows;
using OddSnap.Models;

namespace OddSnap.Helpers;

public enum ToastButtonKind
{
    Close,
    Pin,
    Save,
    Copy,
    Office,
    AiRedirect,
    Delete,
    Share,
    Edit,
    Float
}

public static class ToastButtonLayout
{
    /// <summary>The same symbols as in Windows' own Snipping Tool where it has one.</summary>
    public static string GetIcon(ToastButtonKind button) => button switch
    {
        ToastButtonKind.Close => "close",
        ToastButtonKind.Pin => "keepOpen",
        ToastButtonKind.Save => "save",
        ToastButtonKind.Copy => "copy",
        ToastButtonKind.Office => "export",
        ToastButtonKind.AiRedirect => "ai_redirect",
        ToastButtonKind.Share => "share",
        ToastButtonKind.Edit => "edit",
        ToastButtonKind.Float => "pin",
        _ => "trash"
    };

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

    /// <summary>How wide a preview has to be so the visible buttons do not overlap.</summary>
    public static int GetRowWidth(AppSettings.ToastButtonLayoutSettings settings)
    {
        const int step = 40, gap = 8;
        var used = Enum.GetValues<ToastButtonKind>().Where(button => IsVisible(settings, button)).Select(button => GetSlot(settings, button)).ToHashSet();
        int Side(ToastButtonSlot outer, ToastButtonSlot inner) => used.Contains(inner) ? step * 2 : used.Contains(outer) ? step : 0;
        int Row(int left, int right, bool center) => center ? Math.Max(left, right) * 2 + step + gap : left + right + gap;

        return Math.Max(
            Row(Side(ToastButtonSlot.TopLeft, ToastButtonSlot.TopInnerLeft), Side(ToastButtonSlot.TopRight, ToastButtonSlot.TopInnerRight), used.Contains(ToastButtonSlot.TopCenter)),
            Row(Side(ToastButtonSlot.BottomLeft, ToastButtonSlot.BottomInnerLeft), Side(ToastButtonSlot.BottomRight, ToastButtonSlot.BottomInnerRight), used.Contains(ToastButtonSlot.BottomCenter)));
    }

    public static ToastButtonSlot GetSlot(AppSettings.ToastButtonLayoutSettings settings, ToastButtonKind button)
        => button switch
        {
            ToastButtonKind.Close => settings.CloseSlot,
            ToastButtonKind.Pin => settings.PinSlot,
            ToastButtonKind.Save => settings.SaveSlot,
            ToastButtonKind.Copy => settings.CopySlot,
            ToastButtonKind.Office => settings.OfficeSlot,
            ToastButtonKind.AiRedirect => settings.AiRedirectSlot,
            ToastButtonKind.Delete => settings.DeleteSlot,
            ToastButtonKind.Share => settings.ShareSlot,
            ToastButtonKind.Edit => settings.EditSlot,
            ToastButtonKind.Float => settings.FloatSlot,
            _ => ToastButtonSlot.BottomInnerLeft
        };

    public static bool IsVisible(AppSettings.ToastButtonLayoutSettings settings, ToastButtonKind button)
        => button switch
        {
            ToastButtonKind.Close => settings.ShowClose,
            ToastButtonKind.Pin => settings.ShowPin,
            ToastButtonKind.Save => settings.ShowSave,
            ToastButtonKind.Copy => settings.ShowCopy,
            ToastButtonKind.Office => settings.ShowOffice,
            ToastButtonKind.AiRedirect => settings.ShowAiRedirect,
            ToastButtonKind.Delete => settings.ShowDelete,
            ToastButtonKind.Share => settings.ShowShare,
            ToastButtonKind.Edit => settings.ShowEdit,
            ToastButtonKind.Float => settings.ShowFloat,
            _ => false
        };

    public static void SetVisible(AppSettings.ToastButtonLayoutSettings settings, ToastButtonKind button, bool visible)
    {
        switch (button)
        {
            case ToastButtonKind.Close: settings.ShowClose = visible; break;
            case ToastButtonKind.Pin: settings.ShowPin = visible; break;
            case ToastButtonKind.Save: settings.ShowSave = visible; break;
            case ToastButtonKind.Copy: settings.ShowCopy = visible; break;
            case ToastButtonKind.Office: settings.ShowOffice = visible; break;
            case ToastButtonKind.AiRedirect: settings.ShowAiRedirect = visible; break;
            case ToastButtonKind.Delete: settings.ShowDelete = visible; break;
            case ToastButtonKind.Share: settings.ShowShare = visible; break;
            case ToastButtonKind.Edit: settings.ShowEdit = visible; break;
            case ToastButtonKind.Float: settings.ShowFloat = visible; break;
        }
    }

    public static void AssignSlot(AppSettings.ToastButtonLayoutSettings settings, ToastButtonKind button, ToastButtonSlot targetSlot)
    {
        var currentSlot = GetSlot(settings, button);
        if (currentSlot == targetSlot)
            return;

        var occupant = FindButtonAt(settings, targetSlot);
        SetSlot(settings, button, targetSlot);
        if (occupant.HasValue && occupant.Value != button)
            SetSlot(settings, occupant.Value, currentSlot);
    }

    public static ToastButtonKind? FindButtonAt(AppSettings.ToastButtonLayoutSettings settings, ToastButtonSlot slot)
    {
        if (settings.CloseSlot == slot) return ToastButtonKind.Close;
        if (settings.PinSlot == slot) return ToastButtonKind.Pin;
        if (settings.SaveSlot == slot) return ToastButtonKind.Save;
        if (settings.CopySlot == slot) return ToastButtonKind.Copy;
        if (settings.OfficeSlot == slot) return ToastButtonKind.Office;
        if (settings.AiRedirectSlot == slot) return ToastButtonKind.AiRedirect;
        if (settings.DeleteSlot == slot) return ToastButtonKind.Delete;
        if (settings.ShareSlot == slot) return ToastButtonKind.Share;
        if (settings.EditSlot == slot) return ToastButtonKind.Edit;
        if (settings.FloatSlot == slot) return ToastButtonKind.Float;
        return null;
    }

    private static void SetSlot(AppSettings.ToastButtonLayoutSettings settings, ToastButtonKind button, ToastButtonSlot slot)
    {
        switch (button)
        {
            case ToastButtonKind.Close: settings.CloseSlot = slot; break;
            case ToastButtonKind.Pin: settings.PinSlot = slot; break;
            case ToastButtonKind.Save: settings.SaveSlot = slot; break;
            case ToastButtonKind.Copy: settings.CopySlot = slot; break;
            case ToastButtonKind.Office: settings.OfficeSlot = slot; break;
            case ToastButtonKind.AiRedirect: settings.AiRedirectSlot = slot; break;
            case ToastButtonKind.Delete: settings.DeleteSlot = slot; break;
            case ToastButtonKind.Share: settings.ShareSlot = slot; break;
            case ToastButtonKind.Edit: settings.EditSlot = slot; break;
            case ToastButtonKind.Float: settings.FloatSlot = slot; break;
        }
    }
}
