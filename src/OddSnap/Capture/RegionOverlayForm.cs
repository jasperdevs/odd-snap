using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Drawing.Text;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;

namespace OddSnap.Capture;

public sealed partial class RegionOverlayForm : ScreenPixelForm
{
    private Bitmap _screenshot; // replaced by the cut out tool
    private readonly int _bmpW, _bmpH;
    private Rectangle _virtualBounds; // moves with the editor window
    private readonly WindowDetectionMode _windowDetectionMode;
    private readonly CenterSelectionAspectRatio _centerSelectionAspectRatio;

    private CaptureMode _mode = CaptureMode.Rectangle;
    private bool _isSelecting;
    private Point _selectionStart;
    private Point _selectionEnd;
    private Rectangle _selectionRect;
    private bool _hasSelection;
    private bool _hasDragged;
    private readonly List<Point> _freeformPoints = new();

    // Dynamic toolbar built from enabled tools + fixed buttons (color, close)
    private ToolDef[] _visibleTools = ToolDef.AllTools;
    private ToolDef[] _mainBarTools = Array.Empty<ToolDef>();
    private ToolDef[] _flyoutTools = Array.Empty<ToolDef>();
    private List<string>? _toolbarToolOrderIds;
    private List<string>? _toolbarPinnedToolIds;
    private int BtnCount => _mainBarTools.Length + (_flyoutTools.Length > 0 ? 1 : 0) + EndButtonCount; // +more +color +close
    private int EndButtonCount => IsEditor ? 1 : 2; // the editor closes like any window
    private int ColorButtonIndex => BtnCount - EndButtonCount;
    private int _moreButtonIndex = -1; // index of "..." button in _toolbarButtons
    private Rectangle[] _toolbarButtons = Array.Empty<Rectangle>();
    private string[] _toolbarIcons = Array.Empty<string>();
    private string[] _toolbarLabels = Array.Empty<string>();
    private string[] _toolbarToolIds = Array.Empty<string>();
    private CaptureMode?[] _toolbarModes = Array.Empty<CaptureMode?>();
    private string? _activeToolId;
    private readonly Dictionary<string, (uint Modifiers, uint Key)> _toolHotkeysById = new(StringComparer.OrdinalIgnoreCase);
    private readonly Dictionary<(uint Modifiers, uint Key), ToolDef> _annotationHotkeysByChord = new();
    private int _hoveredButton = -1;
    private int _tooltipButton = -1;
    private WindowsToolTip? _toolbarToolTip;

    // More-tools dropdown state
    private bool _flyoutOpen;
    private DateTime _suppressOverlayClickUntilUtc;
    private bool _showToolNumberBadges = true;
    private Rectangle _toolbarRect;
    private Rectangle _toolbarAnchorArea;
    private Rectangle _lastOverlayUiBounds;
    private int _toolbarRenderVersion;
    private float _toolbarAnim;
    private Point _lastCursorPos;
    private Point _prevCursorPos; // crosshair ghosting fix
    private CaptureEscapeKeyHook? _escapeHook;
    private readonly System.Windows.Forms.Timer _animTimer;
    private readonly System.Windows.Forms.Timer _autoDetectTimer;
    private readonly System.Windows.Forms.Timer _selectionMoveTimer;
    private DateTime _showTime;
    private ToolbarForm? _toolbarForm;
    private bool _allowDeactivation;
    private bool _cancelRequested;
    /// <summary>Closing when the button goes down would leave its release, and the menu it opens, to the window below.</summary>
    private bool _cancelOnRightUp;
    /// <summary>What was in use when the capture started, like a game.</summary>
    private WindowBehind? _windowBehind;
    private System.Windows.Forms.Timer? _stayOnTopTimer;
    private Point _pendingAutoDetectPoint = Point.Empty;
    private bool _autoDetectQueued;
    private long _lastAutoDetectFrameMs;
    private bool _firstPaintLogged;
    private long _lastDragPaintLogTicks;
    private bool _crosshairVisible;
    private Point _crosshairPoint = Point.Empty;
    private bool _captureMagnifierVisible;
    private Rectangle _captureMagnifierBounds;
    private Point _pendingSelectionMovePoint = Point.Empty;
    private bool _selectionMoveQueued;
    private long _lastSelectionMoveFrameMs;

    private const long MaxCommittedAnnotationCachePixels = 12_000_000;

    // Color picker state
    private readonly Bitmap _magBitmap;
    private readonly int[] _magPixels;
    private readonly Graphics _magGfx;
    private static Font _hexFont => UiChrome.SharedFont(UiChrome.BodyText, FontStyle.Bold);
    private static Font _rgbFont => UiChrome.SharedFont(UiChrome.SmallText);
    private readonly Font _readoutFont = UiChrome.ChromeFont(UiChrome.SmallText, FontStyle.Bold);
    private readonly SolidBrush _mutedBrush = new(Color.FromArgb(140, 255, 255, 255));
    private readonly Pen _crossPen = new(Color.FromArgb(210, 255, 255, 255), 1f);
    private Point _pickerCursorPos;
    private Point _lastMagnifierSamplePoint = new(-1, -1);
    private Color _pickedColor = Color.Black;
    private string _hexStr = "000000";
    private string _rgbStr = "0, 0, 0";
    private readonly System.Windows.Forms.Timer _pickerTimer;

