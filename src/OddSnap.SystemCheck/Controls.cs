using System.Diagnostics;
using System.IO;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using OddSnap.Models;
using OddSnap.Services;
using OddSnap.UI;
using static OddSnap.Platform.Mac.ObjC;

namespace OddSnap.SystemCheck;

/// <summary>Uses the switches, lists and the menu that macOS shows in Settings, and looks whether that changes the settings.</summary>
internal static class Controls
{
    public static void Use(string folder, Action<int> pump, Action<bool, string> require)
    {
        Directory.CreateDirectory(folder);
        string file = Path.Combine(folder, "controls.json");
        System.IO.File.WriteAllText(file, "{}");
        using var service = new SettingsService(file, TimeSpan.FromHours(1));
        service.Load();
        using var history = new HistoryService(Path.Combine(folder, "history"));
        using var index = new ImageSearchIndexService(Path.Combine(folder, "history", "history.db"));
        history.Load();
        index.Load();
        var settings = service.Settings;
        var main = new SettingsWindow(service, history, index);
        main.Show();
        pump(1500);
        try
        {
            nint window = new System.Windows.Interop.WindowInteropHelper(main).Handle, content = Send(window, "contentView");
            T Named<T>(string name) where T : FrameworkElement => (T)main.FindName(name)!;

            nint Real(string type, FrameworkElement? ours = null)
            {
                string? name = ours is null ? null : AutomationProperties.GetName(ours);
                nint found = Below(content).FirstOrDefault(view => Is(view, "isKindOfClass:", Class(type)) && (name is null || Text(Send(view, "accessibilityLabel")) == name));
                require(found != 0, $"There is no {type} for {name ?? "the window"}.");
                return found;
            }

            // A switch, there and back. macOS only has those that can be seen, and some screens are too low for this one.
            var mute = Named<Wpf.Ui.Controls.ToggleSwitch>("MuteSoundsCheck");
            mute.BringIntoView();
            pump(500);
            nint muteView = Real("NSSwitch", mute);
            foreach (bool on in (bool[])[true, false])
            {
                Send(muteView, "performClick:", 0);
                pump(500);
                require(mute.IsChecked == on && settings.MuteSounds == on && Send(muteView, "state") == (on ? 1 : 0), $"The switch did not go {(on ? "on" : "off")}.");
            }

            // A slider, and back
            nint volume = Real("NSSlider", Named<Slider>("SoundVolumeSlider"));
            foreach (int to in (int[])[40, 100])
            {
                Send(volume, "setDoubleValue:", (double)to);
                Send(volume, "sendAction:to:", Send(volume, "action"), Send(volume, "target"));
                pump(800);
                require(settings.SoundVolume == to, $"The volume is {settings.SoundVolume} instead of {to}.");
            }

            Named<ScrollViewer>("SettingsPanel").ScrollToVerticalOffset(0);
            pump(500);

            // A list
            var action = Named<ComboBox>("TrayLeftClickActionCombo");
            nint list = Real("NSPopUpButton", action);
            require(Send(list, "numberOfItems") == action.Items.Count, "The list has other choices.");
            Send(list, "selectItemAtIndex:", 1);
            Send(list, "sendAction:to:", Send(list, "action"), Send(list, "target"));
            pump(500);
            require(action.SelectedIndex == 1 && settings.TrayLeftClickAction != TrayIconAction.AreaCapture, "The list did not change the setting.");

            // What is set by the app shows in the list too
            action.SelectedIndex = 0;
            pump(500);
            require(Send(list, "indexOfSelectedItem") == 0, "The list does not follow the app.");

            // They move with the page
            var page = Named<ScrollViewer>("SettingsPanel");
            double before = Place(list, content);
            page.ScrollToVerticalOffset(40);
            pump(400);
            require(Math.Abs(Math.Abs(Place(list, content) - before) - 40) < 0.6, "The list did not move with the page.");
            var watch = Stopwatch.StartNew();
            const int steps = 60;
            for (int i = 0; i < steps; i++)
            {
                page.ScrollToVerticalOffset(i * 4);
                pump(0);
            }

            Console.WriteLine($"     scrolling: {watch.Elapsed.TotalMilliseconds / steps:0.0} ms for each step");
            page.ScrollToVerticalOffset(0);
            pump(300);

            // The menu, and the way back
            nint menu = Below(content).First(view => Is(view, "isKindOfClass:", Class("NSTableView")));
            var pages = Named<Panel>("NavItems").Children.OfType<RadioButton>().ToList();
            Choose(menu, 2);
            pump(700);
            require(pages[2].IsChecked == true && Text(Send(window, "title")) == Named<TextBlock>("PageTitleText").Text, "The menu did not open the page.");
            nint go = Items(Send(Send(window, "toolbar"), "items")).First(item => Is(item, "isKindOfClass:", Class("NSToolbarItemGroup")));
            Go(go, 0);
            pump(700);
            require(pages[0].IsChecked == true && Send(menu, "selectedRow") == 0, "The way back did not work.");
            Go(go, 1);
            pump(700);
            require(pages[2].IsChecked == true, "The way forward did not work.");

            // Search
            nint search = Real("NSSearchField"), listener = Send(search, "delegate");
            Send(search, "setStringValue:", Text("fps"));
            Send(listener, "controlTextDidChange:", 0);
            pump(700);
            require(Named<System.Windows.Controls.Primitives.Popup>("SettingsSearchPopup").IsOpen, "The search found nothing.");
            Is(listener, "control:textView:doCommandBySelector:", search, 0, Selector("insertNewline:"));
            pump(900);
            require(Named<RadioButton>("RecordingTab").IsChecked == true, "Enter did not open what was found.");
            require(Text(Send(search, "stringValue")) == "", "The search box is not empty again.");
        }
        finally
        {
            main.Close();
            pump(300);
        }
    }

    private static void Choose(nint menu, nint row) => Send(menu, "selectRowIndexes:byExtendingSelection:", Send(Class("NSIndexSet"), "indexSetWithIndex:", row), 0);

    private static void Go(nint group, nint which)
    {
        Send(group, "setSelectedIndex:", which);
        Send(Send(group, "target"), "go:", group);
    }

    /// <summary>How far down it is in the window.</summary>
    private static double Place(nint view, nint content)
    {
        double place = 0;
        for (; view != 0 && view != content; view = Send(view, "superview"))
            place += Bounds(view, "frame").Y;
        return place;
    }

    private static IEnumerable<nint> Below(nint view) => Items(Send(view, "subviews")).SelectMany(child => Below(child).Prepend(child));
}
