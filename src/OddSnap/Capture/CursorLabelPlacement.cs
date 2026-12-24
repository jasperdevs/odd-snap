namespace OddSnap.Capture;

/// <summary>
/// Where the size label, the magnifier and the ruler's label go. They only depend on the cursor and the direction of
/// the drag, never on where they were before, so they stay in one place next to the cursor.
/// </summary>
internal static class CursorLabelPlacement
{
    public static int Gap => Helpers.UiChrome.ScaleInt(12);

    /// <summary>
    /// Next to the cursor, on the outside of the selection: bottom right when dragging that way, top left when dragging back.
    /// At the edge of the screen it slides along, and only goes to the other side when it would cover the cursor.
    /// </summary>
    /// <param name="selection">The selection as it is on the screen, or empty when there is none.</param>
    /// <param name="beyond">Another label at this cursor, which this one goes behind.</param>
    /// <param name="opposite">A label elsewhere, such as the one of a ruler. This one goes to the other side of the cursor.</param>
    public static Rectangle Place(Point cursor, Rectangle selection, Size size, Rectangle area, int margin, Rectangle beyond = default, Rectangle opposite = default)
    {
        // A tiny selection has no clear direction yet.
        int small = Helpers.UiChrome.ScaleInt(24);
        bool left = selection.Width >= small ? cursor.X < selection.X + selection.Width / 2
            : !opposite.IsEmpty && opposite.X + opposite.Width / 2 > cursor.X;
        bool up = !opposite.IsEmpty ? opposite.Y + opposite.Height / 2 > cursor.Y : beyond.IsEmpty
            ? selection.Height >= small && cursor.Y < selection.Y + selection.Height / 2
            : beyond.Bottom <= cursor.Y;

        int over = cursor.Y - Gap - size.Height;
        int below = cursor.Y + Gap;
        int y = beyond.IsEmpty ? (up ? over : below) : up ? beyond.Y - Gap / 2 - size.Height : beyond.Bottom + Gap / 2;
        if (up && y < area.Top + margin)
            y = below;
        else if (!up && y + size.Height > area.Bottom - margin)
            y = over;

        int x = left ? cursor.X - Gap - size.Width : cursor.X + Gap;
        return KeepIn(new Rectangle(new Point(x, y), size), area, margin);
    }

    /// <summary>
    /// Beside the middle of a line and never on it. It turns along with the line: above one drawn to the right, right of one drawn down.
    /// </summary>
    public static RectangleF PlaceBesideLine(PointF from, PointF to, SizeF size, RectangleF area)
    {
        float dx = to.X - from.X, dy = to.Y - from.Y;
        float length = MathF.Sqrt(dx * dx + dy * dy);
        var (nx, ny) = length < 1 ? (0f, -1f) : (dy / length, -dx / length);
        float distance = Math.Abs(nx) * size.Width / 2 + Math.Abs(ny) * size.Height / 2 + 12;

        RectangleF At(float side) => new(
            (from.X + to.X) / 2 + nx * distance * side - size.Width / 2,
            (from.Y + to.Y) / 2 + ny * distance * side - size.Height / 2,
            size.Width, size.Height);

        var label = At(1);
        return area.Contains(label) || !area.Contains(At(-1)) ? label : At(-1);
    }

    private static Rectangle KeepIn(Rectangle label, Rectangle area, int margin) => label with
    {
        X = Math.Clamp(label.X, area.Left + margin, Math.Max(area.Left + margin, area.Right - label.Width - margin)),
        Y = Math.Clamp(label.Y, area.Top + margin, Math.Max(area.Top + margin, area.Bottom - label.Height - margin)),
    };
}
