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
    Share
}

public static class ToastButtonLayout
{
    /// <summary>The same symbols as in Windows' own Snipping Tool where it has one.</summary>
    public static string GetIcon(ToastButtonKind button) => button switch
    {
        ToastButtonKind.Close => "close",
        ToastButtonKind.Pin => "pin",
        ToastButtonKind.Save => "save",
        ToastButtonKind.Copy => "copy",
        ToastButtonKind.Office => "export",
        ToastButtonKind.AiRedirect => "ai_redirect",
        ToastButtonKind.Share => "share",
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
            ToastButtonSlot.TopRight => (System.Windows.HorizontalAlignment.Right, System.Windows.VerticalAlignment.Top, new Thickness(0, inset, inset, 0)),
            ToastButtonSlot.BottomLeft => (System.Windows.HorizontalAlignment.Left, System.Windows.VerticalAlignment.Bottom, new Thickness(inset, 0, 0, inset)),
            ToastButtonSlot.BottomInnerLeft => (System.Windows.HorizontalAlignment.Left, System.Windows.VerticalAlignment.Bottom, new Thickness(inset + 40, 0, 0, inset)),
            ToastButtonSlot.BottomInnerRight => (System.Windows.HorizontalAlignment.Right, System.Windows.VerticalAlignment.Bottom, new Thickness(0, 0, inset + 40, inset)),
            _ => (System.Windows.HorizontalAlignment.Right, System.Windows.VerticalAlignment.Bottom, new Thickness(0, 0, inset, inset))
        };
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
        }
    }
}