    private const int Grid = 11, Cell = 10, Mag = Grid * Cell;
    private const int InfoH = 0, PPad = 0;
    private const int PW = Mag, PH = Mag;

    // Typed undo stack: all annotations in creation order
    private readonly List<Annotation> _drawings = new();
    private Bitmap? _committedAnnotationsBitmap;
    private readonly GdiBlitSource _backgroundBlit = new();
    private bool _committedAnnotationsDirty = true;

    // Draw / Blur / Arrow state
    private List<Point>? _currentStroke;
    private bool _preserveStrokePoints;
    private Point _blurStart;
    private bool _isBlurring;
    private Bitmap? _blurPreviewBitmap;
    private Graphics? _blurPreviewGraphics;
    private Size _blurPreviewSize;

    private Point _arrowStart;
    private bool _isArrowDragging;

    // Straight line
    private Point _lineStart;
    private bool _isLineDragging;

    // Ruler tool
    private Point _rulerStart;
    private bool _isRulerDragging;

    // Tracks the union of pixels painted by the most recent PaintAnnotations call,
    // so InvalidateLivePreview can always re-clear the previous frame's live overlay
    // even when a tool's per-frame bounds underestimate the actual paint extent.
    private Rectangle _lastLivePreviewPaintExtent;

    // Curved arrows: freehand path with arrowhead at end
    private List<Point>? _currentCurvedArrow;
    private bool _isCurvedArrowDragging;

    // Highlight rectangles (semi-transparent, yellow default)
    private Point _highlightStart;
    private bool _isHighlighting;
    private static readonly Color DefaultHighlightColor = Color.FromArgb(255, 255, 220, 0);

    // Shape tools
    private Point _shapeStart;
    private bool _isRectShapeDragging;
    private bool _isCircleShapeDragging;

    // Step numbering
    private int _nextStepNumber = 1;

    // Region auto-detect
    private Rectangle _autoDetectRect;
    private bool _autoDetectActive;
    private Rectangle _clickAutoDetectRect;

    // Color picker popup state
    private bool _colorPickerOpen;
    private Rectangle _colorPickerRect;
    private static RegionOverlayForm? _currentOverlay;

    // Select tool state
    private int _selectedAnnotationIndex = -1;
    private bool _isSelectDragging;
    private bool _isSelectResizing;
    private int _selectResizeHandle = -1; // 0=TL,1=TR,2=BL,3=BR
    private Point _selectDragStart;
    private Point _selectDragOffset;
    private Rectangle _selectHandleBounds; // cached bounds for handle hit-testing
    private Annotation? _selectResizeOriginalAnnotation;
    private Annotation? _selectPreviewAnnotation;
    // Index in _drawings to skip when rebuilding the committed bitmap.
    // While a select drag/resize is active, the live preview is the only
    // rendering of that annotation — without skipping, you see a ghost at
    // the original position.
    private int _renderSkipIndex = -1;

    // Smart eraser state
    private Point _eraserStart;
    private Color _eraserColor;
    private bool _isEraserDragging;
    private bool _isTyping;
    private Point _textPos;
    private string _textBuffer = "";
    private float _textFontSize = 24f;
    private bool _textBold = true; // default bold
    private bool _textItalic;
    private bool _textStroke = true; // outline stroke enabled by default
    private bool _textShadow = true; // shadow enabled by default
    private bool _textBackground;
    private float _textStrokeWidth = TextStyleDefaults.StrokeWidth;
    private TextBackgroundStyle _textBackgroundStyle = TextBackgroundStyle.Fill;
    private string _textFontFamily = UiChrome.FallbackFamilyName;
    private TextBox? _textBox; // real textbox for native text editing

    // Inline text formatting toolbar hit rects (computed during paint)
    private RectangleF _textToolbarRect;
    private RectangleF _textBoldBtnRect;
    private RectangleF _textItalicBtnRect;
    private RectangleF _textStrokeBtnRect;
    private RectangleF _textShadowBtnRect;
    private RectangleF _textBackgroundBtnRect;
    private RectangleF _textFontBtnRect;
    private RectangleF _textColorBtnRect;
    private bool _colorPickerForText; // opened from the text toolbar

