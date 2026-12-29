using Bitmap = System.Drawing.Bitmap;
using System.IO;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Threading;
using OddSnap.Capture;
using OddSnap.Helpers;
using OddSnap.Native;
using OddSnap.Services;
using Color = System.Windows.Media.Color;

namespace OddSnap.UI;

public partial class ToastWindow : Window
{
    private static double RootCornerRadius => Look.SurfaceRadius;
    private const long MaxSynchronousDragPngPixels = 4_000_000;
    private const int ToastGoogleLensUploadTimeoutSeconds = 25;
    private const int CopyFeedbackDurationMs = 1400;
    private readonly DispatcherTimer _timer;
    /// <summary>Since the timer started, so that pointing at the preview only pauses it.</summary>
    private readonly System.Diagnostics.Stopwatch _visibleClock = new();
    private double _secondsLeft = 0.1;
    private ToastSpec _spec;
    private const double ShortDismissTravel = 40;
    private bool _isDismissing;
    private bool _isHovered;
    private bool _isFading;
    private bool _isSavingPreview;
    private bool _isOpeningAiRedirect;
    private bool _isDeletingSavedFile;
    private bool _isRunningOfficeAction;
    private bool _restoreAutoDismissAfterOfficeAction;
    private double _officeActionRemainingAutoDismissSeconds = 0.1;
    private int _toastStateVersion;
    private bool _closeAfterOpacityAnimation;
    private int _dismissAnimationToken;
    private DispatcherTimer? _dismissCloseTimer;
    private bool _resumeDismissOnMouseLeave;
    private bool _entryStarted;
    private EventHandler? _entryRenderingHandler;
    private bool _isClosed;
    /// <summary>The monitor it is on, in screen pixels.</summary>
    private System.Drawing.Rectangle _placementMonitor;
    private Rect PlacementArea => WindowPlacement.ToUnitsOf(this, _placementMonitor);
    private OddSnap.Models.ToastPosition _placementPosition;
    private double _stackOffset;

    private static ToastWindow? _current;
    private static readonly List<ToastWindow> _retainedPinnedToasts = [];
    private static bool _isReflowingStack;
    private static OddSnap.Models.ToastPosition _position = OddSnap.Models.ToastPosition.Right;
    private static double _durationSeconds = Models.AppSettings.DefaultToastDurationSeconds;
    private double ToastDuration => _spec.Action is null ? _durationSeconds : Math.Max(10, _durationSeconds);
    private static bool _fadeOutEnabled;
    private static double _fadeOutSeconds = 1.0;
    private static bool _closePreviewAfterCopy;
    private static Models.AppSettings.ToastButtonLayoutSettings _buttonLayout = new();

    private bool _isPinned;
    private string? _savedFilePath;
    private Bitmap? _previewBitmap;
    private Task<string>? _dragTempFileTask;
    private string? _dragTempFilePath;
    private bool _dragTempFileWasDropped;

    /// <summary>Starts the drag and opens sharing. Tests put their own here.</summary>
    internal static Func<DependencyObject, object, System.Windows.DragDropEffects> StartDrag { get; set; } = StartDragWithSystem;
    internal static Action<string, System.Drawing.Rectangle> ShareFile { get; set; } = ShareService.Show;

    private static System.Windows.DragDropEffects StartDragWithSystem(DependencyObject source, object data)
        => System.Windows.DragDrop.DoDragDrop(source, data, System.Windows.DragDropEffects.Copy);

    private bool _isDragging;
    private System.Windows.Point _mouseDownPos;
    private System.Windows.Media.Brush? _dragBorderBrush;
    private Thickness _dragBorderThickness;
    private System.Windows.Controls.ContextMenu? _officeMenu;
    private readonly DispatcherTimer _officeMenuDismissTimer;
    private readonly DispatcherTimer _copyFeedbackTimer;
    private bool _officeMenuMouseWasDown;

    private const int PreviewMaxWidth = 332;
    private const int PreviewMaxHeight = 220;
    private const int PreviewMinWidth = 140;
    private const int PreviewMinHeight = 56;
    private const int PreviewButtonSafeWidth = 152;
    private const int PreviewButtonSafeHeight = 100;
    private const double PreviewMaxUpscale = 2.0;

    internal static (int Width, int Height, bool Framed) ComputeImageOnlyPreviewLayout(int sourceWidth, int sourceHeight, int buttonWidth = PreviewButtonSafeWidth)
    {
        int safeWidth = Math.Max(1, sourceWidth);
        int safeHeight = Math.Max(1, sourceHeight);
        double aspect = safeWidth / (double)safeHeight;

        double width = PreviewMaxWidth;
        double height = width / aspect;
        if (height > PreviewMaxHeight)
        {
            height = PreviewMaxHeight;
            width = height * aspect;
        }

        if (width > safeWidth * PreviewMaxUpscale)
        {
            width = safeWidth * PreviewMaxUpscale;
            height = width / aspect;
        }

        if (width < PreviewMinWidth && PreviewMinWidth / aspect <= PreviewMaxHeight)
        {
            width = PreviewMinWidth;
            height = width / aspect;
        }

        if (height < PreviewMinHeight && PreviewMinHeight * aspect <= PreviewMaxWidth)
        {
            height = PreviewMinHeight;
            width = height * aspect;
        }

        width = Math.Clamp(width, 1, PreviewMaxWidth);
        height = Math.Clamp(height, 1, PreviewMaxHeight);

        bool framed = false;
        if (width < buttonWidth)
        {
            width = buttonWidth;
            framed = true;
        }

        if (height < PreviewButtonSafeHeight)
        {
            height = PreviewButtonSafeHeight;
            framed = true;
        }

        return ((int)Math.Round(width), (int)Math.Round(height), framed);
    }

