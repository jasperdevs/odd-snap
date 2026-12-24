using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using Avalonia.Input;
using OddSnap.Services;
using OddSnap.Toolkit;
using OddSnap.UI;
using Xunit;

namespace OddSnap.Desktop.Tests;

/// <summary>Arabic and Hebrew: windows are turned round for them, and lines have pieces that read different ways.</summary>
public class RightToLeftTests
{
    /// <summary>Large letters stand for Hebrew ones, and what is expected is what is seen from left to right.</summary>
    [Theory]
    [InlineData("car means CAR.", false, "car means RAC.")]
    [InlineData("car MEANS CAR.", true, ".RAC SNAEM car")]
    [InlineData("CAR 123 x", false, "123 RAC x")]
    [InlineData("CAR 123", true, "123 RAC")]
    [InlineData("100% CAR", true, "RAC 100%")]
    [InlineData("CAR 1,234.5 AT -3", true, "3- TA 1,234.5 RAC")]
    [InlineData("CAR (abc)", true, "(abc) RAC")]
    [InlineData("(CAR) abc", false, "(RAC) abc")]
    [InlineData("Ctrl+1", true, "Ctrl+1")]
    [InlineData("#16 CAR", true, "RAC #16")]
    [InlineData("abc  ", true, "  abc")]
    [InlineData("\u202Argb(1, 2)\u202C · CAR", true, "RAC · rgb(1, 2)")]
    [InlineData("rgb(1, 2) · CAR", false, "rgb(1, 2) · RAC")]
    [InlineData("abc!\u200E CAR", true, "RAC abc!")]
    [InlineData("", true, "")]
    public void TheOrderIsThatOfUnicode(string text, bool rightToLeft, string seen)
    {
        var letters = string.Concat(text.Select(c => c is >= 'A' and <= 'Z' && !text.StartsWith("Ctrl") ? (char)(c - 'A' + 'א') : c));
        var shown = string.Concat(ReadingOrder.Of(letters, rightToLeft).Select(piece =>
        {
            var part = letters.Substring(piece.Start, piece.Length);
            // The font turns brackets round.
            return piece.RightToLeft ? string.Concat(part.Reverse().Select(c => c switch { '(' => ')', ')' => '(', _ => c })) : part;
        }));

        Assert.Equal(seen, string.Concat(shown.Select(c => c is >= 'א' and <= 'ת' ? (char)(c - 'א' + 'A') : c)));
    }

    private static Window Open(UIElement content)
    {
        AppThread.UseLook(mac: false, dark: true);
        var window = new Window { Width = 400, Height = 300, Content = content, FlowDirection = FlowDirection.RightToLeft };
        window.Show();
        AppThread.Settle();
        return window;
    }

    private static Rect OnScreen(UIElement element) => element.TransformToAncestor(element.Surface!.Root).TransformBounds(new Rect(element.RenderSize));

    [Fact]
    public void AWindowIsTurnedRoundButNotItsPicturesAndCodes() => AppThread.Run(() =>
    {
        var first = new Button { Content = "One", Width = 100, Height = 32, Margin = new Thickness(10, 0, 0, 0) };
        var picture = new Border { Width = 40, Height = 40, FlowDirection = FlowDirection.LeftToRight };
        var code = new TextBlock { Text = "#16A34A", HorizontalAlignment = HorizontalAlignment.Left, FlowDirection = FlowDirection.LeftToRight };
        int clicks = 0;
        first.Click += (_, _) => clicks++;
        var row = new StackPanel { Orientation = Orientation.Horizontal, Children = { first, picture } };
        var window = Open(new StackPanel { Children = { row, code } });
        try
        {
            double right = window.ActualWidth;
            Assert.Equal(new Rect(right - 110, OnScreen(first).Y, 100, 32), OnScreen(first));
            Assert.Equal(right - 150, OnScreen(picture).X);
            Assert.Equal(right, OnScreen(code).Right);

            AppThread.Click(first);
            Assert.Equal(1, clicks);

            // Its left is on the left of the screen, and that of the rest on the right.
            var root = (UIElement)window.Surface!.Root;
            Assert.Equal(right - 150, picture.TranslatePoint(default, root).X);
            Assert.Equal(right - 10, first.TranslatePoint(default, root).X);
        }
        finally
        {
            window.Close();
        }
    });

