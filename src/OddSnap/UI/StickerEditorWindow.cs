using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using OddSnap.Helpers;
using OddSnap.Services;
using Wpf.Ui.Controls;
using Button = Wpf.Ui.Controls.Button;
using HorizontalAlignment = System.Windows.HorizontalAlignment;
using Orientation = System.Windows.Controls.Orientation;
using TextBlock = System.Windows.Controls.TextBlock;

namespace OddSnap.UI;

/// <summary>Corrects a sticker: paint back what was cut off by mistake, erase what should not be there.</summary>
internal sealed class StickerEditorWindow : Window
{
    private const double SmallestBrush = 6, LargestBrush = 240;

    private readonly StickerCanvas _canvas;
    private readonly Button _bringBack, _erase, _undo, _redo, _save, _saveCopy;
    private readonly Slider _size = new() { Minimum = SmallestBrush, Maximum = LargestBrush, Width = 160, VerticalAlignment = VerticalAlignment.Center };
    private readonly bool _outlineBefore, _shadowBefore;

    /// <summary>The sticker with its changes.</summary>
    public StickerDocument Sticker { get; }

    /// <summary>The file it belongs to.</summary>
    public string Path { get; }

    public bool Saved { get; private set; }

    /// <summary>Keep the old one too.</summary>
    public bool AsCopy { get; private set; }

    public StickerEditorWindow(StickerDocument sticker, string path)
    {
        Sticker = sticker;
        Path = path;
        (_outlineBefore, _shadowBefore) = (sticker.Outline, sticker.Shadow);
        Title = T("Edit sticker");
        Width = 940;
        Height = 720;
        MinWidth = 820;
        MinHeight = 480;
        WindowStartupLocation = WindowStartupLocation.CenterScreen;
        FontFamily = UiChrome.UiFontFamily;
        SetResourceReference(BackgroundProperty, "SolidBackgroundFillColorBaseBrush");
        SetResourceReference(ForegroundProperty, "TextFillColorPrimaryBrush");

        _canvas = new StickerCanvas(sticker);
        AutomationProperties.SetName(_canvas, T("Sticker"));
        _canvas.Changed += Update;
        _canvas.BrushSizeWanted += size => _size.Value = size;

        _bringBack = WindowParts.Tool(SymbolRegular.PaintBrush20, "Bring back", "B", () => Choose(bringBack: true), showText: true);
        _erase = WindowParts.Tool(SymbolRegular.Eraser20, "Erase", "E", () => Choose(bringBack: false), showText: true);
        if (!sticker.HasSource)
        {
            _bringBack.IsEnabled = false;
        }

        var sizeLabel = new TextBlock { Text = T("Brush size"), FontSize = 14, VerticalAlignment = VerticalAlignment.Center };
        _size.ValueChanged += (_, _) => _canvas.BrushSize = _size.Value;
        _size.Value = 44;
        AutomationProperties.SetName(_size, T("Brush size"));
        _size.ToolTip = T("Ctrl and scroll");
        _undo = WindowParts.Tool(SymbolRegular.ArrowUndo20, "Undo", "Ctrl+Z", _canvas.Undo);
        _redo = WindowParts.Tool(SymbolRegular.ArrowRedo20, "Redo", "Ctrl+Y", _canvas.Redo);
        var fit = WindowParts.Tool(SymbolRegular.ZoomFit20, "Fit to window", "Ctrl+0", _canvas.Fit);
        var tools = new Grid
        {
            Margin = new Thickness(24, 12, 24, 12),
            Children =
            {
                WindowParts.Row(8, _bringBack, _erase, sizeLabel, _size),
                WindowParts.Row(8, fit, _undo, _redo),
            },
        };

        ((FrameworkElement)tools.Children[1]).HorizontalAlignment = HorizontalAlignment.Right;

        _save = WindowParts.Answer("Save", () => Save(copy: false), does: true, tip: HotkeyFormatter.Shown("Ctrl+S"));
        _saveCopy = WindowParts.Answer("Save as new", () => Save(copy: true), tip: HotkeyFormatter.Shown("Ctrl+Shift+S"));
        var looks = new StackPanel { Orientation = Orientation.Horizontal };
        // Without the picture, an outline it already has would get another one around it.
        if (sticker.HasSource)
        {
            looks.Children.Add(Switch("Outline", sticker.Outline, on => sticker.Outline = on));
            looks.Children.Add(Switch("Shadow", sticker.Shadow, on => sticker.Shadow = on));
        }
        else
        {
            var note = new TextBlock { Text = T("This sticker was saved without its original picture, so parts can only be erased."), FontSize = 12, Width = 380, TextWrapping = TextWrapping.Wrap, VerticalAlignment = VerticalAlignment.Center };
            note.SetResourceReference(ForegroundProperty, "TextFillColorSecondaryBrush");
            looks.Children.Add(note);
        }

        var footer = WindowParts.Footer(looks, WindowParts.Answer("Cancel", Close, cancels: true), _saveCopy, _save);
        DockPanel.SetDock(footer, Dock.Bottom);
        DockPanel.SetDock(tools, Dock.Top);
        var layout = new DockPanel { Children = { footer, tools, _canvas } };
        Content = layout;

        PreviewKeyDown += OnKey;
        PreviewKeyUp += (_, e) =>
        {
            if (e.Key == Key.Space)
                _canvas.SetSpace(false);
        };
        Deactivated += (_, _) => _canvas.SetSpace(false);
        Loaded += (_, _) => _canvas.Focus();
        LocalizationService.ApplyTo(this);
        WindowReveal.ShowWhenDrawn(this);
        OddSnapUiCaptureVisibility.Track(this);
        UiScale.ApplyToWindow(this, layout, scaleWindowBounds: true);
        OddSnapWindowChrome.BlendTitleBar(this);
        Closing += (_, e) => e.Cancel = !Saved && _save.IsEnabled && !ThemedConfirmDialog.Confirm(this, "Discard changes?", "Your changes to this image have not been saved.", "Discard", "Cancel");
        Choose(bringBack: sticker.HasSource);
        Update();
    }

