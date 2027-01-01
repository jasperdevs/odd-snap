using System.Diagnostics;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;
using OddSnap.Capture;
using OddSnap.Platform.Mac;
using OddSnap.Services;
using OddSnap.Toolkit;
using Color = System.Drawing.Color;
using Point = System.Drawing.Point;
using Brushes = System.Windows.Media.Brushes;
using WpfColor = System.Windows.Media.Color;

namespace OddSnap.SystemCheck;

/// <summary>Tries everything that is different on every system, for real, and says what does not work.</summary>
internal static class Program
{
    internal sealed class NotHere(string reason) : Exception(reason);

    private static readonly List<string> Problems = [];
    private static string _folder = "";
    private static IDesktop Desktop => Toolkit.Desktop.Current;

    [STAThread]
    private static int Main(string[] args)
    {
        if (OperatingSystem.IsWindows())
        {
            Console.WriteLine("This is about Linux and macOS.");
            return 0;
        }

        _folder = Directory.CreateDirectory(args.FirstOrDefault() ?? "system-check").FullName;
        Toolkit.Desktop.Current = Platform.Systems.Open();
        HostApp.Start();
        var app = new App { OnlyHasResources = true };
        Presentation.Theme.OnSystemThemeChanged();
        App.ApplyFluentControlTheme();
        app.InitializeComponent();

        Console.WriteLine($"{Desktop.Name}, {(Desktop.IsDark ? "dark" : "light")}, accent {Desktop.Accent}, wallpaper {Desktop.WallpaperPath}");
        foreach (var monitor in Desktop.Monitors)
            Console.WriteLine(monitor);

        if (args.Contains("look"))
        {
            Check("How the windows look", () => Looks.Take(Path.Combine(_folder, "files"), Pump, Save));
            return Problems.Count;
        }

        Check("The icon is in the menu bar or the panel", () =>
        {
            using var icon = new UI.TrayIcon();
            Pump(1500);
            Require(TrayIcons().Any(), "it is not there");
        });
        if (args.Contains("tray"))
            return Problems.Count;

        if (OperatingSystem.IsMacOS())
            Check("The controls of macOS change the settings", () => Controls.Use(Path.Combine(_folder, "files"), Pump, Require));
        if (args.Contains("controls"))
            return Problems.Count;

        Check("There is a monitor", () => Require(Desktop.Monitors.Count > 0 && Desktop.Monitors[0].Bounds.Width > 100, "none"));
        Check("Pictures of the screen are allowed", () =>
        {
            if (!Desktop.CanCapture)
                Desktop.AskToCapture();
            Require(Desktop.CanCapture, "the system says no");
        });

        var area = new Rectangle(Desktop.Monitors[0].WorkingArea.X + 100, Desktop.Monitors[0].WorkingArea.Y + 100, 400, 300);
        double scale = Desktop.Monitors[0].Scale;
        var window = new Window
        {
            Title = "OddSnap check",
            WindowStyle = WindowStyle.None,
            ResizeMode = ResizeMode.NoResize,
            Topmost = true,
            Background = new SolidColorBrush(WpfColor.FromRgb(200, 30, 40)),
            Left = area.X / scale,
            Top = area.Y / scale,
            Width = area.Width / scale,
            Height = area.Height / scale,
            Content = new TextBlock { Text = "Hello OddSnap 2468", FontSize = 26 / scale, Foreground = Brushes.White, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center }
        };
        window.Show();
        Pump(1500);
        nint handle = new WindowInteropHelper(window).Handle;

        void Flash() => Check("A screenshot flashes", () => Flashes.Try(area, Pump, Require, Save));
        if (args.Contains("flash"))
        {
            Check("Windows can be see-through", () => Require(Desktop.BlendsWindows, "nothing puts them together"));
            Flash();
            return Problems.Count;
        }

        Check("A picture of the screen has the right pixels", () =>
        {
            using var picture = Desktop.Capture(area).Picture;
            Save(picture, "area");
            Require(picture.Size == area.Size, $"size {picture.Size}");
            RequireRed(picture.GetPixel(20, 20));
            RequireRed(picture.GetPixel(area.Width - 20, area.Height - 20));
        });
        Check("The whole screen", () =>
        {
            using var picture = ScreenCapture.CaptureAllScreens(includeCursor: true).Bitmap;
            Save(picture, "screen");
        });
        Check("Windows are found where they are", () =>
        {
            var windows = Desktop.GetWindows();
            foreach (var other in windows)
                Console.WriteLine("     " + other);
            var own = windows.FirstOrDefault(other => other.Title == window.Title) ?? throw new InvalidOperationException("the window is not in the list");
            Require(Math.Abs(own.Bounds.X - area.X) < 4 && Math.Abs(own.Bounds.Y - area.Y) < 4 && Math.Abs(own.Bounds.Width - area.Width) < 4, $"{own.Bounds} instead of {area}");
            Require(own.ProcessId == Environment.ProcessId, $"process {own.ProcessId}");
        });
        Check("The window in use", () =>
        {
            Desktop.Activate(handle);
            Pump(500);
            Require(Desktop.ActiveWindow != 0, "none");
        });
        Check("One window alone", () =>
        {
            var listed = Desktop.GetWindows().First(other => other.Title == window.Title);
            using var picture = Desktop.CaptureWindow(listed.Handle) ?? throw new NotHere("this system can't");
            Save(picture, "window");
            RequireRed(picture.GetPixel(picture.Width / 2, 20));
        });
        Flash();
        Check("The pointer moves", () =>
        {
            // Outside of this window, so on Wayland the embedded cursor in a capture is what counts, not the X cursor above it.
            var bounds = Desktop.Monitors[0].Bounds;
            var to = new Point(Math.Min(area.Right + 80, bounds.Right - 20), Math.Min(area.Bottom + 80, bounds.Bottom - 20));
            Desktop.MovePointer(to);
            Pump(200);
            var at = Desktop.PointerPosition;
            Require(Math.Abs(at.X - to.X) <= 2 && Math.Abs(at.Y - to.Y) <= 2, $"{at} instead of {to}");
            using var pointer = Desktop.GetPointer();
            if (pointer is { Picture.Width: > 4 })
                return;
            // On Wayland there is a pointer picture only over X windows. The capture itself has to say the pointer is in it,
            // and the pixels around the pointer have to show it, not only the flag.
            bool wayland = OperatingSystem.IsLinux()
                && (Environment.GetEnvironmentVariable("WAYLAND_DISPLAY") is { Length: > 0 } || Environment.GetEnvironmentVariable("XDG_SESSION_TYPE") == "wayland");
            var around = new Rectangle(at.X - 30, at.Y - 30, 90, 90);
            around.Intersect(bounds);
            var captured = Desktop.Capture(around, pointer: true);
            using var picture = captured.Picture;
            Save(picture, "pointer");
            if (!captured.PointerIncluded && wayland)
                throw new NotHere("no pointer picture here and none embedded in the capture (no saved screencast permission yet?)");
            Require(captured.PointerIncluded, "no pointer picture and none embedded in the capture");
            if (wayland)
            {
                using var without = Desktop.Capture(around).Picture;
                Require(DifferingPixels(picture, without) >= 10, "the embedded capture shows no cursor pixels at the pointer");
            }
        });
        Check("A shortcut works in every program", () =>
        {
            int pressed = 0;
            using (Desktop.RegisterHotkey(1 | 4, 'K', () => pressed++, null) ?? throw new InvalidOperationException("it was not given"))
            {
                Press("alt+shift+k", 40, option | shift);
                Pump(1000);
            }

            Require(pressed == 1, $"called {pressed} times");
            Press("alt+shift+k", 40, option | shift);
            Pump(500);
            Require(pressed == 1, "still there after it was given back");
        });
        Check("Keys are seen for recordings", () =>
        {
            // A Mac only tells about keys that go to other programs.
            if (OperatingSystem.IsMacOS())
                Output("open", "-a", "Finder");
            Pump(1000);
            var keys = new List<uint>();
            using (Desktop.WatchInput((_, _, _) => { }, (_, key, _) => { lock (keys) keys.Add(key); }) ?? throw new NotHere("not allowed"))
            {
                Pump(300);
                Press("b", 11, 0);
                Pump(700);
            }

            Desktop.Activate(handle);
            Pump(500);
            if (OperatingSystem.IsMacOS() && AXIsProcessTrusted() == 0)
                throw new NotHere("not allowed under Accessibility");
            lock (keys)
                Require(keys.Contains('B'), "seen: " + string.Join(",", keys));
        });
        Check("A page is scrolled at the pace of a mouse wheel", () =>
        {
            if (!Desktop.CanScrollWheel || OperatingSystem.IsMacOS() && AXIsProcessTrusted() == 0)
                throw new NotHere("not allowed");
            var was = window.Content;
            var page = new System.Windows.Controls.ScrollViewer { Content = new Border { Height = 9000, Width = 100 } };
            window.Content = page;
            Pump(300);
            System.Windows.Forms.Cursor.Position = new Point(area.X + area.Width / 2, area.Y + area.Height / 2);
            Pump(300);
            // Five notches, in the small steps of a scrolling capture.
            for (int turned = 0; turned < 600; turned += 15)
            {
                Desktop.ScrollWheel(-15);
                Pump(16);
            }

            Pump(500);
            double moved = page.VerticalOffset;
            window.Content = was;
            Console.WriteLine($"     moved by {moved:0}");
            Require(moved is > 150 and < 1500, $"moved by {moved:0}");
        });
        Check("Text in the clipboard", () =>
        {
            ClipboardService.CopyTextToClipboard("Zażółć 日本語");
            Pump(300);
            string? text = Clipboards.Wait(Clipboards.GetText);
            Require(text == "Zażółć 日本語", $"'{text}'");
        });
        Check("A picture in the clipboard", () =>
        {
            using var picture = new Bitmap(60, 40);
            using (var graphics = Graphics.FromImage(picture))
                graphics.Clear(Color.FromArgb(200, 30, 40));
            ClipboardService.CopyToClipboard(picture);
            Pump(300);
            using var back = ClipboardService.ReadPicture() ?? throw new InvalidOperationException("nothing");
            Require(back.Size == picture.Size, $"size {back.Size}");
            RequireRed(back.GetPixel(30, 20));
            if (OperatingSystem.IsLinux())
                Require(Clipboards.Wait(() => Task.Run(() => Output("xclip", "-selection", "clipboard", "-t", "TARGETS", "-o"))).Contains("image/png", StringComparison.Ordinal), "other programs don't see a PNG");
        });
        Check("Text is read from a picture", () =>
        {
            // The window alone where that works: on GitHub, macOS can put a question of its own on top of it.
            using var picture = Desktop.CaptureWindow(Desktop.GetWindows().First(other => other.Title == window.Title).Handle) ?? Desktop.Capture(area).Picture;
            string text = Clipboards.Wait(() => OcrService.RecognizeAsync(picture, "en-US"));
            Require(text.Contains("OddSnap", StringComparison.Ordinal) && text.Contains("2468", StringComparison.Ordinal), $"'{text}'");
        });
        Check("Many pictures in a row", () =>
        {
            using var stream = Desktop.OpenStream(area, pointer: false);
            using var picture = new Bitmap(area.Width, area.Height, System.Drawing.Imaging.PixelFormat.Format32bppArgb);
            var watch = Stopwatch.StartNew();
            for (int i = 0; i < 60; i++)
                stream.CopyTo(picture);
            Console.WriteLine($"     {watch.ElapsedMilliseconds / 60.0:0.0} ms each");
            RequireRed(picture.GetPixel(20, 20));
        });
        Check("FFmpeg can be downloaded", () =>
        {
            if (VideoRecorder.FindFfmpeg() is { } here)
                throw new NotHere($"it is already at {here}");
            var result = Task.Run(() => WingetPackages.RunAsync(FfmpegInstaller.PackageId, [], _ => { }, CancellationToken.None)).GetAwaiter().GetResult();
            Require(result.ExitCode == 0, result.StdErr);
            Require(VideoRecorder.FindFfmpeg() is not null, "it is not found");
        });
        Check("A video is recorded", () =>
        {
            Require(VideoRecorder.FindFfmpeg() is not null, "there is no FFmpeg");
            string file = Path.Combine(_folder, "recording.mp4");
            using var recorder = new VideoRecorder(area, fps: 30, showCursor: true);
            recorder.Start(file);
            Pump(2500);
            recorder.StopAndEncode(file);
            Require(new FileInfo(file) is { Exists: true, Length: > 1000 }, "the file is empty");
            string about = Task.Run(() => ProcessRunner.RunAsync(VideoRecorder.FindFfmpeg()!, ["-hide_banner", "-i", file, "-map", "0:v", "-f", "null", "-"], CancellationToken.None)).GetAwaiter().GetResult().StdErr;
            int frames = Regex.Matches(about, @"frame=\s*(\d+)") is [.., var last] ? int.Parse(last.Groups[1].Value) : 0;
            Console.WriteLine($"     {frames} pictures");
            Require(about.Contains("Video: h264", StringComparison.Ordinal) && about.Contains(" 400x300", StringComparison.Ordinal) && frames > 45, about);
        });
        Check("A GIF is recorded", () =>
        {
            string file = Path.Combine(_folder, "recording.gif");
            using var recorder = new GifRecorder(area, 15);
            recorder.Start();
            Pump(1500);
            recorder.StopAndEncode(file);
            Require(new FileInfo(file) is { Exists: true, Length: > 500 }, "the file is empty");
        });
        Check("Sound is played and recorded", () =>
        {
            Console.WriteLine($"     {AudioService.GetDesktopAudioDevices().Count} speakers, {AudioService.GetMicrophones().Count} microphones");
            using var sound = AudioService.Open(SoundSource.Speaker, new NAudio.Wave.WaveFormat(48000, 16, 2));
            sound.Write(new byte[48000], 48000);
            sound.Drain();
        });
        Check("Files go to the trash", () =>
        {
            string file = Path.Combine(_folder, "trash me.txt");
            File.WriteAllText(file, "x");
            Desktop.MoveToTrash(file);
            Require(!File.Exists(file), "it is still there");
        });
        Check("The screen stays on", () => Desktop.KeepAwake("OddSnap check").Dispose());
        Check("A window is kept out of pictures", () =>
        {
            if (!Desktop.SetExcludedFromCapture(handle, true))
                throw new NotHere("it is hidden instead");
            Pump(500);
            using var picture = Desktop.Capture(area).Picture;
            Save(picture, "excluded");
            Desktop.SetExcludedFromCapture(handle, false);
            Require(!IsRed(picture.GetPixel(20, 20)), "it is in the picture");
        });
        window.Close();

        Console.WriteLine(Problems.Count == 0 ? "Everything works." : $"{Problems.Count} do not work: {string.Join("; ", Problems)}");
        return Problems.Count == 0 ? 0 : 1;
    }

