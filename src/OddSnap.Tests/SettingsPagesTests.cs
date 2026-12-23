using System.Reflection;
using System.Text.RegularExpressions;
using OddSnap.Services;
using OddSnap.UI;
using Xunit;

namespace OddSnap.Tests;

/// <summary>
/// Settings builds its pages on first use, so the elements named on them are reached through properties
/// (SettingsWindow.Pages.g.cs) instead of the fields WPF would make. Those must match the layout file.
/// </summary>
[Collection(nameof(LargeCaptureTests))] // alone: it draws all the time, and tests with a time limit would wait
public class SettingsPagesTests
{
    // Set this before any parallel editor or overlay test can cache the runner as the resource assembly.
#pragma warning disable CA2255 // a test program is an application, so this is what it is for
    [System.Runtime.CompilerServices.ModuleInitializer]
#pragma warning restore CA2255
    internal static void InitializeResources() =>
        typeof(System.Windows.Application).GetField("_resourceAssembly", BindingFlags.NonPublic | BindingFlags.Static)!.SetValue(null, typeof(App).Assembly);

    [Fact]
    public void EveryNamedElementOnALazyPageHasItsProperty()
    {
        var root = FindRepositoryRoot();
        var xaml = File.ReadAllText(Path.Combine(root, "src", "OddSnap", "UI", "SettingsWindow.xaml"));
        var properties = File.ReadAllText(Path.Combine(root, "src", "OddSnap", "UI", "Settings", "SettingsWindow.Pages.g.cs"));

        var inLayout = new SortedSet<string>(StringComparer.Ordinal);
        foreach (Match page in Regex.Matches(xaml, @"<controls:LazyPage x:Name=""(\w+)""(.*?)</controls:LazyPage>", RegexOptions.Singleline))
        {
            foreach (Match name in Regex.Matches(page.Groups[2].Value, @"x:Name=""(\w+)"""))
                inLayout.Add($"{name.Groups[1].Value} on {page.Groups[1].Value}");
        }

        var inCode = new SortedSet<string>(
            Regex.Matches(properties, @"private [\w.]+ (\w+) => (\w+)\.Find<").Select(m => $"{m.Groups[1].Value} on {m.Groups[2].Value}"),
            StringComparer.Ordinal);

        Assert.NotEmpty(inLayout);
        Assert.Equal(inLayout, inCode);
    }

    // A page built after the window has loaded raised its own handlers while it was still being made, and one of them crashed the app.
    [Fact]
    public void EveryPageBuildsInALoadedWindowWithoutChangingSettings()
    {
        var failures = new List<string>();
        string? before = null, after = null;
        // The window is shown for the last part, so it is on a desktop nobody sees.
        LargeCaptureTests.OnWindowThread(() =>
        {
            var app = new App { OnlyHasResources = true };
            app.InitializeComponent();
            var folder = Directory.CreateDirectory(Path.Combine(Path.GetTempPath(), $"oddsnap-pages-{Guid.NewGuid():N}")).FullName;
            var path = Path.Combine(folder, "settings.json");
            using var settings = new SettingsService(path, TimeSpan.FromHours(1));
            settings.Load();
            settings.Save();
            settings.FlushPendingWritesOrThrow();
            before = File.ReadAllText(path);
            using var history = new HistoryService(Path.Combine(folder, "history"));
            var index = new ImageSearchIndexService(Path.Combine(folder, "history", "history.db"));
            history.Load();
            index.Load();
            var window = new SettingsWindow(settings, history, index);

            // Shown windows are loaded; this one is not shown, so it is marked loaded the way WPF does it.
            typeof(System.Windows.FrameworkElement).GetProperty("IsLoadedCache", BindingFlags.Instance | BindingFlags.NonPublic)!.SetValue(window, true);
            var pages = (Array)typeof(SettingsWindow).GetProperty("SettingsPages", BindingFlags.Instance | BindingFlags.NonPublic)!.GetValue(window)!;
            foreach (System.Windows.FrameworkElement page in pages)
            {
                try { page.GetType().GetMethod("Realize")!.Invoke(page, null); }
                catch (TargetInvocationException ex) { failures.Add($"{page.Name}: {ex.GetBaseException().Message}"); }
            }

            settings.FlushPendingWritesOrThrow();
            after = File.ReadAllText(path);

            // Exercise the live event handlers after lazy initialization has finished.
            Wpf.Ui.Controls.ToggleSwitch Toggle(string name) =>
                (Wpf.Ui.Controls.ToggleSwitch)typeof(SettingsWindow)
                    .GetProperty(name, BindingFlags.Instance | BindingFlags.NonPublic)!.GetValue(window)!;

            Toggle("CopyAfterCaptureCheck").IsChecked = false;
            Assert.Equal(Models.AfterCaptureAction.PreviewOnly, settings.Settings.AfterCapture);
            Toggle("PreviewAfterCaptureCheck").IsChecked = false;
            Toggle("SmoothFreehandCheck").IsChecked = false;
            Toggle("RevealAfterCaptureCheck").IsChecked = true;
            settings.FlushPendingWritesOrThrow();
            Assert.True(SettingsService.TryDeserialize(File.ReadAllText(path), out var saved));
            Assert.Equal(Models.AfterCaptureAction.Neither, saved.AfterCapture);
            Assert.False(saved.SmoothFreehand);
            Assert.True(saved.RevealAfterCapture);
            // Here, because there can only be one App in a process.
            HistoryCardsCheck.Run(window, history, index);
            window.Close();
            index.Dispose();
        });

        Assert.Empty(failures);
        Assert.Equal(before, after);
    }

    [Fact]
    public void NoTestStartsTheRealApp()
    {
        var tests = Path.Combine(FindRepositoryRoot(), "src", "OddSnap.Tests");
        Assert.Empty(Directory.EnumerateFiles(tests, "*.cs").Where(file => Regex.IsMatch(File.ReadAllText(file), @"new (OddSnap\.)?App\(")).Select(Path.GetFileName));
    }

    private static string FindRepositoryRoot()
    {
        for (var dir = new DirectoryInfo(AppContext.BaseDirectory); dir is not null; dir = dir.Parent)
        {
            if (File.Exists(Path.Combine(dir.FullName, "OddSnap.sln")))
                return dir.FullName;
        }

        throw new DirectoryNotFoundException("The repository was not found above the test output.");
    }
}