    /// <summary>When editing an existing image: where the image sits on the canvas.</summary>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public Rectangle EditorBounds { get; private set; }
    private int _hoveredTextBtn = -1; // 0=B, 1=I, 2=S, 3=Sh, 4=Font, -1=none
    private int _textResizeHandle = -1;
    private bool _textResizing;
    private Point _textResizeStart;
    private float _textResizeStartFontSize;
    private bool _textDragging;
    private Point _textDragOffset;
    private Point _lastTextDragLocation = Point.Empty;
    private DateTime _lastTextDragFrameUtc;
    private bool _textSelecting;
    private int _textSelectionAnchor;
    private RectangleF _activeTextRectCache;
    private float _activeTextMeasureWidth;
    private readonly RectangleF[] _activeTextHandleCache = new RectangleF[4];
    private bool _activeTextLayoutDirty = true;
    private bool _snapGuideXVisible;
    private bool _snapGuideYVisible;

    // Font picker popup
    private bool _fontPickerOpen;
    private Rectangle _fontPickerRect;
    private int _fontPickerHovered = -1;
    private int _fontPickerScroll;
    private string _fontSearch = "";
    private string[]? _filteredFonts;
    private TextBox? _fontSearchBox;

    // Font cache for picker rendering (avoid creating Font objects every paint)
    private static readonly Dictionary<string, Font> _fontCache = new();

    // Emoji rendering (Direct2D for color emoji)
    private readonly EmojiRenderer _emojiRenderer = new();

    // Emoji tool state
    private bool _emojiPickerOpen;
    private Rectangle _emojiPickerRect;
    private string _emojiSearch = "";
    private int _emojiHovered = -1;
    private TextBox? _emojiSearchBox;
    private int _emojiScrollOffset;
    private string? _selectedEmoji;
    private bool _isPlacingEmoji;
    private float _emojiPlaceSize = 32f;
    private bool _isPlacingMagnifier;
    private int _emojiWarmupIndex;
    private bool _emojiWarmupPending;
    private const int EmojiPickerColumns = 8;
    private const int EmojiPickerVisibleRows = 4;
    private static int EmojiPickerIconSize => UiChrome.ScaleInt(32);
    private static int EmojiPickerPadding => UiChrome.ScaleInt(8);
    private static int EmojiPickerSearchBarHeight => UiChrome.ScaleInt(32);
    private static float EmojiPickerRenderSize => UiChrome.ScaleFloat(24f);
    private static int EmojiPickerWidth => EmojiPickerColumns * (EmojiPickerIconSize + EmojiPickerPadding) + EmojiPickerPadding + UiChrome.ScaleInt(4);

