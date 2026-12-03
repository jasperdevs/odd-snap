using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using OddSnap.Services;
using MouseEventArgs = System.Windows.Input.MouseEventArgs;
using UserControl = System.Windows.Controls.UserControl;

namespace OddSnap.UI.Controls;

public partial class OddSnapTitleBar : UserControl
{
    public static readonly DependencyProperty TitleProperty =
        DependencyProperty.Register(
            nameof(Title),
            typeof(string),
            typeof(OddSnapTitleBar),
            new PropertyMetadata(string.Empty));

    /// <summary>
    /// The English author text. <see cref="Title"/> holds the localized value so
    /// the binding inside the template keeps working, while this records what to
    /// translate from when the interface language changes.
    /// </summary>
    public static readonly DependencyProperty SourceTitleProperty =
        DependencyProperty.Register(
            nameof(SourceTitle),
            typeof(string),
            typeof(OddSnapTitleBar),
            new PropertyMetadata(string.Empty));

    public event EventHandler? CloseRequested;
    public event EventHandler? MinimizeRequested;

    public OddSnapTitleBar()
    {
        InitializeComponent();
        Loaded += (_, _) => RefreshIcons();
        IsVisibleChanged += (_, _) => RefreshIcons();
        Loaded += (_, _) => ApplyLocalizedTitle();
        IsVisibleChanged += (_, _) => ApplyLocalizedTitle();
    }

    public string Title
    {
        get => (string)GetValue(TitleProperty);
        set
        {
            // Remember the authored (English) text once, then show the
            // translation. XAML assigns the literal, code assigns the key.
            SourceTitle = LocalizationService.ToSourceKey(value);
            SetValue(TitleProperty, LocalizationService.Translate(SourceTitle));
        }
    }

    public string SourceTitle
    {
        get => (string)GetValue(SourceTitleProperty);
        set => SetValue(SourceTitleProperty, value);
    }

    private void ApplyLocalizedTitle()
    {
        // Prefer the recorded source. When the control is created entirely in
        // XAML the setter already ran and SourceTitle is set; when it is reused
        // across windows the current Title may be a stale translation.
        var source = SourceTitle;
        if (string.IsNullOrEmpty(source))
            source = LocalizationService.ToSourceKey(Title);
        if (string.IsNullOrEmpty(source))
            return;

        SourceTitle = source;
        var localized = LocalizationService.Translate(source);
        if (!string.Equals(Title, localized, StringComparison.Ordinal))
            SetValue(TitleProperty, localized);
    }

    /// <summary>Glyphs follow the theme brushes; kept for callers that refresh on theme change.</summary>
    public void RefreshIcons()
    {
    }

    private Window? OwnerWindow => Window.GetWindow(this);

    private void TitleBar_MouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        if (e.ChangedButton != MouseButton.Left)
            return;

        try { OwnerWindow?.DragMove(); } catch { }
    }

    private void MinimizeBtn_MouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        e.Handled = true;
        if (MinimizeRequested is { } minimize)
        {
            minimize(this, EventArgs.Empty);
            return;
        }
        if (OwnerWindow is { } window)
            window.WindowState = WindowState.Minimized;
    }

    private void CloseBtn_MouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        e.Handled = true;
        CloseRequested?.Invoke(this, EventArgs.Empty);
    }

    // Windows 11 caption hover: subtle fill, or the red close button with a white glyph.
    private static readonly SolidColorBrush CloseHoverBrush = CreateFrozen(System.Windows.Media.Color.FromRgb(0xC4, 0x2B, 0x1C));

    private static SolidColorBrush CreateFrozen(System.Windows.Media.Color color)
    {
        var brush = new SolidColorBrush(color);
        brush.Freeze();
        return brush;
    }

    private void TitleBtn_MouseEnter(object sender, MouseEventArgs e)
    {
        if (sender is not Border border)
            return;

        if (ReferenceEquals(border, CloseBtn))
        {
            border.Background = CloseHoverBrush;
            CloseIcon.Foreground = System.Windows.Media.Brushes.White;
        }
        else
        {
            border.SetResourceReference(Border.BackgroundProperty, "SubtleFillColorSecondaryBrush");
        }
    }

    private void TitleBtn_MouseLeave(object sender, MouseEventArgs e)
    {
        if (sender is not Border border)
            return;

        border.Background = System.Windows.Media.Brushes.Transparent;
        if (ReferenceEquals(border, CloseBtn))
            CloseIcon.ClearValue(TextBlock.ForegroundProperty);
    }
}