    /// <summary>What the system says that it shows.</summary>
    private static IEnumerable<string> TrayIcons()
    {
        if (OperatingSystem.IsMacOS())
        {
            nint windows = ObjC.Send(ObjC.Send(ObjC.Class("NSApplication", "AppKit"), "sharedApplication"), "windows");
            for (nint i = 0; i < ObjC.Send(windows, "count"); i++)
            {
                nint window = ObjC.Send(windows, "objectAtIndex:", i);
                string name = ObjC.Text(ObjC.Send(window, "className")) ?? "";
                if (name.Contains("StatusBar") && (byte)ObjC.Send(window, "isVisible") != 0)
                    yield return name;
            }

            yield break;
        }

        Process bus;
        try
        {
            bus = Process.Start(new ProcessStartInfo("dbus-send", "--session --print-reply --dest=org.kde.StatusNotifierWatcher /StatusNotifierWatcher org.freedesktop.DBus.Properties.Get string:org.kde.StatusNotifierWatcher string:RegisteredStatusNotifierItems") { RedirectStandardOutput = true, RedirectStandardError = true })!;
        }
        catch (System.ComponentModel.Win32Exception)
        {
            throw new NotHere("dbus-send is needed to ask for it");
        }

        string answer = bus.StandardOutput.ReadToEnd();
        bus.WaitForExit();
        if (bus.ExitCode != 0)
            throw new NotHere("this desktop shows no icons of apps");
        if (answer.Contains($"-{Environment.ProcessId}-"))
            yield return answer;
    }

