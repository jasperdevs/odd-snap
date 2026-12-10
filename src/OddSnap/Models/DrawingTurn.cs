using System.Drawing;

namespace OddSnap.Models;

/// <summary>The arithmetic of drawings that are turned around their own middle.</summary>
internal static class DrawingTurn
{
    public static PointF Middle(Rectangle area) => new(area.X + area.Width / 2f, area.Y + area.Height / 2f);

    /// <param name="degrees">Clockwise, as on the screen.</param>
    public static PointF Turn(PointF point, PointF around, float degrees)
    {
        if (degrees == 0)
            return point;

        double angle = degrees * Math.PI / 180, cos = Math.Cos(angle), sin = Math.Sin(angle);
        double x = point.X - around.X, y = point.Y - around.Y;
        return new PointF((float)(around.X + x * cos - y * sin), (float)(around.Y + x * sin + y * cos));
    }

    /// <summary>What a turned box covers.</summary>
    public static Rectangle BoundsOf(Rectangle area, float degrees)
    {
        if (degrees == 0)
            return area;

        var middle = Middle(area);
        float left = float.MaxValue, top = float.MaxValue, right = float.MinValue, bottom = float.MinValue;
        foreach (var corner in (PointF[])[new(area.Left, area.Top), new(area.Right, area.Top), new(area.Left, area.Bottom), new(area.Right, area.Bottom)])
        {
            var turned = Turn(corner, middle, degrees);
            (left, top, right, bottom) = (Math.Min(left, turned.X), Math.Min(top, turned.Y), Math.Max(right, turned.X), Math.Max(bottom, turned.Y));
        }

        return Rectangle.FromLTRB((int)Math.Floor(left), (int)Math.Floor(top), (int)Math.Ceiling(right), (int)Math.Ceiling(bottom));
    }

    /// <summary>
    /// How far something is turned when its handle, which starts straight above the middle, is at the mouse.
    /// Close to upright or sideways it snaps there, and in steps of 15 degrees it goes all the way round.
    /// </summary>
    public static float Angle(PointF middle, PointF mouse, bool inSteps)
    {
        double degrees = Math.Atan2(mouse.Y - middle.Y, mouse.X - middle.X) * 180 / Math.PI + 90;
        if (inSteps)
            degrees = Math.Round(degrees / 15) * 15;
        else if (Math.Abs(degrees - Math.Round(degrees / 90) * 90) < 3)
            degrees = Math.Round(degrees / 90) * 90;

        degrees %= 360;
        return (float)(degrees > 180 ? degrees - 360 : degrees <= -180 ? degrees + 360 : degrees);
    }

    /// <summary>
    /// The box after a corner was dragged, before turning. The opposite corner stays where it is on the screen,
    /// also when the box is turned.
    /// </summary>
    public static Rectangle Resize(Rectangle old, float degrees, bool left, bool top, Point from, Point to, bool keepShape)
    {
        // The drag as the drawing sees it.
        var drag = Turn(new PointF(to.X - from.X, to.Y - from.Y), PointF.Empty, -degrees);
        int dx = (int)Math.Round(drag.X), dy = (int)Math.Round(drag.Y);
        int width = Math.Max(6, old.Width + (left ? -dx : dx)), height = Math.Max(6, old.Height + (top ? -dy : dy));
        if (keepShape)
        {
            double scale = Math.Max((double)width / old.Width, (double)height / old.Height);
            width = Math.Max(1, (int)Math.Round(old.Width * scale));
            height = Math.Max(1, (int)Math.Round(old.Height * scale));
        }

        var next = new Rectangle(left ? old.Right - width : old.X, top ? old.Bottom - height : old.Y, width, height);
        if (degrees == 0)
            return next;

        // It turns around its own middle, which has moved, and the corner that should stay with it. Put that back.
        var still = new PointF(left ? old.Right : old.X, top ? old.Bottom : old.Y);
        PointF was = Turn(still, Middle(old), degrees), now = Turn(still, Middle(next), degrees);
        next.Offset((int)Math.Round(was.X - now.X), (int)Math.Round(was.Y - now.Y));
        return next;
    }
}
