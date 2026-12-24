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
        // Settings looks for a newer version when it opens, and tests stay off the network.
        var news = typeof(UpdateService).GetField("_cached", System.Reflection.BindingFlags.Static | System.Reflection.BindingFlags.NonPublic)!;
        news.SetValue(null, new UpdateCheckResult(UpdateService.GetCurrentVersionLabel(), "", false, ""));
        typeof(UpdateService).GetField("_cachedAt", System.Reflection.BindingFlags.Static | System.Reflection.BindingFlags.NonPublic)!.SetValue(null, DateTimeOffset.UtcNow);
        // Otherwise it would read the settings and the log of the person whose computer this is.
        if (!AppStoragePaths.IsPortable)
            throw new InvalidOperationException($"Tests may not use the real files in {AppStoragePaths.DataDirectory}.");
        var thread = new Thread(() =>
        {
            HostApp.Platform = builder => Avalonia.HarfBuzzApplicationExtensions.UseHarfBuzz(Avalonia.SkiaApplicationExtensions.UseSkia(builder)).UseHeadless(new AvaloniaHeadlessPlatformOptions { UseHeadlessDrawing = false });
            Toolkit.Desktop.Current = Quiet;
            HostApp.Start();
            foreach (var work in Work.GetConsumingEnumerable())
                work();
        }) { IsBackground = true, Name = "Windows" };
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
