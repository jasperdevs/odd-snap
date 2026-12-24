using System.Drawing;

namespace OddSnap.Toolkit;

/// <summary>What the system can put behind parts of a window: nothing, what is behind it blurred, or Liquid Glass.</summary>
public enum GlassKind { None, Blurred, Liquid }

public enum GlassUse { Menu, Panel, Sidebar }

/// <summary>A part of a window with glass behind it, measured from its top left in the units of the system.</summary>
public readonly record struct GlassArea(RectangleF Bounds, double Radius, GlassUse Use, double Opacity = 1);
