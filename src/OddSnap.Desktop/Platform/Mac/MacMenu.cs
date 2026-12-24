using System.Runtime.InteropServices;
using Avalonia.Threading;
using OddSnap.Toolkit;
using static OddSnap.Platform.Mac.ObjC;

namespace OddSnap.Platform.Mac;

/// <summary>
/// Apple's own sidebar and toolbar, as in System Settings: a split view with a search box and a list, and above the page
/// its name and the way back. Only the side with the menu is there for the mouse, the page beside it is what we draw.
/// </summary>
internal static unsafe class MacMenu
{
    /// <summary>What System Settings has.</summary>
    public const double Width = 232;
    private const double TitleBar = 52, Side = 10, SearchHeight = 28, AppHeight = 56, Row = 32, GroupSpace = 13;
    private const string GoItem = "oddsnap.go";

    private sealed class Shown
    {
        public required nint Window { get; init; }
        public WindowMenu? Now { get; set; }
        /// <summary>What each row of the list is in the menu, and -1 for the room above a group.</summary>
        public int[] Rows { get; set; } = [];
        /// <summary>While the menu follows the window, and not the other way round.</summary>
        public bool Following { get; set; }
        public nint Holder, Split, Search, List, Picture, Name, Version, Toolbar, Listener, Go;
    }

    private static readonly List<Shown> Windows = [];

    /// <summary>As this app has it, and with it the window buttons, the split view and the toolbar.</summary>
    public static readonly bool IsRightToLeft = Pool(() => Send(Send(Class("NSApplication", "AppKit"), "sharedApplication"), "userInterfaceLayoutDirection") == 1);

    /// <summary>The place of something in the menu when that is on the right.</summary>
    private static Area Turn(Area place, double width) => IsRightToLeft ? place with { X = width - place.X - place.Width } : place;

    private static readonly nint HolderClass = DefineClass("OddSnapMenuHolder", Class("NSView", "AppKit"), ("hitTest:", (nint)(delegate* unmanaged<nint, nint, PointD, nint>)&FindBelow, "@@:{CGPoint=dd}"));
    private static readonly nint FromTopClass = DefineClass("OddSnapMenuSide", Class("NSView", "AppKit"), ("isFlipped", (nint)(delegate* unmanaged<nint, nint, byte>)&Yes, "B@:"));

    private static readonly nint CellClass = DefineClass("OddSnapMenuCell", Class("NSTableCellView"), ("setBackgroundStyle:", (nint)(delegate* unmanaged<nint, nint, nint, void>)&SetBackgroundStyle, "v@:q"));

    private static readonly nint ListenerClass = DefineClass("OddSnapMenuListener", Class("NSObject"),
        ("numberOfRowsInTableView:", (nint)(delegate* unmanaged<nint, nint, nint, nint>)&CountRows, "q@:@"),
        ("tableView:heightOfRow:", (nint)(delegate* unmanaged<nint, nint, nint, nint, double>)&GetRowHeight, "d@:@q"),
        ("tableView:shouldSelectRow:", (nint)(delegate* unmanaged<nint, nint, nint, nint, byte>)&CanChoose, "B@:@q"),
        ("tableView:viewForTableColumn:row:", (nint)(delegate* unmanaged<nint, nint, nint, nint, nint, nint>)&MakeRow, "@@:@@q"),
        ("tableViewSelectionDidChange:", (nint)(delegate* unmanaged<nint, nint, nint, void>)&Chose, "v@:@"),
        ("controlTextDidChange:", (nint)(delegate* unmanaged<nint, nint, nint, void>)&Typed, "v@:@"),
        ("control:textView:doCommandBySelector:", (nint)(delegate* unmanaged<nint, nint, nint, nint, nint, byte>)&PressedKey, "B@:@@:"),
        ("toolbarDefaultItemIdentifiers:", (nint)(delegate* unmanaged<nint, nint, nint, nint>)&ListToolbar, "@@:@"),
        ("toolbarAllowedItemIdentifiers:", (nint)(delegate* unmanaged<nint, nint, nint, nint>)&ListToolbar, "@@:@"),
        ("toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:", (nint)(delegate* unmanaged<nint, nint, nint, nint, byte, nint>)&MakeToolbarItem, "@@:@@B"),
        ("go:", (nint)(delegate* unmanaged<nint, nint, nint, void>)&Went, "v@:@"));

