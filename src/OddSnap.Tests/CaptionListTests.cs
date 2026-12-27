using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Threading;
using OddSnap.Services;
using OddSnap.UI;
using Xunit;
using KeyEventArgs = System.Windows.Input.KeyEventArgs;
using TextBox = System.Windows.Controls.TextBox;

namespace OddSnap.Tests;

/// <summary>An hour of speech has over a thousand captions, and only those that can be seen have a box.</summary>
public class CaptionListTests
{
    private static List<Caption> Make(int count, string word = "word") =>
        [.. Enumerable.Range(0, count).Select(i => new Caption(TimeSpan.FromSeconds(i * 3), TimeSpan.FromSeconds(i * 3 + 2), string.Join(' ', Enumerable.Repeat(word + i, 1 + i * 7 % 23))))];

    private static void InPanel(IReadOnlyList<Caption> captions, Action<CaptionPanel, ScrollViewer> test) => LargeCaptureTests.OnWindowThread(() =>
    {
        var panel = new CaptionPanel("x.mp4", default, default);
        var window = new Window { Width = 320, Height = 700, Content = panel, ShowActivated = false, ShowInTaskbar = false };
        window.Resources.MergedDictionaries.Add(new Wpf.Ui.Markup.ThemesDictionary());
        window.Resources.MergedDictionaries.Add(new Wpf.Ui.Markup.ControlsDictionary());
        window.Show();
        try
        {
            panel.Show(captions);
            Settle();
            test(panel, All<ScrollViewer>(panel).First());
        }
        finally
        {
            window.Close();
            Dispatcher.CurrentDispatcher.InvokeShutdown();
        }
    });

    private static void Settle() => Dispatcher.CurrentDispatcher.Invoke(() => { }, DispatcherPriority.ContextIdle);

    private static IEnumerable<T> All<T>(DependencyObject from) where T : DependencyObject
    {
        for (int i = 0; i < VisualTreeHelper.GetChildrenCount(from); i++)
        {
            var child = VisualTreeHelper.GetChild(from, i);
            if (child is T found)
                yield return found;
            foreach (var deeper in All<T>(child))
                yield return deeper;
        }
    }

    private static void ScrollTo(ScrollViewer view, double offset)
    {
        view.ScrollToVerticalOffset(offset);
        Settle();
    }

    private static void Press(Key key)
    {
        var focused = (Visual)Keyboard.FocusedElement;
        InputManager.Current.ProcessInput(new KeyEventArgs(Keyboard.PrimaryDevice, PresentationSource.FromVisual(focused)!, 0, key) { RoutedEvent = Keyboard.PreviewKeyDownEvent });
        Settle();
    }

    /// <summary>All of what can be seen is covered by rows that belong there, in order and without holes.</summary>
    private static void AssertFilled(CaptionPanel panel, ScrollViewer view)
    {
        double bottom = 0;
        int before = -1;
        foreach (var box in All<TextBox>(view))
        {
            int index = panel.Captions.ToList().FindIndex(caption => caption.Text == box.Text);
            Assert.True(index > before, $"{index} comes after {before}");
            var row = (FrameworkElement)VisualTreeHelper.GetParent(box);
            Assert.Equal(TimelineBar.Format(panel.Captions[index].From), All<TextBlock>(row).First().Text);
            Assert.Contains(TimelineBar.Format(panel.Captions[index].From), System.Windows.Automation.AutomationProperties.GetName(box));
            double top = row.TranslatePoint(default, view).Y - row.Margin.Top, end = top + row.ActualHeight + row.Margin.Top;
            if (index == before + 1 || end > 0 && top < view.ViewportHeight)
                Assert.True(index == 0 || Math.Abs(top - bottom) < 1 || bottom <= 0 && top <= 0.5, $"Row {index} is at {top}, and the one before it ends at {bottom}.");
            (bottom, before) = (end, index);
            if (end >= view.ViewportHeight)
                return;
        }

        Assert.Equal(panel.Captions.Count - 1, before);
    }

