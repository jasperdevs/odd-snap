using System.Runtime.ExceptionServices;
using Avalonia.Headless;
using Avalonia.Threading;
using OddSnap.Services;
using OddSnap.UI;
using SkiaSharp;
using System.Windows;

namespace OddSnap.Desktop.Tests;

/// <summary>The one thread that all windows of a program live on. They are only in memory.</summary>
internal static class AppThread
{
    private static readonly System.Collections.Concurrent.BlockingCollection<Action> Work = [];
    public static QuietDesktop Quiet { get; } = new();

    /// <summary>Folders to delete at the end, when no file in them is open anymore.</summary>
    public static List<string> CleanUp { get; } = [];

    static AppThread()
    {
        // Every test that waits for its turn holds one, and what the app does in the background needs some too.
        ThreadPool.GetMinThreads(out _, out int forFiles);
        ThreadPool.SetMinThreads(64, forFiles);
        // Settings looks for a newer version when it opens, and tests stay off the network.
        var news = typeof(UpdateService).GetField("_cached", System.Reflection.BindingFlags.Static | System.Reflection.BindingFlags.NonPublic)!;
        news.SetValue(null, new UpdateCheckResult(UpdateService.GetCurrentVersionLabel(), "", false, ""));
        typeof(UpdateService).GetField("_cachedAt", System.Reflection.BindingFlags.Static | System.Reflection.BindingFlags.NonPublic)!.SetValue(null, DateTimeOffset.UtcNow);
        // Otherwise it would read the settings and the log of the person whose computer this is.
        if (!AppStoragePaths.IsPortable)
            throw new InvalidOperationException($"Tests may not use the real files in {AppStoragePaths.DataDirectory}.");
        var thread = new Thread(() =>
        {
            HostApp.Platform = builder => builder.UseHeadless(new AvaloniaHeadlessPlatformOptions { UseHeadlessDrawing = false });
            Toolkit.Desktop.Current = Quiet;
            HostApp.PopupsStayInside = true;
            HostApp.Start();
            foreach (var work in Work.GetConsumingEnumerable())
                work();
        })
        { IsBackground = true, Name = "Windows" };
        thread.Start();
        AppDomain.CurrentDomain.ProcessExit += (_, _) =>
        {
            Microsoft.Data.Sqlite.SqliteConnection.ClearAllPools();
            foreach (var folder in CleanUp)
                try { Directory.Delete(folder, true); }
                catch (IOException) { }
        };
    }

    public static void Run(Action test)
    {
        Exception? problem = null;
        using var done = new ManualResetEventSlim();
        Work.Add(() =>
        {
            try
            {
                test();
            }
            catch (Exception ex)
            {
                problem = ex;
            }

            done.Set();
        });
        if (!done.Wait(TimeSpan.FromMinutes(3)))
            throw new TimeoutException("The window did not finish.");
        if (problem is not null)
            ExceptionDispatchInfo.Throw(problem);
    }

    public static void Settle()
    {
        for (int i = 0; i < 6; i++)
        {
            Dispatcher.UIThread.RunJobs();
            AvaloniaHeadlessPlatform.ForceRenderTimerTick();
        }
    }

    /// <summary>Lets time go by as it does in the app: timers only run while the loop does.</summary>
    public static void Wait(int milliseconds)
    {
        var frame = new DispatcherFrame();
        using var end = new Timer(_ => Dispatcher.UIThread.Post(() => frame.Continue = false), null, milliseconds, Timeout.Infinite);
        Dispatcher.UIThread.PushFrame(frame);
        Settle();
    }

    /// <summary>The app with its resources, in the look of one of the systems.</summary>
    public static void UseLook(bool mac, bool dark)
    {
        bool isNew = System.Windows.Application.Current is null || SystemLook.IsMac != mac;
        SystemLook.IsMac = Helpers.HotkeyFormatter.IsMacStyle = mac;
        LocalizationService.ForgetLanguages();
        Quiet.IsDark = dark;
        Quiet.Accent = mac ? System.Drawing.Color.FromArgb(0, 122, 255) : System.Drawing.Color.FromArgb(0x35, 0x84, 0xE4);
        if (isNew)
        {
            var app = new App { OnlyHasResources = true };
            Presentation.Theme.OnSystemThemeChanged();
            App.ApplyFluentControlTheme();
            app.InitializeComponent();
        }

        Presentation.Theme.OnSystemThemeChanged();
        App.ApplyFluentControlTheme();
        Settle();
    }

    /// <summary>The settings of somebody new, in a folder of their own that is deleted at the end.</summary>
    public static SettingsService NewSettings(out string folder)
    {
        folder = Directory.CreateTempSubdirectory("oddsnap-look-").FullName;
        CleanUp.Add(folder);
        var file = Path.Combine(folder, "settings.json");
        File.WriteAllText(file, "{}");
        var settings = new SettingsService(file, TimeSpan.FromHours(1));
        settings.Load();
        return settings;
    }

    // Using it

    /// <summary>What copies, selects all and undoes. The system decides it and not the look.</summary>
    public static Avalonia.Input.RawInputModifiers CommandKey => OperatingSystem.IsMacOS() ? Avalonia.Input.RawInputModifiers.Meta : Avalonia.Input.RawInputModifiers.Control;