    public static void Set(nint window, WindowMenu menu) => Pool(() =>
    {
        foreach (var closed in Windows.Where(shown => Send(shown.Holder, "window") == 0).ToList())
            Remove(closed);
        var shown = Windows.Find(shown => shown.Window == window);
        if (shown is null)
        {
            var content = Send(window, "contentView");
            if (content == 0)
                return;
            shown = new Shown { Window = window };
            Windows.Add(shown);
            Build(shown, content);
        }

        Follow(shown, menu);
    });

    private static void Build(Shown shown, nint content)
    {
        const nint withParent = 2 | 16, fromTop = 2 | 32, large = 3, sourceList = 3;
        shown.Listener = New(ListenerClass);
        double height = Bounds(content, "bounds").Height;

        var side = New(FromTopClass);
        Send(side, "setFrame:", new Area(0, 0, Width, height));

        shown.Search = New(Class("NSSearchField"));
        Send(shown.Search, "setControlSize:", large);
        Send(shown.Search, "setFrame:", new Area(Side, TitleBar + 8, Width - 2 * Side, SearchHeight));
        Send(shown.Search, "setAutoresizingMask:", fromTop);
        Send(shown.Search, "setDelegate:", shown.Listener);
        Send(side, "addSubview:", shown.Search);

        double top = TitleBar + 8 + SearchHeight + 8;
        shown.Picture = New(Class("NSImageView"));
        Send(shown.Picture, "setFrame:", Turn(new Area(Side + 8, top + (AppHeight - 36) / 2, 36, 36), Width));
        Send(side, "addSubview:", shown.Picture);
        shown.Name = Label(13, bold: true, "labelColor");
        Send(shown.Name, "setFrame:", Turn(new Area(Side + 52, top + 11, Width - Side - 60, 17), Width));
        Send(side, "addSubview:", shown.Name);
        shown.Version = Label(11, bold: false, "secondaryLabelColor");
        Send(shown.Version, "setFrame:", Turn(new Area(Side + 52, top + 29, Width - Side - 60, 15), Width));
        Send(side, "addSubview:", shown.Version);
        top += AppHeight;

        shown.List = New(Class("NSTableView"));
        var column = Send(Send(Class("NSTableColumn"), "alloc"), "initWithIdentifier:", Text("page"));
        Send(column, "setResizingMask:", 1);
        Send(shown.List, "addTableColumn:", column);
        Release(column);
        Send(shown.List, "setHeaderView:", 0);
        Send(shown.List, "setStyle:", sourceList);
        Send(shown.List, "setRowSizeStyle:", 0);
        Send(shown.List, "setBackgroundColor:", Send(Class("NSColor"), "clearColor"));
        Send(shown.List, "setAllowsEmptySelection:", false);
        Send(shown.List, "setDataSource:", shown.Listener);
        Send(shown.List, "setDelegate:", shown.Listener);
        var scroller = New(Class("NSScrollView"));
        Send(scroller, "setDrawsBackground:", false);
        Send(scroller, "setHasVerticalScroller:", true);
        Send(scroller, "setAutohidesScrollers:", true);
        Send(scroller, "setAutomaticallyAdjustsContentInsets:", false);
        Send(scroller, "setDocumentView:", shown.List);
        Send(scroller, "setFrame:", new Area(0, top, Width, height - top));
        Send(scroller, "setAutoresizingMask:", withParent);
        Send(side, "addSubview:", scroller);
        Release(scroller);

        var menu = New(Class("NSViewController"));
        Send(menu, "setView:", side);
        var page = New(Class("NSViewController"));
        var nothing = New(Class("NSView"));
        Send(page, "setView:", nothing);
        shown.Split = New(Class("NSSplitViewController"));
        var menuItem = Send(Class("NSSplitViewItem"), "sidebarWithViewController:", menu);
        Send(menuItem, "setMinimumThickness:", Width);
        Send(menuItem, "setMaximumThickness:", Width);
        Send(menuItem, "setCanCollapse:", false);
        Send(shown.Split, "addSplitViewItem:", menuItem);
        Send(shown.Split, "addSplitViewItem:", Send(Class("NSSplitViewItem"), "splitViewItemWithViewController:", page));
        foreach (var made in (nint[])[side, menu, page, nothing])
            Release(made);

        shown.Holder = New(HolderClass);
        Send(shown.Holder, "setFrame:", Bounds(content, "bounds"));
        Send(shown.Holder, "setAutoresizingMask:", withParent);
        var all = Send(shown.Split, "view");
        Send(all, "setFrame:", Bounds(content, "bounds"));
        Send(all, "setAutoresizingMask:", withParent);
        Send(shown.Holder, "addSubview:", all);
        Send(content, "addSubview:", shown.Holder);

        const nint unified = 3, visible = 0, iconOnly = 2;
        shown.Toolbar = Send(Send(Class("NSToolbar"), "alloc"), "initWithIdentifier:", Text("oddsnap.pages"));
        Send(shown.Toolbar, "setDelegate:", shown.Listener);
        Send(shown.Toolbar, "setDisplayMode:", iconOnly);
        Send(shown.Toolbar, "setAllowsUserCustomization:", false);
        Send(shown.Window, "setToolbar:", shown.Toolbar);
        Send(shown.Window, "setToolbarStyle:", unified);
        Send(shown.Window, "setTitleVisibility:", visible);
    }

