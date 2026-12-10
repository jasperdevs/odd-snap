using System.Drawing;
using OddSnap.Capture;
using Xunit;

namespace OddSnap.Tests;

public sealed class WindowPartsTests
{
    private static readonly Rectangle Window = new(100, 100, 800, 600);

    [Fact]
    public void PartsThatLookLikeTheOneAroundThemOrAreTinyAreLeftOut()
    {
        var parts = WindowParts.Simplify(
        [
            new Rectangle(101, 101, 798, 598), // the window again, a pixel smaller
            new Rectangle(100, 140, 800, 560), // everything below the title bar
            new Rectangle(100, 140, 250, 560), // a side bar
            new Rectangle(102, 141, 247, 558), // the list that fills it
            new Rectangle(110, 200, 230, 40),  // a row
            new Rectangle(118, 212, 12, 12),   // its icon
        ], Window);

        Assert.Equal([new Rectangle(100, 140, 800, 560), new Rectangle(100, 140, 250, 560), new Rectangle(110, 200, 230, 40)], parts);
    }

    [Fact]
    public void APartIsCutToWhatIsInsideTheWindow()
    {
        var parts = WindowParts.Simplify([new Rectangle(50, 300, 400, 900)], Window);
        Assert.Equal([new Rectangle(100, 300, 350, 400)], parts);
    }

    [Fact]
    public void EveryStepGoesOnePartFurtherIn()
    {
        Rectangle[] parts = [new(100, 140, 800, 560), new(100, 140, 250, 560), new(110, 200, 230, 40)];
        var onTheRow = new Point(150, 220);

        Assert.Equal(Window, WindowParts.PartAt(parts, 0, onTheRow, Window));
        Assert.Equal(parts[0], WindowParts.PartAt(parts, 1, onTheRow, Window));
        Assert.Equal(parts[2], WindowParts.PartAt(parts, 3, onTheRow, Window));
        Assert.Equal(parts[2], WindowParts.PartAt(parts, 9, onTheRow, Window)); // no further than there is
    }

    [Fact]
    public void AwayFromTheKnownPartsTheNextOneAroundThePointerIsOutlined()
    {
        Rectangle[] parts = [new(100, 140, 800, 560), new(100, 140, 250, 560), new(110, 200, 230, 40)];

        Assert.Equal(parts[1], WindowParts.PartAt(parts, 3, new Point(150, 500), Window)); // still in the side bar
        Assert.Equal(parts[0], WindowParts.PartAt(parts, 3, new Point(600, 400), Window));
        Assert.Equal(Window, WindowParts.PartAt(parts, 3, new Point(600, 120), Window)); // on the title bar
    }
}