    private ToastWindow(ToastSpec spec)
    {
        _spec = spec;
        _placementPosition = _position;
        InitializeComponent();
        OuterShell.CornerRadius = Root.CornerRadius = new CornerRadius(RootCornerRadius);
        OddSnapWindowChrome.ApplyRoundedCorners(this);
        Opacity = 1;
        Theme.Refresh();
        LoadOverlayIcons();
        UiScale.ApplyToWindow(this, OuterShell, scaleWindowBounds: false);

        _timer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(_durationSeconds) };
        _timer.Tick += (_, _) =>
        {
            _timer.Stop();
            if (ToastPinPolicy.CanAutoDismiss(_isPinned, _isHovered))
                DismissAnimated();
        };
        _officeMenuDismissTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(30) };
        _officeMenuDismissTimer.Tick += OfficeMenuDismissTimer_Tick;
        _copyFeedbackTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(CopyFeedbackDurationMs) };
        _copyFeedbackTimer.Tick += (_, _) =>
        {
            _copyFeedbackTimer.Stop();
            ResetCopyFeedback();
        };

        ConfigureShell();
        ApplySpec(spec);

        MouseEnter += (_, _) =>
        {
            _isHovered = true;
            CancelDismissForHover();
            PauseToastAutoDismiss();
            if (_spec.ShowOverlayButtons)
                AnimateOverlayButtons(1, _isPinned ? 1 : 1);
        };
        MouseLeave += (_, _) =>
        {
            _isHovered = false;
            if (_spec.ShowOverlayButtons)
                AnimateOverlayButtons(0, _isPinned ? 0.7 : 0);
            if (_isPinned)
            {
                _timer.Stop();
                return;
            }
            if (_resumeDismissOnMouseLeave)
            {
                _resumeDismissOnMouseLeave = false;
                DismissAnimated();
                return;
            }
            RestartVisibleTimer(_secondsLeft);
        };
        MouseLeftButtonDown += OnMouseLeftButtonDown;
        MouseMove += OnMouseMove;
        MouseLeftButtonUp += OnMouseLeftButtonUp;
        Cursor = System.Windows.Input.Cursors.Hand;
        SourceInitialized += (_, _) => PopupWindowHelper.ApplyNoActivateChrome(this);
        SizeChanged += (_, _) => UpdateRootClip();
        // Not inside of the event: the window gets its new size after it.
        DpiChanged += (_, _) => TryPostToToastDispatcher(() => ApplyStackPlacement(_stackOffset), DispatcherPriority.Loaded, "toast.scaling-post");
        Loaded += OnLoaded;
    }

    private bool TryPostToToastDispatcher(
        Action action,
        DispatcherPriority priority = DispatcherPriority.Normal,
        string diagnosticKey = "toast.dispatcher-post")
    {
        if (_isClosed || Dispatcher.HasShutdownStarted || Dispatcher.HasShutdownFinished)
            return false;

        try
        {
            _ = Dispatcher.BeginInvoke(action, priority);
            return true;
        }
        catch (InvalidOperationException ex)
        {
            AppDiagnostics.LogWarning(diagnosticKey, ex.Message, ex);
            return false;
        }
    }

    private const string ToastSurfaceBrush = Look.PanelBrush;

    private void ConfigureShell()
    {
        ApplyStrokeFreeShell();
        OuterShell.Effect = null;
        Root.SetResourceReference(System.Windows.Controls.Border.BackgroundProperty, ToastSurfaceBrush);
        Root.SetResourceReference(System.Windows.Controls.Border.BorderBrushProperty, "SurfaceStrokeColorFlyoutBrush");
        Root.BorderThickness = Look.Outline;
        TitleText.SetResourceReference(System.Windows.Controls.TextBlock.ForegroundProperty, "TextFillColorPrimaryBrush");
        BodyText.SetResourceReference(System.Windows.Controls.TextBlock.ForegroundProperty, "TextFillColorSecondaryBrush");
        ImageFrame.BorderBrush = System.Windows.Media.Brushes.Transparent;
        ImageFrame.BorderThickness = new Thickness(0);
        InlinePreviewHost.SetResourceReference(System.Windows.Controls.Border.BackgroundProperty, "SubtleFillColorSecondaryBrush");
        InlinePreviewHost.BorderBrush = System.Windows.Media.Brushes.Transparent;
        InlinePreviewHost.BorderThickness = new Thickness(0);
    }

    /// <summary>Errors and warnings keep the normal surface and add the Windows status icon and color.</summary>
    private void ApplySeverity(ToastSpec spec)
    {
        bool hasSeverity = spec.IsWarning || spec.IsError;
        var brush = spec.IsWarning ? "SystemFillColorCautionBrush"
            : spec.IsError ? "SystemFillColorCriticalBrush"
            : "TextFillColorPrimaryBrush";
        SeverityIcon.Visibility = hasSeverity ? Visibility.Visible : Visibility.Collapsed;
        SeverityIcon.Text = spec.IsWarning ? "\uE7BA" : "\uEB90";
        SeverityIcon.SetResourceReference(System.Windows.Controls.TextBlock.ForegroundProperty, brush);
    }

    internal bool TryUpdateInPlace(ToastSpec spec)
    {
        if (_isPinned || !IsLoaded || _isDragging)
            return false;

        if (!CanUpdateInPlace(_spec, spec))
            return false;

        CancelActiveToastState();
        BeginAtomicToastContentSwap();
        _spec = spec;
        ApplySpec(spec);
        Root.Opacity = 1;
        OuterShell.Opacity = 1;
        SlideTransform.X = 0;
        SlideTransform.Y = 0;
        DragScale.ScaleX = 1;
        DragScale.ScaleY = 1;
        UpdateLayout();
        UpdateRootClip();
        ApplyPlacement(animateEntry: true, subtleEntry: true);

        _isHovered = IsMouseOver;
        if (_spec.ShowOverlayButtons && _isHovered)
            AnimateOverlayButtons(1, _isPinned ? 1 : 1);

        if (!_isPinned && !_isHovered)
            RestartVisibleTimer(ToastDuration);

        return true;
    }

    private static bool CanUpdateInPlace(ToastSpec current, ToastSpec next)
    {
        return IsTextOnlyToast(current)
            && IsTextOnlyToast(next)
            && current.IsError == next.IsError
            && current.IsWarning == next.IsWarning
            && current.TransparentShell == next.TransparentShell
            && current.ShowOverlayButtons == next.ShowOverlayButtons;
    }

    private static bool IsTextOnlyToast(ToastSpec spec)
        => spec.PreviewBitmap is null
            && spec.InlinePreviewBitmap is null
            && !spec.SwatchColor.HasValue;

    private void BeginAtomicToastContentSwap()
    {
        BeginAnimation(OpacityProperty, null);
        Opacity = 1;
        Root.Opacity = 1;
        OuterShell.Opacity = 1;
        ImageArea.BeginAnimation(UIElement.OpacityProperty, null);
        ImageArea.Opacity = 1;
        ImageFrame.BeginAnimation(UIElement.OpacityProperty, null);
        ImageFrame.Opacity = 1;
    }

    private void ApplySpec(ToastSpec spec)
    {
        _isPinned = false;
        ConfigureShell();
        ApplyToastOverlayButtonVisual(PinBtn, PinIcon, "keepOpen", active: false);

        _savedFilePath = spec.FilePath;

        TitleText.Text = LocalizationService.Translate(spec.Title);
        BodyText.Text = LocalizationService.Translate(spec.Body);
        LocalizationService.SetReadingDirection(TextContentPanel, TitleText, BodyText);
        TitleText.Visibility = string.IsNullOrWhiteSpace(spec.Title) ? Visibility.Collapsed : Visibility.Visible;
        BodyText.Visibility = string.IsNullOrWhiteSpace(spec.Body) ? Visibility.Collapsed : Visibility.Visible;
        TextContentPanel.Visibility = (TitleText.Visibility == Visibility.Collapsed && BodyText.Visibility == Visibility.Collapsed)
            ? Visibility.Collapsed
            : Visibility.Visible;
        RefreshToastContentAccessibility(spec);

        if (spec.SwatchColor.HasValue)
        {
            ColorSwatch.Background = Theme.Brush(spec.SwatchColor.Value);
            ColorSwatch.Visibility = Visibility.Visible;
        }
        else
        {
            ColorSwatch.Visibility = Visibility.Collapsed;
        }

        if (spec.InlinePreviewBitmap is not null)
        {
            _previewBitmap = spec.InlinePreviewBitmap;
            InlinePreviewHost.Visibility = Visibility.Visible;
            ConfigureInlinePreviewLayout(spec.InlinePreviewBitmap);
            InlinePreviewImage.Source = ToPreviewSource(spec.InlinePreviewBitmap, Stretch.Uniform);
        }
        else
        {
            InlinePreviewHost.Visibility = Visibility.Collapsed;
            InlinePreviewImage.Source = null;
        }

        if (spec.PreviewBitmap is not null)
        {
            _previewBitmap = spec.PreviewBitmap;
            ImageArea.Visibility = Visibility.Visible;
            PreparePreviewFrameForUnifiedEntry();
            ConfigureImagePreview(spec);
        }
        else
        {
            ImageArea.Visibility = Visibility.Collapsed;
            ImageFrame.BeginAnimation(UIElement.OpacityProperty, null);
            ImageFrame.Opacity = 1;
            PreviewImage.Source = null;
            CloseBtn.Visibility = Visibility.Collapsed;
            PinBtn.Visibility = Visibility.Collapsed;
            SaveBtn.Visibility = Visibility.Collapsed;
            CopyBtn.Visibility = Visibility.Collapsed;
        }

        if (spec.TransparentShell)
        {
            OuterShell.Background = System.Windows.Media.Brushes.Transparent;
        }

        QueueToastDragTempWarmup();

        ToastActionButton.Content = LocalizationService.Translate(spec.ClickActionLabel ?? "");
        ToastActionButton.Visibility = spec.Action is null ? Visibility.Collapsed : Visibility.Visible;
        ApplySeverity(spec);
        if (spec.IsWarning || spec.IsError)
            ApplyStrokeFreeShell();
        else if (spec.PreviewBitmap is not null)
        {
            ApplyStrokeFreeShell();
        }

        RefreshInteractiveTooltip(spec);

        if (spec.AutoPin)
            ApplyPinnedState(true);

        HookOverlayButtons();
        RefreshOverlayButtonLayout();
    }

    private void ConfigureImagePreview(ToastSpec spec)
    {
        var preview = spec.PreviewBitmap!;
        bool imageOnly = TitleText.Visibility == Visibility.Collapsed &&
                         BodyText.Visibility == Visibility.Collapsed &&
                         TextContentPanel.Visibility == Visibility.Collapsed;
        bool fallbackFramed = false;

        double aspect = preview.Height <= 0 ? 1d : preview.Width / (double)preview.Height;

        int toastW;
        int toastH;
        var previewStretch = spec.PreviewStretch;
        if (imageOnly)
        {
            var imageOnlyLayout = ComputeImageOnlyPreviewLayout(preview.Width, preview.Height,
                Math.Max(PreviewButtonSafeWidth, Helpers.ToastButtonLayout.GetRowWidth(_buttonLayout)));
            fallbackFramed = imageOnlyLayout.Framed;
            toastW = imageOnlyLayout.Width;
            toastH = imageOnlyLayout.Height;

            Root.MinWidth = toastW;
            Root.MaxWidth = toastW;
            ImageArea.Width = toastW;
            ImageArea.Height = toastH;
            ImageArea.MaxHeight = toastH;
            Root.SetResourceReference(System.Windows.Controls.Border.BackgroundProperty, ToastSurfaceBrush);
            ImageFrame.SetResourceReference(System.Windows.Controls.Border.BackgroundProperty, ToastSurfaceBrush);
            ImageFrame.CornerRadius = new CornerRadius(RootCornerRadius);
            ImageFrame.BorderThickness = new Thickness(0);
        }
        else
        {
            toastW = spec.MaxWidthOverride ?? (int)Math.Clamp(180 * aspect, 200, 340);
            toastH = spec.PreviewMaxHeight is double maxH
                ? (int)maxH
                : (int)Math.Clamp(toastW / Math.Max(0.35, aspect), 80, 200);
            Root.MaxWidth = toastW;
            Root.MinWidth = spec.MinWidthOverride ?? Math.Min(200, toastW);
            ImageArea.Width = double.NaN;
            ImageArea.Height = double.NaN;
            ImageArea.MaxHeight = toastH;
            Root.SetResourceReference(System.Windows.Controls.Border.BackgroundProperty, ToastSurfaceBrush);
            ImageFrame.SetResourceReference(System.Windows.Controls.Border.BackgroundProperty, ToastSurfaceBrush);
            ImageFrame.CornerRadius = new CornerRadius(RootCornerRadius, RootCornerRadius, 0, 0);
            ImageFrame.BorderThickness = new Thickness(0);
        }

        PreviewImage.Stretch = previewStretch;
        PreviewImage.Margin = imageOnly
            ? (fallbackFramed ? new Thickness(0) : new Thickness(-1))
            : spec.PreviewMargin;
        PreviewImage.HorizontalAlignment = System.Windows.HorizontalAlignment.Stretch;
        PreviewImage.VerticalAlignment = System.Windows.VerticalAlignment.Stretch;
        PreviewImage.Source = ToPreviewSource(preview, previewStretch);

        RefreshOverlayButtonLayout();
    }

    private void PreparePreviewFrameForUnifiedEntry()
    {
        ImageArea.BeginAnimation(UIElement.OpacityProperty, null);
        ImageArea.Opacity = 1;
        ImageFrame.BeginAnimation(UIElement.OpacityProperty, null);
        ImageFrame.Opacity = 1;
    }

    private void RevealPreviewFrame(bool animateEntry)
    {
        ImageArea.BeginAnimation(UIElement.OpacityProperty, null);
        ImageArea.Opacity = 1;
        ImageFrame.BeginAnimation(UIElement.OpacityProperty, null);
        ImageFrame.Opacity = 1;
    }

    private void ApplyStrokeFreeShell()
    {
        OuterShell.BorderBrush = System.Windows.Media.Brushes.Transparent;
        OuterShell.BorderThickness = new Thickness(0);
    }

    private void ConfigureInlinePreviewLayout(Bitmap preview)
    {
        var aspect = preview.Height <= 0 ? 1d : preview.Width / (double)preview.Height;
        if (aspect >= 1.8)
        {
            var width = Math.Clamp(preview.Width / 3d, 72d, 112d);
            InlinePreviewHost.Width = width;
            InlinePreviewHost.Height = 40;
            InlinePreviewImage.Margin = new Thickness(8, 8, 8, 8);
        }
        else
        {
            InlinePreviewHost.Width = 44;
            InlinePreviewHost.Height = 44;
            InlinePreviewImage.Margin = new Thickness(4);
        }
    }

    private (System.Windows.Controls.Border Button, System.Windows.Controls.Image Icon, Helpers.ToastButtonKind Kind)[] OverlayButtons =>
    [
        (CloseBtn, CloseIcon, Helpers.ToastButtonKind.Close),
        (PinBtn, PinIcon, Helpers.ToastButtonKind.Pin),
        (SaveBtn, SaveIcon, Helpers.ToastButtonKind.Save),
        (CopyBtn, CopyIcon, Helpers.ToastButtonKind.Copy),
        (ShareBtn, ShareIcon, Helpers.ToastButtonKind.Share),
        (EditBtn, EditIcon, Helpers.ToastButtonKind.Edit),
        (FloatBtn, FloatIcon, Helpers.ToastButtonKind.Float),
        (OfficeBtn, OfficeIcon, Helpers.ToastButtonKind.Office),
        (AiRedirectBtn, AiRedirectIcon, Helpers.ToastButtonKind.AiRedirect),
        (DeleteBtn, DeleteIcon, Helpers.ToastButtonKind.Delete),
        .. _extraButtons,
    ];

    private void LoadOverlayIcons()
    {
        CreateExtraButtons();
        foreach (var (button, icon, kind) in OverlayButtons)
        {
            var iconId = Helpers.ToastButtonLayout.GetIcon(kind);
            ApplyToastOverlayButtonVisual(button, icon, iconId, active: false);
            HookOverlayHover(button, icon, iconId);
        }

        ApplyTextCloseVisual(active: false);
        TextCloseBtn.MouseEnter += (_, _) => ApplyTextCloseVisual(active: true);
        TextCloseBtn.MouseLeave += (_, _) => ApplyTextCloseVisual(active: false);
    }

    private void ApplyTextCloseVisual(bool active)
    {
        var iconColor = Theme.IsDark
            ? System.Drawing.Color.FromArgb(active ? 255 : 200, 255, 255, 255)
            : System.Drawing.Color.FromArgb(active ? 255 : 180, 24, 24, 24);
        TextCloseIcon.Source = FluentIcons.GetImage("close", iconColor);
        TextCloseIcon.Opacity = 1.0;
        if (active)
            TextCloseBtn.SetResourceReference(System.Windows.Controls.Border.BackgroundProperty, "SubtleFillColorSecondaryBrush");
        else
            TextCloseBtn.Background = System.Windows.Media.Brushes.Transparent;
    }

    private void HookOverlayHover(System.Windows.Controls.Border btn, System.Windows.Controls.Image icon, string iconId)
    {
        btn.MouseEnter += (_, _) =>
        {
            if ((iconId == "keepOpen" && _isPinned) || (ReferenceEquals(btn, CopyBtn) && _copyFeedbackTimer.IsEnabled)) return;
            ApplyToastOverlayButtonVisual(btn, icon, iconId, active: true);
        };
        btn.MouseLeave += (_, _) =>
        {
            if ((iconId == "keepOpen" && _isPinned) || (ReferenceEquals(btn, CopyBtn) && _copyFeedbackTimer.IsEnabled)) return;
            ApplyToastOverlayButtonVisual(btn, icon, iconId, active: false);
        };
    }

    private static void ApplyToastOverlayButtonVisual(System.Windows.Controls.Border btn, System.Windows.Controls.Image icon, string iconId, bool active)
    {
        if (btn is Controls.ButtonBorder button)
            button.IconId = iconId;
        ApplyOverlayButtonSurface(btn, active);
        icon.Source = FluentIcons.GetImage(iconId, OverlayIconColor, active);
    }

    private static System.Drawing.Color OverlayIconColor => Theme.IsDark
        ? System.Drawing.Color.FromArgb(255, 255, 255, 255)
        : System.Drawing.Color.FromArgb(255, 24, 24, 24);

    // Windows 11 control over an image: opaque surface, lighter on hover.
    private static void ApplyOverlayButtonSurface(System.Windows.Controls.Border btn, bool active)
    {
        btn.SetResourceReference(System.Windows.Controls.Border.BackgroundProperty,
            active ? "SolidBackgroundFillColorTertiaryBrush" : "SolidBackgroundFillColorQuarternaryBrush");
        btn.SetResourceReference(System.Windows.Controls.Border.BorderBrushProperty, "ControlStrokeColorDefaultBrush");
        btn.BorderThickness = Look.Outline;
    }

    private void HookOverlayButtons()
    {
        CloseBtn.MouseLeftButtonDown -= CloseBtn_MouseLeftButtonDown;
        PinBtn.MouseLeftButtonDown -= PinBtn_MouseLeftButtonDown;
        SaveBtn.MouseLeftButtonDown -= SaveBtn_MouseLeftButtonDown;
        CopyBtn.MouseLeftButtonDown -= CopyBtn_MouseLeftButtonDown;
        ShareBtn.MouseLeftButtonDown -= ShareBtn_MouseLeftButtonDown;
        EditBtn.MouseLeftButtonDown -= EditBtn_MouseLeftButtonDown;
        FloatBtn.MouseLeftButtonDown -= FloatBtn_MouseLeftButtonDown;
        OfficeBtn.MouseLeftButtonDown -= OfficeBtn_MouseLeftButtonDown;
        AiRedirectBtn.MouseLeftButtonDown -= AiRedirectBtn_MouseLeftButtonDown;
        DeleteBtn.MouseLeftButtonDown -= DeleteBtn_MouseLeftButtonDown;
        TextCloseBtn.MouseLeftButtonDown -= CloseBtn_MouseLeftButtonDown;

        // Text-only toasts (no preview bitmap) always get an X — independent of ShowOverlayButtons.
        TextCloseBtn.MouseLeftButtonDown += CloseBtn_MouseLeftButtonDown;

        if (_previewBitmap is null || !_spec.ShowOverlayButtons)
            return;

        CloseBtn.MouseLeftButtonDown += CloseBtn_MouseLeftButtonDown;
        PinBtn.MouseLeftButtonDown += PinBtn_MouseLeftButtonDown;
        SaveBtn.MouseLeftButtonDown += SaveBtn_MouseLeftButtonDown;
        CopyBtn.MouseLeftButtonDown += CopyBtn_MouseLeftButtonDown;
        ShareBtn.MouseLeftButtonDown += ShareBtn_MouseLeftButtonDown;
        EditBtn.MouseLeftButtonDown += EditBtn_MouseLeftButtonDown;
        FloatBtn.MouseLeftButtonDown += FloatBtn_MouseLeftButtonDown;
        OfficeBtn.MouseLeftButtonDown += OfficeBtn_MouseLeftButtonDown;
        AiRedirectBtn.MouseLeftButtonDown += AiRedirectBtn_MouseLeftButtonDown;
        DeleteBtn.MouseLeftButtonDown += DeleteBtn_MouseLeftButtonDown;
    }

    internal void RefreshOverlayButtonLayout()
    {
        foreach (var (button, _, kind) in OverlayButtons)
            ApplyOverlayButton(button, kind);

        // Every text-only toast gets an X — Scan/Error/Color/Standard alike.
        bool textCloseVisible = _previewBitmap is null &&
                                Helpers.ToastButtonLayout.IsVisible(_buttonLayout, Helpers.ToastButtonKind.Close) &&
                                TextContentPanel.Visibility == Visibility.Visible;
        SetToastElementAccessibility(TextCloseBtn, "Close notification", "Close this notification.");
        TextCloseBtn.Visibility = textCloseVisible ? Visibility.Visible : Visibility.Collapsed;
        if (textCloseVisible)
            ApplyTextCloseVisual(active: false);
    }

    private void ApplyOverlayButton(System.Windows.Controls.Border button, Helpers.ToastButtonKind kind)
    {
        RefreshOverlayButtonAccessibility(button, kind);
        bool visible = _previewBitmap is not null &&
                       _spec.ShowOverlayButtons &&
                       Helpers.ToastButtonLayout.IsVisible(_buttonLayout, kind) &&
                       (kind != Helpers.ToastButtonKind.AiRedirect || CanShowAiRedirectButton()) &&
                       (kind != Helpers.ToastButtonKind.Float || !IsRecordingFile(_savedFilePath)) &&
                       (kind != Helpers.ToastButtonKind.Share || ShareService.IsSupported) &&
                       (kind != Helpers.ToastButtonKind.Delete || HasSavedFileOnDisk()) &&
                       CanUseExtraButton(kind);

        button.Visibility = visible ? Visibility.Visible : Visibility.Collapsed;
        if (!visible)
            return;

        var placement = Helpers.ToastButtonLayout.ToPlacement(Helpers.ToastButtonLayout.GetSlot(_buttonLayout, kind));
        button.HorizontalAlignment = placement.horizontal;
        button.VerticalAlignment = placement.vertical;
        button.Margin = placement.margin;
    }

    private void RefreshToastContentAccessibility(ToastSpec spec)
    {
        var title = TitleText.Text ?? "";
        TitleText.ToolTip = title;
        AutomationProperties.SetName(TitleText, "Toast title");
        AutomationProperties.SetHelpText(TitleText, title);

        var body = BodyText.Text ?? "";
        BodyText.ToolTip = body;
        AutomationProperties.SetName(BodyText, "Toast message");
        AutomationProperties.SetHelpText(BodyText, body);

        if (spec.SwatchColor.HasValue)
            SetToastElementAccessibility(ColorSwatch, "Toast color swatch", string.IsNullOrWhiteSpace(body) ? "Color preview." : body);

        if (spec.InlinePreviewBitmap is not null)
            SetToastElementAccessibility(InlinePreviewHost, "Inline toast preview", "Preview image shown inside this notification.");

        if (spec.PreviewBitmap is not null)
        {
            var previewHelp = string.IsNullOrWhiteSpace(spec.FilePath)
                ? "Toast preview image"
                : Path.GetFileName(spec.FilePath);
            SetToastElementAccessibility(PreviewImage, "Toast preview image", previewHelp);
        }
    }

    private void RefreshOverlayButtonAccessibility(System.Windows.Controls.Border button, Helpers.ToastButtonKind kind)
    {
        var (name, helpText) = kind switch
        {
            Helpers.ToastButtonKind.Close => ("Close preview", "Close this preview."),
            Helpers.ToastButtonKind.Pin => _isPinned
                ? ("Let it close", "Let this preview close by itself again.")
                : ("Keep open", "Keep this preview in its corner until you close it."),
            Helpers.ToastButtonKind.Save => _isSavingPreview
                ? ("Saving preview", "Save is already running.")
                : ("Save preview", "Save this preview image."),
            Helpers.ToastButtonKind.Copy => ("Copy image", "Copy this preview image to the clipboard."),
            Helpers.ToastButtonKind.Edit when IsRecordingFile(_savedFilePath) => ("Edit", "Cut this recording, change its speed, or add captions."),
            Helpers.ToastButtonKind.Edit => ("Edit", "Draw on this capture or crop it."),
            Helpers.ToastButtonKind.Float => ("Pin on top", "Float this capture above other windows. Drag to move it, scroll to resize it."),
            Helpers.ToastButtonKind.Upload => ("Upload", "Upload this capture and copy its link."),
            Helpers.ToastButtonKind.Folder => ("Show in folder", "Show this file in File Explorer."),
            Helpers.ToastButtonKind.CopyText => ("Copy text", "Copy the text in this capture."),
            Helpers.ToastButtonKind.Print => ("Print", "Print this capture."),
            Helpers.ToastButtonKind.Pdf => ("Save as PDF", "Save a PDF of this capture next to it."),
            Helpers.ToastButtonKind.Smaller => ("Make smaller", "Save a copy that fits into the size you choose."),
            Helpers.ToastButtonKind.CopyPath => ("Copy file path", "Copy where this file is saved."),
            Helpers.ToastButtonKind.Share => ("Share", "Share this capture with a person or another app."),
            Helpers.ToastButtonKind.Office => _isRunningOfficeAction
                ? ("Office action running", "Open with or Office export is already running.")
                : ("Open with or send to Office", "Open this preview with another app or send it to Office."),
            Helpers.ToastButtonKind.AiRedirect => _isOpeningAiRedirect
                ? ("Opening in AI", "AI Redirect is already running.")
                : ("Open in AI", "Open this preview in the configured AI destination."),
            Helpers.ToastButtonKind.Delete => _isDeletingSavedFile
                ? ("Deleting file", "Delete is already running.")
                : ("Delete file", "Delete the saved file for this preview."),
            _ => ("Toast action", "Run this toast action.")
        };
        SetToastElementAccessibility(button, name, helpText);
    }

    private static void SetToastElementAccessibility(FrameworkElement element, string name, string helpText)
    {
        // Single choke point for every toast button's accessibility text.
        // Translate here so each caller can keep passing plain English.
        name = LocalizationService.Translate(name);
        helpText = LocalizationService.Translate(helpText);
        element.ToolTip = helpText;
        AutomationProperties.SetName(element, name);
        AutomationProperties.SetHelpText(element, helpText);
    }

    private void ToastActionButton_Click(object sender, RoutedEventArgs e)
    {
        var action = _spec.Action;
        Close();
        action?.Invoke();
    }

    private void CloseBtn_MouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        if (!CanActivateMouseControl(sender))
        {
            e.Handled = true;
            return;
        }

        e.Handled = true;
        CloseToast();
    }

    private void CloseBtn_KeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (!CanActivateKeyboardControl(sender, e))
            return;

        e.Handled = true;
        CloseToast();
    }

    private void PinBtn_MouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        if (!CanActivateMouseControl(sender))
        {
            e.Handled = true;
            return;
        }

        e.Handled = true;
        TogglePinned();
    }

    private void PinBtn_KeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (!CanActivateKeyboardControl(sender, e))
            return;

        e.Handled = true;
        TogglePinned();
    }

    private void SaveBtn_MouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        if (!CanActivateMouseControl(sender))
        {
            e.Handled = true;
            return;
        }

        e.Handled = true;
        SavePreview();
    }

    private void SaveBtn_KeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (!CanActivateKeyboardControl(sender, e))
            return;

        e.Handled = true;
        SavePreview();
    }

    private void CopyBtn_MouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        if (!CanActivateMouseControl(sender))
        {
            e.Handled = true;
            return;
        }

        e.Handled = true;
        CopyPreviewToClipboard();
    }

    private void CopyBtn_KeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (!CanActivateKeyboardControl(sender, e))
            return;

        e.Handled = true;
        CopyPreviewToClipboard();
    }

    private void CopyPreviewToClipboard()
    {
        if (_previewBitmap is null || _isClosed)
            return;

        try
        {
            ClipboardService.CopyToClipboard(_previewBitmap, _savedFilePath);
            if (_closePreviewAfterCopy)
                CloseToast();
            else
                ShowCopyFeedback(succeeded: true);
        }
        catch (Exception)
        {
            ShowCopyFeedback(succeeded: false);
        }
    }

    private void ShowCopyFeedback(bool succeeded)
    {
        _copyFeedbackTimer.Stop();

        var (name, helpText, iconId) = succeeded
            ? ("Copied", "Image copied to clipboard.", "check")
            : ("Copy failed", "Could not copy the image. Try again.", "warning");
        SetToastElementAccessibility(CopyBtn, name, helpText);
        CopyBtn.IconId = iconId;
        CopyIcon.Source = FluentIcons.GetImage(iconId, OverlayIconColor, active: succeeded);
        ApplyOverlayButtonSurface(CopyBtn, active: true);
        _copyFeedbackTimer.Start();
    }

    private void ResetCopyFeedback()
    {
        if (_isClosed)
            return;

        RefreshOverlayButtonAccessibility(CopyBtn, Helpers.ToastButtonKind.Copy);
        ApplyToastOverlayButtonVisual(CopyBtn, CopyIcon, "copy", active: CopyBtn.IsMouseOver);
    }

    private static bool IsKeyboardActivateKey(System.Windows.Input.KeyEventArgs e) =>
        e.Key is Key.Enter or Key.Space;

    private static bool CanActivateKeyboardControl(object sender, System.Windows.Input.KeyEventArgs e) =>
        IsKeyboardActivateKey(e) && sender is not UIElement { IsEnabled: false };

    private static bool CanActivateMouseControl(object sender) =>
        sender is not UIElement { IsEnabled: false };

    private void CloseToast() => RequestDismiss(force: true);

    private void TogglePinned() => ApplyPinnedState(!_isPinned);

    private async void SavePreview()
    {
        if (_previewBitmap is null || _isSavingPreview)
            return;

        _isSavingPreview = true;
        SaveBtn.IsEnabled = false;
        RefreshOverlayButtonAccessibility(SaveBtn, Helpers.ToastButtonKind.Save);
        var wasPinnedBeforeSave = _isPinned;
        var remainingAutoDismissSeconds = PauseToastAutoDismiss();
        void Unpin()
        {
            if (!wasPinnedBeforeSave)
                ResumeToastAutoDismiss(remainingAutoDismissSeconds);
        }

        try
        {
            ApplyPinnedState(true);
            RegionOverlayForm.CloseTransientUi();

            // A recording is copied as it is: its preview is only a picture of the first frame.
            var recordingPath = IsRecordingFile(_savedFilePath) ? _savedFilePath : null;
            if (recordingPath is not null && !File.Exists(recordingPath))
            {
                Unpin();
                ShowSavedFileMissingError(recordingPath);
                return;
            }

            var (filter, filterIndex) = GetSaveDialogFilter(_savedFilePath);
            var dlg = new Microsoft.Win32.SaveFileDialog
            {
                FileName = _savedFilePath != null ? Path.GetFileName(_savedFilePath) : "screenshot.png",
                Filter = filter,
                FilterIndex = filterIndex
            };
            if (dlg.ShowDialog(this) != true)
            {
                Unpin();
                return;
            }

            try
            {
                var outputPath = dlg.FileName;
                if (recordingPath is not null)
                {
                    if (!string.Equals(Path.GetFullPath(recordingPath), Path.GetFullPath(outputPath), StringComparison.OrdinalIgnoreCase))
                        await Task.Run(() => File.Copy(recordingPath, outputPath, overwrite: true));
                }
                else
                {
                    var format = CaptureOutputService.FormatOf(outputPath) ?? Models.CaptureImageFormat.Png;
                    using var previewToSave = new Bitmap(_previewBitmap);
                    if (outputPath.EndsWith(".pdf", StringComparison.OrdinalIgnoreCase))
                        await Task.Run(() => PdfWriter.Save(previewToSave, outputPath));
                    else
                        await Task.Run(() => CaptureOutputService.SaveBitmap(previewToSave, outputPath, format, jpegQuality: 92));
                }
                if (_isClosed)
                    return;

                Unpin();
                Show(ToastSpec.Standard("Saved", Path.GetFileName(dlg.FileName)));
            }
            catch (Exception ex)
            {
                if (_isClosed)
                    return;

                Unpin();
                Show(ToastSpec.Error(
                    "Save failed",
                    BuildToastActionFailureBody("OddSnap could not save the preview. Choose another folder or check write permissions.", ex.Message),
                    GetExistingSavedFilePathOrNull()));
            }
        }
        finally
        {
            if (!_isClosed)
            {
                _isSavingPreview = false;
                SaveBtn.IsEnabled = true;
                RefreshOverlayButtonAccessibility(SaveBtn, Helpers.ToastButtonKind.Save);
            }
        }
    }

    internal static bool IsRecordingFile(string? path)
        => Path.GetExtension(path)?.ToLowerInvariant() is ".mp4" or ".webm" or ".mkv" or ".gif";

    /// <summary>The file types offered when saving, starting on the type the capture already has.</summary>
    internal static (string Filter, int FilterIndex) GetSaveDialogFilter(string? path)
    {
        var extension = Path.GetExtension(path)?.ToLowerInvariant();
        if (IsRecordingFile(path))
            return ($"{extension![1..].ToUpperInvariant()}|*{extension}", 1);

        return (CaptureOutputService.SaveFilter + "|PDF|*.pdf", extension switch { ".jpg" or ".jpeg" => 2, ".webp" => 3, ".bmp" => 4, _ => 1 });
    }

    private double PauseToastAutoDismiss()
    {
        if (_timer.IsEnabled)
            _secondsLeft = Math.Max(0.1, _timer.Interval.TotalSeconds - _visibleClock.Elapsed.TotalSeconds);
        _timer.Stop();
        return _secondsLeft;
    }

    private void ResumeToastAutoDismiss(double remainingSeconds)
    {
        _isPinned = false;
        ApplyToastOverlayButtonVisual(PinBtn, PinIcon, "keepOpen", active: false);
        RefreshOverlayButtonAccessibility(PinBtn, Helpers.ToastButtonKind.Pin);
        if (_isHovered)
            return;

        RestartVisibleTimer(remainingSeconds);
    }

    private void FloatBtn_MouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        e.Handled = true;
        if (CanActivateMouseControl(sender))
            FloatPreview();
    }

    private void FloatBtn_KeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (!CanActivateKeyboardControl(sender, e))
            return;

        e.Handled = true;
        FloatPreview();
    }

    private void FloatPreview()
    {
        if (System.Windows.Application.Current is not App app || _previewBitmap is null)
            return;

        if (HasSavedFileOnDisk())
            app.PinCapture(_savedFilePath!);
        else
            app.PinCapture(new Bitmap(_previewBitmap));
        CloseToast();
    }

    private void EditBtn_MouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        e.Handled = true;
        if (CanActivateMouseControl(sender))
            EditPreview();
    }

    private void EditBtn_KeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (!CanActivateKeyboardControl(sender, e))
            return;

        e.Handled = true;
        EditPreview();
    }

    private void EditPreview()
    {
        if (System.Windows.Application.Current is not App app || _previewBitmap is null)
            return;

        if (HasSavedFileOnDisk())
            app.OpenEditor(_savedFilePath!);
        else
            app.OpenImageEditor(new Bitmap(_previewBitmap));
        CloseToast();
    }

    private void ShareBtn_MouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        e.Handled = true;
        if (CanActivateMouseControl(sender))
            SharePreview();
    }

    private void ShareBtn_KeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (!CanActivateKeyboardControl(sender, e))
            return;

        e.Handled = true;
        SharePreview();
    }

    internal async void SharePreview()
    {
        string? path = null;
        bool isTemporary = false;
        ShareBtn.IsEnabled = false;
        try
        {
            RegionOverlayForm.CloseTransientUi();
            (path, isTemporary) = await EnsurePreviewActionFileAsync("oddsnap_share");
            if (_isClosed)
            {
                CleanupTemporaryOfficeActionFile(path, isTemporary, "toast.share-closed-delete");
                return;
            }

            ShareFile(path, WindowPlacement.AreaUnderMouse());
            // The app it is shared with reads it after this.
            if (isTemporary)
                Services.OfficeExportService.ScheduleTemporaryOpenWithCleanup(path);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("toast.share", ex.Message, ex);
            CleanupTemporaryOfficeActionFile(path, isTemporary, "toast.share-temp-delete");
            if (!_isClosed)
                Show(ToastSpec.Error("Share failed", "Windows could not open sharing. Save or copy the capture instead.", GetExistingSavedFilePathOrNull()));
        }
        finally
        {
            ShareBtn.IsEnabled = true;
        }
    }

    private void OfficeBtn_MouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        if (!CanActivateMouseControl(sender))
        {
            e.Handled = true;
            return;
        }

        e.Handled = true;
        OpenOfficeMenu();
    }

    private void OfficeBtn_KeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (!CanActivateKeyboardControl(sender, e))
            return;

        e.Handled = true;
        OpenOfficeMenu();
    }

    private void OpenOfficeMenu()
    {
        if (_previewBitmap is null || _isRunningOfficeAction)
            return;

        if (_officeMenu?.IsOpen == true)
        {
            _officeMenu.IsOpen = false;
            return;
        }

        var wasPinnedBeforeMenu = _isPinned;
        var menuActionSelected = false;
        _restoreAutoDismissAfterOfficeAction = !wasPinnedBeforeMenu;
        _officeActionRemainingAutoDismissSeconds = PauseToastAutoDismiss();
        ApplyPinnedState(true);
        RegionOverlayForm.CloseTransientUi();

        var menu = new System.Windows.Controls.ContextMenu
        {
            PlacementTarget = OfficeBtn,
            Placement = System.Windows.Controls.Primitives.PlacementMode.Bottom,
            StaysOpen = false,
            Focusable = true
        };
        _officeMenu = menu;
        menu.Closed += (_, _) =>
        {
            _officeMenuDismissTimer.Stop();
            _officeMenuMouseWasDown = false;
            if (ReferenceEquals(_officeMenu, menu))
                _officeMenu = null;
            if (!wasPinnedBeforeMenu && !menuActionSelected)
            {
                _restoreAutoDismissAfterOfficeAction = false;
                ResumeToastAutoDismiss(_officeActionRemainingAutoDismissSeconds);
            }
        };
        menu.PreviewKeyDown += (_, args) =>
        {
            if (args.Key != Key.Escape)
                return;

            args.Handled = true;
            menu.IsOpen = false;
        };

        AddOpenWithMenuItem(menu, () => menuActionSelected = true);
        var installedOfficeTargets = Services.OfficeExportService.GetInstalledTargets().ToList();
        if (installedOfficeTargets.Count > 0)
        {
            menu.Items.Add(new System.Windows.Controls.Separator());
            foreach (var target in installedOfficeTargets)
                AddOfficeMenuItem(menu, target, () => menuActionSelected = true);
        }

        menu.IsOpen = true;
        _officeMenuMouseWasDown = true;
        _officeMenuDismissTimer.Start();
    }

    private void OfficeMenuDismissTimer_Tick(object? sender, EventArgs e)
    {
        var menu = _officeMenu;
        if (menu is null || !menu.IsOpen)
        {
            _officeMenuDismissTimer.Stop();
            _officeMenuMouseWasDown = false;
            return;
        }

        bool mouseDown = IsMouseDown();
        if (!mouseDown)
        {
            _officeMenuMouseWasDown = false;
            return;
        }

        if (_officeMenuMouseWasDown)
            return;

        _officeMenuMouseWasDown = true;
        if (!User32.GetCursorPos(out var cursor))
            return;

        if (IsScreenPointOver(menu, cursor) || IsScreenPointOver(OfficeBtn, cursor))
            return;

        menu.IsOpen = false;
    }

    private static bool IsMouseDown()
        => (User32.GetAsyncKeyState(0x01) & 0x8000) != 0 ||
           (User32.GetAsyncKeyState(0x02) & 0x8000) != 0;

    internal static bool IsScreenPointOver(FrameworkElement element, User32.POINT point)
    {
        if (!element.IsVisible || element.ActualWidth <= 0 || element.ActualHeight <= 0)
            return false;

        // Both corners: the size of an element is not in screen pixels, unless the screen is at 100%.
        return new Rect(
            element.PointToScreen(new System.Windows.Point(0, 0)),
            element.PointToScreen(new System.Windows.Point(element.ActualWidth, element.ActualHeight)))
            .Contains(point.X, point.Y);
    }

    private void AddOpenWithMenuItem(System.Windows.Controls.ContextMenu menu, Action onInvoked)
    {
        var item = new System.Windows.Controls.MenuItem { Header = "Open with..." };
        item.Click += (_, _) =>
        {
            onInvoked();
            OpenPreviewWithWindowsPicker();
        };
        menu.Items.Add(item);
    }

    private async void OpenPreviewWithWindowsPicker()
    {
        if (_previewBitmap is null || !TryBeginOfficeAction())
            return;

        var restoreAutoDismiss = _restoreAutoDismissAfterOfficeAction;
        var remainingAutoDismissSeconds = _officeActionRemainingAutoDismissSeconds;
        bool isTemporary = false;
        string? openPath = null;
        try
        {
            var prepared = await EnsurePreviewActionFileAsync("oddsnap_openwith");
            openPath = prepared.Path;
            isTemporary = prepared.IsTemporary;
            if (_isClosed)
            {
                CleanupTemporaryOfficeActionFile(openPath, isTemporary, "toast.open-with-closed-delete");
                return;
            }

            if (TryOpenWithConfiguredApp(openPath, out var configuredAppName))
            {
                if (isTemporary)
                    Services.OfficeExportService.ScheduleTemporaryOpenWithCleanup(openPath);
                Show(ToastSpec.Standard("Open with", LocalizationService.Format("Opened {0}.", configuredAppName), GetExistingSavedFilePathOrNull()) with { SuppressSound = true });
                return;
            }

            if (!Services.OfficeExportService.ShowOpenWithDialog(openPath))
            {
                CleanupTemporaryOfficeActionFile(openPath, isTemporary, "toast.open-with-cancelled-delete");
                return;
            }

            if (isTemporary)
                Services.OfficeExportService.ScheduleTemporaryOpenWithCleanup(openPath);
            Show(ToastSpec.Standard("Open with", "Choose an app from Windows.", GetExistingSavedFilePathOrNull()) with { SuppressSound = true });
        }
        catch (Exception ex)
        {
            CleanupTemporaryOfficeActionFile(openPath, isTemporary, "toast.open-with-temp-delete");
            if (!_isClosed)
            {
                Show(ToastSpec.Error(
                    "Open with failed",
                    BuildToastActionFailureBody("OddSnap could not open the image with another app. Save the capture or open it from History, then try Windows Open with.", ex.Message),
                    GetExistingSavedFilePathOrNull()));
            }
        }
        finally
        {
            if (!_isClosed)
                EndOfficeAction(restoreAutoDismiss, remainingAutoDismissSeconds);
        }
    }

    private static bool TryOpenWithConfiguredApp(string imagePath, out string appName)
    {
        appName = "";
        var settings = SettingsService.LoadStatic();
        if (settings is null ||
            !Services.OfficeExportService.TryGetConfiguredApp(settings, Path.GetExtension(imagePath), out var appPath))
        {
            return false;
        }

        Services.OfficeExportService.OpenFileWithApp(imagePath, appPath);
        appName = Path.GetFileNameWithoutExtension(appPath);
        if (string.IsNullOrWhiteSpace(appName))
            appName = Services.OfficeExportService.GetOpenWithLabel(Path.GetExtension(imagePath));
        return true;
    }

    private void AddOfficeMenuItem(System.Windows.Controls.ContextMenu menu, Services.OfficeExportTarget target, Action onInvoked)
    {
        var targetName = Services.OfficeExportService.GetTargetName(target);
        var item = new System.Windows.Controls.MenuItem
        {
            Header = $"Insert into {targetName}"
        };

        item.Click += (_, _) =>
        {
            onInvoked();
            SendPreviewToOffice(target);
        };
        menu.Items.Add(item);
    }

    private async void SendPreviewToOffice(Services.OfficeExportTarget target)
    {
        if (_previewBitmap is null || !TryBeginOfficeAction())
            return;

        var restoreAutoDismiss = _restoreAutoDismissAfterOfficeAction;
        var remainingAutoDismissSeconds = _officeActionRemainingAutoDismissSeconds;
        string? imagePath = null;
        bool isTemporary = false;
        try
        {
            var prepared = await EnsurePreviewActionFileAsync("oddsnap_office");
            imagePath = prepared.Path;
            isTemporary = prepared.IsTemporary;
            if (_isClosed)
            {
                CleanupTemporaryOfficeActionFile(imagePath, isTemporary, "toast.office-closed-delete");
                return;
            }

            Services.OfficeExportService.SendFile(imagePath, target);
            CleanupTemporaryOfficeActionFile(imagePath, isTemporary, "toast.office-temp-delete");
            Show(ToastSpec.Standard("Sent to Office", Services.OfficeExportService.GetTargetName(target), GetExistingSavedFilePathOrNull()) with { SuppressSound = true });
        }
        catch (Exception ex)
        {
            CleanupTemporaryOfficeActionFile(imagePath, isTemporary, "toast.office-temp-delete");
            if (!_isClosed)
            {
                Show(ToastSpec.Error(
                    "Office send failed",
                    BuildToastActionFailureBody("OddSnap could not send the image to Office. Save the capture and insert it manually, or try another Office target.", ex.Message),
                    GetExistingSavedFilePathOrNull()));
            }
        }
        finally
        {
            if (!_isClosed)
                EndOfficeAction(restoreAutoDismiss, remainingAutoDismissSeconds);
        }
    }

    private async Task<(string Path, bool IsTemporary)> EnsurePreviewActionFileAsync(string tempPrefix)
    {
        if (HasSavedFileOnDisk())
            return (_savedFilePath!, false);

        if (_previewBitmap is null)
            throw new InvalidOperationException("No preview image is available.");

        var previewCopy = new Bitmap(_previewBitmap);
        var tempPath = await Task.Run(() =>
        {
            using (previewCopy)
            {
                return CaptureOutputService.SaveBitmapToTempPng(previewCopy, tempPrefix);
            }
        });

        return (tempPath, true);
    }

    private static void CleanupTemporaryOfficeActionFile(string? path, bool isTemporary, string diagnosticKey)
    {
        if (!isTemporary || string.IsNullOrWhiteSpace(path) || !File.Exists(path))
            return;

        try
        {
            File.Delete(path);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning(diagnosticKey, $"Failed to delete temporary Office file {Path.GetFileName(path)}: {ex.Message}", ex);
        }
    }

    private bool TryBeginOfficeAction()
    {
        if (_isRunningOfficeAction)
            return false;

        _isRunningOfficeAction = true;
        OfficeBtn.IsEnabled = false;
        RefreshOverlayButtonAccessibility(OfficeBtn, Helpers.ToastButtonKind.Office);
        return true;
    }

    private void EndOfficeAction(bool restoreAutoDismiss, double remainingAutoDismissSeconds)
    {
        _isRunningOfficeAction = false;
        OfficeBtn.IsEnabled = true;
        RefreshOverlayButtonAccessibility(OfficeBtn, Helpers.ToastButtonKind.Office);
        _restoreAutoDismissAfterOfficeAction = false;
        if (restoreAutoDismiss)
        {
            ResumeToastAutoDismiss(remainingAutoDismissSeconds);
        }
    }

    private async void AiRedirectBtn_MouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        if (!CanActivateMouseControl(sender))
        {
            e.Handled = true;
            return;
        }

        e.Handled = true;
        await OpenAiRedirectAsync();
    }

    private async void AiRedirectBtn_KeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (!CanActivateKeyboardControl(sender, e))
            return;

        e.Handled = true;
        await OpenAiRedirectAsync();
    }

    private async Task OpenAiRedirectAsync()
    {
        if (_isOpeningAiRedirect)
            return;

        if (!HasSavedFileOnDisk())
        {
            ShowSavedFileMissingError();
            return;
        }
        var savedFilePath = _savedFilePath!;

        var settings = SettingsService.LoadStatic();
        if (settings is null)
            return;

        _isOpeningAiRedirect = true;
        AiRedirectBtn.IsEnabled = false;
        RefreshOverlayButtonAccessibility(AiRedirectBtn, Helpers.ToastButtonKind.AiRedirect);
        var actionStateVersion = _toastStateVersion;
        try
        {
            var uploadSettings = settings.ImageUploadSettings;
            var provider = uploadSettings.AiChatProvider;
            var providerName = UploadService.GetAiChatProviderName(provider);
            if (provider == AiChatProvider.GoogleLens)
            {
                if (!SavedFilePathStillExists(savedFilePath))
                {
                    ShowSavedFileMissingError(savedFilePath);
                    return;
                }

                var hostDest = UploadService.NormalizeAiChatUploadDestination(uploadSettings.AiChatUploadDestination);
                using var uploadTimeout = new CancellationTokenSource(TimeSpan.FromSeconds(ToastGoogleLensUploadTimeoutSeconds));
                var result = await UploadService.UploadAsync(savedFilePath, hostDest, uploadSettings, uploadTimeout.Token);
                if (!IsCurrentToastState(actionStateVersion))
                    return;

                if (!result.Success || string.IsNullOrWhiteSpace(result.Url))
                {
                    Show(ToastSpec.Error(
                        "Google Lens upload failed",
                        BuildGoogleLensUploadFailureBody(UploadService.GetName(hostDest), GetGoogleLensUploadActionError(result, uploadTimeout), result.IsRateLimit),
                        GetExistingSavedFilePathOrNull()));
                    return;
                }

                if (!OpenExternalUrl(UploadService.BuildGoogleLensUrl(result.Url), GetExistingSavedFilePathOrNull()))
                    return;

                Show(ToastSpec.Standard("AI Redirect Ready", LocalizationService.Format("Opened {0}.", providerName), GetExistingSavedFilePathOrNull()) with { SuppressSound = true });
                return;
            }

            if (!SavedFilePathStillExists(savedFilePath))
            {
                ShowSavedFileMissingError(savedFilePath);
                return;
            }

            var copySucceeded = _previewBitmap is null || TryCopyAiRedirectPreviewToClipboard(_previewBitmap, savedFilePath);

            var startUrl = UploadService.BuildAiChatStartUrl(provider);
            if (!OpenExternalUrl(startUrl, GetExistingSavedFilePathOrNull()))
                return;

            _spec = _spec with { ClickActionUrl = startUrl, ClickActionLabel = providerName };
            RefreshInteractiveTooltip(_spec);
            ApplyPinnedState(true);
            if (!copySucceeded)
                LocalizationService.SetLocalizedToolTip(this, new LocalizedTextSegment("Opened {0}. Clipboard copy failed; drag the image from this toast.", providerName));
        }
        catch (Exception ex)
        {
            if (IsCurrentToastState(actionStateVersion))
                Show(ToastSpec.Error(
                    "AI Redirect failed",
                    BuildToastActionFailureBody("OddSnap could not finish AI Redirect. Check Settings -> Uploads or open the saved file from History.", ex.Message),
                    GetExistingSavedFilePathOrNull()));
        }
        finally
        {
            if (IsCurrentToastState(actionStateVersion))
            {
                _isOpeningAiRedirect = false;
                AiRedirectBtn.IsEnabled = true;
                RefreshOverlayButtonAccessibility(AiRedirectBtn, Helpers.ToastButtonKind.AiRedirect);
            }
        }
    }

    private bool CanShowAiRedirectButton()
    {
        return HasSavedFileOnDisk();
    }

    private bool HasSavedFileOnDisk()
        => !string.IsNullOrWhiteSpace(_savedFilePath) && File.Exists(_savedFilePath);

    private string? GetExistingSavedFilePathOrNull()
        => HasSavedFileOnDisk() ? _savedFilePath : null;

    private static string BuildToastActionFailureBody(string recoveryMessage, string details)
        => string.IsNullOrWhiteSpace(details) ? recoveryMessage : $"{recoveryMessage}\n{details}";

    private static string BuildGoogleLensUploadFailureBody(string providerName, string? error, bool isRateLimit)
    {
        var providerLabel = string.IsNullOrWhiteSpace(providerName) ? "upload destination" : providerName;
        var details = string.IsNullOrWhiteSpace(error) ? "Upload returned no link." : error;
        var recovery = isRateLimit
            ? "Try another upload destination or wait before retrying Google Lens."
            : LocalizationService.Format("Check {0} settings or try another upload destination for Google Lens.", providerLabel);

        return $"{providerLabel}: {details}\n{recovery}";
    }

    private static string GetGoogleLensUploadActionError(UploadResult result, CancellationTokenSource uploadTimeout)
    {
        if (uploadTimeout.IsCancellationRequested &&
            string.Equals(result.Error, "Upload canceled.", StringComparison.OrdinalIgnoreCase))
        {
            return LocalizationService.Format("Timed out after {0} seconds.", ToastGoogleLensUploadTimeoutSeconds);
        }

        return result.Error;
    }

    private static bool SavedFilePathStillExists(string filePath)
        => !string.IsNullOrWhiteSpace(filePath) && File.Exists(filePath);

    private bool IsCurrentToastState(int stateVersion)
        => !_isClosed && _toastStateVersion == stateVersion;

    private void ShowSavedFileMissingError(string? filePath = null)
    {
        Show(ToastSpec.Error("File missing", "The saved file is no longer on disk.", filePath ?? _savedFilePath));
    }

    private static bool OpenExternalUrl(string url, string? filePath = null)
    {
        if (string.IsNullOrWhiteSpace(url))
        {
            Show(ToastSpec.Error("Open failed", "No link is available.", filePath));
            return false;
        }

        try
        {
            System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo
            {
                FileName = url,
                UseShellExecute = true
            });
            return true;
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("toast.external-url-open", $"Failed to open external URL: {ex.Message}", ex);
            Show(ToastSpec.Error(
                "Open failed",
                $"OddSnap could not open the link. Try again from the toast, or open the link manually if it is still visible.\n{ex.Message}",
                filePath));
            return false;
        }
    }

    private static bool TryCopyAiRedirectPreviewToClipboard(Bitmap previewBitmap, string savedFilePath)
    {
        try
        {
            ClipboardService.CopyToClipboard(previewBitmap, savedFilePath);
            return true;
        }
        catch
        {
            return false;
        }
    }

    private void RefreshInteractiveTooltip(ToastSpec spec)
    {
        ToolTip = null;
    }

    private void DeleteBtn_MouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        if (!CanActivateMouseControl(sender))
        {
            e.Handled = true;
            return;
        }

        e.Handled = true;
        DeleteSavedFile();
    }

    private void DeleteBtn_KeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (!CanActivateKeyboardControl(sender, e))
            return;

        e.Handled = true;
        DeleteSavedFile();
    }

    private void DeleteSavedFile()
    {
        if (_isDeletingSavedFile)
            return;

        if (!HasSavedFileOnDisk())
        {
            ShowSavedFileMissingError();
            return;
        }

        _isDeletingSavedFile = true;
        DeleteBtn.IsEnabled = false;
        RefreshOverlayButtonAccessibility(DeleteBtn, Helpers.ToastButtonKind.Delete);
        var deletePath = _savedFilePath!;
        try
        {
            if (!SavedFilePathStillExists(deletePath))
            {
                _isDeletingSavedFile = false;
                DeleteBtn.IsEnabled = true;
                RefreshOverlayButtonAccessibility(DeleteBtn, Helpers.ToastButtonKind.Delete);
                ShowSavedFileMissingError(deletePath);
                return;
            }

            RecordingDeletion.RecycleOrDelete(deletePath);
            _isDeletingSavedFile = false;
            DeleteBtn.IsEnabled = true;
            RefreshOverlayButtonAccessibility(DeleteBtn, Helpers.ToastButtonKind.Delete);
            DismissAnimated();
            Show(ToastSpec.Standard("Deleted", Path.GetFileName(deletePath) ?? deletePath));
        }
        catch (Exception ex)
        {
            _isDeletingSavedFile = false;
            DeleteBtn.IsEnabled = true;
            RefreshOverlayButtonAccessibility(DeleteBtn, Helpers.ToastButtonKind.Delete);
            Show(ToastSpec.Error(
                "Delete failed",
                BuildToastActionFailureBody("OddSnap could not delete the saved file. Open it from History or delete it manually in File Explorer.", ex.Message),
                GetExistingSavedFilePathOrNull()));
        }
    }

    private void ApplyPinnedState(bool pinned)
    {
        _isPinned = pinned;
        PinBtn.IsOn = pinned;
        if (_isPinned)
        {
            _timer.Stop();
            ApplyToastOverlayButtonVisual(PinBtn, PinIcon, "keepOpen", active: true);
            RefreshOverlayButtonAccessibility(PinBtn, Helpers.ToastButtonKind.Pin);
            PinBtn.Opacity = 1;
            return;
        }

        _secondsLeft = ToastDuration;
        if (_isHovered)
        {
            ApplyToastOverlayButtonVisual(PinBtn, PinIcon, "keepOpen", active: false);
            RefreshOverlayButtonAccessibility(PinBtn, Helpers.ToastButtonKind.Pin);
            return;
        }

        RestartVisibleTimer(ToastDuration);
        ApplyToastOverlayButtonVisual(PinBtn, PinIcon, "keepOpen", active: false);
        RefreshOverlayButtonAccessibility(PinBtn, Helpers.ToastButtonKind.Pin);
    }

    private void AnimateOverlayButtons(double targetOpacity, double pinnedOpacity)
    {
        foreach (var (button, _, kind) in OverlayButtons)
        {
            bool keepPin = kind == Helpers.ToastButtonKind.Pin && targetOpacity == 0;
            button.BeginAnimation(OpacityProperty, Motion.To(keepPin ? pinnedOpacity : targetOpacity, 150, Motion.SmoothOut));
        }
    }

    private void UpdateRootClip()
    {
        if (Root.ActualWidth <= 0 || Root.ActualHeight <= 0)
            return;

        Root.Clip = new RectangleGeometry(new Rect(0, 0, Root.ActualWidth, Root.ActualHeight), RootCornerRadius, RootCornerRadius);
    }

    private void OnMouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        if (IsToastOverlayButtonSource(e.OriginalSource as DependencyObject))
        {
            e.Handled = true;
            return;
        }

        _mouseDownPos = e.GetPosition(this);
        _isDragging = false;
        CaptureMouse();
    }

    private void OnMouseMove(object sender, System.Windows.Input.MouseEventArgs e)
    {
        if (IsToastOverlayButtonSource(e.OriginalSource as DependencyObject))
        {
            CancelRootInteractionFromOverlaySource(e);
            return;
        }

        if (!IsMouseCaptured || e.LeftButton != MouseButtonState.Pressed)
            return;

        var diff = e.GetPosition(this) - _mouseDownPos;
        if (!_isDragging && Math.Abs(diff.X) < 5 && Math.Abs(diff.Y) < 5)
            return;

        if (!_isDragging)
        {
            _isDragging = true;
            BeginDragFeedback();
        }

        string? dragFile = null;
        bool wasDropped = false;
        System.Windows.GiveFeedbackEventHandler? feedback = null;
        try
        {
            dragFile = GetDragFilePath();
            if (dragFile is null)
            {
                EndDragFeedback(cancelled: false);
                ReleaseMouseCapture();
                if (!string.IsNullOrWhiteSpace(_savedFilePath))
                    ShowSavedFileMissingError();
                else
                    ShowToastDragError("No preview file is available to drag.");
                return;
            }

            var data = new System.Windows.DataObject();
            data.SetFileDropList(new System.Collections.Specialized.StringCollection { dragFile });
            feedback = (_, args) =>
            {
                Mouse.SetCursor(System.Windows.Input.Cursors.Hand);
                args.UseDefaultCursors = false;
                args.Handled = true;
            };
            GiveFeedback += feedback;
            var result = StartDrag(this, data);
            if (result == System.Windows.DragDropEffects.None)
            {
                EndDragFeedback(cancelled: true);
                return;
            }

            // The app it was dropped on may read it later, and only got its name.
            wasDropped = true;
            if (string.Equals(dragFile, _dragTempFilePath, StringComparison.OrdinalIgnoreCase))
                _dragTempFileWasDropped = true;

            // One that should stay open can be dragged into several apps.
            if (_isPinned)
                EndDragFeedback(cancelled: true);
            else
                DismissAnimated();
        }
        catch (Exception ex)
        {
            EndDragFeedback(cancelled: true);
            ShowToastDragError(ex.Message);
        }
        finally
        {
            if (feedback is not null)
                GiveFeedback -= feedback;

            if (_savedFilePath is null &&
                !string.IsNullOrWhiteSpace(dragFile) &&
                !string.Equals(dragFile, _dragTempFilePath, StringComparison.OrdinalIgnoreCase) &&
                File.Exists(dragFile))
            {
                if (wasDropped)
                    Services.OfficeExportService.ScheduleTemporaryOpenWithCleanup(dragFile);
                else
                    TryDeleteToastDragTempFile(dragFile, "toast.drag-temp-delete");
            }

            _isDragging = false;
            if (IsMouseCaptured) ReleaseMouseCapture();
        }
    }

    private void OnMouseLeftButtonUp(object sender, MouseButtonEventArgs e)
    {
        if (IsToastOverlayButtonSource(e.OriginalSource as DependencyObject))
        {
            CancelRootInteractionFromOverlaySource(e);
            return;
        }

        if (!IsMouseCaptured)
            return;

        ReleaseMouseCapture();
        if (_isDragging)
            return;

        if (!string.IsNullOrWhiteSpace(_spec.ClickActionUrl))
        {
            try
            {
                System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo
                {
                    FileName = _spec.ClickActionUrl,
                    UseShellExecute = true
                });
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning("toast.click-action-open", $"Failed to open click action URL: {ex.Message}", ex);
                if (HasSavedFileOnDisk())
                {
                    OpenFileLocation(_savedFilePath);
                }
                else if (!string.IsNullOrWhiteSpace(_savedFilePath))
                {
                    ShowSavedFileMissingError();
                }
                else
                {
                    ShowToastOpenError("Could not open the linked target.");
                }
            }
            return;
        }

        if (HasSavedFileOnDisk())
        {
            OpenFileLocation(_savedFilePath);
            return;
        }

        if (!string.IsNullOrWhiteSpace(_savedFilePath))
        {
            ShowSavedFileMissingError();
            return;
        }

        DismissAnimated();
    }

    private void BeginDragFeedback()
    {
        CancelDismissForHover();
        _dragBorderThickness = OuterShell.BorderThickness;
        _dragBorderBrush = OuterShell.BorderBrush;
        ApplyStrokeFreeShell();
        DragScale.CenterX = ActualWidth / 2;
        DragScale.CenterY = ActualHeight / 2;
        DragScale.BeginAnimation(ScaleTransform.ScaleXProperty,
            Motion.To(0.96, 160, Motion.SmoothOut));
        DragScale.BeginAnimation(ScaleTransform.ScaleYProperty,
            Motion.To(0.96, 160, Motion.SmoothOut));
        Root.BeginAnimation(UIElement.OpacityProperty, Motion.To(0.88, 160, Motion.SoftOut));
    }

    private void EndDragFeedback(bool cancelled)
    {
        if (_dragBorderBrush is not null)
            OuterShell.BorderBrush = _dragBorderBrush;
        OuterShell.BorderThickness = _dragBorderThickness;
        ApplyStrokeFreeShell();
        _dragBorderBrush = null;
        DragScale.BeginAnimation(ScaleTransform.ScaleXProperty,
            Motion.To(1, 140, Motion.SmoothOut));
        DragScale.BeginAnimation(ScaleTransform.ScaleYProperty,
            Motion.To(1, 140, Motion.SmoothOut));
        Root.BeginAnimation(UIElement.OpacityProperty, Motion.To(1, 140, Motion.SoftOut));
        if (cancelled)
            ResumeDismissAfterAbortedInteractionIfNeeded();
    }

    private void CancelRootInteractionFromOverlaySource(System.Windows.Input.MouseEventArgs e)
    {
        if (_isDragging)
            EndDragFeedback(cancelled: true);
        else
            ResumeDismissAfterAbortedInteractionIfNeeded();

        _isDragging = false;
        if (IsMouseCaptured) ReleaseMouseCapture();
        e.Handled = true;
    }

    private void ResumeDismissAfterAbortedInteractionIfNeeded()
    {
        if (!_resumeDismissOnMouseLeave || _isPinned)
            return;

        _isHovered = IsCursorOverToast();
        if (_isHovered)
            return;

        _resumeDismissOnMouseLeave = false;
        DismissAnimated();
    }

    private bool IsCursorOverToast()
    {
        if (!User32.GetCursorPos(out var cursor))
            return IsMouseOver;

        return IsScreenPointOver(OuterShell, cursor);
    }

    private static bool IsChildOf(DependencyObject? child, DependencyObject parent)
    {
        while (child != null)
        {
            if (child == parent) return true;
            child = VisualTreeHelper.GetParent(child);
        }
        return false;
    }

    private bool IsToastOverlayButtonSource(DependencyObject? source) =>
        OverlayButtons.Any(overlay => IsChildOf(source, overlay.Button)) ||
        IsChildOf(source, TextCloseBtn);

    private string? GetDragFilePath()
    {
        if (HasSavedFileOnDisk())
            return _savedFilePath;

        if (_previewBitmap is null)
            return null;

        var preparedPath = GetPreparedToastDragFilePath();
        if (preparedPath is not null)
            return preparedPath;

        if (!ShouldSaveToastDragFileSynchronously(_previewBitmap))
            throw new InvalidOperationException("Preparing the preview file. Try dragging again in a moment.");

        var temp = Path.Combine(Path.GetTempPath(), $"oddsnap_toast_{Guid.NewGuid():N}.png");
        CaptureOutputService.SavePng(_previewBitmap, temp);
        return temp;
    }

    private string? GetPreparedToastDragFilePath()
    {
        if (!string.IsNullOrWhiteSpace(_dragTempFilePath) && File.Exists(_dragTempFilePath))
            return _dragTempFilePath;

        if (_dragTempFileTask?.IsCompletedSuccessfully == true)
        {
            var path = _dragTempFileTask.Result;
            if (File.Exists(path))
            {
                _dragTempFilePath = path;
                return path;
            }
        }

        StartToastDragTempWarmup();
        return null;
    }

    private void QueueToastDragTempWarmup()
    {
        if (_savedFilePath is not null || _previewBitmap is null)
            return;

        _ = TryPostToToastDispatcher(
            StartToastDragTempWarmup,
            DispatcherPriority.Background,
            "toast.drag-warmup-post");
    }

    private void StartToastDragTempWarmup()
    {
        if (_dragTempFileTask is not null ||
            _savedFilePath is not null ||
            _previewBitmap is null ||
            _isClosed)
        {
            return;
        }

        Bitmap previewCopy;
        try
        {
            previewCopy = new Bitmap(_previewBitmap);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("toast.drag-warmup.clone", $"Failed to prepare toast drag image: {ex.Message}", ex);
            return;
        }

        var tempPath = Path.Combine(Path.GetTempPath(), $"oddsnap_toast_drag_{Guid.NewGuid():N}.png");
        _dragTempFileTask = Task.Run(() =>
        {
            using (previewCopy)
            {
                CaptureOutputService.SavePng(previewCopy, tempPath);
            }

            return tempPath;
        });

        _ = _dragTempFileTask.ContinueWith(task =>
        {
            if (!TryPostToToastDispatcher(() =>
            {
                if (task.IsCompletedSuccessfully && !_isClosed)
                {
                    _dragTempFilePath = task.Result;
                    return;
                }

                TryDeleteToastDragTempFile(tempPath, "toast.drag-warmup.cleanup");
                if (task.Exception is not null)
                    AppDiagnostics.LogWarning("toast.drag-warmup", $"Failed to prepare toast drag file: {task.Exception.GetBaseException().Message}", task.Exception.GetBaseException());
            }, DispatcherPriority.Background, "toast.drag-warmup-complete-post"))
            {
                TryDeleteToastDragTempFile(tempPath, "toast.drag-warmup.shutdown");
                if (task.Exception is not null)
                    AppDiagnostics.LogWarning("toast.drag-warmup", $"Failed to prepare toast drag file: {task.Exception.GetBaseException().Message}", task.Exception.GetBaseException());
            }
        });
    }

    private static void TryDeleteToastDragTempFile(string path, string diagnosticKey)
    {
        try
        {
            if (File.Exists(path))
                File.Delete(path);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning(diagnosticKey, $"Failed to delete temporary drag file {Path.GetFileName(path)}: {ex.Message}", ex);
        }
    }

    private static bool ShouldSaveToastDragFileSynchronously(Bitmap bitmap) =>
        (long)bitmap.Width * bitmap.Height <= MaxSynchronousDragPngPixels;

    private void ShowToastOpenError(string message)
    {
        Show(ToastSpec.Error("Open failed", message, _savedFilePath));
    }

    private void ShowToastDragError(string message)
    {
        Show(ToastSpec.Error("Drag failed", message, _savedFilePath));
    }

    private void OnLoaded(object sender, RoutedEventArgs e)
    {
        QueueEntryAfterFirstComposedFrame();
    }

    internal void PrepareForShow()
    {
        _placementMonitor = WindowPlacement.AreaUnderMouse();
        WindowPlacement.MoveTo(this, _placementMonitor);
        UpdateLayout();
        UpdateRootClip();

        var width = GetPreparedWidth();
        var height = GetPreparedHeight();
        _placementPosition = _position;
        PrepareStackPlacement(this, height);
        var (targetLeft, targetTop, _, _, _) = PopupWindowHelper.GetPlacement(
            _placementPosition, width, height, PlacementArea, Edge, _stackOffset);

        BeginAnimation(OpacityProperty, null);
        BeginAnimation(LeftProperty, null);
        BeginAnimation(TopProperty, null);
        SlideTransform.BeginAnimation(TranslateTransform.XProperty, null);
        SlideTransform.BeginAnimation(TranslateTransform.YProperty, null);
        WindowPlacement.Put(this, targetLeft, targetTop);
        SlideTransform.X = 0;
        SlideTransform.Y = 0;
        RevealPreviewFrame(animateEntry: false);
        Root.Opacity = 1;
        OuterShell.Opacity = 1;
        Opacity = 1;
    }

    private double GetPreparedWidth()
    {
        if (ActualWidth > 0)
            return ActualWidth;

        OuterShell.Measure(new System.Windows.Size(double.PositiveInfinity, double.PositiveInfinity));
        return Math.Max(1, OuterShell.DesiredSize.Width);
    }

    private double GetPreparedHeight()
    {
        if (ActualHeight > 0)
            return ActualHeight;

        OuterShell.Measure(new System.Windows.Size(double.PositiveInfinity, double.PositiveInfinity));
        return Math.Max(1, OuterShell.DesiredSize.Height);
    }

    private void QueueEntryAfterFirstComposedFrame()
    {
        DetachEntryRenderingHandler();
        var entryToken = _toastStateVersion;
        EventHandler? rendered = null;
        rendered = (_, _) =>
        {
            DetachEntryRenderingHandler(rendered);
            _ = TryPostToToastDispatcher(() =>
            {
                if (_isClosed || _entryStarted || _toastStateVersion != entryToken || !IsLoaded)
                    return;

                _entryStarted = true;
                UpdateLayout();
                UpdateRootClip();
                ApplyPlacement(animateEntry: true, subtleEntry: false);

                if (!_isPinned)
                    RestartVisibleTimer(ToastDuration);
            }, DispatcherPriority.Render, "toast.entry-frame-post");
        };
        _entryRenderingHandler = rendered;

        _ = TryPostToToastDispatcher(() =>
        {
            if (!_isClosed && ReferenceEquals(_entryRenderingHandler, rendered))
                CompositionTarget.Rendering += rendered;
        }, DispatcherPriority.Render, "toast.entry-render-hook-post");
    }

    private void DetachEntryRenderingHandler(EventHandler? expectedHandler = null)
    {
        var handler = _entryRenderingHandler;
        if (handler is null)
            return;

        if (expectedHandler is not null && !ReferenceEquals(handler, expectedHandler))
            return;

        _entryRenderingHandler = null;
        CompositionTarget.Rendering -= handler;
    }

    private void CancelActiveToastState()
    {
        _toastStateVersion++;
        _entryStarted = false;
        DetachEntryRenderingHandler();
        _timer.Stop();
        _isHovered = false;
        _isDragging = false;
        _isDismissing = false;
        _isFading = false;
        _closeAfterOpacityAnimation = false;
        _resumeDismissOnMouseLeave = false;
        _isSavingPreview = false;
        _isOpeningAiRedirect = false;
        _isDeletingSavedFile = false;
        _isRunningOfficeAction = false;
        _restoreAutoDismissAfterOfficeAction = false;
        _officeMenuDismissTimer.Stop();
        _copyFeedbackTimer.Stop();
        _officeMenuMouseWasDown = false;
        if (_officeMenu?.IsOpen == true)
            _officeMenu.IsOpen = false;
        _officeMenu = null;
        if (IsMouseCaptured)
            ReleaseMouseCapture();
        SaveBtn.IsEnabled = true;
        AiRedirectBtn.IsEnabled = true;
        DeleteBtn.IsEnabled = true;
        OfficeBtn.IsEnabled = true;
        ShareBtn.IsEnabled = true;
        RefreshOverlayButtonLayout();
        StopDismissAnimationTimer();
        BeginAnimation(LeftProperty, null);
        BeginAnimation(TopProperty, null);
        BeginAnimation(OpacityProperty, null);
        Root.BeginAnimation(UIElement.OpacityProperty, null);
        OuterShell.BeginAnimation(UIElement.OpacityProperty, null);
        ImageArea.BeginAnimation(UIElement.OpacityProperty, null);
        ImageArea.Opacity = 1;
        ImageFrame.BeginAnimation(UIElement.OpacityProperty, null);
        ImageFrame.Opacity = 1;
        SlideTransform.BeginAnimation(TranslateTransform.XProperty, null);
        SlideTransform.BeginAnimation(TranslateTransform.YProperty, null);
        DragScale.BeginAnimation(ScaleTransform.ScaleXProperty, null);
        DragScale.BeginAnimation(ScaleTransform.ScaleYProperty, null);
        if (_dragBorderBrush is not null)
            OuterShell.BorderBrush = _dragBorderBrush;
        OuterShell.BorderThickness = _dragBorderThickness == default ? new Thickness(0) : _dragBorderThickness;
        ApplyStrokeFreeShell();
        _dragBorderBrush = null;
        _dragBorderThickness = default;
        Mouse.OverrideCursor = null;
    }

    private void ApplyPlacement(bool animateEntry, bool subtleEntry)
    {
        EnsurePlacementContext();
        var (targetLeft, targetTop, _, _, _) = PopupWindowHelper.GetPlacement(
            _placementPosition, ActualWidth, ActualHeight, PlacementArea, Edge, _stackOffset);

        BeginAnimation(LeftProperty, null);
        BeginAnimation(TopProperty, null);
        SlideTransform.BeginAnimation(TranslateTransform.XProperty, null);
        SlideTransform.BeginAnimation(TranslateTransform.YProperty, null);
        OuterShell.BeginAnimation(UIElement.OpacityProperty, null);
        WindowPlacement.Put(this, targetLeft, targetTop);
        SlideTransform.X = 0;
        SlideTransform.Y = 0;

        if (!animateEntry)
        {
            RevealPreviewFrame(animateEntry: false);
            Opacity = 1;
            Root.Opacity = 1;
            OuterShell.Opacity = 1;
            return;
        }

        RevealPreviewFrame(animateEntry: true);
        Root.Opacity = 1;
        BeginAnimation(OpacityProperty, null);
        Opacity = 1;
        OuterShell.Opacity = 1;
        OuterShell.BeginAnimation(UIElement.OpacityProperty, new DoubleAnimation
        {
            From = 0,
            To = 1,
            Duration = Motion.Ms(subtleEntry ? 100 : 140),
            EasingFunction = Motion.Ease(Motion.SmoothOut),
            FillBehavior = FillBehavior.Stop
        });
    }

    private void EnsurePlacementContext()
    {
        if (!_placementMonitor.IsEmpty)
            return;

        _placementMonitor = WindowPlacement.AreaUnderMouse();
        _placementPosition = _position;
    }

    private bool MatchesStack(System.Drawing.Rectangle monitor, OddSnap.Models.ToastPosition position) =>
        _placementPosition == position && _placementMonitor == monitor;

    private void ApplyStackPlacement(double offset)
    {
        _stackOffset = Math.Max(0, offset);
        if (_isClosed || !IsLoaded || _isDismissing)
            return;

        EnsurePlacementContext();
        UpdateLayout();
        var (targetLeft, targetTop, _, _, _) = PopupWindowHelper.GetPlacement(
            _placementPosition,
            GetPreparedWidth(),
            GetPreparedHeight(),
            PlacementArea,
            Edge,
            _stackOffset);

        BeginAnimation(LeftProperty, null);
        BeginAnimation(TopProperty, null);
        SlideTransform.BeginAnimation(TranslateTransform.XProperty, null);
        SlideTransform.BeginAnimation(TranslateTransform.YProperty, null);
        WindowPlacement.Put(this, targetLeft, targetTop);
        SlideTransform.X = 0;
        SlideTransform.Y = 0;
    }

    private void DismissAnimated()
    {
        if (!IsLoaded)
        {
            TryForceClose(force: true);
            return;
        }

        if (_fadeOutEnabled)
            FadeAway();
        else
            SlideAway();
    }

    private void RestartVisibleTimer(double seconds)
    {
        _timer.Stop();
        _timer.Interval = TimeSpan.FromSeconds(seconds);
        _secondsLeft = seconds;
        _visibleClock.Restart();
        _timer.Start();
    }

    private void CancelDismissForHover()
    {
        if (!_isFading && !_isDismissing)
            return;

        _resumeDismissOnMouseLeave = true;
        _isDismissing = false;
        _isFading = false;
        _closeAfterOpacityAnimation = false;
        StopDismissAnimationTimer();
        BeginAnimation(OpacityProperty, null);
        SlideTransform.BeginAnimation(TranslateTransform.XProperty, null);
        SlideTransform.BeginAnimation(TranslateTransform.YProperty, null);
        ApplyPlacement(animateEntry: false, subtleEntry: false); // back to its spot
    }

    private void FadeAway()
    {
        if (_isDismissing || _isFading)
            return;

        _resumeDismissOnMouseLeave = false;
        _isDismissing = true;
        _isFading = true;
        _timer.Stop();
        _closeAfterOpacityAnimation = true;
        StartDismissAnimation(Motion.Sec(_fadeOutSeconds), slide: false, 0, 0);
    }

    private void SlideAway()
    {
        if (_isDismissing) return;
        _resumeDismissOnMouseLeave = false;
        _isDismissing = true;
        _isFading = false;
        _timer.Stop();
        _closeAfterOpacityAnimation = true;

        var dur = Motion.Ms(150);
        var (dismissOffsetX, dismissOffsetY) = GetDismissOffset();
        StartDismissAnimation(dur, slide: true, dismissOffsetX, dismissOffsetY);
    }

    private void StartDismissAnimation(TimeSpan duration, bool slide, double offsetX, double offsetY)
    {
        StopDismissAnimationTimer();
        BeginAnimation(LeftProperty, null);
        BeginAnimation(TopProperty, null);
        BeginAnimation(OpacityProperty, null);
        OuterShell.BeginAnimation(UIElement.OpacityProperty, null);
        SlideTransform.BeginAnimation(TranslateTransform.XProperty, null);
        SlideTransform.BeginAnimation(TranslateTransform.YProperty, null);
        Opacity = 1;
        Root.Opacity = 1;
        OuterShell.Opacity = 1;
        SlideTransform.X = 0;
        SlideTransform.Y = 0;
        var dismissToken = _dismissAnimationToken;
        var (travelX, travelY) = slide
            ? ComputeDismissTravel(ActualWidth, ActualHeight, offsetX, offsetY)
            : (0, 0);

        // Leaving the screen needs no fade. With another screen or another preview in the way it would
        // slide across that, so move a little and fade instead.
        bool leavesScreen = slide && IsWayOutClear(travelX, travelY);
        if (slide && !leavesScreen)
            (travelX, travelY) = (Math.Sign(travelX) * ShortDismissTravel, Math.Sign(travelY) * ShortDismissTravel);

        // Everything moves and fades as one window. Animating only the content would leave its empty panel behind.
        if (travelX != 0)
            BeginAnimation(LeftProperty, CreateDismissAnimation(Left, Left + travelX, duration, slide));
        if (travelY != 0)
            BeginAnimation(TopProperty, CreateDismissAnimation(Top, Top + travelY, duration, slide));
        if (!leavesScreen)
            BeginAnimation(OpacityProperty, CreateDismissAnimation(1, 0, duration, slide));

        StartDismissCloseTimer(duration, dismissToken);
    }

    private static DoubleAnimationUsingKeyFrames CreateDismissAnimation(double from, double to, TimeSpan duration, bool slide)
    {
        var animation = new DoubleAnimationUsingKeyFrames { Duration = duration, FillBehavior = FillBehavior.HoldEnd };
        animation.KeyFrames.Add(new DiscreteDoubleKeyFrame(from, KeyTime.FromTimeSpan(TimeSpan.Zero)));
        // Things that leave speed up, but start moving right away.
        animation.KeyFrames.Add(slide
            ? new SplineDoubleKeyFrame(to, KeyTime.FromTimeSpan(duration), new KeySpline(0.4, 0.1, 1, 0.7))
            : new EasingDoubleKeyFrame(to, KeyTime.FromTimeSpan(duration), Motion.SmoothInOut));
        PageTransition.UseScreenRefreshRate(animation);
        return animation;
    }

    private bool IsWayOutClear(double travelX, double travelY)
    {
        if (travelY != 0 && _stackOffset > 0)
            return false;
        if (!User32.GetWindowRect(new WindowInteropHelper(this).Handle, out var rect))
            return true;

        var dpi = VisualTreeHelper.GetDpi(this);
        var destination = rect.ToRectangle();
        destination.Offset((int)(travelX * dpi.DpiScaleX), (int)(travelY * dpi.DpiScaleY));
        return !MonitorAreas.All().Any(monitor => monitor.Bounds.IntersectsWith(destination));
    }

    internal static (double X, double Y) ComputeDismissTravel(
        double actualWidth,
        double actualHeight,
        double offsetX,
        double offsetY)
    {
        var travelX = offsetX == 0 ? 0 : Math.Sign(offsetX) * (Math.Max(0, actualWidth) + 24);
        var travelY = offsetY == 0 ? 0 : Math.Sign(offsetY) * (Math.Max(0, actualHeight) + 24);
        return (travelX, travelY);
    }

    /// <summary>Whatever has left the screen has to be closed, or it would invisibly keep its place in the stack.</summary>
    private void StartDismissCloseTimer(TimeSpan duration, int dismissToken)
    {
        StopDismissCloseTimer();

        if (duration == TimeSpan.Zero)
        {
            if (dismissToken == _dismissAnimationToken && _closeAfterOpacityAnimation)
                TryForceClose(force: true);
            return;
        }

        var closeTimer = new DispatcherTimer { Interval = duration + TimeSpan.FromMilliseconds(80) };
        closeTimer.Tick += (_, _) =>
        {
            closeTimer.Stop();
            if (ReferenceEquals(_dismissCloseTimer, closeTimer))
                _dismissCloseTimer = null;

            if (dismissToken == _dismissAnimationToken && _closeAfterOpacityAnimation)
                TryForceClose(force: true);
        };
        _dismissCloseTimer = closeTimer;
        closeTimer.Start();
    }

    private void StopDismissCloseTimer()
    {
        var closeTimer = _dismissCloseTimer;
        _dismissCloseTimer = null;
        closeTimer?.Stop();
    }

    private void StopDismissAnimationTimer()
    {
        _dismissAnimationToken++;
        StopDismissCloseTimer();
        BeginAnimation(OpacityProperty, null);
        BeginAnimation(LeftProperty, null);
        BeginAnimation(TopProperty, null);
        OuterShell.BeginAnimation(UIElement.OpacityProperty, null);
    }

    internal void RequestDismiss(bool force = false)
    {
        if (force)
        {
            TryForceClose(force: true);
            return;
        }

        if (_isPinned)
            return;

        if (Dispatcher.CheckAccess())
            DismissAnimated();
        else
            _ = TryPostToToastDispatcher(
                DismissAnimated,
                DispatcherPriority.Background,
                "toast.request-dismiss-post");
    }

    private bool TryForceClose(bool force = false)
    {
        RunOnClosedCleanup("toast.force-close.stop-timer", () => _timer.Stop());
        _resumeDismissOnMouseLeave = false;
        if (_isPinned && !force)
            return false;

        HideToastSurfaceForClose();
        RunOnClosedCleanup("toast.force-close.stop-dismiss-animation", StopDismissAnimationTimer);

        if (_current == this) _current = null;
        try
        {
            Close();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("toast.force-close", ex.Message, ex);
        }

        return true;
    }

    private void HideToastSurfaceForClose()
    {
        var handle = new WindowInteropHelper(this).Handle;
        if (handle != IntPtr.Zero)
            User32.ShowWindow(handle, User32.SW_HIDE);

        BeginAnimation(OpacityProperty, null);
        OuterShell.BeginAnimation(UIElement.OpacityProperty, null);
        Opacity = 0;
        OuterShell.Opacity = 0;
        Visibility = System.Windows.Visibility.Hidden;
    }

    protected override void OnClosed(EventArgs e)
    {
        _isClosed = true;
        RunOnClosedCleanup("toast.closed.stop-timer", () => _timer.Stop());
        RunOnClosedCleanup("toast.closed.stop-office-menu-timer", () => _officeMenuDismissTimer.Stop());
        RunOnClosedCleanup("toast.closed.stop-copy-feedback-timer", () => _copyFeedbackTimer.Stop());
        RunOnClosedCleanup("toast.closed.close-office-menu", () =>
        {
            if (_officeMenu?.IsOpen == true)
                _officeMenu.IsOpen = false;
        });
        RunOnClosedCleanup("toast.closed.stop-dismiss-animation", StopDismissAnimationTimer);
        RunOnClosedCleanup("toast.closed.detach-entry-rendering", () => DetachEntryRenderingHandler());
        if (_current == this) _current = null;
        OnToastClosed(this);
        RunOnClosedCleanup("toast.closed.delete-drag-temp", () =>
        {
            if (_dragTempFileWasDropped)
                Services.OfficeExportService.ScheduleTemporaryOpenWithCleanup(_dragTempFilePath);
            else if (!string.IsNullOrWhiteSpace(_dragTempFilePath))
                TryDeleteToastDragTempFile(_dragTempFilePath, "toast.closed.delete-drag-temp");
        });
        RunOnClosedCleanup("toast.closed.dispose-preview", () => _previewBitmap?.Dispose());
        _previewBitmap = null;
        RunOnClosedCleanup("toast.closed.clear-preview-source", () => PreviewImage.Source = null);
        RunOnClosedCleanup("toast.closed.clear-inline-source", () => InlinePreviewImage.Source = null);
        base.OnClosed(e);
    }

    private static void RunOnClosedCleanup(string diagnosticKey, Action cleanup)
    {
        try
        {
            cleanup();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning(diagnosticKey, ex.Message, ex);
        }
    }

    private static (double x, double y) GetDismissOffset() => _position switch
    {
        OddSnap.Models.ToastPosition.Left => (-56, 0),
        OddSnap.Models.ToastPosition.TopLeft => (0, -32),
        OddSnap.Models.ToastPosition.TopRight => (0, -32),
        _ => (56, 0)
    };

}
