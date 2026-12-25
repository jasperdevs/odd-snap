using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text.RegularExpressions;
using System.Windows.Forms;
using OddSnap.Capture;
using OddSnap.Helpers;
using Xunit;

namespace OddSnap.Tests;

/// <summary>What Windows does with OddSnap's windows: who has the keyboard, and which get a shadow.</summary>
[Collection(nameof(LargeCaptureTests))] // alone: the language is the same for all tests that run at once
public sealed class WindowBehaviorTests
{
    [Fact]
    public void AutomaticLanguage_AfterAnotherOne_IsThatOfTheSystemAgain()
    {
        var (setting, culture, uiCulture) = (OddSnap.Services.LocalizationService.CurrentLanguageSetting, System.Globalization.CultureInfo.CurrentCulture, System.Globalization.CultureInfo.CurrentUICulture);
        var (all, allUi) = (System.Globalization.CultureInfo.DefaultThreadCurrentCulture, System.Globalization.CultureInfo.DefaultThreadCurrentUICulture);
        var system = OddSnap.Services.LocalizationService.ResolveLanguageCode("auto");
        try
        {
            foreach (var chosen in new[] { "he", "de" })
            {
                OddSnap.Services.LocalizationService.ApplyCurrentCulture(chosen);
                Assert.Equal(system, OddSnap.Services.LocalizationService.ResolveLanguageCode("auto"));
            }
        }
        finally
        {
            OddSnap.Services.LocalizationService.ApplyCurrentCulture(setting);
            (System.Globalization.CultureInfo.CurrentCulture, System.Globalization.CultureInfo.CurrentUICulture) = (culture, uiCulture);
            (System.Globalization.CultureInfo.DefaultThreadCurrentCulture, System.Globalization.CultureInfo.DefaultThreadCurrentUICulture) = (all, allUi);
        }
    }

    private const BindingFlags Hidden = BindingFlags.Instance | BindingFlags.NonPublic;

    // The tooltip of the toolbar once made itself active for a moment, and the capture then took that back: everything flashed.
    [Fact]
    public void ATooltipOverACaptureTakesNothingFromIt() => LargeCaptureTests.OnWindowThread(() =>
    {
        Application.SetUnhandledExceptionMode(UnhandledExceptionMode.ThrowException, threadScope: true); // instead of a dialog nobody sees
        var size = new Size(1600, 900);
        using var overlay = new RegionOverlayForm(LargeCaptureTests.Picture(size), new Rectangle(Point.Empty, size));
        overlay.Show();
        Pump(600);
        Assert.True(overlay.ContainsFocus || GetActiveWindow() == overlay.Handle, "The capture did not get the keyboard, so this shows nothing.");
        using var spy = new Spy(overlay.Handle);

        PointAt(1);
        Pump(UiChrome.ToolTipDelay + 200);
        var tip = (Form)typeof(RegionOverlayForm).GetField("_toolbarToolTip", Hidden)!.GetValue(overlay)!;
        Assert.True(tip.Visible);
        PointAt(2);
        Pump(100);
        Assert.True(tip.Visible);
        PointAt(-1);
        PointAt(3);
        Pump(UiChrome.ToolTipDelay + 200);

        Assert.Equal([], spy.Lost);
        Assert.Equal(overlay.Handle, GetActiveWindow());
        Assert.NotEqual(0, GetWindowLong(tip.Handle, -20) & 0x8); // above everything
        Assert.Equal(-1, SendMessage(tip.Handle, 0x84, 0, 0)); // the pointer goes through

        void PointAt(int button)
        {
            typeof(RegionOverlayForm).GetField("_hoveredButton", Hidden)!.SetValue(overlay, button);
            typeof(RegionOverlayForm).GetMethod("UpdateToolbarTooltip", Hidden)!.Invoke(overlay, [Point.Empty]);
        }
    });

