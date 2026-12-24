using OddSnap.Toolkit;
using static OddSnap.Platform.Mac.ObjC;

namespace OddSnap.Platform.Mac;

/// <summary>
/// Puts the glass of macOS behind parts of a window: Liquid Glass since macOS 26, and before that the blur that menus and
/// sidebars had. The system draws it, so it also follows what the user chose in its settings about transparency.
/// </summary>
internal static class MacGlass
{
    private static readonly Dictionary<nint, List<nint>> Views = [];

    public static readonly GlassKind Kind = Class("NSGlassEffectView", "AppKit") != 0 ? GlassKind.Liquid : GlassKind.Blurred;

    public static void Set(nint window, IReadOnlyList<GlassArea> areas, bool dark) => Pool(() =>
    {
        var content = Send(window, "contentView");
        if (content == 0)
            return;
        if (!Views.TryGetValue(window, out var views))
        {
            if (areas.Count == 0)
                return;
            Views[window] = views = [];
        }

        while (views.Count > areas.Count)
        {
            Send(views[^1], "removeFromSuperview");
            Release(views[^1]);
            views.RemoveAt(views.Count - 1);
        }

        if (areas.Count == 0)
        {
            Views.Remove(window);
            return;
        }

        // Otherwise clicks on what is only glass go to what is below the window.
        if (!Is(window, "ignoresMouseEvents"))
            Send(window, "setIgnoresMouseEvents:", false);
        double height = Bounds(content, "bounds").Height;
        bool fromTop = Is(content, "isFlipped");
        var look = Send(Class("NSAppearance", "AppKit"), "appearanceNamed:", Text(dark ? "NSAppearanceNameDarkAqua" : "NSAppearanceNameAqua"));
        for (int i = 0; i < areas.Count; i++)
        {
            var area = areas[i];
            if (i == views.Count)
            {
                const nint below = -1;
                views.Add(Make());
                Send(content, "addSubview:positioned:relativeTo:", views[i], below, 0);
            }

            var view = views[i];
            Send(view, "setAppearance:", look);
            Send(view, "setAlphaValue:", area.Opacity);
            Send(view, "setFrame:", new Area(area.Bounds.X, fromTop ? area.Bounds.Y : height - area.Bounds.Bottom, area.Bounds.Width, area.Bounds.Height));
            if (Kind == GlassKind.Liquid)
            {
                Send(view, "setCornerRadius:", area.Radius);
                continue;
            }

            const nint menu = 5, popover = 6, sidebar = 7;
            Send(view, "setMaterial:", area.Use switch { GlassUse.Menu => menu, GlassUse.Sidebar => sidebar, _ => popover });
            Send(Send(view, "layer"), "setCornerRadius:", area.Radius);
        }

        Send(window, "invalidateShadow");
    });

    private static nint Make()
    {
        if (Kind == GlassKind.Liquid)
            return New(Class("NSGlassEffectView", "AppKit"));
        const nint active = 1, behindWindow = 0;
        var view = New(Class("NSVisualEffectView", "AppKit"));
        Send(view, "setBlendingMode:", behindWindow);
        Send(view, "setState:", active);
        Send(view, "setWantsLayer:", true);
        Send(Send(view, "layer"), "setMasksToBounds:", true);
        return view;
    }
}
