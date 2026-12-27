using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using Avalonia.Input;
using OddSnap.Services;
using OddSnap.UI;
using Xunit;
using Keyboard = System.Windows.Input.Keyboard;

namespace OddSnap.Desktop.Tests;

/// <summary>Only the captions that can be seen have a box.</summary>
public class CaptionListTests
{
    [Theory]
    [InlineData(true, 1200)]
    [InlineData(false, 1200)]
    [InlineData(false, 5000)]
    [InlineData(false, 4)]
    public void ALongListScrollsAndCanBeCorrected(bool mac, int count) => AppThread.Run(() =>
    {
        AppThread.UseLook(mac, dark: true);
        List<Caption> captions = [.. Enumerable.Range(0, count).Select(i => new Caption(TimeSpan.FromSeconds(i * 3), TimeSpan.FromSeconds(i * 3 + 2), string.Join(' ', Enumerable.Repeat("word" + i, 1 + i * 7 % 23))))];
        var panel = new CaptionPanel("x.mp4", default, default);
        var window = new Window { Width = 320, Height = 700, Content = panel, Background = System.Windows.Media.Brushes.Black };
        window.Show();
        try
        {
            panel.Show(captions);
            AppThread.Settle();
            var view = AppThread.Inside<ScrollViewer>(panel).First();

            void AssertFilled()
            {
                double bottom = 0;
                foreach (var box in AppThread.Inside<TextBox>(view))
                {
                    int index = panel.Captions.ToList().FindIndex(caption => caption.Text == box.Text);
                    double top = box.TransformToAncestor(view).Transform(default).Y, end = top + box.RenderSize.Height;
                    if (end <= 0)
                        continue;
                    Assert.True(top - Math.Max(0, bottom) < 45, $"Nothing is between {bottom} and {top}, before row {index}.");
                    Assert.Contains(TimelineBar.Format(panel.Captions[index].From), System.Windows.Automation.AutomationProperties.GetName(box));
                    bottom = end;
                    if (bottom >= view.ViewportHeight)
                        break;
                }

                Assert.True(bottom >= Math.Min(view.ViewportHeight, view.ExtentHeight) - 1, $"It ends at {bottom}.");
                Assert.InRange(AppThread.Inside<TextBox>(view).Count(), Math.Min(count, 5) - 1, 25);
            }

            AssertFilled();
            AppThread.Save(window, $"Captions-{(mac ? "mac" : "linux")}-{count}");
            for (int i = 0; i < 30; i++)
            {
                view.ScrollToVerticalOffset(i < 10 ? i * 48 : i * 7919 % Math.Max(1, view.ScrollableHeight));
                AppThread.Settle();
                AssertFilled();
            }

            view.ScrollToEnd();
            AppThread.Settle();
            AssertFilled();
            Assert.Equal(view.ScrollableHeight, view.VerticalOffset, 1);
            Assert.Equal(captions, panel.Captions);

            view.ScrollToTop();
            AppThread.Settle();
            var first = AppThread.Inside<TextBox>(view).First();
            first.Focus();
            first.CaretIndex = 0;
            AppThread.Type(window, "Hello ");
            Assert.StartsWith("Hello word0", panel.Captions[0].Text);
            for (int i = 1; i < Math.Min(count, 40); i++)
            {
                AppThread.Press(window, i % 2 == 0 ? PhysicalKey.Enter : PhysicalKey.Tab);
                Assert.Equal(captions[i].Text, ((TextBox)Keyboard.FocusedElement!).Text);
                Assert.InRange(((TextBox)Keyboard.FocusedElement!).TransformToAncestor(view).Transform(default).Y, -200, view.ViewportHeight);
            }

            Assert.Same(first, AppThread.Inside<TextBox>(view).First());
            first.Undo();
            Assert.Equal(captions, panel.Captions);
        }
        finally
        {
            window.Close();
            AppThread.Settle();
        }
    });
}