    private static string T(string text) => LocalizationService.Translate(text);

    private StackPanel Switch(string name, bool on, Action<bool> changed)
    {
        var toggle = new ToggleSwitch { IsChecked = on, VerticalAlignment = VerticalAlignment.Center };
        void Change()
        {
            changed(toggle.IsChecked == true);
            _canvas.RefreshFinished();
            Update();
        }

        toggle.Checked += (_, _) => Change();
        toggle.Unchecked += (_, _) => Change();
        System.Windows.Automation.AutomationProperties.SetName(toggle, T(name));
        var label = new TextBlock { Text = T(name), FontSize = 14, Margin = new Thickness(8, 0, 20, 0), VerticalAlignment = VerticalAlignment.Center };
        label.MouseLeftButtonUp += (_, _) => toggle.IsChecked = toggle.IsChecked != true;
        return new StackPanel { Orientation = Orientation.Horizontal, Children = { toggle, label } };
    }

    internal void Choose(bool bringBack)
    {
        _canvas.BringsBack = bringBack && Sticker.HasSource;
        _bringBack.Appearance = _canvas.BringsBack ? ControlAppearance.Primary : ControlAppearance.Secondary;
        _erase.Appearance = _canvas.BringsBack ? ControlAppearance.Secondary : ControlAppearance.Primary;
        _canvas.InvalidateVisual();
    }

    private void Update()
    {
        _undo.IsEnabled = _canvas.CanUndo;
        _redo.IsEnabled = _canvas.CanRedo;
        _save.IsEnabled = _saveCopy.IsEnabled = _canvas.CanUndo || (Sticker.Outline, Sticker.Shadow) != (_outlineBefore, _shadowBefore);
    }

    private void OnKey(object sender, System.Windows.Input.KeyEventArgs e)
    {
        bool control = Keyboard.Modifiers.HasFlag(ModifierKeys.Control), shift = Keyboard.Modifiers.HasFlag(ModifierKeys.Shift);
        switch (e.Key)
        {
            case Key.Z when control && !shift: _canvas.Undo(); break;
            case Key.Z or Key.Y when control: _canvas.Redo(); break;
            case Key.S when control:
                if (_save.IsEnabled)
                    Save(copy: shift);
                break;
            case Key.D0 or Key.NumPad0 when control: _canvas.Fit(); break;
            case Key.B when Sticker.HasSource: Choose(bringBack: true); break;
            case Key.E: Choose(bringBack: false); break;
            case Key.OemOpenBrackets: _size.Value /= 1.2; break;
            case Key.OemCloseBrackets: _size.Value *= 1.2; break;
            case Key.Space when _canvas.IsKeyboardFocused: _canvas.SetSpace(true); break;
            default: return;
        }

        e.Handled = true;
    }

    private void Save(bool copy)
    {
        AsCopy = copy;
        Saved = true;
        Close();
    }
}
