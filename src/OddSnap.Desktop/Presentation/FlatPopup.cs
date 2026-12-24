using System.Windows;

namespace OddSnap.Presentation;

/// <summary>On Windows this takes the shadow off menus and lists. Here they come without one, or with the one of the system.</summary>
public static class FlatPopup
{
    public static readonly DependencyProperty IsFlatProperty = DependencyProperty.RegisterAttached("IsFlat", typeof(bool), typeof(FlatPopup));
    public static bool GetIsFlat(DependencyObject element) => (bool)element.GetValue(IsFlatProperty)!;
    public static void SetIsFlat(DependencyObject element, bool value) => element.SetValue(IsFlatProperty, value);
    public static void Apply() { }
}
