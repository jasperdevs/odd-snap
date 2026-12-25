using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using static OddSnap.Platform.Mac.ObjC;

namespace OddSnap.Platform.Mac;

/// <summary>Apple's own icons, SF Symbols. macOS draws them, and they are the same as in every other program of a Mac.</summary>
internal static class MacIcons
{
    private const string Graphics_ = "/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics";

    /// <summary>What Apple calls the icon that is drawn for this one of ours.</summary>
    public static string? NameOf(string icon) => Names.GetValueOrDefault(icon);

    // The characters are those of Windows' icon font, and the names those of FluentIconData.
    private static readonly Dictionary<string, string> Names = new()
    {
        ["\uE1D1"] = "arrow.up.right",
        ["\uE1D9"] = "arrow.up.left.and.arrow.down.right",
        ["\uE700"] = "sidebar.left",
        ["\uE706"] = "sun.max",
        ["\uE70D"] = "chevron.down",
        ["\uE70F"] = "pencil",
        ["\uE710"] = "plus",
        ["\uE711"] = "xmark",
        ["\uE712"] = "ellipsis",
        ["\uE713"] = "gearshape",
        ["\uE714"] = "video",
        ["\uE718"] = "pin",
        ["\uE720"] = "mic",
        ["\uE721"] = "magnifyingglass",
        ["\uE722"] = "camera",
        ["\uE72A"] = "arrow.right",
        ["\uE72E"] = "lock",
        ["\uE734"] = "star",
        ["\uE735"] = "star.fill",
        ["\uE737"] = "macwindow",
        ["\uE738"] = "minus",
        ["\uE73E"] = "checkmark",
        ["\uE73F"] = "arrow.down.right.and.arrow.up.left",
        ["\uE740"] = "arrow.up.left.and.arrow.down.right",
        ["\uE74D"] = "trash",
        ["\uE74E"] = "square.and.arrow.down",
        ["\uE74F"] = "speaker.slash",
        ["\uE765"] = "keyboard",
        ["\uE767"] = "speaker.wave.2",
        ["\uE768"] = "play",
        ["\uE76E"] = "face.smiling",
        ["\uE76F"] = "line.3.horizontal",
        ["\uE777"] = "arrow.counterclockwise",
        ["\uE789"] = "megaphone",
        ["\uE790"] = "paintpalette",
        ["\uE7A8"] = "crop",
        ["\uE7AD"] = "arrow.clockwise",
        ["\uE7BA"] = "exclamationmark.triangle",
        ["\uE7C4"] = "rectangle.stack",
        ["\uE7E8"] = "power",
        ["\uE7F0"] = "captions.bubble",
        ["\uE7F4"] = "display",
        ["\uE80A"] = "tablecells",
        ["\uE81C"] = "clock.arrow.circlepath",
        ["\uE838"] = "folder",
        ["\uE840"] = "pin",
        ["\uE890"] = "eye",
        ["\uE895"] = "arrow.triangle.2.circlepath",
        ["\uE896"] = "arrow.down.to.line",
        ["\uE898"] = "arrow.up.to.line",
        ["\uE8A0"] = "sidebar.right",
        ["\uE8A1"] = "doc.richtext",
        ["\uE8A5"] = "doc",
        ["\uE8A7"] = "arrow.up.right.square",
        ["\uE8AB"] = "arrow.left.arrow.right",
        ["\uE8AC"] = "character.cursor.ibeam",
        ["\uE8B0"] = "cursorarrow",
        ["\uE8B7"] = "folder",
        ["\uE8B9"] = "photo.on.rectangle",
        ["\uE8BB"] = "xmark",
        ["\uE8C1"] = "globe",
        ["\uE8C6"] = "scissors",
        ["\uE8C8"] = "doc.on.doc",
        ["\uE8CB"] = "arrow.up.arrow.down",
        ["\uE8D2"] = "textformat",
        ["\uE8D7"] = "key",
        ["\uE8DB"] = "italic",
        ["\uE8DD"] = "bold",
        ["\uE8F4"] = "folder.badge.plus",
        ["\uE8FD"] = "list.bullet",
        ["\uE90F"] = "wrench.adjustable",
        ["\uE916"] = "timer",
        ["\uE91B"] = "photo",
        ["\uE921"] = "minus",
        ["\uE922"] = "square",
        ["\uE923"] = "square.on.square",
        ["\uE943"] = "curlybraces",
        ["\uE945"] = "bolt",
        ["\uE946"] = "info.circle",
        ["\uE950"] = "cpu",
        ["\uE962"] = "cursorarrow.click",
        ["\uE964"] = "memorychip",
        ["\uE9A6"] = "arrow.up.left.and.arrow.down.right",
        ["\uE9D2"] = "chart.xyaxis.line",
        ["\uE9D5"] = "checklist",
        ["\uE9E9"] = "slider.horizontal.3",
        ["\uE9F9"] = "doc.text.magnifyingglass",
        ["\uEA8F"] = "bell",
        ["\uEB90"] = "xmark.circle.fill",
        ["\uEBE8"] = "ladybug",
        ["\uF2B7"] = "character.bubble",
        ["\uF501"] = "arrow.down.right.and.arrow.up.left",
        ["\uF502"] = "arrow.uturn.forward",
        ["\uF503"] = "arrow.uturn.backward",
        ["\uF504"] = "captions.bubble",
        ["\uF505"] = "trash",
        ["\uF506"] = "eraser",
        ["\uF507"] = "paintbrush",
        ["\uF508"] = "pause.fill",
        ["\uF509"] = "play.fill",
        ["\uF50A"] = "play.fill",
        ["\uF50B"] = "magnifyingglass",
        ["\uF50C"] = "rectangle.split.2x1",
        ["\uF50D"] = "gauge.with.dots.needle.67percent",
        ["\uF50E"] = "arrow.up.left.and.down.right.magnifyingglass",

        ["rect"] = "rectangle.dashed",
        ["center"] = "plus.viewfinder",
        ["pan"] = "hand.raised",
        ["undo"] = "arrow.uturn.backward",
        ["redo"] = "arrow.uturn.forward",
        ["free"] = "lasso",
        ["ocr"] = "text.viewfinder",
        ["sticker"] = "person.and.background.dotted",
        ["picker"] = "eyedropper",
        ["scan"] = "qrcode.viewfinder",
        ["select"] = "cursorarrow",
        ["arrow"] = "arrow.up.right",
        ["curvedArrow"] = "arrow.turn.right.up",
        ["text"] = "textformat",
        ["highlight"] = "highlighter",
        ["blur"] = "drop",
        ["blackout"] = "rectangle.fill",
        ["step"] = "1.circle",
        ["draw"] = "scribble",
        ["line"] = "line.diagonal",
        ["plus"] = "plus",
        ["ruler"] = "ruler",
        ["rectShape"] = "rectangle",
        ["circleShape"] = "circle",
        ["emoji"] = "face.smiling",
        ["eraser"] = "eraser",
        ["cutout"] = "scissors",
        ["spotlight"] = "flashlight.on.fill",
        ["resize"] = "arrow.up.left.and.arrow.down.right",
        ["addImage"] = "photo.badge.plus",
        ["rotateRight"] = "rotate.right",
        ["rotateLeft"] = "rotate.left",
        ["flipHorizontal"] = "arrow.left.and.right.righttriangle.left.righttriangle.right",
        ["flipVertical"] = "arrow.up.and.down.righttriangle.up.righttriangle.down",
        ["backdrop"] = "photo.artframe",
        ["thickness"] = "lineweight",
        ["fill"] = "rectangle.inset.filled",
        ["aiCheck"] = "sparkles",
        ["gear"] = "gearshape",
        ["minimize"] = "minus",
        ["close"] = "xmark",
        ["more"] = "ellipsis",
        ["record"] = "record.circle",
        ["stop"] = "stop.circle",
        ["pause"] = "pause",
        ["play"] = "play",
        ["stopSquare"] = "stop",
        ["folder"] = "folder",
        ["filter"] = "line.3.horizontal.decrease",
        ["gpu"] = "memorychip",
        ["cpu"] = "cpu",
        ["download"] = "arrow.down.to.line",
        ["recent"] = "clock",
        ["pin"] = "pin",
        ["save"] = "square.and.arrow.down",
        ["trash"] = "trash",
        ["copy"] = "doc.on.doc",
        ["eraseButton"] = "eraser",
        ["bringBack"] = "arrow.uturn.backward",
        ["copyPath"] = "link",
        ["smaller"] = "arrow.down.right.and.arrow.up.left",
        ["folderButton"] = "folder",
        ["uploadButton"] = "arrow.up.to.line",
        ["keepOpen"] = "timer",
        ["cut"] = "scissors",
        ["captions"] = "captions.bubble",
        ["pdf"] = "doc.richtext",
        ["print"] = "printer",
        ["edit"] = "pencil",
        ["export"] = "arrow.up.forward.app",
        ["share"] = "square.and.arrow.up",
        ["check"] = "checkmark",
        ["ai_redirect"] = "sparkles",
        ["search"] = "magnifyingglass",
        ["magnifier"] = "plus.magnifyingglass",
        ["warning"] = "exclamationmark.triangle",
        ["scrollCapture"] = "arrow.up.and.down.square",
        ["fullscreen"] = "menubar.dock.rectangle",
        ["activeWindow"] = "macwindow",
        ["lastRegion"] = "rectangle.dashed.badge.record",
    };

