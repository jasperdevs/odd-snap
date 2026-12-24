using RectangleF = System.Drawing.RectangleF;

namespace OddSnap.Toolkit;

public enum ControlKind
{
    Button, Switch, CheckBox, RadioButton, List, Slider,

    /// <summary>A round button with an icon, which lies on a picture.</summary>
    GlassButton
}

public enum ControlLook
{
    Normal,

    /// <summary>The one that does what the window is for. It has the accent color.</summary>
    Main,

    /// <summary>Deletes something.</summary>
    Danger,

    /// <summary>In a row of settings, where a list is only its text and arrows.</summary>
    InRow
}

/// <summary>What a control of ours is told when somebody used the one of the system in its place.</summary>
public interface ISystemControlOwner
{
    /// <param name="value">On or off, the place in the list, or the value of the slider.</param>
    void Used(double value);
}

/// <summary>A control that the system draws and handles itself, where ours would be. See <see cref="IDesktop.SetControls"/>.</summary>
/// <param name="Bounds">In the window, from its top left.</param>
/// <param name="Visible">The part of the window where it can be seen, when it scrolls for example.</param>
/// <param name="Icon">The name of an icon of ours, for <see cref="IDesktop.GetIcon"/>.</param>
public sealed record SystemControl(ISystemControlOwner Owner, ControlKind Kind, RectangleF Bounds, RectangleF Visible, double Opacity, bool IsEnabled)
{
    /// <summary>For what is being drawn, which finds out where it is in the window.</summary>
    internal static SystemControl Of<T>(T owner, ControlKind kind, System.Windows.Rect area) where T : System.Windows.UIElement, ISystemControlOwner =>
        new(owner, kind, new RectangleF((float)area.X, (float)area.Y, (float)area.Width, (float)area.Height), default, 1, owner.IsEnabled) { Name = System.Windows.Automation.AutomationProperties.GetName(owner) ?? "", RightToLeft = owner is System.Windows.FrameworkElement { IsRightToLeft: true } };

    public ControlLook Look { get; init; }
    public string Text { get; init; } = "";

    /// <summary>What a screen reader says, when that is not the text.</summary>
    public string Name { get; init; } = "";
    public string? Icon { get; init; }

    /// <summary>For the language of the window: on is on the left then, and a slider starts at the right.</summary>
    public bool RightToLeft { get; init; }
    public double Value { get; init; }
    public double Minimum { get; init; }
    public double Maximum { get; init; } = 1;
    public Choices? Items { get; init; }

    /// <summary>What is in a list. Two with the same texts are equal.</summary>
    public sealed class Choices(IReadOnlyList<string> texts, IReadOnlyList<bool> enabled) : IEquatable<Choices>
    {
        public IReadOnlyList<string> Texts => texts;
        public IReadOnlyList<bool> Enabled => enabled;
        public bool Equals(Choices? other) => other is not null && texts.SequenceEqual(other.Texts) && enabled.SequenceEqual(other.Enabled);
        public override bool Equals(object? obj) => Equals(obj as Choices);
        public override int GetHashCode() => texts.Count;
    }
}
