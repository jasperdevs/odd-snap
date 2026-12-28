using System.Windows;
using System.Windows.Controls;
using Avalonia.Headless;
using Avalonia.Input;
using OddSnap.Services;
using OddSnap.UI;
using Xunit;

namespace OddSnap.Desktop.Tests;

/// <summary>Windows used with the mouse and the keyboard.</summary>
public class InputTests
{
    public static TheoryData<bool, bool> Looks => new() { { true, false }, { true, true }, { false, false }, { false, true } };

    private static string Look(bool mac, bool dark) => (mac ? "mac" : "linux") + (dark ? "-dark" : "-light");

    private static void InSettings(bool mac, bool dark, Action<SettingsWindow, SettingsService> test) => AppThread.Run(() =>
    {
        AppThread.UseLook(mac, dark);
        using var settings = AppThread.NewSettings(out var folder);
        using var history = new HistoryService(Path.Combine(folder, "history"));
        using var index = new ImageSearchIndexService(Path.Combine(folder, "history", "history.db"));
        history.Load();
        index.Load();
        var window = new SettingsWindow(settings, history, index);
        window.Show();
        AppThread.Settle();
        try
        {
            test(window, settings);
        }
        finally
        {
            window.Close();
            AppThread.Settle();
        }
    });

    [Theory]
    [MemberData(nameof(Looks))]
    public void AListOpensAndAnItemIsChosen(bool mac, bool dark) => InSettings(mac, dark, (window, settings) =>
    {
        var list = (ComboBox)window.FindName("UiScaleCombo")!;
        int before = list.SelectedIndex;
        AppThread.Click(list);
        Assert.True(list.IsDropDownOpen);
        AppThread.SavePopup(Look(mac, dark) + "-List");
        var items = AppThread.Inside<ComboBoxItem>(AppThread.OpenPopup.Root).ToList();
        AppThread.Click(items[before + 1]);
        Assert.False(list.IsDropDownOpen);
        Assert.Equal(before + 1, list.SelectedIndex);

        list.Focus();
        AppThread.Press(window, PhysicalKey.ArrowUp);
        Assert.Equal(before, list.SelectedIndex);
    });

    [Theory]
    [MemberData(nameof(Looks))]
    public void ASwitchTurnsOnWithTheMouseAndTheSpaceBar(bool mac, bool dark) => InSettings(mac, dark, (window, settings) =>
    {
        var toggle = (Wpf.Ui.Controls.ToggleSwitch)window.FindName("DisableAnimationsCheck")!;
        Assert.False(toggle.IsChecked);
        AppThread.Click(toggle);
        Assert.True(toggle.IsChecked);
        Assert.True(settings.Settings.DisableAnimations);
        toggle.Focus(); // on a Mac a click leaves the keyboard where it is
        AppThread.Press(window, PhysicalKey.Space);
        Assert.False(toggle.IsChecked);
    });

    [Theory]
    [MemberData(nameof(Looks))]
    public void TheVolumeIsSavedOnceTheSliderRests(bool mac, bool dark) => InSettings(mac, dark, (window, settings) =>
    {
        var slider = (Slider)window.FindName("SoundVolumeSlider")!;
        try
        {
            Assert.Equal(100, slider.Value);
            slider.BringIntoView();
            AppThread.Settle();
            AppThread.Click(slider); // in its middle
            Assert.Equal(50, slider.Value);
            Assert.Equal(100, settings.Settings.SoundVolume);
            AppThread.Wait(600);
            Assert.Equal(50, settings.Settings.SoundVolume);
            Assert.Equal(50, SoundService.Volume);
            Assert.Equal("50%", ((TextBlock)window.FindName("SoundVolumeText")!).Text);
            AppThread.Save(window, Look(mac, dark) + "-Volume");

            slider.Focus();
            AppThread.Press(window, PhysicalKey.ArrowLeft);
            Assert.Equal(45, slider.Value);
            window.Close(); // right away: it is saved all the same
            Assert.Equal(45, settings.Settings.SoundVolume);
        }
        finally
        {
            SoundService.Volume = 100;
        }
    });

