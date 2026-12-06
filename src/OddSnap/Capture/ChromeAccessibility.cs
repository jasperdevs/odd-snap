using System.Windows.Forms;

namespace OddSnap.Capture;

/// <summary>One button of a self-drawn toolbar, as screen readers should see it.</summary>
internal sealed record ChromeAccessibleItem(string Name, string? Shortcut, Rectangle ScreenBounds, bool Selected, Action Invoke);

/// <summary>
/// Exposes the buttons of a self-drawn toolbar to assistive technology. Without this a layered
/// capture window is one unnamed blank pane to Narrator and other UI Automation clients.
/// </summary>
internal sealed class ChromeAccessibleObject(Control owner, string name, Func<IReadOnlyList<ChromeAccessibleItem>> getItems)
    : Control.ControlAccessibleObject(owner)
{
    public override AccessibleRole Role => AccessibleRole.ToolBar;
    public override string? Name { get => name; set { } }
    public override int GetChildCount() => getItems().Count;

    public override AccessibleObject? GetChild(int index)
    {
        var items = getItems();
        return index >= 0 && index < items.Count ? new ItemObject(this, items[index], index) : null;
    }

    public override AccessibleObject? HitTest(int x, int y)
    {
        var items = getItems();
        for (int i = 0; i < items.Count; i++)
        {
            if (items[i].ScreenBounds.Contains(x, y))
                return new ItemObject(this, items[i], i);
        }

        return Bounds.Contains(x, y) ? this : null;
    }

    private void Post(Action action)
    {
        if (Owner is { IsDisposed: false, IsHandleCreated: true } control)
            control.BeginInvoke(action);
    }

    private sealed class ItemObject(ChromeAccessibleObject parent, ChromeAccessibleItem item, int index) : AccessibleObject
    {
        public override AccessibleObject Parent => parent;
        public override string? Name { get => item.Name; set { } }
        public override string? KeyboardShortcut => item.Shortcut;
        public override Rectangle Bounds => item.ScreenBounds;
        public override AccessibleRole Role => AccessibleRole.PushButton;
        public override AccessibleStates State => item.Selected ? AccessibleStates.Pressed : AccessibleStates.None;
        public override string DefaultAction => "Press";
        public override void DoDefaultAction() => parent.Post(item.Invoke);

        public override AccessibleObject? Navigate(AccessibleNavigation direction) => direction switch
        {
            AccessibleNavigation.Next or AccessibleNavigation.Right => parent.GetChild(index + 1),
            AccessibleNavigation.Previous or AccessibleNavigation.Left => parent.GetChild(index - 1),
            _ => null
        };
    }
}