    [Fact]
    public void AListOpensBelowItsRightEdgeAndASliderStartsThere() => AppThread.Run(() =>
    {
        var list = new ComboBox { Items = { "One", "A longer choice than this" }, SelectedIndex = 0, Width = 90, Margin = new Thickness(40, 0, 0, 0), HorizontalAlignment = HorizontalAlignment.Left };
        var slider = new Slider { Maximum = 100, SmallChange = 1, Width = 200, HorizontalAlignment = HorizontalAlignment.Left };
        var window = Open(new StackPanel { Children = { list, slider } });
        try
        {
            AppThread.Click(list);
            var opened = AppThread.OpenPopup;
            Assert.True(opened.Root.RenderSize.Width > 90);
            var top = Avalonia.Controls.TopLevel.GetTopLevel(opened.View)!;
            double at = Avalonia.VisualExtensions.TranslatePoint(opened.View, new Avalonia.Point(opened.Root.RenderSize.Width, 0), top)!.Value.X;
            Assert.Equal(window.ActualWidth - 40, at, 1);
            AppThread.Press(window, PhysicalKey.Escape);

            slider.Focus();
            AppThread.Press(window, PhysicalKey.ArrowLeft);
            Assert.Equal(1, slider.Value);
            AppThread.Press(window, PhysicalKey.ArrowRight);
            Assert.Equal(0, slider.Value);
        }
        finally
        {
            window.Close();
        }
    });

    [Fact]
    public void AMenuOfTheCaptureScreenBeginsAtTheRight() => AppThread.Run(() =>
    {
        // From the icon to the end of the text.
        (int First, int Last, int Width) Row(string language)
        {
            LocalizationService.ApplyCurrentCulture(language);
            using var menu = Helpers.WindowsMenuRenderer.Create();
            menu.Items.Add(Helpers.WindowsMenuRenderer.Item("QR", null, "ocr"));
            int width = Helpers.WindowsMenuRenderer.NormalizeItemWidths(menu), height = menu.Items[0].Height;
            menu.Items[0].Bounds = new System.Drawing.Rectangle(0, 0, width, height);
            using var picture = new System.Drawing.Bitmap(width, height);
            using (var graphics = System.Drawing.Graphics.FromImage(picture))
                menu.Renderer.Draw(graphics, menu, menu.Items[0].Bounds);
            var ground = picture.GetPixel(width / 2, 1);
            var drawn = Enumerable.Range(0, width).Where(x => Enumerable.Range(0, height).Any(y => picture.GetPixel(x, y) != ground)).ToList();
            return (drawn[0], drawn[^1], width);
        }

        try
        {
            var english = Row("en");
            var hebrew = Row("he");
            Assert.Equal(english.Width, hebrew.Width);
            Assert.True(english.Last < english.Width / 2 && hebrew.First > hebrew.Width / 2);
            Assert.InRange(hebrew.Last, english.Width - english.First - 3, english.Width - english.First + 1);
        }
        finally
        {
            LocalizationService.ApplyCurrentCulture("en");
        }
    });

