using System.Runtime.InteropServices;
using Avalonia.Threading;
using OddSnap.Toolkit;
using static OddSnap.Platform.Mac.ObjC;

namespace OddSnap.Platform.Mac;

/// <summary>
/// Apple's own switches, buttons, lists, boxes and sliders in our windows, where <see cref="System.Windows.SystemControls"/>
/// leaves room for them. macOS draws them and follows the mouse, so they are the same as in every other program, also
/// with the next look that Apple gives them.
/// </summary>
internal static unsafe class MacControls
{
    private sealed class Shown
    {
        public required nint Holder { get; init; }
        public required nint View { get; init; }
        public required SystemControl Now { get; set; }

        /// <summary>What a button on a picture lies on.</summary>
        public nint Glass { get; init; }
    }

    /// <summary>For setAlignment: this is another number on a Mac with an Intel processor.</summary>
    public static readonly nint Right = RuntimeInformation.ProcessArchitecture == Architecture.Arm64 ? 2 : 1;

    private static readonly Dictionary<nint, Dictionary<ISystemControlOwner, Shown>> Windows = [];
    private static readonly Dictionary<nint, Shown> ByView = [];
    private static readonly nint Listener = New(DefineClass("OddSnapControlListener", "used:", (nint)(delegate* unmanaged<nint, nint, nint, void>)&Used, "v@:@"));

    /// <summary>The part of the window around one control, which cuts it off where it scrolls out of sight. The mouse goes through it.</summary>
    private static readonly nint HolderClass = DefineClass("OddSnapControlHolder", Class("NSView", "AppKit"), ("hitTest:", (nint)(delegate* unmanaged<nint, nint, PointD, nint>)&FindBelow, "@@:{CGPoint=dd}"));

    [UnmanagedCallersOnly]
    private static nint FindBelow(nint view, nint selector, PointD place)
    {
        var found = SendToParent(view, Class("NSView"), "hitTest:", place);
        return found == view ? 0 : found;
    }

    [UnmanagedCallersOnly]
    private static void Used(nint self, nint selector, nint view)
    {
        if (!ByView.TryGetValue(view, out var shown))
            return;
        double value = shown.Now.Kind switch
        {
            ControlKind.List => Send(view, "indexOfSelectedItem"),
            ControlKind.Slider => Number(view, "doubleValue"),
            ControlKind.Button or ControlKind.GlassButton => 1,
            _ => Send(view, "state")
        };
        // Whatever it does must not run inside of the click: it may close the window.
        Dispatcher.UIThread.Post(() => shown.Now.Owner.Used(value), DispatcherPriority.Input);
        // If that didn't change anything, it goes back to what it was.
        Dispatcher.UIThread.Post(() => Pool(() =>
        {
            if (ByView.ContainsKey(view))
                SetValue(shown, shown.Now);
        }), DispatcherPriority.Background);
    }

    public static void Open(ISystemControlOwner owner)
    {
        if (ByView.Values.FirstOrDefault(shown => ReferenceEquals(shown.Now.Owner, owner)) is { } found)
            Send(found.View, "performClick:", 0);
    }

    public static void Set(nint window, IReadOnlyList<SystemControl> controls, bool dark) => Pool(() =>
    {
        // A new window can get the address of a closed one, so whatever is no longer in a window goes first.
        foreach (var (closed, left) in Windows.Where(entry => entry.Value.Values.First() is var first && Send(first.Holder, "window") == 0).ToList())
        {
            foreach (var shown in left.Values)
                Remove(shown);
            Windows.Remove(closed);
        }

        if (!Windows.TryGetValue(window, out var all))
        {
            if (controls.Count == 0)
                return;
            all = [];
        }

        foreach (var (owner, shown) in all.Where(entry => !controls.Any(control => ReferenceEquals(control.Owner, entry.Key) && control.Kind == entry.Value.Now.Kind)).ToList())
        {
            Remove(shown);
            all.Remove(owner);
        }

        if (controls.Count == 0)
        {
            Windows.Remove(window);
            return;
        }

        Windows[window] = all;
        // Inside of what we draw on, so that it still gets the wheel and right clicks.
        var ours = MacGlass.FindOurs(Send(window, "contentView"));
        if (ours == 0)
            return;
        var space = Bounds(ours, "bounds");
        bool fromTop = Is(ours, "isFlipped");
        var look = Send(Class("NSAppearance"), "appearanceNamed:", Text(dark ? "NSAppearanceNameDarkAqua" : "NSAppearanceNameAqua"));
        foreach (var control in controls)
        {
            bool isNew = !all.TryGetValue(control.Owner, out var shown);
            if (shown is null)
            {
                var holder = New(HolderClass);
                Send(holder, "setWantsLayer:", true);
                Send(Send(holder, "layer"), "setMasksToBounds:", true);
                var view = Make(control.Kind);
                // Not a button that is made of glass itself: that one is faint in a window that isn't the active one, and a preview never is.
                var glass = control.Kind == ControlKind.GlassButton ? New(Class("NSGlassEffectView")) : 0;
                if (glass != 0)
                    Send(holder, "addSubview:", glass);
                Send(holder, "addSubview:", view);
                all[control.Owner] = ByView[view] = shown = new Shown { Holder = holder, View = view, Now = control, Glass = glass };
            }

            SetContent(shown, isNew ? null : shown.Now, control);
            shown.Now = control;
            SetValue(shown, control);
            Send(shown.Holder, "setAppearance:", look);
            Send(shown.Holder, "setAlphaValue:", control.Opacity);
            Put(shown, control, space, fromTop);
            if (isNew)
                Send(ours, "addSubview:", shown.Holder);
        }
    });