    // Full emoji palette (searchable by name - includes semantic tags after |)
    private static readonly (string emoji, string name)[] EmojiPalette = {
        // Smileys
        ("\U0001F600", "grinning|happy face"), ("\U0001F603", "smiley|happy"), ("\U0001F604", "smile|happy"),
        ("\U0001F601", "grin|happy teeth"), ("\U0001F605", "sweat smile|nervous"), ("\U0001F602", "joy|laugh crying"),
        ("\U0001F923", "rofl|funny"), ("\U0001F609", "wink|flirt"), ("\U0001F60A", "blush|happy shy"),
        ("\U0001F607", "innocent|angel halo"), ("\U0001F60D", "heart eyes|love"), ("\U0001F929", "star struck|amazed"),
        ("\U0001F618", "kiss|love blow"), ("\U0001F617", "kissing"), ("\U0001F61B", "tongue|silly playful"),
        ("\U0001F92A", "zany|crazy wild"), ("\U0001F60E", "sunglasses|cool"), ("\U0001F913", "nerd|smart glasses"),
        ("\U0001F914", "thinking|hmm wonder"), ("\U0001F928", "raised eyebrow|skeptical doubt"), ("\U0001F610", "neutral|meh"),
        ("\U0001F611", "expressionless|blank"), ("\U0001F636", "no mouth|silent quiet"), ("\U0001F644", "rolling eyes|annoyed"),
        ("\U0001F60F", "smirk|sly"), ("\U0001F62C", "grimacing|awkward cringe"), ("\U0001F925", "lying|pinocchio"),
        ("\U0001F60C", "relieved|calm peaceful"), ("\U0001F614", "pensive|sad thoughtful"), ("\U0001F62A", "sleepy|tired"),
        ("\U0001F924", "drooling"), ("\U0001F634", "sleeping|zzz"), ("\U0001F637", "mask|sick covid"),
        ("\U0001F912", "thermometer|sick fever"), ("\U0001F915", "bandage|hurt injured"), ("\U0001F922", "nauseated|sick gross"),
        ("\U0001F92E", "vomiting|sick gross"), ("\U0001F927", "sneezing|sick cold"), ("\U0001F975", "hot|warm sweating"),
        ("\U0001F976", "cold|freezing"), ("\U0001F974", "woozy|drunk"), ("\U0001F635", "dizzy|confused"),
        ("\U0001F92F", "exploding head|mind blown wow"), ("\U0001F920", "cowboy"), ("\U0001F973", "partying|party celebrate"),
        ("\U0001F978", "disguise|spy hidden"), ("\U0001F62D", "crying|sob sad tears"),
        ("\U0001F622", "cry|tear sad"), ("\U0001F625", "sad|disappointed"), ("\U0001F624", "angry huff|frustrated"),
        ("\U0001F621", "angry|mad"), ("\U0001F620", "rage|furious"), ("\U0001F92C", "swearing|cursing"),
        ("\U0001F608", "devil|evil"), ("\U0001F47F", "imp|evil"), ("\U0001F480", "skull|dead death"),
        ("\U0001F4A9", "poop|shit"), ("\U0001F921", "clown|funny"), ("\U0001F47B", "ghost|spooky"),
        ("\U0001F47D", "alien|space ufo"), ("\U0001F916", "robot|tech"), ("\U0001F63A", "cat smile"),
        // Gestures & People
        ("\U0001F44D", "thumbs up|yes good ok like approve"), ("\U0001F44E", "thumbs down|no bad dislike reject"), ("\U0001F44F", "clap|applause bravo"),
        ("\U0001F64C", "raised hands|hooray celebrate"), ("\U0001F91D", "handshake|deal agree"), ("\U0001F64F", "pray|please thanks hope"),
        ("\U0000270D", "writing hand|note"), ("\U0001F4AA", "muscle|strong power flex"), ("\U0001F449", "point right|this here"),
        ("\U0001F448", "point left"), ("\U0001F446", "point up|look above"), ("\U0001F447", "point down|look below"),
        ("\U0000261D", "index up"), ("\U0000270B", "hand|stop wait high five"), ("\U0001F91A", "back hand"),
        ("\U0001F596", "vulcan|spock"), ("\U0001F918", "rock|metal"), ("\U0001F919", "call me|phone"),
        ("\U0001F90C", "pinched"), ("\U0001F90F", "pinch|small tiny"), ("\U0000270C", "peace|victory"),
        ("\U0001F91E", "crossed fingers|luck hope"), ("\U0001F91F", "love you"), ("\U0001F440", "eyes|look see watch"),
        ("\U0001F441", "eye|see watch"), ("\U0001F9E0", "brain|smart think idea"), ("\U0001F5E3", "speaking head|talk say"),
        // Hearts & Symbols
        ("\U00002764", "heart|love red"), ("\U0001F9E1", "orange heart|love"), ("\U0001F49B", "yellow heart|love"),
        ("\U0001F49A", "green heart|love"), ("\U0001F499", "blue heart|love"), ("\U0001F49C", "purple heart|love"),
        ("\U0001F5A4", "black heart|love dark"), ("\U0001F90D", "white heart|love"), ("\U0001F494", "broken heart|sad"),
        ("\U0001F495", "two hearts|love"), ("\U0001F496", "sparkling heart|love"), ("\U0001F4AF", "100|perfect score"),
        ("\U0001F4A5", "boom|explosion bang"), ("\U0001F4A2", "anger|mad"), ("\U0001F4AB", "dizzy star"),
        ("\U0001F4AC", "speech bubble|talk chat message"), ("\U0001F4AD", "thought bubble|think idea"),
        ("\U00002705", "check|yes done correct complete"), ("\U0000274C", "cross mark|no wrong error delete"), ("\U00002753", "question|help why"),
        ("\U00002757", "exclamation|important alert"), ("\U000026A0", "warning|caution danger"), ("\U0001F6AB", "prohibited|ban forbidden no"),
        ("\U0001F6D1", "stop sign|halt"), ("\U0000267B", "recycle|environment green"), ("\U00002B50", "star|favorite rate"),
        ("\U0001F31F", "glowing star|sparkle shine"), ("\U00002728", "sparkles|magic new clean"), ("\U0001F525", "fire|hot lit trending popular"),
        ("\U0001F4A3", "bomb|explosive"), ("\U0001F4A1", "light bulb|idea tip hint"), ("\U0001F514", "bell|notification alert ring"),
        // Objects & Tools
        ("\U0001F50D", "magnifying glass|search find zoom"), ("\U0001F4CC", "pin|location mark save"), ("\U0001F4CB", "clipboard|copy paste"),
        ("\U0001F4DD", "memo|note write"), ("\U0001F4C1", "folder|file directory"), ("\U0001F4C2", "open folder|file"),
        ("\U0001F4C4", "document|page file"), ("\U0001F4C8", "chart up|graph growth increase"), ("\U0001F4C9", "chart down|graph decline decrease"),
        ("\U0001F4CA", "bar chart|data graph stats"), ("\U0001F4E7", "email|mail message"), ("\U0001F4E2", "loudspeaker|announce"),
        ("\U0001F4E3", "megaphone|announce"), ("\U0001F512", "lock|secure private"), ("\U0001F513", "unlock|open"),
        ("\U0001F511", "key|password access"), ("\U0001F527", "wrench|fix repair"), ("\U00002699", "gear|settings config"),
        ("\U0001F6E0", "tools|fix build"), ("\U0001F5D1", "trash|delete remove"), ("\U0001F4F7", "camera|photo screenshot"),
        ("\U0001F4F8", "camera flash|photo"), ("\U0001F3A5", "movie camera|video film"), ("\U0001F4F1", "phone|mobile"),
        ("\U0001F4BB", "laptop|computer"), ("\U0001F5A5", "desktop|computer monitor"), ("\U00002328", "keyboard|type"),
        ("\U0001F5A8", "printer|print"), ("\U0001F50B", "battery|power energy"), ("\U0001F50C", "plug|electric power"),
        ("\U000023F0", "alarm clock|time wake"), ("\U0000231A", "watch|time"), ("\U0001F4B0", "money bag|rich cash"),
        ("\U0001F4B3", "credit card|payment"), ("\U0001F4E6", "package|box delivery"), ("\U0001F381", "gift|present birthday"),
        ("\U0001F3AF", "target|goal aim bullseye"), ("\U0001F3C6", "trophy|winner champion"), ("\U0001F396", "medal|award"),
        // Nature & Animals
        ("\U0001F436", "dog"), ("\U0001F431", "cat"), ("\U0001F42D", "mouse"),
        ("\U0001F430", "rabbit"), ("\U0001F43B", "bear"), ("\U0001F43C", "panda"),
        ("\U0001F414", "chicken"), ("\U0001F41B", "bug"), ("\U0001F41D", "bee"),
        ("\U0001F40D", "snake"), ("\U0001F422", "turtle"), ("\U0001F419", "octopus"),
        ("\U0001F988", "shark"), ("\U0001F984", "unicorn"), ("\U0001F409", "dragon"),
        ("\U0001F332", "tree"), ("\U0001F333", "tree2"), ("\U0001F335", "cactus"),
        ("\U0001F339", "rose"), ("\U0001F33B", "sunflower"), ("\U0001F340", "four leaf"),
        ("\U0001F30D", "globe"), ("\U0001F30E", "americas"), ("\U0001F30F", "asia"),
        // Food & Drink
        ("\U0001F34E", "apple"), ("\U0001F34F", "green apple"), ("\U0001F353", "strawberry"),
        ("\U0001F352", "cherry"), ("\U0001F349", "watermelon"), ("\U0001F34C", "banana"),
        ("\U0001F355", "pizza"), ("\U0001F354", "burger"), ("\U0001F35F", "fries"),
        ("\U0001F32E", "taco"), ("\U0001F370", "cake"), ("\U0001F36D", "lollipop"),
        ("\U00002615", "coffee"), ("\U0001F37A", "beer"), ("\U0001F377", "wine"),
        // Travel & Transport
        ("\U0001F680", "rocket"), ("\U00002708", "airplane"), ("\U0001F697", "car"),
        ("\U0001F695", "taxi"), ("\U0001F6B2", "bicycle"), ("\U0001F3E0", "house"),
        ("\U0001F3E2", "office"), ("\U0001F3D7", "construction"), ("\U0001F5FC", "tower"),
        // Activities & Celebration
        ("\U0001F389", "party"), ("\U0001F38A", "confetti"), ("\U0001F388", "balloon"),
        ("\U0001F3B5", "music note"), ("\U0001F3B6", "notes"), ("\U0001F3A8", "palette"),
        ("\U0001F3AE", "gaming"), ("\U0001F3B2", "dice"), ("\U0001F504", "arrows"),
        // Flags & misc
        ("\U0001F6A8", "alert"), ("\U0001F4A8", "dash"), ("\U0001F4A4", "zzz sleep"),
        ("\U0001F573", "hole"), ("\U0001F648", "see no evil"), ("\U0001F649", "hear no evil"),
        ("\U0001F64A", "speak no evil"), ("\U0001F4F0", "newspaper"), ("\U0001F5DE", "rolled newspaper"),
    };