    /// <summary>How large and thick an icon is.</summary>
    public static nint Configuration(double textSize, bool medium = false) =>
        GetConfiguration(Class("NSImageSymbolConfiguration", "AppKit"), Selector("configurationWithPointSize:weight:"), textSize, medium ? 0.23 : 0);

    /// <summary>In black, and as large as it belongs to text of this many pixels. Null when this macOS does not have it.</summary>
    public static Bitmap? Draw(string icon, bool filled, float textSize) => !Names.TryGetValue(icon, out var name) ? null : Pool(() =>
    {
        var type = Class("NSImage", "AppKit");
        nint image = filled ? Send(type, "imageWithSystemSymbolName:accessibilityDescription:", Text(name + ".fill"), 0) : 0;
        if (image == 0)
            image = Send(type, "imageWithSystemSymbolName:accessibilityDescription:", Text(name), 0);
        if (image == 0)
            return null;

        var configurations = Class("NSImageSymbolConfiguration");
        var configuration = Configuration(textSize);
        if (Has(configurations, "configurationPreferringMonochrome"))
            configuration = Send(configuration, "configurationByApplyingConfiguration:", Send(configurations, "configurationPreferringMonochrome"));
        image = Send(image, "imageWithSymbolConfiguration:", configuration);
        var size = Place(image, "size");
        var picture = new Bitmap(Math.Max(1, (int)Math.Ceiling(size.X)), Math.Max(1, (int)Math.Ceiling(size.Y)), PixelFormat.Format32bppPArgb);
        var data = picture.LockBits(new Rectangle(0, 0, picture.Width, picture.Height), ImageLockMode.ReadWrite, PixelFormat.Format32bppPArgb);
        try
        {
            const uint premultipliedFirst = 2, littleEndian = 2 << 12;
            var space = CGColorSpaceCreateDeviceRGB();
            var context = CGBitmapContextCreate(data.Scan0, (nuint)picture.Width, (nuint)picture.Height, 8, (nuint)data.Stride, space, premultipliedFirst | littleEndian);
            var contexts = Class("NSGraphicsContext");
            Send(contexts, "saveGraphicsState");
            // Some are drawn the other way round for a dark window, which only the color of the icon should do here.
            var looks = Class("NSAppearance");
            Send(looks, "setCurrentAppearance:", Send(looks, "appearanceNamed:", Text("NSAppearanceNameAqua")));
            Send(contexts, "setCurrentContext:", Send(contexts, "graphicsContextWithCGContext:flipped:", context, 0));
            Send(image, "drawInRect:", new Area((picture.Width - size.X) / 2, (picture.Height - size.Y) / 2, size.X, size.Y));
            Send(contexts, "restoreGraphicsState");
            CGContextRelease(context);
            CGColorSpaceRelease(space);
        }
        finally
        {
            picture.UnlockBits(data);
        }

        return picture;
    });

    [DllImport("/usr/lib/libobjc.A.dylib", EntryPoint = "objc_msgSend")] private static extern nint GetConfiguration(nint target, nint selector, double size, double weight);
    [DllImport(Graphics_)] private static extern nint CGColorSpaceCreateDeviceRGB();
    [DllImport(Graphics_)] private static extern void CGColorSpaceRelease(nint space);
    [DllImport(Graphics_)] private static extern nint CGBitmapContextCreate(nint data, nuint width, nuint height, nuint bits, nuint stride, nint space, uint format);
    [DllImport(Graphics_)] private static extern void CGContextRelease(nint context);
}