    // Longer words than in English once pushed the buttons into each other.
    [Fact]
    public void TheEditorOpensWithRoomForEveryButtonInEveryLanguage() => LargeCaptureTests.OnWindowThread(() =>
    {
        _ = System.IO.Packaging.PackUriHelper.UriSchemePack; // the editor's icon is inside the app
        string before = OddSnap.Services.LocalizationService.CurrentLanguageSetting;
        try
        {
            foreach (var language in OddSnap.Services.LocalizationService.Languages)
            {
                OddSnap.Services.LocalizationService.ApplyCurrentCulture(language.Code);
                UiChrome.UseScreenAt(new Point(960, 540));
                using var bar = new EditorBar { ShowsSaveCopy = true };
                // A normal screen, and one that is only just wide enough.
                foreach (int width in new[] { 1920, bar.NeededWidth })
                {
                    using var editor = RegionOverlayForm.CreateEditor(new Bitmap(320, 200), new Rectangle(0, 0, width, 1080));
                    // Windows makes no window that is wider than all screens together, and the ones that build OddSnap have a small one.
                    int possible = SystemInformation.MaxWindowTrackSize.Width - (editor.Width - editor.ClientSize.Width);
                    Assert.True(editor.ClientSize.Width >= Math.Min(bar.NeededWidth, possible), $"{language.Code} on {width}: {editor.ClientSize.Width} of {bar.NeededWidth}");
                }
            }
        }
        finally
        {
            OddSnap.Services.LocalizationService.ApplyCurrentCulture(before);
        }
    });

    [Fact]
    public void SmallCaptureWindowsStayOnTopWithoutTopMost()
    {
        // TopMost makes a window active, whatever else is set.
        foreach (var file in Directory.EnumerateFiles(Path.Combine(Source(), "Capture"), "*.cs").Append(Path.Combine(Source(), "Helpers", "WindowsToolTip.cs")))
        {
            var text = File.ReadAllText(file);
            if (text.Contains("WS_EX_NOACTIVATE") || text.Contains("ShowWithoutActivation => true"))
                Assert.False(text.Contains("TopMost = "), $"{Path.GetFileName(file)}: use StaysOnTop.");
        }
    }

    [Fact]
    public void NoWindowIsThereBeforeItsPicture()
    {
        // It would flash white. OddSnapWindowChrome.Apply does this by itself, as the first thing.
        Assert.Matches(@"public static void Apply\([^)]*\)\s*\{\s*WindowReveal\.ShowWhenDrawn\(window\);", File.ReadAllText(Path.Combine(Source(), "UI", "OddSnapWindowChrome.cs")));
        foreach (var file in Directory.EnumerateFiles(Path.Combine(Source(), "UI"), "*.cs").Where(file => Path.GetFileName(file) != "OddSnapWindowChrome.cs"))
        {
            var text = File.ReadAllText(file);
            if (text.Contains("BlendTitleBar(this)") || text.Contains("ExtendIntoTitleBar(this)"))
                Assert.True(text.Contains("WindowReveal.ShowWhenDrawn(this)"), Path.GetFileName(file));

            // First, or Windows shows the window while the others are still at work.
            int held = Regex.Match(text, @"WindowReveal\.ShowWhenDrawn\((this|window)\);|OddSnapWindowChrome\.Apply\(this").Index;
            var others = Regex.Matches(text, @"SourceInitialized \+=|OddSnapUiCaptureVisibility\.Track\((this|window)\)|BlendTitleBar\(this\)|ExtendIntoTitleBar\(this\)");
            if (held > 0 && others.Count > 0)
                Assert.True(held < others[0].Index, Path.GetFileName(file));
        }
    }

    [Fact]
    public void AWindowHoldsItsOwnColorUntilItsPictureIsThere() => LargeCaptureTests.OnWindowThread(() =>
    {
        // White, or what was left in the memory of the graphics card, would flash.
        var window = new System.Windows.Window { Background = new System.Windows.Media.SolidColorBrush(System.Windows.Media.Color.FromRgb(32, 40, 48)) };
        OddSnap.UI.WindowReveal.ShowWhenDrawn(window);
        var handle = new System.Windows.Interop.WindowInteropHelper(window).EnsureHandle();
        Assert.Equal(Color.FromArgb(32, 40, 48).ToArgb(), Erased());
        Assert.Equal(Color.Red.ToArgb(), Erased()); // only once: later it would wipe out the picture
        window.Close();

        int Erased()
        {
            using var held = new Bitmap(8, 8);
            using (var g = Graphics.FromImage(held))
            {
                g.Clear(Color.Red);
                var dc = g.GetHdc();
                SendMessage(handle, 0x14, dc, 0);
                g.ReleaseHdc(dc);
            }

            return held.GetPixel(4, 4).ToArgb();
        }
    });