    // Shared by everything that is drawn, except for text, which keeps its own
    private Color _toolColor = Color.Red;
    private Color _textColor = Color.Red;
    private static readonly Color[] ToolColors = {
        Color.Red, Color.FromArgb(255, 136, 0), Color.FromArgb(255, 220, 0),
        Color.FromArgb(0, 200, 0), Color.FromArgb(0, 136, 255), Color.White
    };
    private int _toolColorIndex = 0;
    private const int GlobalCenterSnapThreshold = 8;

    // Blank cursor for color picker (we draw our own crosshair)

    // Events
    /// <summary>The window that was clicked to capture it, if the capture is one whole window.</summary>
    internal Rectangle ClickedWindowBounds { get; private set; }

    public event Action<Rectangle>? RegionSelected;
    public event Action<Rectangle>? OcrRegionSelected;
    public event Action<Bitmap>? FreeformSelected;
    public event Action<string>? ColorPicked;
    public event Action<Rectangle>? ScanRegionSelected;
    public event Action<Rectangle>? StickerRegionSelected;
    public event Action<string>? ToolbarActionRequested;
    public event Action? SelectionCancelled;

    public RegionOverlayForm(Bitmap screenshot, Rectangle virtualBounds,
        CaptureMode initialMode = CaptureMode.Rectangle,
        WindowDetectionMode windowDetectionMode = WindowDetectionMode.WindowOnly,
        CenterSelectionAspectRatio centerSelectionAspectRatio = CenterSelectionAspectRatio.Free)
        : this(screenshot, virtualBounds, initialMode, windowDetectionMode, centerSelectionAspectRatio, editorImage: null)
    {
    }