    private static void Remove(Shown shown)
    {
        Windows.Remove(shown);
        Send(shown.List, "setDelegate:", 0);
        Send(shown.List, "setDataSource:", 0);
        Send(shown.Search, "setDelegate:", 0);
        Send(shown.Toolbar, "setDelegate:", 0);
        foreach (var part in (nint[])[shown.Holder, shown.Split, shown.Search, shown.List, shown.Picture, shown.Name, shown.Version, shown.Toolbar, shown.Go, shown.Listener])
            Release(part);
    }

    private static void Follow(Shown shown, WindowMenu now)
    {
        var before = shown.Now;
        shown.Now = now;
        shown.Following = true;
        try
        {
            if (before?.IsDark != now.IsDark)
                Send(shown.Window, "setAppearance:", Send(Class("NSAppearance"), "appearanceNamed:", Text(now.IsDark ? "NSAppearanceNameDarkAqua" : "NSAppearanceNameAqua")));
            Send(shown.Window, "setTitle:", Text(now.Title));
            Send(shown.Name, "setStringValue:", Text(now.AppName));
            Send(shown.Version, "setStringValue:", Text(now.AppVersion));
            if (!ReferenceEquals(before?.AppPicture, now.AppPicture) && now.AppPicture is { } picture)
                fixed (byte* first = picture)
                {
                    var image = Send(Send(Class("NSImage"), "alloc"), "initWithData:", Send(Class("NSData"), "dataWithBytes:length:", (nint)first, picture.Length));
                    Send(shown.Picture, "setImage:", image);
                    Release(image);
                }

            if (before?.SearchHint != now.SearchHint)
                Send(shown.Search, "setPlaceholderString:", Text(now.SearchHint));
            if (Text(Send(shown.Search, "stringValue")) != now.Search)
                Send(shown.Search, "setStringValue:", Text(now.Search));
            if (before is null || !before.Items.SequenceEqual(now.Items))
            {
                shown.Rows = [.. now.Items.SelectMany((item, i) => item.StartsGroup ? (int[])[-1, i] : [i])];
                Send(shown.List, "reloadData");
            }

            nint row = Array.IndexOf(shown.Rows, now.Chosen);
            if (row >= 0 && Send(shown.List, "selectedRow") != row)
            {
                Send(shown.List, "selectRowIndexes:byExtendingSelection:", Send(Class("NSIndexSet"), "indexSetWithIndex:", row), 0);
                Send(shown.List, "scrollRowToVisible:", row);
            }

            if (before is null)
                Send(shown.Window, "makeFirstResponder:", shown.List);
            ShowGo(shown);
        }
        finally
        {
            shown.Following = false;
        }
    }

