using System.Windows;
using System.Windows.Controls;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;
using OddSnap.UI.Controls;

namespace OddSnap.UI;

/// <summary>The setup demonstration on its own, opened from Settings.</summary>
internal sealed class TutorialWindow : Window
{
    public TutorialWindow(AppSettings settings)
    {
        Title = LocalizationService.Translate("How it works");
        Width = 480;
        SizeToContent = SizeToContent.Height;
        ResizeMode = ResizeMode.NoResize;
        ShowInTaskbar = false;
        WindowStartupLocation = WindowStartupLocation.CenterOwner;
        FontFamily = UiChrome.UiFontFamily;
        SetResourceReference(BackgroundProperty, "SolidBackgroundFillColorBaseBrush");

        var tutorial = new CaptureTutorial { Margin = WindowParts.Edge };
        var (modifiers, key) = settings.GetToolHotkey("rect");
        if (key != 0)
            tutorial.SetShortcut(HotkeyFormatter.Format(modifiers, key));

        var done = WindowParts.Answer("Done", Close, does: true, cancels: true);
        done.IsDefault = true;
        var footer = WindowParts.Footer(null, done);
        var layout = new DockPanel();
        DockPanel.SetDock(footer, Dock.Bottom);
        layout.Children.Add(footer);
        layout.Children.Add(tutorial);

        var root = new Border { Child = layout };
        Content = root;
        LocalizationService.ApplyTo(this);
        WindowReveal.ShowWhenDrawn(this);
        OddSnapUiCaptureVisibility.Track(this);
        UiScale.ApplyToWindow(this, root, scaleWindowBounds: false);
        OddSnapWindowChrome.BlendTitleBar(this);
    }
}
