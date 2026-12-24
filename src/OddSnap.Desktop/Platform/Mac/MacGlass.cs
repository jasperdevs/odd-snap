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
        // A new window can get the address of a closed one, so whatever is no longer in a window goes first.
        foreach (var (closed, left) in Views.Where(entry => Send(entry.Value[0], "window") == 0).ToList())
        {
            left.ForEach(Release);
            Views.Remove(closed);
        }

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
            // Sidebars are not made of Liquid Glass: they only have a little of the color of what is behind the window.
            bool liquid = Kind == GlassKind.Liquid && area.Use != GlassUse.Sidebar;
            if (i < views.Count && Is(views[i], "isKindOfClass:", Class("NSVisualEffectView", "AppKit")) == liquid)
            {
                for (int j = views.Count - 1; j >= i; j--)
                {
                    Send(views[j], "removeFromSuperview");
                    Release(views[j]);
                    views.RemoveAt(j);
                }
            }

            if (i == views.Count)
            {
                // Right below what we draw, and above the strip that Avalonia has behind the title bar.
                const nint below = -1;
                var ours = FindOurs(content);
                views.Add(Make(liquid));
                Send(content, "addSubview:positioned:relativeTo:", views[i], below, ours);
            }

            var view = views[i];
            Send(view, "setAppearance:", look);
            Send(view, "setAlphaValue:", area.Opacity);
            Send(view, "setFrame:", new Area(area.Bounds.X, fromTop ? area.Bounds.Y : height - area.Bounds.Bottom, area.Bounds.Width, area.Bounds.Height));
            if (liquid)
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

    /// <summary>What Avalonia draws on. Only the menu of a window is above it.</summary>
    public static nint FindOurs(nint content)
    {
        var type = Class("AvnView");
        return Items(Send(content, "subviews")).LastOrDefault(view => type == 0 || Is(view, "isKindOfClass:", type));
    }

    private static nint Make(bool liquid)
    {
        if (liquid)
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
