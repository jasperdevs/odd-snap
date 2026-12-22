using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using OddSnap.UI;
using Xunit;

namespace OddSnap.Tests;

/// <summary>Scrolling follows how far the wheel turned (#114).</summary>
public class WheelScrollingTests
{
    [Fact]
    public void ANotchScrollsTheLinesSetInWindows_OrAScreen()
    {
        Assert.Equal(48, WheelScrolling.NotchDistance(3, 600));
        Assert.Equal(160, WheelScrolling.NotchDistance(10, 600));
        Assert.Equal(600, WheelScrolling.NotchDistance(-1, 600));
    }

    [Fact]
    public void PartsOfANotchAddUp_AlsoBeforeThePageIsLaidOut()
    {
        Exception? error = null;
        var thread = new Thread(() =>
        {
            try
            {
                WheelScrolling.Register();
                var viewer = new ScrollViewer { Content = new Border { Height = 3000 }, Width = 300, Height = 400 };
                viewer.Measure(new System.Windows.Size(300, 400));
                viewer.Arrange(new Rect(0, 0, 300, 400));
                viewer.UpdateLayout();
                double notch = WheelScrolling.NotchDistance(SystemParameters.WheelScrollLines, viewer.ViewportHeight);

                void Turn(int delta) => viewer.RaiseEvent(new MouseWheelEventArgs(Mouse.PrimaryDevice, 0, delta) { RoutedEvent = UIElement.MouseWheelEvent });
                double Offset() { viewer.UpdateLayout(); return viewer.VerticalOffset; }

                Turn(-15);
                Assert.Equal(notch / 8, Offset(), 3);
                for (int i = 0; i < 7; i++)
                    Turn(-15);
                Assert.Equal(notch, Offset(), 3);
                Turn(-120);
                Assert.Equal(notch * 2, Offset(), 3);
                Turn(120);
                Turn(1200);
                Assert.Equal(0, Offset(), 3);
                viewer.ScrollToVerticalOffset(500); // the scroll bar, in between
                viewer.UpdateLayout();
                Turn(-120);
                Assert.Equal(500 + notch, Offset(), 3);
                viewer.ScrollToVerticalOffset(500); // and back to where the last turn began
                viewer.UpdateLayout();
                Turn(-120);
                Assert.Equal(500 + notch, Offset(), 3);
            }
            catch (Exception ex) { error = ex; }
        });
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        thread.Join();
        Assert.Null(error);
    }
}