    [Theory]
    [InlineData(3)]
    [InlineData(1200)]
    [InlineData(5000)]
    public void OnlyWhatCanBeSeenHasABox(int count) => InPanel(Make(count), (panel, view) =>
    {
        int changes = 0;
        panel.Changed += () => changes++;
        Assert.InRange(All<TextBox>(panel).Count(), Math.Min(count, 5), 20);
        AssertFilled(panel, view);
        for (int i = 0; i < 40; i++)
        {
            ScrollTo(view, i < 10 ? i * 48 : i < 20 ? i * 700 : i * 7919 % Math.Max(1, view.ScrollableHeight));
            AssertFilled(panel, view);
            Assert.InRange(All<TextBox>(panel).Count(), Math.Min(count, 5), 25);
        }

        view.ScrollToEnd();
        Settle();
        AssertFilled(panel, view);
        Assert.Equal(view.ScrollableHeight, view.VerticalOffset, 1);
        Assert.Equal(0, changes);
        Assert.Equal(Make(count), panel.Captions);
        Assert.All(All<TextBox>(panel), box => Assert.False(box.CanUndo));
    });

    [Fact]
    public void WhatIsOnTheScreenStaysThere_WhenRowsAboveHaveAnotherHeightThanGuessed() => InPanel(Make(1200), (panel, view) =>
    {
        ScrollTo(view, 60_000);
        for (int i = 0; i < 60; i++)
        {
            var seen = All<TextBox>(view).First(box => box.TranslatePoint(default, view).Y > 100);
            var (text, at) = (seen.Text, seen.TranslatePoint(default, view).Y);
            ScrollTo(view, view.VerticalOffset - 48);
            Assert.InRange(All<TextBox>(view).Single(box => box.Text == text).TranslatePoint(default, view).Y, at + 47, at + 49);
        }
    });

    [Fact]
    public void ACorrectionStays_WithItsCursorAndWhatCanBeUndone() => InPanel(Make(1200), (panel, view) =>
    {
        string was = panel.Captions[2].Text;
        var box = All<TextBox>(panel).ElementAt(2);
        box.Focus();
        box.CaretIndex = 3;
        box.SelectedText = "new ";
        box.CaretIndex = 5;
        string now = was.Insert(3, "new ");
        Assert.Equal(now, panel.Captions[2].Text);

        for (int i = 1; i < 30; i++)
            ScrollTo(view, i * 3000);
        Assert.True(box.IsKeyboardFocused);
        All<TextBox>(panel).Last().Focus();
        ScrollTo(view, 40_000);
        ScrollTo(view, 0);
        AssertFilled(panel, view);
        Assert.Same(box, All<TextBox>(panel).ElementAt(2));
        Assert.Equal((now, 5), (box.Text, box.CaretIndex));
        box.Undo();
        Assert.Equal(was, box.Text);
        Assert.Equal(Make(1200), panel.Captions);
    });

    [Fact]
    public void EnterGoesToTheNextCaption_AlsoToOneThatWasNeverSeen() => InPanel(Make(1200), (panel, view) =>
    {
        var times = new List<TimeSpan>();
        panel.MomentChosen += times.Add;
        All<TextBox>(panel).First().Focus();
        for (int i = 1; i <= 60; i++)
        {
            Press(i % 2 == 0 ? Key.Enter : Key.Tab);
            var box = Assert.IsAssignableFrom<TextBox>(Keyboard.FocusedElement);
            Assert.Equal(panel.Captions[i].Text, box.Text);
            Assert.InRange(box.TranslatePoint(default, view).Y, -1, view.ViewportHeight);
        }
        Assert.Equal(panel.Captions.Take(61).Select(caption => caption.From + TimeSpan.FromMilliseconds(50)), times);

        ScrollTo(view, 80_000);
        Press(Key.Enter);
        Assert.Equal(panel.Captions[61].Text, ((TextBox)Keyboard.FocusedElement).Text);
        AssertFilled(panel, view);

        ScrollTo(view, 80_000);
        ((TextBox)Keyboard.FocusedElement).MoveFocus(new TraversalRequest(FocusNavigationDirection.Previous));
        Settle();
        Assert.Equal(panel.Captions[60].Text, ((TextBox)Keyboard.FocusedElement).Text);
    });

    [Fact]
    public void OtherCaptionsReplaceAllOfThem() => InPanel(Make(1200), (panel, view) =>
    {
        ScrollTo(view, 50_000);
        All<TextBox>(panel).ElementAt(3).Focus();
        panel.Show(Make(7, "other"));
        Settle();
        Assert.Equal(Make(7, "other").Select(caption => caption.Text), All<TextBox>(panel).Select(box => box.Text));
        AssertFilled(panel, view);
        panel.Show([]);
        Settle();
        Assert.Empty(All<TextBox>(panel));
        panel.Show(Make(3000));
        Settle();
        AssertFilled(panel, view);
    });
}
