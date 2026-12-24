namespace System.Windows.Controls;

/// <summary>
/// Boxes below each other become the rows of one, with a line between them, as in the settings of macOS and GNOME.
/// One that is hidden is left out, and one with a margin of its own above it starts another box.
/// </summary>
public static class Rows
{
    /// <summary>Whether something is on a row, however deep. Controls look calmer there.</summary>
    public static readonly DependencyProperty IsInRowProperty = DependencyProperty.RegisterAttached("IsInRow", typeof(bool), typeof(Rows), new FrameworkPropertyMetadata(false, FrameworkPropertyMetadataOptions.Inherits));

    public static readonly DependencyProperty IsRowProperty = DependencyProperty.RegisterAttached("IsRow", typeof(bool), typeof(Rows), new PropertyMetadata(false, (d, e) =>
    {
        if (d is not FrameworkElement row || e.NewValue is not true)
            return;
        row.SetValue(IsInRowProperty, true);
        row.Loaded += (_, _) =>
        {
            // Once for all of them, when the last one is there.
            if (row.Parent is Panel panel && panel.Children.LastOrDefault(IsRow) == row)
                Join(panel);
        };
        row.IsVisibleChanged += (_, _) =>
        {
            if (row.IsLoaded && row.Parent is Panel panel)
                Join(panel);
        };
    }));

    internal static readonly DependencyProperty HasLineProperty = DependencyProperty.RegisterAttached("HasLine", typeof(bool), typeof(Rows), new FrameworkPropertyMetadata(false, FrameworkPropertyMetadataOptions.AffectsRender));

    public static bool GetIsRow(DependencyObject element) => (bool)element.GetValue(IsRowProperty)!;
    public static bool GetIsInRow(DependencyObject element) => (bool)element.GetValue(IsInRowProperty)!;
    public static void SetIsInRow(DependencyObject element, bool value) => element.SetValue(IsInRowProperty, value);
    public static void SetIsRow(DependencyObject element, bool value) => element.SetValue(IsRowProperty, value);
    private static bool IsRow(UIElement element) => GetIsRow(element);

    /// <summary>A list of rows among other rows, like the one that is filled in code.</summary>
    private static bool IsOnlyRows(UIElement element) =>
        element is StackPanel { Orientation: Orientation.Vertical } list && list.Margin == default && list.Children.Count > 0 && list.Children.All(IsRow);

    private static IEnumerable<UIElement> Visible(Panel panel) =>
        panel.Children.Where(child => child.Visibility == Visibility.Visible).SelectMany(child => IsOnlyRows(child) ? Visible((Panel)child) : [child]);

    private static void Join(Panel panel)
    {
        while (IsOnlyRows(panel) && panel.Parent is StackPanel { Orientation: Orientation.Vertical } around)
            panel = around;
        var box = new List<FrameworkElement>();
        foreach (var child in Visible(panel).ToList())
        {
            var row = IsRow(child) ? (FrameworkElement)child : null;
            if (row is null || row.Margin.Top > 0 || box.Count > 0 && box[^1].Margin.Bottom > 0)
                Close();
            if (row is not null)
                box.Add(row);
        }

        Close();

        void Close()
        {
            for (int i = 0; i < box.Count; i++)
            {
                var row = box[i];
                bool first = i == 0, last = i == box.Count - 1;
                double radius = row.TryFindResource("ControlCornerRadius") is CornerRadius corners ? corners.TopLeft : 8;
                var shape = new CornerRadius(first ? radius : 0, first ? radius : 0, last ? radius : 0, last ? radius : 0);
                var edge = new Thickness(1, first ? 1 : 0, 1, last ? 1 : 0);
                if (row is Border border)
                    (border.CornerRadius, border.BorderThickness) = (shape, edge);
                else if (row is Control control)
                    (control.CornerRadius, control.BorderThickness) = (shape, edge);
                row.SetValue(HasLineProperty, !first);
            }

            box.Clear();
        }
    }

    /// <summary>The line above a row, not all the way on a Mac.</summary>
    internal static void DrawLine(Border border, Media.DrawingContext context)
    {
        var row = border.TemplatedParent is Control { } owner && (bool)owner.GetValue(HasLineProperty)! && border.BorderThickness.Left > 0 ? owner : (FrameworkElement)border;
        if (!(bool)row.GetValue(HasLineProperty)! || row.TryFindResource("DividerStrokeColorDefaultBrush") is not Media.Brush brush)
            return;
        double inset = SystemLook.IsMac ? 10 : 0;
        context.DrawRectangle(brush, null, new Rect(inset, 0, Math.Max(0, border.RenderSize.Width - inset * 2), 1));
    }
}
