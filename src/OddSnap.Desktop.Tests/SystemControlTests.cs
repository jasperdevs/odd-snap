using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using OddSnap.Toolkit;
using Xunit;

namespace OddSnap.Desktop.Tests;

public class SystemControlTests
{
    /// <summary>What the window hands over to a system that shows controls by itself.</summary>
    private static List<SystemControl> Draw(FrameworkElement content, Action? use = null)
    {
        AppThread.UseLook(mac: true, dark: true);
        var desktop = (QuietDesktop)Toolkit.Desktop.Current;
        var window = new Window { Width = 400, Height = 300, Content = content };
        window.Show();
        AppThread.Settle();
        desktop.HasControls = true;
        try
        {
            use?.Invoke();
            var (found, picture) = SystemControls.Collect(() => AppThread.Draw(window.Surface!, 1));
            picture.Dispose();
            return found;
        }
        finally
        {
            desktop.HasControls = false;
            window.Close();
        }
    }

    [Fact]
    public void ASystemGetsWhatItCanShow() => AppThread.Run(() =>
    {
        var button = new Button { Content = "Save", Width = 100, Height = 32, HorizontalAlignment = HorizontalAlignment.Left };
        var colored = new Button { Content = "Red", Background = new SolidColorBrush(Color.FromRgb(200, 0, 0)), Width = 100, Height = 32 };
        var list = new ComboBox { Items = { "One", "Two" }, SelectedIndex = 1, Width = 120, Height = 32 };
        var on = new Wpf.Ui.Controls.ToggleSwitch { IsChecked = true };

        var found = Draw(new StackPanel { Children = { button, colored, list, on } });

        Assert.Equal([ControlKind.Button, ControlKind.List, ControlKind.Switch], found.Select(control => control.Kind));
        Assert.Equal("Save", found[0].Text);
        Assert.Equal(100, found[0].Bounds.Width);
        Assert.Equal(["One", "Two"], found[1].Items!.Texts);
        Assert.Equal(1, found[1].Value);
        Assert.Equal(1, found[2].Value);
        // One in a color of its own stays ours.
        Assert.DoesNotContain(found, control => ReferenceEquals(control.Owner, colored));
    });

    [Fact]
    public void ButtonsOnAPreviewAreHandedOverAndPressed() => AppThread.Run(() =>
    {
        int pressed = 0;
        var close = new UI.Controls.ButtonBorder { IconId = "close", Width = 32, Height = 32, Opacity = 0.5 };
        close.MouseLeftButtonDown += (_, _) => pressed++;

        var found = Draw(new StackPanel { Children = { close, new UI.Controls.ButtonBorder { Width = 32, Height = 32 } } });

        var button = Assert.Single(found);
        Assert.Equal(ControlKind.GlassButton, button.Kind);
        Assert.Equal("close", button.Icon);
        Assert.Equal(0.5, button.Opacity);
        button.Owner.Used(1);
        Assert.Equal(1, pressed);
    });

    [Fact]
    public void OnlyWhatIsInSightIsHandedOver() => AppThread.Run(() =>
    {
        var rows = new StackPanel();
        for (int i = 0; i < 40; i++)
            rows.Children.Add(new Wpf.Ui.Controls.ToggleSwitch { Height = 32 });

        var found = Draw(new ScrollViewer { Content = rows });

        Assert.InRange(found.Count, 5, 15);
        Assert.All(found, control => Assert.True(control.Visible.Height <= 300));
    });

    [Fact]
    public void UsingItChangesOurs() => AppThread.Run(() =>
    {
        var list = new ComboBox { Items = { "One", "Two" }, SelectedIndex = 0 };
        var box = new CheckBox();
        var button = new Button { Content = "Go" };
        int clicks = 0, changes = 0;
        button.Click += (_, _) => clicks++;
        list.SelectionChanged += (_, _) => changes++;
        Draw(new StackPanel { Children = { list, box, button } }, () =>
        {
            ((ISystemControlOwner)list).Used(1);
            ((ISystemControlOwner)box).Used(1);
            ((ISystemControlOwner)button).Used(1);
            AppThread.Settle();
        });

        Assert.Equal((1, 1, 1), (list.SelectedIndex, clicks, changes));
        Assert.True(box.IsChecked);
    });
}