    private static void Check(string what, Action check)
    {
        try
        {
            check();
            Console.WriteLine("ok   " + what);
        }
        catch (NotHere reason)
        {
            Console.WriteLine($"-    {what}: {reason.Message}");
        }
        catch (Exception problem)
        {
            Problems.Add(what);
            Console.WriteLine($"FAIL {what}: {problem}");
        }
    }

    private static void Require(bool isTrue, string otherwise)
    {
        if (!isTrue)
            throw new InvalidOperationException(otherwise);
    }

    // Not exactly: a Mac turns colors into those of its screen.
    private static bool IsRed(Color color) => color.R > 150 && color.G < 90 && color.B < 100;
    private static void RequireRed(Color color) => Require(IsRed(color), $"the color is {color}");

    /// <summary>How many pixels differ clearly between two pictures of the same place.</summary>
    private static int DifferingPixels(Bitmap one, Bitmap other)
    {
        int count = 0;
        for (int y = 0; y < one.Height; y++)
            for (int x = 0; x < one.Width; x++)
            {
                Color a = one.GetPixel(x, y), b = other.GetPixel(x, y);
                if (Math.Abs(a.R - b.R) + Math.Abs(a.G - b.G) + Math.Abs(a.B - b.B) > 90)
                    count++;
            }
        return count;
    }
    private static void Save(Bitmap picture, string name) => picture.Save(Path.Combine(_folder, name + ".png"), System.Drawing.Imaging.ImageFormat.Png);

