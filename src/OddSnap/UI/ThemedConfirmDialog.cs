using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using OddSnap.Helpers;
using UiButton = Wpf.Ui.Controls.Button;

namespace OddSnap.UI;

/// <summary>
/// Yes/no confirmation: title, body text and the same row of buttons as every other window, the primary one in the
/// accent color, or red if something is lost.
/// </summary>
internal sealed class ThemedConfirmDialog : Window
{
    private Action? _whenYes;

    public bool Confirmed { get; private set; }

    private ThemedConfirmDialog(string title, string message, string primaryText, string secondaryText, bool danger)
    {
        Theme.Refresh();
        title = Services.LocalizationService.Translate(title);
        message = TranslateParagraphs(message);
        primaryText = Services.LocalizationService.Translate(primaryText);
        secondaryText = Services.LocalizationService.Translate(secondaryText);

        Title = title;
        Width = Sizes.DialogWidth;
        SizeToContent = SizeToContent.Height;
        ResizeMode = ResizeMode.NoResize;
        ShowInTaskbar = false;
        OddSnapWindowChrome.Apply(this);
        WindowStartupLocation = WindowStartupLocation.CenterOwner;
        FontFamily = UiChrome.UiFontFamily;
        SetResourceReference(ForegroundProperty, "TextFillColorPrimaryBrush");

        var content = BuildContent(title, message, primaryText, secondaryText, danger);
        Content = content;
        Services.LocalizationService.ApplyTo(this);
        UiScale.ApplyToWindow(this, content, scaleWindowBounds: true);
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

    /// <param name="danger">Whether something is lost by it. The button is red then.</param>
    public static bool Confirm(
        Window? owner,
        string title,
        string message,
        string primaryText = "Yes",
        string secondaryText = "No",
        bool danger = true)
    {
        var dialog = new ThemedConfirmDialog(title, message, primaryText, secondaryText, danger);
        if (owner is { IsVisible: true })
            dialog.Owner = owner;
        else
            dialog.ShowAlone();

        dialog.ShowDialog();
        return dialog.Confirmed;
    }

    /// <summary>A question where the window stays until what follows from a yes is done.</summary>
    public static void Ask(string title, string message, string primaryText, string secondaryText, Action whenYes)
    {
        var dialog = new ThemedConfirmDialog(title, message, primaryText, secondaryText, danger: false) { _whenYes = whenYes };
        dialog.ShowAlone();
        // GNOME takes no notice of a window that is not listed anywhere, and what follows may need it to.
        dialog.ShowInTaskbar = true;
        dialog.ShowDialog();
    }

    /// <summary>For windows that are not from WPF. The caller sets the owner and shows it.</summary>
    public static ThemedConfirmDialog Create(string title, string message, string primaryText, string secondaryText) => new(title, message, primaryText, secondaryText, danger: true);

    /// <summary>Nothing keeps it in front, and it has no button on the taskbar to find it again.</summary>
    private void ShowAlone()
    {
        Topmost = true;
        WindowStartupLocation = WindowStartupLocation.CenterScreen;
    }

    private FrameworkElement BuildContent(string title, string message, string primaryText, string secondaryText, bool danger)
    {
        var card = new Border
        {
            BorderThickness = Look.Outline,
        };
        card.SetResourceReference(Border.BackgroundProperty, "SolidBackgroundFillColorBaseBrush");
        card.SetResourceReference(Border.BorderBrushProperty, "SurfaceStrokeColorFlyoutBrush");

        var root = new Grid();
        root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });

        var body = new Border { Padding = new Thickness(24, 20, 24, 0), Background = System.Windows.Media.Brushes.Transparent, Cursor = System.Windows.Input.Cursors.Arrow };
        body.MouseLeftButtonDown += (_, e) =>
        {
            if (e.ChangedButton == MouseButton.Left)
                DragMove();
        };

        var bodyStack = new StackPanel();
        var titleText = new TextBlock
        {
            Text = title,
            FontSize = Sizes.Subtitle,
            FontWeight = FontWeights.SemiBold,
            TextWrapping = TextWrapping.Wrap,
            Margin = new Thickness(0, 0, 0, 8)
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

        var primary = WindowParts.Answer(primaryText, () =>
        {
            if (Confirmed)
                return;
            Confirmed = true;
            _whenYes?.Invoke();
            Close();
        }, does: true);
        primary.IsDefault = true;
        if (danger && Theme.Contrast is null)
            MakeRed(primary);
        var footer = WindowParts.Footer(null, WindowParts.Answer(secondaryText, Close, cancels: true), primary);
        Grid.SetRow(footer, 1);
        root.Children.Add(footer);

        card.Child = root;
        Loaded += (_, _) => primary.Focus();
        return card;
    }

    /// <summary>Windows' own red for such things: light with black text in dark mode, and the other way around.</summary>
    private void MakeRed(UiButton button)
    {
        // Other systems have a red of their own for it, always with white text.
        var own = TryFindResource("DestructiveFillBrush");
        if ((own ?? TryFindResource("SystemFillColorCriticalBrush")) is not SolidColorBrush red)
            return;

        // Under the mouse and when pressed it fades as much as Windows' blue one does.
        SolidColorBrush Faded(double opacity)
        {
            var brush = new SolidColorBrush(red.Color) { Opacity = opacity };
            brush.Freeze();
            return brush;
        }

        button.Background = red;
        button.MouseOverBackground = Faded(0.9);
        button.PressedBackground = Faded(0.8);
        if (own is not null)
        {
            button.Foreground = button.PressedForeground = System.Windows.Media.Brushes.White;
            return;
        }

        button.SetResourceReference(ForegroundProperty, "TextOnAccentFillColorPrimaryBrush");
        button.SetResourceReference(UiButton.PressedForegroundProperty, "TextOnAccentFillColorSecondaryBrush");
    }
}