    private static void ShowGo(Shown shown)
    {
        if (shown.Go == 0 || shown.Now is not { } now)
            return;
        var both = Items(Send(shown.Go, "subitems")).ToList();
        Send(both[0], "setEnabled:", now.CanGoBack);
        Send(both[1], "setEnabled:", now.CanGoForward);
    }

    /// <summary>The caller has to give it back.</summary>
    private static nint Label(double size, bool bold, string color)
    {
        const nint cutOff = 4;
        var label = New(Class("NSTextField"));
        Send(label, "setEditable:", false);
        Send(label, "setSelectable:", false);
        Send(label, "setBordered:", false);
        Send(label, "setDrawsBackground:", false);
        Send(label, "setLineBreakMode:", cutOff);
        if (IsRightToLeft)
            Send(label, "setAlignment:", MacControls.Right);
        Send(label, "setFont:", GetObject(Class("NSFont"), bold ? "boldSystemFontOfSize:" : "systemFontOfSize:", size));
        Send(label, "setTextColor:", Send(Class("NSColor"), color));
        return label;
    }

    /// <summary>After the click or key is over: what it opens may close the window.</summary>
    private static void Later(nint listener, Action<IWindowMenuOwner> work)
    {
        if (Find(listener) is { Now.Owner: var owner })
            Dispatcher.UIThread.Post(() => work(owner), DispatcherPriority.Input);
    }

    private static Shown? Find(nint listener) => Windows.Find(shown => shown.Listener == listener);
    private static int ItemOf(Shown? shown, nint row) => shown is not null && row >= 0 && row < shown.Rows.Length ? shown.Rows[row] : -1;

    // What macOS asks and tells

    [UnmanagedCallersOnly]
    private static byte Yes(nint self, nint selector) => 1;

    [UnmanagedCallersOnly]
    private static nint FindBelow(nint view, nint selector, PointD place) => (IsRightToLeft ? Bounds(view, "bounds").Width - place.X : place.X) >= Width ? 0 : SendToParent(view, Class("NSView"), "hitTest:", place);

    [UnmanagedCallersOnly]
    private static nint CountRows(nint self, nint selector, nint list) => Find(self)?.Rows.Length ?? 0;

    [UnmanagedCallersOnly]
    private static double GetRowHeight(nint self, nint selector, nint list, nint row) => ItemOf(Find(self), row) < 0 ? GroupSpace : Row;

    [UnmanagedCallersOnly]
    private static byte CanChoose(nint self, nint selector, nint list, nint row) => ItemOf(Find(self), row) < 0 ? (byte)0 : (byte)1;

    [UnmanagedCallersOnly]
    private static nint MakeRow(nint self, nint selector, nint list, nint column, nint row)
    {
        var shown = Find(self);
        int index = ItemOf(shown, row);
        if (index < 0 || shown?.Now is not { } now)
            return 0;
        const nint middle = 2 | 8 | 32, wide = 2, roomBefore = 1;
        const double cellWidth = Width - 2 * Side;
        var item = now.Items[index];
        var cell = New(CellClass);
        Send(cell, "setFrame:", new Area(0, 0, cellWidth, Row));
        var icon = New(Class("NSImageView"));
        Send(icon, "setImage:", Send(Class("NSImage"), "imageWithSystemSymbolName:accessibilityDescription:", Text(MacIcons.NameOf(item.Icon) ?? "circle"), 0));
        // In one shade. Otherwise some of them are filled with a second one.
        if (Class("NSImageSymbolConfiguration") is var shades && Has(shades, "configurationPreferringMonochrome"))
            Send(icon, "setSymbolConfiguration:", Send(shades, "configurationPreferringMonochrome"));
        Send(icon, "setFrame:", Turn(new Area(0, (Row - 20) / 2, 22, 20), cellWidth));
        Send(icon, "setAutoresizingMask:", middle & ~wide | (IsRightToLeft ? roomBefore : 0));
        var text = Label(13, bold: false, "labelColor");
        Send(text, "setStringValue:", Text(item.Text));
        Send(text, "setFrame:", Turn(new Area(28, (Row - 17) / 2, cellWidth - 40, 17), cellWidth));
        Send(text, "setAutoresizingMask:", middle);
        Send(cell, "addSubview:", icon);
        Send(cell, "addSubview:", text);
        Send(cell, "setImageView:", icon);
        Color(cell, 0);
        Send(cell, "setTextField:", text);
        Release(icon);
        Release(text);
        return Send(cell, "autorelease");
    }

