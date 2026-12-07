using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using OddSnap.Helpers;
using WpfBrushes = System.Windows.Media.Brushes;
using WpfHorizontalAlignment = System.Windows.HorizontalAlignment;
using UiButton = Wpf.Ui.Controls.Button;
using UiControlAppearance = Wpf.Ui.Controls.ControlAppearance;

namespace OddSnap.UI;

/// <summary>
/// Yes/no confirmation laid out like a Windows 11 ContentDialog: title, body text and a
/// footer with equal-width buttons, the primary one in the accent color. Uses WPF-UI
/// controls and theme brushes so it matches the rest of the app.
/// </summary>
internal sealed class ThemedConfirmDialog : Window
{
    // Room around the card for its drop shadow (the window itself is transparent).
    private const double ShadowMargin = 24;

    public bool Confirmed { get; private set; }

    private ThemedConfirmDialog(string title, string message, string primaryText, string secondaryText)
    {
        Theme.Refresh();
        title = Services.LocalizationService.Translate(title);
        message = TranslateParagraphs(message);
        primaryText = Services.LocalizationService.Translate(primaryText);
        secondaryText = Services.LocalizationService.Translate(secondaryText);

        Title = title;
        Width = 448 + ShadowMargin * 2;
        SizeToContent = SizeToContent.Height;
        WindowStyle = WindowStyle.None;
        ResizeMode = ResizeMode.NoResize;
        ShowInTaskbar = false;
        AllowsTransparency = true;
        Background = WpfBrushes.Transparent;
        WindowStartupLocation = WindowStartupLocation.CenterOwner;
        FontFamily = UiChrome.UiFontFamily;
        SetResourceReference(ForegroundProperty, "TextFillColorPrimaryBrush");

        var content = BuildContent(title, message, primaryText, secondaryText);
        Content = content;
        OddSnapUiCaptureVisibility.Track(this);
        UiScale.ApplyToWindow(this, content, scaleWindowBounds: false);
        PreviewKeyDown += (_, e) =>
        {
            if (e.Key == Key.Escape)
            {
                e.Handled = true;
                Close();
            }
        };
    }

    /// <summary>
    /// Translates a message that may consist of several blank-line separated
    /// paragraphs. Callers often pass one combined literal such as
    /// "Reset all settings to defaults?\n\nThis cannot be undone.", but the
    /// translation table stores each sentence separately, so translating the
    /// whole block would never match.
    /// </summary>
    private static string TranslateParagraphs(string message)
    {
        if (string.IsNullOrEmpty(message))
            return message;

        var parts = message.Split("\n\n", StringSplitOptions.None);
        for (var i = 0; i < parts.Length; i++)
            parts[i] = Services.LocalizationService.Translate(parts[i]);

        return string.Join("\n\n", parts);
    }

    /// <param name="danger">Kept for callers; Windows 11 dialogs always use the accent primary button.</param>
    public static bool Confirm(
        Window? owner,
        string title,
        string message,
        string primaryText = "Yes",
        string secondaryText = "No",
        bool danger = true)
    {
        _ = danger;
        var dialog = new ThemedConfirmDialog(title, message, primaryText, secondaryText);
        if (owner is { IsVisible: true })
            dialog.Owner = owner;
        else
            dialog.ShowAlone();

        dialog.ShowDialog();
        return dialog.Confirmed;
    }

    /// <summary>For windows that are not from WPF. The caller sets the owner and shows it.</summary>
    public static ThemedConfirmDialog Create(string title, string message, string primaryText, string secondaryText) => new(title, message, primaryText, secondaryText);

    /// <summary>Nothing keeps it in front, and it has no button on the taskbar to find it again.</summary>
    private void ShowAlone()
    {
        Topmost = true;
        WindowStartupLocation = WindowStartupLocation.CenterScreen;
    }

    private FrameworkElement BuildContent(string title, string message, string primaryText, string secondaryText)
    {
        var card = new Border
        {
            CornerRadius = new CornerRadius(8),
            BorderThickness = new Thickness(1),
            Margin = new Thickness(ShadowMargin),
            Effect = new System.Windows.Media.Effects.DropShadowEffect
            {
                Color = Colors.Black,
                BlurRadius = 32,
                ShadowDepth = 8,
                Direction = 270,
                Opacity = Theme.IsDark ? 0.5 : 0.22
            }
        };
        card.SetResourceReference(Border.BackgroundProperty, "SolidBackgroundFillColorBaseBrush");
        card.SetResourceReference(Border.BorderBrushProperty, "SurfaceStrokeColorFlyoutBrush");

        var root = new Grid();
        root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });

        // Body: slightly lighter layer than the footer, like WinUI's ContentDialog top overlay.
        var body = new Border
        {
            CornerRadius = new CornerRadius(8, 8, 0, 0),
            Padding = new Thickness(24, 24, 24, 24),
            Cursor = System.Windows.Input.Cursors.Arrow
        };
        body.SetResourceReference(Border.BackgroundProperty, "LayerFillColorAltBrush");
        body.MouseLeftButtonDown += (_, e) =>
        {
            if (e.ChangedButton == MouseButton.Left)
                DragMove();
        };

        var bodyStack = new StackPanel();
        var titleText = new TextBlock
        {
            Text = title,
            FontSize = 20,
            FontWeight = FontWeights.SemiBold,
            TextWrapping = TextWrapping.Wrap,
            Margin = new Thickness(0, 0, 0, 12)
        };
        titleText.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorPrimaryBrush");
        bodyStack.Children.Add(titleText);

        var messageText = new TextBlock
        {
            Text = message,
            FontSize = 14,
            TextWrapping = TextWrapping.Wrap,
            LineHeight = 20
        };
        messageText.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorPrimaryBrush");
        bodyStack.Children.Add(messageText);
        body.Child = bodyStack;
        root.Children.Add(body);

        // Footer: equal-width buttons, primary first, separated by a top stroke.
        var footer = new Border
        {
            BorderThickness = new Thickness(0, 1, 0, 0),
            CornerRadius = new CornerRadius(0, 0, 8, 8),
            Padding = new Thickness(24)
        };
        footer.SetResourceReference(Border.BorderBrushProperty, "CardStrokeColorDefaultBrush");

        var buttons = new Grid();
        buttons.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        buttons.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(8) });
        buttons.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });

        var primary = BuildButton(primaryText, UiControlAppearance.Primary, isDefault: true);
        primary.Click += (_, _) =>
        {
            Confirmed = true;
            Close();
        };
        buttons.Children.Add(primary);

        var secondary = BuildButton(secondaryText, UiControlAppearance.Secondary, isDefault: false);
        secondary.Click += (_, _) => Close();
        Grid.SetColumn(secondary, 2);
        buttons.Children.Add(secondary);

        footer.Child = buttons;
        Grid.SetRow(footer, 1);
        root.Children.Add(footer);

        card.Child = root;
        Loaded += (_, _) => primary.Focus();
        return card;
    }

    private static UiButton BuildButton(string text, UiControlAppearance appearance, bool isDefault) => new()
    {
        Content = text,
        Appearance = appearance,
        HorizontalAlignment = WpfHorizontalAlignment.Stretch,
        Height = 32,
        FontSize = 14,
        IsDefault = isDefault,
        IsCancel = !isDefault
    };
}