    [Fact]
    public void ATextFieldFollowsTheMouseAndTheArrowKeys() => AppThread.Run(() =>
    {
        var box = new TextBox { Width = 300, Height = 32 };
        var window = Open(box);
        try
        {
            AppThread.Click(box);
            AppThread.Type(window, "שלום");
            var view = box.View;
            double Caret() => view.TranslatePoint(view.CaretArea.TopLeft, box.Surface!.Root).X;

            // Four letters from the right, and the next one is to the left of them.
            double end = Caret();
            box.Select(0, 0);
            double start = Caret();
            Assert.True(start > end + 10);
            AppThread.Press(window, PhysicalKey.ArrowLeft);
            Assert.Equal(1, box.CaretIndex);
            Assert.InRange(Caret(), end, start - 1);
            AppThread.Press(window, PhysicalKey.ArrowRight);
            Assert.Equal(0, box.CaretIndex);

            // A place in the text is found again where it is shown, also between two languages.
            box.Text = "שלום OddSnap 12 עולם";
            AppThread.Settle();
            for (int i = 0; i <= box.Text.Length; i++)
            {
                box.Select(i, 0);
                var area = view.CaretArea;
                int found = view.IndexAt(new Point(area.X, area.Y + area.Height / 2));
                box.Select(found, 0);
                Assert.InRange(Math.Abs(view.CaretArea.X - area.X), 0, 1);
            }
        }
        finally
        {
            window.Close();
        }
    });

    [Fact]
    public void ATextInAnotherLanguageReadsItsOwnWay() => AppThread.Run(() =>
    {
        var box = new TextBox { Width = 300, Height = 80, AcceptsReturn = true };
        LocalizationService.FollowText(box);
        var window = Open(box);
        try
        {
            LocalizationService.ApplyTo(window, "ar");
            Assert.Equal(FlowDirection.RightToLeft, box.FlowDirection);
            box.Text = "12 plain words.";
            Assert.Equal(FlowDirection.LeftToRight, box.FlowDirection);
            box.Text = "\"שלום\" OddSnap";
            Assert.Equal(FlowDirection.RightToLeft, box.FlowDirection);

            LocalizationService.ApplyTo(window, "en");
            Assert.Equal(FlowDirection.LeftToRight, window.FlowDirection);
            Assert.Equal(FlowDirection.RightToLeft, box.FlowDirection);
        }
        finally
        {
            window.Close();
            LocalizationService.ApplyTo(new TextBlock(), "en");
        }
    });

    /// <summary>All pages for looking at, and every text of ours is drawn the way it is read.</summary>
    [Theory]
    [InlineData("ar", false)]
    [InlineData("he", true)]
    public void SettingsAreTurnedRound(string language, bool mac) => AppThread.Run(() =>
    {
        AppThread.UseLook(mac, dark: !mac);
        using var settings = AppThread.NewSettings(out var folder);
        settings.Settings.InterfaceLanguage = language;
        using var history = new HistoryService(Path.Combine(folder, "history"));
        using var index = new ImageSearchIndexService(Path.Combine(folder, "history", "history.db"));
        history.Load();
        index.Load();
        history.SaveColorEntry("#16A34A");
        var window = new SettingsWindow(settings, history, index);
        try
        {
            window.Show();
            AppThread.Settle();
            Assert.Equal(window.ActualWidth, OnScreen((UIElement)window.FindName("SidebarPane")!).Right, 1);
            foreach (var tab in (string[])["SettingsTab", "HotkeysTab", "CaptureTab", "HistoryTab"])
            {
                if (window.FindName(tab) is RadioButton button)
                    button.IsChecked = true;
                AppThread.Settle();
                AppThread.Save(window, $"{language}-{tab}");
                Assert.DoesNotContain(AppThread.Inside<TextBlock>(window), text => text.Text == "All providers");
                foreach (var image in AppThread.Inside<Image>(window))
                    Assert.Equal(FlowDirection.LeftToRight, image.FlowDirection);
                foreach (var box in AppThread.Inside<TextBox>(window).Where(box => box is not Wpf.Ui.Controls.TextBox))
                    Assert.Equal(FlowDirection.LeftToRight, box.FlowDirection);
            }
        }
        finally
        {
            window.Close();
            LocalizationService.ApplyTo(new TextBlock(), "en");
        }
    });
}