    [UnmanagedCallersOnly]
    private static void SetBackgroundStyle(nint cell, nint selector, nint style)
    {
        SendToParent(cell, Class("NSTableCellView"), "setBackgroundStyle:", style);
        Color(cell, style);
    }

    /// <summary>The icon in the color of the text. By itself a list gives it the accent color.</summary>
    private static void Color(nint cell, nint style)
    {
        const nint selected = 1;
        Send(Send(cell, "imageView"), "setContentTintColor:", Send(Class("NSColor"), style == selected ? "alternateSelectedControlTextColor" : "labelColor"));
    }

    [UnmanagedCallersOnly]
    private static void Chose(nint self, nint selector, nint notification)
    {
        if (Find(self) is { Following: false } shown && ItemOf(shown, Send(shown.List, "selectedRow")) is >= 0 and var item && item != shown.Now?.Chosen)
            Later(self, owner => owner.Open(item));
    }

    [UnmanagedCallersOnly]
    private static void Typed(nint self, nint selector, nint notification)
    {
        if (Find(self) is { Following: false } shown && Text(Send(shown.Search, "stringValue")) is { } text)
            Later(self, owner => owner.Search(text));
    }

    [UnmanagedCallersOnly]
    private static byte PressedKey(nint self, nint selector, nint control, nint editor, nint command)
    {
        MenuKey? key = command == Selector("moveDown:") ? MenuKey.Down : command == Selector("moveUp:") ? MenuKey.Up
            : command == Selector("insertNewline:") ? MenuKey.Enter : command == Selector("cancelOperation:") ? MenuKey.Escape : null;
        if (key is not { } pressed || Find(self)?.Now is not { } now)
            return 0;
        try
        {
            return now.Owner.SearchKey(pressed) ? (byte)1 : (byte)0;
        }
        catch (Exception ex)
        {
            Services.AppDiagnostics.LogError("mac.menu", ex);
            return 0;
        }
    }

    [UnmanagedCallersOnly]
    private static nint ListToolbar(nint self, nint selector, nint toolbar) => List(Text("NSToolbarSidebarTrackingSeparatorItemIdentifier"), Text(GoItem));

    [UnmanagedCallersOnly]
    private static nint MakeToolbarItem(nint self, nint selector, nint toolbar, nint name, byte willBeIn)
    {
        if (Text(name) != GoItem || Find(self) is not { } shown)
            return 0;
        if (shown.Go == 0)
        {
            const nint eachAlone = 2;
            var images = List(Symbol("chevron.backward"), Symbol("chevron.forward"));
            shown.Go = Retain(Send(Class("NSToolbarItemGroup"), "groupWithItemIdentifier:images:selectionMode:labels:target:action:", name, images, eachAlone, List(Text(""), Text("")), self, Selector("go:")));
            Send(shown.Go, "setNavigational:", true);
            foreach (var half in Items(Send(shown.Go, "subitems")))
                Send(half, "setAutovalidates:", false);
            Send(shown.Go, "setAutovalidates:", false);
            ShowGo(shown);
        }

        return shown.Go;

        static nint Symbol(string name) => Send(Class("NSImage"), "imageWithSystemSymbolName:accessibilityDescription:", Text(name), 0);
    }

    [UnmanagedCallersOnly]
    private static void Went(nint self, nint selector, nint sender)
    {
        bool back = Send(sender, "selectedIndex") == 0;
        Later(self, owner => owner.Go(back));
    }
}
