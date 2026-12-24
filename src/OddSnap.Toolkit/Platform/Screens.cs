using System.Drawing;
using System.Windows.Forms;

namespace OddSnap.Toolkit;

/// <summary>The monitors as Avalonia knows them, which is also what its windows go by. Kept, so that every thread can ask.</summary>
public static class Screens
{
    private static readonly object Gate = new();
    private static Avalonia.Controls.Window? _asks;
    private static IReadOnlyList<Monitor>? _all;

    /// <summary>How often a monitor shows a new picture. Avalonia does not tell.</summary>
    public static Func<Rectangle, int>? RefreshRate { get; set; }

    /// <summary>How many pixels a point of a Mac has. Avalonia always says one.</summary>
    public static Func<double>? PixelsPerPoint { get; set; }

    public static event Action? Changed;

    public static IReadOnlyList<Monitor> All
    {
        get
        {
            lock (Gate)
                if (_all is not null)
                    return _all;
            return Avalonia.Threading.Dispatcher.UIThread.CheckAccess() ? Read() : Avalonia.Threading.Dispatcher.UIThread.Invoke(Read);
        }
    }

    private static IReadOnlyList<Monitor> Read()
    {
        System.Windows.HostApp.Start();
        if (_asks is null)
        {
            _asks = new Avalonia.Controls.Window();
            _asks.Screens.Changed += (_, _) =>
            {
                Read();
                Changed?.Invoke();
            };
        }

        var screens = _asks.Screens.All;
        // A Mac counts the places of windows in points, which are the same everywhere, also where they have more pixels.
        if (OperatingSystem.IsMacOS())
            ScreenSpace.Factor = PixelsPerPoint?.Invoke() ?? 1;
        double factor = ScreenSpace.Factor;
        Rectangle Area(Avalonia.PixelRect area) => Rectangle.Round(new RectangleF((float)(area.X * factor), (float)(area.Y * factor), (float)(area.Width * factor), (float)(area.Height * factor)));
        var all = screens.Select((screen, index) =>
        {
            var bounds = Area(screen.Bounds);
            return new Monitor(screen.DisplayName ?? "Display " + (index + 1), bounds, Area(screen.WorkingArea), OperatingSystem.IsMacOS() ? factor : screen.Scaling, screen.IsPrimary, RefreshRate?.Invoke(bounds) ?? 60);
        }).ToList();
        if (all.Count == 0)
            all.Add(new Monitor("Display", new Rectangle(0, 0, 1920, 1080), new Rectangle(0, 0, 1920, 1080), 1, true));
        else if (!all.Exists(monitor => monitor.IsPrimary))
            all[0] = all[0] with { IsPrimary = true };
        lock (Gate)
            return _all = all;
    }
}
