using System.Windows.Media;
using Avalonia.Controls;

namespace OddSnap.Helpers;

/// <summary>The menu of the icon in the panel or the menu bar. The system draws it.</summary>
internal sealed class TrayMenu
{
    private readonly List<NativeMenuItemBase> _items = [];

    /// <summary>Without the icon: menus have none on macOS, and none next to the clock in GNOME.</summary>
    public void Add(string text, string? shortcut, ImageSource? icon, Action onClick)
    {
        var item = new NativeMenuItem(shortcut is null || OperatingSystem.IsMacOS() ? text : $"{text}  ({shortcut})");
        item.Click += (_, _) => onClick();
        _items.Add(item);
    }

    public void AddSeparator() => _items.Add(new NativeMenuItemSeparator());

    public void PutInto(NativeMenu menu)
    {
        menu.Items.Clear();
        foreach (var item in _items)
            menu.Items.Add(item);
    }
}
