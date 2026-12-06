using System.Diagnostics;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media;
using OddSnap.Helpers;
using OddSnap.Services;
using HorizontalAlignment = System.Windows.HorizontalAlignment;
using UserControl = System.Windows.Controls.UserControl;

namespace OddSnap.UI.Controls;

/// <summary>
/// The "how it works" demonstration: an animated capture with the matching step highlighted below it.
/// Choosing a step jumps to it. With animations off each step is a still picture.
/// </summary>
internal sealed class CaptureTutorial : UserControl
{
    // The order matters: letting go of the selection takes the screenshot, so drawing comes first.
    private static readonly (string Title, string Text)[] Steps =
    [
        ("Press your shortcut", "The screen freezes and the toolbar appears."),
        ("Draw on the screen", "Open the More menu, pick a tool and paint. Skip this if you don't need it."),
        ("Drag over what you want", "Choose Rectangle select and drag. Letting go takes the screenshot."),
        ("Paste it anywhere", "By default it's copied, and a preview pops up."),
    ];

    private readonly CaptureDemo _demo = new();
    private readonly System.Windows.Controls.RadioButton[] _steps = new System.Windows.Controls.RadioButton[CaptureDemo.StepCount];
    private readonly Stopwatch _clock = new();
    private double _clockOffset;
    private int _step = -1;

    public CaptureTutorial()
    {
        var layout = new StackPanel();
        layout.Children.Add(_demo);
        AutomationProperties.SetName(_demo, LocalizationService.Translate("How it works"));

        var list = new StackPanel { Margin = new Thickness(0, 12, 0, 0) };
        for (int i = 0; i < Steps.Length; i++)
            list.Children.Add(_steps[i] = CreateStep(i));
        layout.Children.Add(list);
        Content = layout;

        IsVisibleChanged += (_, _) => UpdatePlayback();
        Unloaded += (_, _) => StopPlayback();
        ShowStep(0);
    }

    /// <summary>Uses the shortcut the user actually has.</summary>
    public void SetShortcut(string shortcut)
    {
        _demo.Shortcut = shortcut;
        _demo.InvalidateVisual();
    }

    /// <summary>Shows one moment of the demonstration without playing it.</summary>
    internal void ShowMoment(double seconds)
    {
        StopPlayback();
        _demo.Time = seconds;
        ShowStep(CaptureDemo.GetStep(seconds));
    }

    private System.Windows.Controls.RadioButton CreateStep(int index)
    {
        var (title, text) = Steps[index];
        title = LocalizationService.Translate(title);
        text = LocalizationService.Translate(text);

        var number = new TextBlock
        {
            Text = (index + 1).ToString(System.Globalization.CultureInfo.CurrentCulture),
            FontSize = 12,
            FontWeight = FontWeights.SemiBold,
            HorizontalAlignment = HorizontalAlignment.Center,
            VerticalAlignment = VerticalAlignment.Center
        };
        var badge = new Border
        {
            Width = 24,
            Height = 24,
            CornerRadius = new CornerRadius(12),
            Margin = new Thickness(0, 0, 12, 0),
            VerticalAlignment = VerticalAlignment.Center,
            Child = number
        };

        var titleText = new TextBlock { Text = title, FontSize = 14 };
        titleText.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorPrimaryBrush");
        var bodyText = new TextBlock { Text = text, FontSize = 12, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(0, 1, 0, 0) };
        bodyText.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorSecondaryBrush");
        var texts = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
        texts.Children.Add(titleText);
        texts.Children.Add(bodyText);

        var row = new DockPanel();
        DockPanel.SetDock(badge, Dock.Left);
        row.Children.Add(badge);
        row.Children.Add(texts);

        var step = new System.Windows.Controls.RadioButton
        {
            GroupName = "CaptureTutorialStep",
            Content = row,
            Template = StepTemplate,
            HorizontalAlignment = HorizontalAlignment.Stretch,
            Margin = new Thickness(0, 0, 0, 2)
        };
        step.SetResourceReference(FocusVisualStyleProperty, "DefaultControlFocusVisualStyle");
        AutomationProperties.SetName(step, $"{index + 1}. {title}");
        AutomationProperties.SetHelpText(step, text);

        void ApplyState()
        {
            bool current = step.IsChecked == true;
            badge.SetResourceReference(Border.BackgroundProperty, current ? "AccentFillColorDefaultBrush" : "ControlFillColorDefaultBrush");
            number.SetResourceReference(TextBlock.ForegroundProperty, current ? "TextOnAccentFillColorPrimaryBrush" : "TextFillColorSecondaryBrush");
        }

        step.Checked += (_, _) => ApplyState();
        step.Unchecked += (_, _) => ApplyState();
        step.Click += (_, _) => JumpTo(index);
        ApplyState();
        return step;
    }

    private static readonly ControlTemplate StepTemplate = (ControlTemplate)System.Windows.Markup.XamlReader.Parse("""
        <ControlTemplate xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
                         xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" TargetType="RadioButton">
            <Border x:Name="Bd" CornerRadius="4" Padding="12,5" Background="Transparent">
                <ContentPresenter/>
            </Border>
            <ControlTemplate.Triggers>
                <Trigger Property="IsMouseOver" Value="True">
                    <Setter TargetName="Bd" Property="Background" Value="{DynamicResource SubtleFillColorSecondaryBrush}"/>
                </Trigger>
                <Trigger Property="IsChecked" Value="True">
                    <Setter TargetName="Bd" Property="Background" Value="{DynamicResource CardBackgroundFillColorDefaultBrush}"/>
                </Trigger>
            </ControlTemplate.Triggers>
        </ControlTemplate>
        """);

    private void ShowStep(int step)
    {
        if (_step == step)
            return;

        _step = step;
        _steps[step].IsChecked = true;
    }

    private void JumpTo(int step)
    {
        _clockOffset = Motion.Disabled ? CaptureDemo.GetStillTime(step) : CaptureDemo.StepStarts[step];
        _demo.Time = _clockOffset;
        ShowStep(step);
        if (_clock.IsRunning)
            _clock.Restart();
    }

    private void UpdatePlayback()
    {
        StopPlayback();
        if (!IsVisible)
            return;

        JumpTo(0);
        if (Motion.Disabled)
            return;

        _clock.Restart();
        CompositionTarget.Rendering += AdvanceFrame;
    }

    private void StopPlayback()
    {
        CompositionTarget.Rendering -= AdvanceFrame;
        _clock.Reset();
    }

    private void AdvanceFrame(object? sender, EventArgs e)
    {
        double time = (_clockOffset + _clock.Elapsed.TotalSeconds) % CaptureDemo.StepStarts[^1];
        // 30 frames per second is plenty here and halves the work.
        if (Math.Abs(time - _demo.Time) < 1 / 30d)
            return;

        _demo.Time = time;
        ShowStep(CaptureDemo.GetStep(time));
    }
}