    [Fact]
    public void TheSoundIsShownWithoutAnimationsToo() => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: false, dark: false);
        bool before = Motion.Disabled;
        var wave = new OddSnap.UI.Controls.SoundWave();
        var window = new Window { Width = 200, Height = 100, Content = wave };
        try
        {
            Motion.Disabled = true;
            window.Show();
            AppThread.Settle();
            byte[] flat = Picture();
            wave.Show(SoundService.GetCaptureSound(null));
            AppThread.Settle();
            Assert.NotEqual(flat, Picture());
        }
        finally
        {
            Motion.Disabled = before;
            window.Close();
            AppThread.Settle();
        }

        byte[] Picture()
        {
            using var stream = new MemoryStream();
            Avalonia.Controls.TopLevel.GetTopLevel(((ViewSurface)window.Surface!).View)!.CaptureRenderedFrame()!.Save(stream, new Avalonia.Media.Imaging.PngBitmapEncoderOptions());
            return stream.ToArray();
        }
    });

    [Theory]
    [MemberData(nameof(Looks))]
    public void SearchingFindsASetting(bool mac, bool dark) => InSettings(mac, dark, (window, _) =>
    {
        var box = (TextBox)window.FindName("SettingsSearchBox")!;
        AppThread.Click(box);
        Assert.True(box.IsKeyboardFocusWithin);
        AppThread.Type(window, "soundx");
        AppThread.Press(window, PhysicalKey.Backspace);
        Assert.Equal("sound", box.Text);
        AppThread.SavePopup(Look(mac, dark) + "-Search");
        AppThread.SaveWithPopup(Look(mac, dark) + "-SearchOpen");
        AppThread.Save(window, Look(mac, dark) + "-Searching");
        AppThread.Press(window, PhysicalKey.A, AppThread.CommandKey);
        Assert.Equal("sound", box.SelectedText);
        AppThread.Press(window, PhysicalKey.Delete);
        Assert.Equal("", box.Text);
    });

    [Fact]
    public void TheWheelScrolls() => InSettings(false, true, (window, _) =>
    {
        var page = (ScrollViewer)window.FindName("SettingsPanel")!;
        window.MinHeight = 0;
        window.Height = 320; // the whole page fits in it otherwise
        AppThread.Settle();
        Assert.True(page.ScrollableHeight > 60, $"{page.ScrollableHeight} {page.RenderSize}");
        AppThread.Wheel(page, -3);
        Assert.InRange(page.VerticalOffset, 20, 2000);
        AppThread.Wheel(page, 30);
        Assert.Equal(0, page.VerticalOffset);
    });

    [Theory]
    [MemberData(nameof(Looks))]
    public void AMenuOpensAndRunsWhatIsClicked(bool mac, bool dark) => AppThread.Run(() =>
    {
        AppThread.UseLook(mac, dark);
        bool copied = false;
        var copy = new MenuItem { Header = "Copy", InputGestureText = "Ctrl+C" };
        copy.Click += (_, _) => copied = true;
        var more = new MenuItem { Header = "Open in" };
        more.Items.Add(new MenuItem { Header = "ChatGPT" });
        var button = new Button { Content = "Menu", Width = 100, Height = 30, ContextMenu = new ContextMenu { Items = { copy, new Separator(), more, new MenuItem { Header = "Pinned", IsCheckable = true, IsChecked = true }, new MenuItem { Header = "Delete", IsEnabled = false } } } };
        var window = new Window { Width = 400, Height = 300, Content = button };
        window.Show();
        AppThread.Settle();
        AppThread.Click(button, MouseButton.Right);
        Assert.True(button.ContextMenu.IsOpen);
        AppThread.SavePopup(Look(mac, dark) + "-Menu");
        AppThread.SaveWithPopup(Look(mac, dark) + "-MenuOpen");
        AppThread.Click(copy);
        Assert.True(copied);
        Assert.False(button.ContextMenu.IsOpen);
        window.Close();
    });

    [Theory]
    [MemberData(nameof(Looks))]
    public void ATipOpensOverWhatItIsAbout(bool mac, bool dark) => AppThread.Run(() =>
    {
        AppThread.UseLook(mac, dark);
        var button = new Button { Content = "Copy", Width = 100, Height = 30, ToolTip = "Copy the picture" };
        ToolTipService.SetInitialShowDelay(button, 1);
        var beside = new Border { Width = 100, Height = 30, Background = System.Windows.Media.Brushes.Transparent };
        var window = new Window { Width = 400, Height = 200, Content = new StackPanel { Children = { beside, button } } };
        window.Show();
        AppThread.Point(beside);
        int before = PopupSurface.All.Count;
        AppThread.Point(button);
        for (int i = 0; i < 100 && PopupSurface.All.Count == before; i++)
            AppThread.Wait(10);

        Assert.Equal(before + 1, PopupSurface.All.Count);
        AppThread.SaveWithPopup(Look(mac, dark) + "-Tip");
        AppThread.Click(button);
        Assert.Equal(before, PopupSurface.All.Count);
        window.Close();
    });

    /// <summary>Leaving to the window of the tip, which only overlaps the button, keeps the hover and the tip.</summary>
    [Fact]
    public void ATipDoesNotTakeTheHoverFromItself() => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: false, dark: true);
        var button = new Button { Content = "Copy", Width = 100, Height = 30, ToolTip = "Copy the picture" };
        ToolTipService.SetInitialShowDelay(button, 1);
        var window = new Window { Width = 400, Height = 300, Content = button };
        window.Show();
        AppThread.Settle();
        int before = PopupSurface.All.Count;
        AppThread.Point(button);
        for (int i = 0; i < 100 && PopupSurface.All.Count == before; i++)
            AppThread.Wait(10);
        Assert.Equal(before + 1, PopupSurface.All.Count);
        Assert.True(button.IsMouseOver);

        var surface = (ViewSurface)window.Surface!;
        var at = button.TransformToAncestor(surface.Root).Transform(new Point(button.RenderSize.Width / 2, button.RenderSize.Height / 2));
        try
        {
            AppThread.Quiet.TipsTakeTheMouse = true;
            System.Windows.Input.Mouse.Left(surface, at);
            AppThread.Settle();
            Assert.True(button.IsMouseOver);
            Assert.Equal(before + 1, PopupSurface.All.Count);

            System.Windows.Input.Mouse.Left(surface, new Point(-50, -50));
            AppThread.Settle();
            Assert.False(button.IsMouseOver);
            Assert.Equal(before, PopupSurface.All.Count);
        }
        finally
        {
            AppThread.Quiet.TipsTakeTheMouse = false;
            window.Close();
        }
    });

    [Fact]
    public void ALongTipWrapsInsteadOfBeingCutOff() => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: false, dark: true);
        var button = new Button { Content = "Copy", Width = 100, Height = 30, ToolTip = "Keep this preview in its corner until you close it, and keep it above everything else while you work." };
        ToolTipService.SetInitialShowDelay(button, 1);
        var window = new Window { Width = 400, Height = 200, Content = button };
        window.Show();
        AppThread.Settle();
        int before = PopupSurface.All.Count;
        AppThread.Point(button);
        for (int i = 0; i < 100 && PopupSurface.All.Count == before; i++)
            AppThread.Wait(10);

        Assert.Equal(before + 1, PopupSurface.All.Count);
        var text = AppThread.Inside<TextBlock>(AppThread.OpenPopup.Root).First();
        Assert.Equal(TextWrapping.Wrap, text.TextWrapping);
        Assert.True(text.DesiredSize.Height > text.FontSize * 1.8, $"The tip is one line: {text.DesiredSize}");
        AppThread.Click(button);
        Assert.Equal(before, PopupSurface.All.Count);
        window.Close();
    });

    [Fact]
    public void HalfTheSizeIsFilledIn() => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: true, dark: false);
        var window = new ResizeWindow(new System.Drawing.Size(1280, 720));
        window.Show();
        AppThread.Settle();
        AppThread.Click(AppThread.Inside<Button>(window).First(button => button.Content is "50%"));
        Assert.Equal(["640", "360"], AppThread.Inside<TextBox>(window).Select(box => box.Text));
        window.Close();
    });
}
