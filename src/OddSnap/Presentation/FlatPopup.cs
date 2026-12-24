using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Media;

namespace OddSnap.Presentation;

/// <summary>
/// Takes the shadow off tooltips, menus and dropdown lists. It is written into their Windows templates, so it can
/// only go once they are made.
/// </summary>
public static class FlatPopup
{
    public static void Apply()
    {
        EventManager.RegisterClassHandler(typeof(System.Windows.Controls.ToolTip), System.Windows.Controls.ToolTip.OpenedEvent, new RoutedEventHandler((tip, _) => RemoveShadows((DependencyObject)tip)));
        EventManager.RegisterClassHandler(typeof(ContextMenu), ContextMenu.OpenedEvent, new RoutedEventHandler((menu, _) =>
        {
            RemoveShadows((DependencyObject)menu);
            if (((ContextMenu)menu).FlowDirection == System.Windows.FlowDirection.RightToLeft)
                Services.LocalizationService.ApplyTo((ContextMenu)menu); // turns the arrows of what opens further
        }));
        EventManager.RegisterClassHandler(typeof(MenuItem), MenuItem.SubmenuOpenedEvent, new RoutedEventHandler((item, _) => RemoveShadows(OpenPopup((DependencyObject)item))));
    }

    /// <summary>For a dropdown list, which has no event of its own that every one of them can be caught with.</summary>
    public static readonly DependencyProperty IsFlatProperty = DependencyProperty.RegisterAttached(
        "IsFlat", typeof(bool), typeof(FlatPopup), new PropertyMetadata(false, (element, e) =>
        {
            if (e.NewValue is true && element is System.Windows.Controls.ComboBox box)
                box.DropDownOpened += (_, _) => RemoveShadows(OpenPopup(box));
        }));

    public static bool GetIsFlat(DependencyObject element) => (bool)element.GetValue(IsFlatProperty);
    public static void SetIsFlat(DependencyObject element, bool value) => element.SetValue(IsFlatProperty, value);

    private static DependencyObject? OpenPopup(DependencyObject element)
    {
        for (int i = 0; i < VisualTreeHelper.GetChildrenCount(element); i++)
        {
            var child = VisualTreeHelper.GetChild(element, i);
            if ((child is Popup popup ? popup.Child : OpenPopup(child)) is { } found)
                return found;
        }

        return null;
    }

    private static void RemoveShadows(DependencyObject? element)
    {
        if (element is null)
            return;

        if (element is UIElement { Effect: not null } shown)
            shown.Effect = null;
        for (int i = 0; i < VisualTreeHelper.GetChildrenCount(element); i++)
            RemoveShadows(VisualTreeHelper.GetChild(element, i));
    }
}