    private RegionOverlayForm(Bitmap screenshot, Rectangle virtualBounds, CaptureMode initialMode,
        WindowDetectionMode windowDetectionMode, CenterSelectionAspectRatio centerSelectionAspectRatio, Bitmap? editorImage)
    {
        _editorImage = editorImage;
        _screenshot = screenshot;
        _virtualBounds = virtualBounds;
        _windowDetectionMode = windowDetectionMode;
        _centerSelectionAspectRatio = centerSelectionAspectRatio;
        _bmpW = _screenshot.Width;
        _bmpH = _screenshot.Height;
        _mode = initialMode;
        _activeToolId = ToolDef.AllTools.FirstOrDefault(t => t.Mode == _mode)?.Id;
        _showTime = DateTime.UtcNow;

        // Magnifier bitmap for color picker
        _magBitmap = new Bitmap(PW, PH, PixelFormat.Format32bppArgb);
        _magPixels = new int[PW * PH];
        _magGfx = Graphics.FromImage(_magBitmap);
        _magGfx.TextRenderingHint = TextRenderingHint.ClearTypeGridFit;

        SetupForm();
        CalcToolbar();

        _animTimer = new System.Windows.Forms.Timer { Interval = UiChrome.FrameIntervalMs };
        _animTimer.Tick += (_, _) =>
        {
            if (UI.Motion.Disabled)
            {
                _toolbarAnim = 1f;
            }
            else
            {
                float elapsed = (float)(DateTime.UtcNow - _showTime).TotalMilliseconds;
                _toolbarAnim = EaseOutCubic(Math.Min(1f, elapsed / 180f));
            }
            UpdateToolbarSurfaceOnly();
            Invalidate(new Rectangle(_toolbarRect.X - 12, _toolbarRect.Y - 48,
                _toolbarRect.Width + 24, _toolbarRect.Height + 160));
            if (_toolbarAnim >= 1f)
            {
                _animTimer.Stop();
            }
        };

        _pickerTimer = new System.Windows.Forms.Timer { Interval = UiChrome.FrameIntervalMs };
        _pickerTimer.Tick += OnPickerTick;
        if (_mode == CaptureMode.ColorPicker) _pickerTimer.Start();

        _autoDetectTimer = new System.Windows.Forms.Timer { Interval = UiChrome.FrameIntervalMs };
        _autoDetectTimer.Tick += (_, _) => FlushPendingAutoDetectRectUpdate();

        _selectionMoveTimer = new System.Windows.Forms.Timer { Interval = UiChrome.FrameIntervalMs };
        _selectionMoveTimer.Tick += (_, _) => FlushPendingSelectionDragMove();

        if (!IsEditor)
            _windowBehind = new WindowBehind();
    }

    /// <summary>
    /// From now on the shortcuts of other tools switch this overlay. Not every overlay is on its way to the screen: the
    /// one that only warms things up took the first shortcut, and nothing happened.
    /// </summary>
    internal void TakeShortcuts() => _currentOverlay = this;

    public static bool TrySwitchCurrentOverlayMode(CaptureMode mode)
    {
        if (!IsOverlaySwitchableMode(mode))
            return false;

        var overlay = _currentOverlay;
        if (overlay is null || overlay.IsDisposed || overlay.Disposing)
            return false;
        try
        {
            if (overlay.InvokeRequired)
                overlay.BeginInvoke(new Action(() => overlay.SwitchModeFromHotkey(mode)));
            else
                overlay.SwitchModeFromHotkey(mode);
            return true;
        }
        catch (InvalidOperationException)
        {
            return false;
        }
    }

    private static float EaseOutCubic(float t)
        => 1f - (float)Math.Pow(1f - Math.Clamp(t, 0f, 1f), 3f);

    private void SetupForm()
    {
        FormBorderStyle = FormBorderStyle.None;
        ShowInTaskbar = false;
        TopMost = true;
        StartPosition = FormStartPosition.Manual;
        Text = string.Empty;
        Bounds = new Rectangle(_virtualBounds.X, _virtualBounds.Y,
            _virtualBounds.Width, _virtualBounds.Height);
        MinimumSize = Size.Empty;
        MinimizeBox = false;
        MaximizeBox = false;
        Cursor = Cursors.Cross;
        BackColor = Color.Black;
        SetStyle(ControlStyles.AllPaintingInWmPaint |
                 ControlStyles.UserPaint |
                 ControlStyles.OptimizedDoubleBuffer |
                 ControlStyles.Opaque, true);
        KeyPreview = true;
        if (IsEditor)
            SetupEditorWindow();
    }