    [Fact]
    public void AWindowThatOnlyHoldsAMenuIsNeverSeen() => LargeCaptureTests.OnWindowThread(() =>
    {
        var window = new OddSnap.UI.UnseenWindow();
        // The style that the app has for all windows, which once made this one 460 by 320.
        var style = new System.Windows.Style(typeof(System.Windows.Window));
        style.Setters.Add(new System.Windows.Setter(System.Windows.FrameworkElement.MinWidthProperty, 460d));
        window.Resources.Add(typeof(System.Windows.Window), style);
        window.Resources.Add(typeof(OddSnap.UI.UnseenWindow), style);
        window.Show();
        Pump(100);
        var handle = new System.Windows.Interop.WindowInteropHelper(window).Handle;
        Assert.True(OddSnap.Native.User32.GetWindowRect(handle, out var at));
        Assert.True(at.Right - at.Left <= 4 && at.Bottom - at.Top <= 4, $"{at.Right - at.Left} by {at.Bottom - at.Top}");
        Assert.Equal(0, GetWindowLong(handle, -16) & 0x00C70000); // no title, frame or buttons
        Assert.Equal(0, window.Opacity);
        window.Close();

        // A plain window gets that style, so nothing else may make one.
        Assert.DoesNotContain(Directory.EnumerateFiles(Source(), "*.cs", SearchOption.AllDirectories)
            .Where(file => !file.Contains($"{Path.DirectorySeparatorChar}obj{Path.DirectorySeparatorChar}")), file => Regex.IsMatch(File.ReadAllText(file), @"new Window\b"));
    });

    [Fact]
    public void OnlyWhatFadesOverYourWorkIsSeeThrough()
    {
        // A see-through window has no shadow. The last one is never seen: it only holds a menu or Windows' share window.
        string[] allowed = ["ToastWindow.xaml", "PinnedCaptureWindow.cs", "UnseenWindow.cs"];
        var found = Directory.EnumerateFiles(Source(), "*.*", SearchOption.AllDirectories)
            .Where(file => Path.GetExtension(file) is ".cs" or ".xaml" && !file.Contains($"{Path.DirectorySeparatorChar}obj{Path.DirectorySeparatorChar}"))
            .Where(file => Path.GetExtension(file) == ".cs"
                ? Regex.IsMatch(File.ReadAllText(file), @"AllowsTransparency = true")
                : Regex.IsMatch(File.ReadAllText(file), @"\A\s*<Window\b[^>]*AllowsTransparency=""True"""))
            .Select(file => Path.GetFileName(file)!);
        Assert.Equal(allowed.Order(), found.Order());
    }

    /// <summary>
    /// Whether this copy is installed or portable decides where its settings are, and only Velopack knows. Asked for
    /// too early, an installed OddSnap started over with a new setup, in a folder that every update empties.
    /// </summary>
    [Fact]
    public void NothingIsReadBeforeItIsKnownWhereItIs()
    {
        var main = Regex.Match(File.ReadAllText(Path.Combine(Source(), "App.xaml.cs")), @"public static void Main\(\)\s*\{(.*?)\n    \}", RegexOptions.Singleline).Groups[1].Value;
        string first = Regex.Match(main, @"^\s*(?!#|//|if\b|\{|var velopack)(\S+)\(", RegexOptions.Multiline).Groups[1].Value;
        Assert.Equal("velopack.OnBeforeUninstallFastCallback", first);
        Assert.True(main.IndexOf("velopack.Run()", StringComparison.Ordinal) < main.IndexOf("SettingsService.ReadAhead()", StringComparison.Ordinal));
    }

    private static string Source([System.Runtime.CompilerServices.CallerFilePath] string file = "")
        => Path.Combine(Path.GetDirectoryName(file)!, "..", "OddSnap");

    private static void Pump(int milliseconds)
    {
        for (var time = Stopwatch.StartNew(); time.ElapsedMilliseconds < milliseconds; Thread.Sleep(1))
            Application.DoEvents();
    }

    private sealed class Spy : NativeWindow, IDisposable
    {
        public List<string> Lost { get; } = [];
        public Spy(IntPtr window) => AssignHandle(window);
        public void Dispose() => ReleaseHandle();

        protected override void WndProc(ref Message m)
        {
            if (m.Msg == 0x0006 && ((int)m.WParam & 0xFFFF) == 0 || m.Msg == 0x0008)
                Lost.Add(m.ToString());
            base.WndProc(ref m);
        }
    }

    [DllImport("user32.dll")] private static extern IntPtr GetActiveWindow();
    [DllImport("user32.dll")] private static extern int GetWindowLong(IntPtr window, int index);
    [DllImport("user32.dll")] private static extern nint SendMessage(IntPtr window, int message, nint wParam, nint lParam);
}