    private static void Remove(Shown shown)
    {
        ByView.Remove(shown.View);
        Send(shown.View, "setTarget:", 0);
        Send(shown.Holder, "removeFromSuperview");
        Release(shown.View);
        if (shown.Glass != 0)
            Release(shown.Glass);
        Release(shown.Holder);
    }

    private static nint Make(ControlKind kind)
    {
        const nint switchOrBox = 3, radio = 4, momentary = 7, push = 1, imageOnly = 1, mini = 2;
        var view = New(Class(kind switch { ControlKind.Switch => "NSSwitch", ControlKind.List => "NSPopUpButton", ControlKind.Slider => "NSSlider", _ => "NSButton" }));
        switch (kind)
        {
            case ControlKind.Button:
                Send(view, "setButtonType:", momentary);
                Send(view, "setBezelStyle:", push);
                break;
            case ControlKind.GlassButton:
                Send(view, "setButtonType:", momentary);
                Send(view, "setBordered:", false);
                break;
            case ControlKind.CheckBox or ControlKind.RadioButton:
                Send(view, "setButtonType:", kind == ControlKind.CheckBox ? switchOrBox : radio);
                Send(view, "setTitle:", Text(""));
                Send(view, "setImagePosition:", imageOnly);
                break;
            case ControlKind.Switch:
                // The size of the ones in System Settings.
                Send(view, "setControlSize:", mini);
                break;
            case ControlKind.List:
                // Only what is chosen here is chosen: a list with texts that are the same is no menu of commands.
                Send(Send(view, "menu"), "setAutoenablesItems:", false);
                break;
            case ControlKind.Slider:
                Send(view, "setContinuous:", true);
                break;
        }

        // The keyboard stays with the window. Its own Tab key goes to the control below this one.
        Send(view, "setRefusesFirstResponder:", true);
        Send(view, "setTarget:", Listener);
        Send(view, "setAction:", Selector("used:"));
        return view;
    }

    private static void SetContent(Shown shown, SystemControl? before, SystemControl now)
    {
        var view = shown.View;
        if (before?.IsEnabled != now.IsEnabled)
            Send(view, "setEnabled:", now.IsEnabled);
        if (before is null ? now.RightToLeft : before.RightToLeft != now.RightToLeft)
            Send(view, "setUserInterfaceLayoutDirection:", now.RightToLeft ? 1 : 0);
        if (before?.Name != now.Name && now.Name.Length > 0)
            Send(view, "setAccessibilityLabel:", Text(now.Name));
        switch (now.Kind)
        {
            case ControlKind.Button or ControlKind.GlassButton when before is null || before.Value != now.Value || before.Text != now.Text || before.Icon != now.Icon || before.Look != now.Look:
                SetButton(view, now);
                break;
            case ControlKind.List:
                if (before is null || before.Look != now.Look || before.RightToLeft != now.RightToLeft)
                {
                    // As in System Settings: the text and the arrows, and a border while the mouse is over it.
                    const nint push = 1, onlyWhilePointedAt = 6;
                    Send(view, "setBezelStyle:", now.Look == ControlLook.InRow ? onlyWhilePointedAt : push);
                    Send(view, "setShowsBorderOnlyWhileMouseInside:", now.Look == ControlLook.InRow);
                    const nint left = 0;
                    Send(view, "setAlignment:", now.Look == ControlLook.InRow != now.RightToLeft ? Right : left);
                }

                if (before is null || !Equals(before.Items, now.Items))
                    SetItems(view, now.Items!);
                break;
            case ControlKind.Slider when before is null || before.Minimum != now.Minimum || before.Maximum != now.Maximum:
                Send(view, "setMinValue:", now.Minimum);
                Send(view, "setMaxValue:", now.Maximum);
                break;
        }
    }