    private static int GroupGap => UiChrome.ScaledToolbarGroupGap; // spacing between tool groups (includes separator line)

    // Separator indices (computed dynamically based on visible tools)
    private int[] _sepAfter = Array.Empty<int>();

    private void CalcToolbar()
    {
        Point? cursorScreenPoint = null;
        try
        {
            var cursorPos = System.Windows.Forms.Cursor.Position;
            if (_virtualBounds.Contains(cursorPos))
                cursorScreenPoint = cursorPos;
        }
        catch { }

        Rectangle[] screenWorkingAreas = GetScreenWorkingAreas();
        _toolbarAnchorArea = ToolbarLayout.ResolveToolbarAnchorArea(
            _virtualBounds,
            cursorScreenPoint,
            _toolbarAnchorArea,
            screenWorkingAreas);
        Rectangle screenBounds = _toolbarAnchorArea.IsEmpty ? _virtualBounds : _toolbarAnchorArea;

        // Screens can be set to different sizes. The toolbar is as large as the one it is on wants it.
        UiChrome.UseScreenAt(new Point(screenBounds.X + screenBounds.Width / 2, screenBounds.Y + screenBounds.Height / 2));
        int pad = UiChrome.ScaledToolbarInnerPadding;
        int buttonSize = UiChrome.ScaledToolbarButtonSize;
        int buttonSpacing = UiChrome.ScaledToolbarButtonSpacing;
        int toolbarHeight = UiChrome.ScaledToolbarHeight;

        BuildToolbarToolSplit(screenBounds, buttonSize, buttonSpacing, pad);
        bool hasMore = _flyoutTools.Length > 0;
        _sepAfter = GetToolbarSeparatorIndices(_mainBarTools, hasMore);

        int primarySpan = GetToolbarPrimarySpan(BtnCount, _sepAfter.Length, buttonSize, buttonSpacing, pad);
        int w = IsVerticalDock ? toolbarHeight : primarySpan;
        int h = IsVerticalDock ? primarySpan : toolbarHeight;

        _toolbarButtons = new Rectangle[BtnCount];
        _toolbarIcons = new string[BtnCount];
        _toolbarLabels = new string[BtnCount];
        _toolbarToolIds = new string[BtnCount];
        _toolbarModes = new CaptureMode?[BtnCount];

        for (int i = 0; i < _mainBarTools.Length; i++)
        {
            _toolbarIcons[i] = GetToolbarIconId(_mainBarTools[i].Id);
            _toolbarLabels[i] = LocalizationService.Translate(IsEditor && _mainBarTools[i].Id == "rect" ? "Crop" : _mainBarTools[i].Label);
            _toolbarToolIds[i] = _mainBarTools[i].Id;
            _toolbarModes[i] = _mainBarTools[i].Mode;
        }
        int idx = _mainBarTools.Length;
        if (hasMore)
        {
            _moreButtonIndex = idx;
            _toolbarIcons[idx] = "more";
            _toolbarLabels[idx] = LocalizationService.Translate("More tools");
            _toolbarToolIds[idx] = "more";
            _toolbarModes[idx] = null;
            idx++;
        }
        else
        {
            _moreButtonIndex = -1;
        }
        _toolbarIcons[idx] = "color";
        _toolbarLabels[idx] = LocalizationService.Translate("Color");
        _toolbarToolIds[idx] = "color";
        _toolbarModes[idx] = null;
        if (!IsEditor)
        {
            idx++;
            _toolbarIcons[idx] = "close";
            _toolbarLabels[idx] = LocalizationService.Translate("Close (Esc)");
            _toolbarToolIds[idx] = "close";
            _toolbarModes[idx] = null;
        }

        _toolbarRect = ToolbarLayout.GetToolbarRect(
            _virtualBounds,
            screenBounds,
            w,
            h,
            CaptureDockSide,
            UiChrome.ScaledToolbarTopMargin);
        int cx = _toolbarRect.X + pad;
        int cy = _toolbarRect.Y + pad;
        for (int i = 0; i < BtnCount; i++)
        {
            _toolbarButtons[i] = IsVerticalDock
                ? new Rectangle(
                    _toolbarRect.X + (toolbarHeight - buttonSize) / 2,
                    cy,
                    buttonSize,
                    buttonSize)
                : new Rectangle(
                    cx,
                    _toolbarRect.Y + (toolbarHeight - buttonSize) / 2,
                    buttonSize,
                    buttonSize);

            if (IsVerticalDock)
            {
                cy += buttonSize + buttonSpacing;
                if (Array.IndexOf(_sepAfter, i) >= 0) cy += GroupGap;
            }
            else
            {
                cx += buttonSize + buttonSpacing;
                if (Array.IndexOf(_sepAfter, i) >= 0) cx += GroupGap;
            }
        }
    }

