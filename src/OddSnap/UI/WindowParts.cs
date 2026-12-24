using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using OddSnap.Helpers;
using OddSnap.Services;
using Wpf.Ui.Controls;
using Button = Wpf.Ui.Controls.Button;
using HorizontalAlignment = System.Windows.HorizontalAlignment;
using Orientation = System.Windows.Controls.Orientation;
using TextBlock = System.Windows.Controls.TextBlock;

namespace OddSnap.UI;

/// <summary>
/// What the windows that are built in code are put together from, so that they all have the same edges, headings and
/// buttons. The sizes are those of <see cref="Sizes"/>, which the ones in XAML follow too.
/// </summary>
internal static class WindowParts
{
    /// <summary>What is in a window, without its row of answers.</summary>
    public static Thickness Edge { get; } = new(Sizes.WindowEdge, 20, Sizes.WindowEdge, 0);

    /// <summary>One of the buttons at the bottom of a window. The one that does it has the accent color.</summary>
    public static Button Answer(string text, Action clicked, bool does = false, bool cancels = false, string? tip = null)
    {
        var button = new Button
        {
            Content = LocalizationService.Translate(text),
            Appearance = does ? ControlAppearance.Primary : ControlAppearance.Secondary,
            MinWidth = Sizes.AnswerWidth,
            Height = Sizes.ControlHeight,
            FontSize = Sizes.Text,
            IsCancel = cancels,
            ToolTip = tip,
        };
        button.Click += (_, _) => clicked();
        return button;
    }

    /// <summary>A button of an editor: an icon, with its name beside it or in the tip.</summary>
    /// <param name="key">The shortcut for it, which the tip shows too.</param>
    public static Button Tool(SymbolRegular icon, string name, string? key, Action clicked, bool showText = false)
    {
        string translated = LocalizationService.Translate(name);
        var button = new Button
        {
            Icon = new SymbolIcon(icon, Sizes.PictureIcon) { Margin = showText ? Look.IconBesideText : default },
            Content = showText ? translated : null,
            Height = Sizes.ControlHeight,
            Padding = showText ? Look.IconAndTextPadding : new Thickness(0),
            FontSize = Sizes.Text,
            ToolTip = key is null ? translated : $"{translated} ({HotkeyFormatter.Shown(key)})",
        };
        if (!showText)
            button.Width = Look.IconButtonWidth;
        AutomationProperties.SetName(button, translated);
        button.Click += (_, _) => clicked();
        return button;
    }

    /// <summary>The bottom of a window: something about it on the left, and the answers on the right.</summary>
    /// <param name="answers">From the one that does nothing to the one that does it.</param>
    public static Border Footer(UIElement? about, params UIElement[] answers)
    {
        var row = Row(8, InOrder(answers));
        row.HorizontalAlignment = HorizontalAlignment.Right;
        DockPanel.SetDock(row, Dock.Right);
        var line = new DockPanel { Children = { row } };
        if (about is not null)
        {
            if (about is FrameworkElement element)
                element.Margin = new Thickness(0, 0, 16, 0);
            line.Children.Add(about);
        }

        return new Border { Padding = new Thickness(Sizes.WindowEdge, 20, Sizes.WindowEdge, 20), Child = line };
    }

    /// <summary>The answers as the system has them: the one that does it is first in Windows, and last elsewhere.</summary>
    /// <param name="answers">From the one that does nothing to the one that does it.</param>
    public static UIElement[] InOrder(params UIElement[] answers) => Look.ConfirmsLast ? answers : [.. answers.Reverse()];

    /// <summary>Things beside each other, with the same space between them and none after the last.</summary>
    public static StackPanel Row(double gap, params UIElement[] items)
    {
        var row = new StackPanel { Orientation = Orientation.Horizontal };
        foreach (var item in items)
        {
            if (row.Children.Count > 0 && item is FrameworkElement element)
                element.Margin = new Thickness(gap, 0, 0, 0);
            row.Children.Add(item);
        }

        return row;
    }

    /// <summary>The name of a group of settings.</summary>
    public static TextBlock Heading(string text, bool first = false) => new()
    {
        Text = LocalizationService.Translate(text),
        FontSize = Sizes.Text,
        FontWeight = FontWeights.SemiBold,
        Margin = new Thickness(0, first ? 0 : 20, 0, 8),
    };

    /// <summary>A small choice that fills in a value, like 50% or 10 MB.</summary>
    public static Button Preset(string text, Action clicked)
    {
        var button = new Button { Content = text, MinWidth = 56, Height = Sizes.ControlHeight, FontSize = Sizes.Text, HorizontalContentAlignment = HorizontalAlignment.Center };
        button.Click += (_, _) => clicked();
        return button;
    }

    /// <summary>A line that says how something is going is as dark as a title while it goes on.</summary>
    public static void ShowWorking(TextBlock line, bool working) =>
        line.SetResourceReference(TextBlock.ForegroundProperty, working ? "TextFillColorPrimaryBrush" : "TextFillColorSecondaryBrush");
}