    public static (Avalonia.Controls.TopLevel Top, Avalonia.Point At) Place(FrameworkElement element, Point? at)
    {
        var surface = (ViewSurface)element.Surface!;
        var point = element.TransformToAncestor(surface.Root).Transform(at ?? new Point(element.RenderSize.Width / 2, element.RenderSize.Height / 2));
        var top = Avalonia.Controls.TopLevel.GetTopLevel(surface.View)!;
        return (top, Avalonia.VisualExtensions.TranslatePoint(surface.View, new Avalonia.Point(point.X, point.Y), top)!.Value);
    }

    public static void Click(FrameworkElement element, Avalonia.Input.MouseButton button = Avalonia.Input.MouseButton.Left)
    {
        var (top, at) = Place(element, null);
        top.MouseMove(at);
        top.MouseDown(at, button);
        top.MouseUp(at, button);
        Settle();
    }

    public static void Point(FrameworkElement element)
    {
        var (top, at) = Place(element, null);
        top.MouseMove(at);
        Settle();
    }

    public static void Wheel(FrameworkElement element, double steps)
    {
        var (top, at) = Place(element, null);
        top.MouseMove(at);
        top.MouseWheel(at, new Avalonia.Vector(0, steps));
        Settle();
    }

    public static void Type(Window window, string text)
    {
        Avalonia.Controls.TopLevel.GetTopLevel(((ViewSurface)window.Surface!).View)!.KeyTextInput(text);
        Settle();
    }

    public static void Press(Window window, Avalonia.Input.PhysicalKey key, Avalonia.Input.RawInputModifiers modifiers = default)
    {
        var top = Avalonia.Controls.TopLevel.GetTopLevel(((ViewSurface)window.Surface!).View)!;
        top.KeyPressQwerty(key, modifiers);
        top.KeyReleaseQwerty(key, modifiers);
        Settle();
    }

    /// <summary>Everything of this type that can be seen in there.</summary>
    public static IEnumerable<T> Inside<T>(System.Windows.Media.Visual from) where T : UIElement
    {
        for (int i = 0; i < System.Windows.Media.VisualTreeHelper.GetChildrenCount(from); i++)
        {
            if (System.Windows.Media.VisualTreeHelper.GetChild(from, i) is not UIElement { IsVisible: true } child)
                continue;
            if (child is T found)
                yield return found;
            foreach (var deeper in Inside<T>(child))
                yield return deeper;
        }
    }

    public static PopupSurface OpenPopup => PopupSurface.All.Last();

    public static void SavePopup(string name)
    {
        if (Environment.GetEnvironmentVariable("ODDSNAP_TEST_PICTURES") is not { Length: > 0 } folder)
            return;
        Directory.CreateDirectory(folder);
        using var picture = Draw(OpenPopup, 2);
        using var file = File.Create(Path.Combine(folder, name + ".png"));
        picture.Encode(file, SKEncodedImageFormat.Png, 100);
    }

    /// <summary>The window with what is open over it, and the shadow of that.</summary>
    public static void SaveWithPopup(string name)
    {
        Settle();
        if (Environment.GetEnvironmentVariable("ODDSNAP_TEST_PICTURES") is not { Length: > 0 } folder)
            return;
        Directory.CreateDirectory(folder);
        Avalonia.Controls.TopLevel.GetTopLevel(OpenPopup.View)!.CaptureRenderedFrame()?.Save(Path.Combine(folder, name + ".png"), new Avalonia.Media.Imaging.PngBitmapEncoderOptions());
    }

    /// <summary>What a window looks like now, in this many pixels per unit.</summary>
    public static void Save(Window window, string name, double scale = 1.5)
    {
        Settle();
        if (Environment.GetEnvironmentVariable("ODDSNAP_TEST_PICTURES") is not { Length: > 0 } folder)
            return;
        Directory.CreateDirectory(folder);
        using var picture = Draw(window.Surface!, scale);
        using var file = File.Create(Path.Combine(folder, name + ".png"));
        picture.Encode(file, SKEncodedImageFormat.Png, 100);
    }

    /// <summary>The screen with everything that is open on it, as the windows were really drawn.</summary>
    public static void SaveScreen(string name)
    {
        Settle();
        if (Environment.GetEnvironmentVariable("ODDSNAP_TEST_PICTURES") is not { Length: > 0 } folder)
            return;
        Directory.CreateDirectory(folder);
        using var picture = new SKBitmap(1920, 1080);
        using var canvas = new SKCanvas(picture);
        canvas.Clear(new SKColor(90, 90, 90));
        foreach (System.Windows.Forms.Form form in System.Windows.Forms.Form.OpenForms)
        {
            if (!form.Visible)
                continue;
            using var stream = new MemoryStream();
            form.SavePixels(stream);
            using var image = SKBitmap.Decode(stream.ToArray());
            canvas.DrawBitmap(image, form.Left, form.Top);
        }

        using var file = File.Create(Path.Combine(folder, name + ".png"));
        picture.Encode(file, SKEncodedImageFormat.Png, 100);
    }

    public static SKBitmap Draw(Surface surface, double scale)
    {
        var size = surface.Root.RenderSize;
        var picture = new SKBitmap((int)Math.Ceiling(size.Width * scale), (int)Math.Ceiling(size.Height * scale), SKColorType.Bgra8888, SKAlphaType.Premul);
        using var canvas = new SKCanvas(picture);
        canvas.Clear(SKColors.Transparent);
        canvas.Scale((float)(scale / surface.Scale));
        surface.Draw(canvas);
        return picture;
    }
}