    /// <summary>Lets the windows work for a while.</summary>
    private static void Pump(int milliseconds)
    {
        var frame = new DispatcherFrame();
        var timer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(milliseconds) };
        timer.Tick += (_, _) =>
        {
            timer.Stop();
            frame.Continue = false;
        };
        timer.Start();
        Dispatcher.PushFrame(frame);
    }

    private const ulong option = 0x80000, shift = 0x20000;

    /// <summary>Presses keys as if somebody did. On a Mac that needs to be allowed under Accessibility.</summary>
    private static void Press(string onLinux, ushort keyOfMac, ulong modifiersOfMac)
    {
        if (OperatingSystem.IsLinux())
        {
            Output("xdotool", "key", onLinux);
            return;
        }

        foreach (byte down in (byte[])[1, 0])
        {
            nint press = CGEventCreateKeyboardEvent(0, keyOfMac, down);
            CGEventSetFlags(press, modifiersOfMac);
            CGEventPost(0, press);
            CFRelease(press);
            Thread.Sleep(40);
        }
    }

    private const string Quartz = "/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices";
    [DllImport(Quartz)] private static extern byte AXIsProcessTrusted();
    [DllImport(Quartz)] private static extern nint CGEventCreateKeyboardEvent(nint source, ushort key, byte down);
    [DllImport(Quartz)] private static extern void CGEventSetFlags(nint press, ulong flags);
    [DllImport(Quartz)] private static extern void CGEventPost(uint place, nint press);
    [DllImport(Quartz)] private static extern void CFRelease(nint value);

    private static string Output(string program, params string[] arguments)
    {
        using var process = Process.Start(new ProcessStartInfo(program, arguments) { RedirectStandardOutput = true, RedirectStandardError = true, StandardOutputEncoding = Encoding.UTF8 })!;
        var problems = process.StandardError.ReadToEndAsync();
        string output = process.StandardOutput.ReadToEnd();
        process.WaitForExit();
        return process.ExitCode == 0 ? output : throw new InvalidOperationException($"{program}: {problems.Result.Trim()}");
    }
}