    private static void SetButton(nint view, SystemControl now)
    {
        const nint noImage = 0, imageOnly = 1, imageBefore = 7, primary = 2, automatic = 0;
        var picture = now.Icon is not null && MacIcons.NameOf(now.Icon) is { } name ? Send(Class("NSImage"), "imageWithSystemSymbolName:accessibilityDescription:", Text(name), 0) : 0;
        Send(view, "setTitle:", Text(now.Text));
        Send(view, "setImage:", picture);
        Send(view, "setImagePosition:", picture == 0 ? noImage : now.Text.Length == 0 ? imageOnly : imageBefore);
        if (Has(view, "setTintProminence:"))
            Send(view, "setTintProminence:", now.Look == ControlLook.Main ? primary : automatic);
        else
            Send(view, "setBezelColor:", now.Look == ControlLook.Main ? Send(Class("NSColor"), "controlAccentColor") : 0);
        if (now.Kind == ControlKind.GlassButton)
        {
            Send(view, "setImage:", Send(picture, "imageWithSymbolConfiguration:", MacIcons.Configuration(15, medium: true)));
            Send(view, "setContentTintColor:", Send(Class("NSColor"), now.Value == 1 ? "controlAccentColor" : "labelColor"));
            return;
        }

        Send(view, "setHasDestructiveAction:", now.Look == ControlLook.Danger);
        Send(view, "setContentTintColor:", now.Look == ControlLook.Danger ? Send(Class("NSColor"), "systemRedColor") : 0);
    }

    private static void SetItems(nint view, SystemControl.Choices items)
    {
        // Not addItemWithTitle: on the button, which removes another one with the same text.
        var menu = Send(view, "menu");
        Send(menu, "removeAllItems");
        for (int i = 0; i < items.Texts.Count; i++)
        {
            var item = Send(menu, "addItemWithTitle:action:keyEquivalent:", Text(items.Texts[i]), 0, Text(""));
            Send(item, "setEnabled:", items.Enabled[i]);
        }
    }

    private static void SetValue(Shown shown, SystemControl now)
    {
        var view = shown.View;
        switch (now.Kind)
        {
            case ControlKind.Switch or ControlKind.CheckBox or ControlKind.RadioButton when Send(view, "state") != (nint)now.Value:
                Send(view, "setState:", (nint)now.Value);
                break;
            case ControlKind.List when Send(view, "indexOfSelectedItem") != (nint)now.Value:
                Send(view, "selectItemAtIndex:", (nint)now.Value);
                break;
            case ControlKind.Slider when Number(view, "doubleValue") != now.Value:
                Send(view, "setDoubleValue:", now.Value);
                break;
        }
    }

    /// <summary>In the middle of the room for it, as high as Apple wants it.</summary>
    private static void Put(Shown shown, SystemControl control, Area space, bool fromTop)
    {
        // Its glass moves a little over its edge.
        const double around = 8;
        var own = Extent(shown.View, "intrinsicContentSize");
        var room = control.Bounds;
        double width = control.Kind is ControlKind.Button or ControlKind.GlassButton or ControlKind.Slider || control.Kind == ControlKind.List && control.Look != ControlLook.InRow ? room.Width : Math.Min(own.Width, room.Width),
            height = control.Kind == ControlKind.GlassButton ? room.Height : Math.Min(own.Height, Math.Max(room.Height, 16));
        double left = control.Kind is ControlKind.Switch or ControlKind.List ? control.RightToLeft ? room.X : room.Right - width : room.X + (room.Width - width) / 2, top = room.Y + (room.Height - height) / 2;
        double holderLeft = Math.Max(control.Visible.Left, left - around), holderTop = Math.Max(control.Visible.Top, top - around),
            holderRight = Math.Min(control.Visible.Right, left + width + around), holderBottom = Math.Min(control.Visible.Bottom, top + height + around);
        double holderHeight = Math.Max(0, holderBottom - holderTop);
        Send(shown.Holder, "setFrame:", new Area(holderLeft, fromTop ? holderTop : space.Height - holderBottom, Math.Max(0, holderRight - holderLeft), holderHeight));
        var place = new Area(left - holderLeft, holderBottom - top - height, width, height);
        Send(shown.View, "setFrame:", Bounds(shown.View, "frameForAlignmentRect:", place));
        if (shown.Glass == 0)
            return;
        Send(shown.Glass, "setFrame:", place);
        Send(shown.Glass, "setCornerRadius:", height / 2);
    }
}
