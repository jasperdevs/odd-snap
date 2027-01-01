using System.Drawing;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using OddSnap.Models;
using OddSnap.Services;
using OddSnap.UI;
using Button = System.Windows.Controls.Button;
using Color = System.Windows.Media.Color;
using Point = System.Windows.Point;
using Rectangle = System.Drawing.Rectangle;

namespace OddSnap.SystemCheck;

/// <summary>
/// Pictures of the windows as the system itself shows them, with its glass, its title bars and its shadows. They lie on
/// a colorful window of our own, and only that part of the screen is in the pictures.
/// </summary>
internal static class Looks
{
    public static void Take(string folder, Action<int> pump, Action<Bitmap, string> save)
    {
        var monitor = Toolkit.Desktop.Current.Monitors[0];
        double scale = monitor.Scale, width = Math.Min(1180, monitor.WorkingArea.Width / scale - 40), height = Math.Min(800, monitor.WorkingArea.Height / scale - 40);
        double left = monitor.WorkingArea.X / scale + 20, top = monitor.WorkingArea.Y / scale + 20;
        var stripes = new StackPanel();
        foreach (var color in (Color[])[Color.FromRgb(230, 80, 60), Color.FromRgb(250, 190, 40), Color.FromRgb(60, 170, 90), Color.FromRgb(40, 120, 220), Color.FromRgb(140, 70, 190), Color.FromRgb(245, 245, 245), Color.FromRgb(20, 20, 24), Color.FromRgb(230, 80, 60)])
            stripes.Children.Add(new Border { Height = height / 8, Background = new SolidColorBrush(color), Child = new TextBlock { Text = "OddSnap OddSnap OddSnap OddSnap OddSnap OddSnap", FontSize = 40, Foreground = System.Windows.Media.Brushes.White, Opacity = 0.8 } });
        var behind = new Window { Title = "Behind", WindowStyle = WindowStyle.None, ResizeMode = ResizeMode.NoResize, ShowInTaskbar = false, Left = left, Top = top, Width = width, Height = height, Content = stripes };
        behind.Show();
        var area = Rectangle.Round(new RectangleF((float)(left * scale), (float)(top * scale), (float)(width * scale), (float)(height * scale)));

        void Picture(string name, int wait = 900)
        {
            pump(wait);
            using var picture = CaptureOwn(area);
            save(picture, "look-" + name);
            Console.WriteLine("     look-" + name);
        }

        void Put(Window window)
        {
            window.WindowStartupLocation = WindowStartupLocation.Manual;
            window.Left = left + 60;
            window.Top = top + 40;
            window.Show();
            window.Activate();
        }

        Directory.CreateDirectory(folder);
        string file = Path.Combine(folder, "settings.json");
        // LOOK_SETTINGS='{"InterfaceLanguage":"de","UiScale":1.4}' shows how other languages and sizes fit.
        File.WriteAllText(file, Environment.GetEnvironmentVariable("LOOK_SETTINGS") ?? "{}");
        using var settings = new SettingsService(file, TimeSpan.FromHours(1));
        settings.Load();
        UiScale.Set(settings.Settings.UiScale);
        using var history = new HistoryService(Path.Combine(folder, "history"));
        using var index = new ImageSearchIndexService(Path.Combine(folder, "history", "history.db"));
        history.Load();
        index.Load();
        Samples.Fill(history, Path.Combine(folder, "captures"));

        var main = new SettingsWindow(settings, history, index);
        Put(main);
        Picture("settings", 2500);
        foreach (var tab in ((System.Windows.Controls.Panel)main.FindName("NavItems")!).Children.OfType<System.Windows.Controls.RadioButton>().Skip(1).ToList())
        {
            tab.IsChecked = true;
            Picture(tab.Name);
            if (tab.Name is "StickersTab" or "UploadsTab" && Inside<Expander>(main).FirstOrDefault(part => part.IsVisible) is { } opening)
            {
                opening.IsExpanded = true;
                opening.BringIntoView();
                Picture(tab.Name + "-open");
                opening.IsExpanded = false;
            }

            if (tab.Name == "HistoryTab" && Inside<ComboBox>(main).FirstOrDefault(list => list.Name == "HistoryCategoryCombo") is { } kinds)
            {
                for (int kind = 1; kind < kinds.Items.Count; kind++)
                {
                    kinds.SelectedIndex = kind;
                    Picture($"{tab.Name}-{kind}", 1500);
                }
            }
        }

        if (main.FindName("SettingsSearchBox") is System.Windows.Controls.TextBox search)
        {
            search.Text = "sound";
            Picture("settings-search");
            search.Text = "";
        }

        // As someone does it, while the window is open.
        if (main.FindName("UiScaleCombo") is System.Windows.Controls.ComboBox scales)
        {
            int before = scales.SelectedIndex;
            scales.SelectedIndex = scales.Items.Count - 1;
            Picture("settings-scaled");
            scales.SelectedIndex = before;
        }

        main.Width = 620;
        Picture("settings-narrow");
        main.Close();

        var board = new Tests.SizeBoard(OperatingSystem.IsMacOS() ? "Mac" : "Linux");
        Put(board);
        Picture("sizes");
        board.Close();

        var button = new Button { Content = "Menu", Width = 120, HorizontalAlignment = System.Windows.HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(30) };
        var more = new MenuItem { Header = "Open in" };
        more.Items.Add(new MenuItem { Header = "ChatGPT" });
        var menu = new ContextMenu { PlacementTarget = button, Placement = System.Windows.Controls.Primitives.PlacementMode.Bottom, Items = { new MenuItem { Header = "Copy", InputGestureText = "Ctrl+C" }, new Separator(), more, new MenuItem { Header = "Pinned", IsCheckable = true, IsChecked = true }, new MenuItem { Header = "Delete", IsEnabled = false } } };
        button.ContextMenu = menu;
        var small = new Window { Title = "Menu", Width = 380, Height = 130, Content = button };
        Put(small);
        pump(500);
        menu.IsOpen = true;
        Picture("menu");
        menu.IsOpen = false;
        small.Close();

        using var shot = new Bitmap(640, 360);
        using (var graphics = Graphics.FromImage(shot))
        {
            graphics.Clear(System.Drawing.Color.SteelBlue);
            graphics.FillEllipse(System.Drawing.Brushes.White, 220, 80, 200, 200);
        }

        foreach (var (name, spec) in ((string, ToastSpec)[])[("toast", ToastSpec.Standard("Copied to clipboard", "1280 × 720")), ("toast-picture", ToastSpec.InlinePreview(new Bitmap(shot), "Saved", "Screenshot.png"))])
        {
            ToastWindow.Show(spec with { SuppressSound = true });
            pump(1200); // it slides in first
            foreach (var toast in System.Windows.Application.Current!.Windows.OfType<ToastWindow>())
                (toast.Left, toast.Top) = (left + 80, top + 60);
            Picture(name, 500);
            foreach (var toast in System.Windows.Application.Current!.Windows.OfType<ToastWindow>().ToList())
                toast.Close();
        }

        var bar = new CaptureToolbarWindow(settings.Settings);
        Put(bar);
        Picture("toolbar");
        bar.Close();
        var setup = new SetupWizard(settings);
        Put(setup);
        Picture("setup", 1500);
        setup.Close();

        // Its toolbar is a window as well, and has to stay in front when the editor is used.
        var editor = Capture.RegionOverlayForm.CreateEditor(new Bitmap(shot), area);
        editor.SetEnabledTools(null);
        editor.Show();
        pump(800);
        editor.Activate();
        Picture("editor", 1500);
        editor.Close();
        behind.Close();
    }

    private static IEnumerable<T> Inside<T>(DependencyObject from) =>
        Enumerable.Range(0, System.Windows.Media.VisualTreeHelper.GetChildrenCount(from)).Select(i => System.Windows.Media.VisualTreeHelper.GetChild(from, i))
            .SelectMany(child => child is T found ? [found] : Inside<T>(child));

    /// <summary>On a Mac an app may always take pictures of its own windows. All others are missing in it.</summary>
    private static Bitmap CaptureOwn(Rectangle area)
    {
        if (!OperatingSystem.IsMacOS() || Toolkit.Desktop.Current.CanCapture)
            return Toolkit.Desktop.Current.Capture(area).Picture;
        return Platform.Mac.MacScreen.CaptureOwnWindows(area);
    }
}