    private void BuildToolbarToolSplit(Rectangle screenBounds, int buttonSize, int buttonSpacing, int pad)
    {
        var availableTools = GetOrderedAvailableToolbarItems();
        var pinnedIds = GetPinnedToolbarIds();
        pinnedIds.Add("select");
        var mainBarTools = availableTools.Where(t => pinnedIds.Contains(t.Id)).ToList();
        var flyoutTools = availableTools.Where(t => !pinnedIds.Contains(t.Id)).ToList();

        int availablePrimarySpan = Math.Max(1, (IsVerticalDock ? screenBounds.Height : screenBounds.Width) - UiChrome.ScaleInt(16));
        while (mainBarTools.Count > 1)
        {
            bool hasMore = flyoutTools.Count > 0;
            int buttonCount = mainBarTools.Count + (hasMore ? 1 : 0) + EndButtonCount;
            var separators = GetToolbarSeparatorIndices(mainBarTools, hasMore);
            int span = GetToolbarPrimarySpan(buttonCount, separators.Length, buttonSize, buttonSpacing, pad);
            if (span <= availablePrimarySpan)
                break;

            var movedTool = mainBarTools[^1];
            mainBarTools.RemoveAt(mainBarTools.Count - 1);
            flyoutTools.Insert(0, movedTool);
        }

        _mainBarTools = mainBarTools.ToArray();
        _flyoutTools = flyoutTools.ToArray();
    }

    private ToolDef[] GetOrderedAvailableToolbarItems()
    {
        if (IsEditor)
            return ToolDef.AllTools.Where(tool => tool.Group == 1 && _visibleTools.Contains(tool)).Append(ToolDef.AllTools.First(tool => tool.Id == "rect")).OrderBy(tool => tool.Id switch { "select" => 0, "rect" => 1, _ => 2 }).ToArray();

        var enabled = new HashSet<string>(_visibleTools.Select(t => t.Id), StringComparer.OrdinalIgnoreCase);
        var known = ToolDef.AllToolbarItems().ToDictionary(t => t.Id, StringComparer.OrdinalIgnoreCase);
        var order = _toolbarToolOrderIds is { Count: > 0 }
            ? _toolbarToolOrderIds
            : ToolDef.DefaultToolbarOrderIds();

        var result = new List<ToolDef>();
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        foreach (var id in order)
        {
            if (!known.TryGetValue(id, out var tool) || !seen.Add(tool.Id))
                continue;

            if (tool.Mode is null || enabled.Contains(tool.Id))
                result.Add(tool);
        }

        foreach (var tool in ToolDef.AllToolbarItems())
        {
            if (!seen.Add(tool.Id))
                continue;

            if (tool.Mode is null || enabled.Contains(tool.Id))
                result.Add(tool);
        }

        // Select comes first, wherever it was put: it is how everything that is already drawn gets changed.
        return result.OrderBy(tool => tool.Id == "select" ? 0 : 1).ToArray();
    }

    private HashSet<string> GetPinnedToolbarIds() =>
        new(
            IsEditor ? ToolDef.DefaultToolbarOrderIds() : _toolbarPinnedToolIds ?? ToolDef.DefaultPinnedToolbarIds(),
            StringComparer.OrdinalIgnoreCase);

    private static string GetToolbarIconId(string toolId) => toolId switch
    {
        "_fullscreen" => "fullscreen",
        "_activeWindow" => "activeWindow",
        "_scrollCapture" => "scrollCapture",
        "_record" => "record",
        _ => toolId
    };

    private int[] GetToolbarSeparatorIndices(IReadOnlyList<ToolDef> mainBarTools, bool hasMore)
    {
        var gaps = new List<int>();
        for (int i = 0; i < mainBarTools.Count - 1; i++)
        {
            // While capturing there are only a few drawing tools, which are fine as one group.
            if (mainBarTools[i].Section != mainBarTools[i + 1].Section && (IsEditor || mainBarTools[i].Group != 1 || mainBarTools[i + 1].Group != 1))
                gaps.Add(i);
        }

        if (mainBarTools.Count > 0)
            gaps.Add(mainBarTools.Count - 1 + (hasMore ? 1 : 0));

        return gaps.ToArray();
    }

    private static int GetToolbarPrimarySpan(int buttonCount, int separatorCount, int buttonSize, int buttonSpacing, int pad)
    {
        if (buttonCount <= 0)
            return 0;

        return buttonSize * buttonCount
             + buttonSpacing * Math.Max(0, buttonCount - 1)
             + pad * 2
             + separatorCount * GroupGap;
    }

    private static Rectangle NormRect(Point a, Point b) =>
        new(Math.Min(a.X, b.X), Math.Min(a.Y, b.Y), Math.Abs(b.X - a.X), Math.Abs(b.Y - a.Y));

    private static GraphicsPath RRect(RectangleF r, float rad)
    {
        var p = new GraphicsPath();
        float d = rad * 2;
        p.AddArc(r.X, r.Y, d, d, 180, 90);
        p.AddArc(r.Right - d, r.Y, d, d, 270, 90);
        p.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
        p.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
        p.CloseFigure();
        return p;
    }
}
