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
    private readonly Slider _size = new() { Minimum = SmallestBrush, Maximum = LargestBrush, Width = 150, VerticalAlignment = VerticalAlignment.Center };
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

        _bringBack = Tool(SymbolRegular.PaintBrush24, "Bring back", "B", () => Choose(bringBack: true), showText: true);
        _erase = Tool(SymbolRegular.Eraser24, "Erase", "E", () => Choose(bringBack: false), showText: true);
        if (!sticker.HasSource)
        {
            _bringBack.IsEnabled = false;
        }

        var sizeLabel = new TextBlock { Text = T("Brush size"), FontSize = 13, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(14, 0, 10, 0) };
        _size.ValueChanged += (_, _) => _canvas.BrushSize = _size.Value;
        _size.Value = 44;
        AutomationProperties.SetName(_size, T("Brush size"));
        _size.ToolTip = T("Ctrl and scroll");
        _undo = Tool(SymbolRegular.ArrowUndo24, "Undo", "Ctrl+Z", _canvas.Undo);
        _redo = Tool(SymbolRegular.ArrowRedo24, "Redo", "Ctrl+Y", _canvas.Redo);
        var fit = Tool(SymbolRegular.ZoomFit24, "Fit to window", "Ctrl+0", _canvas.Fit);
        var tools = new Grid
        {
            Margin = new Thickness(24, 12, 18, 12),
            Children =
            {
                new StackPanel { Orientation = Orientation.Horizontal, Children = { _bringBack, _erase, sizeLabel, _size } },
                new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Right, Children = { fit, _undo, _redo } },
            },
        };

        _save = new Button { Content = T("Save"), Appearance = ControlAppearance.Primary, MinWidth = 104, Margin = new Thickness(8, 0, 0, 0), ToolTip = "Ctrl+S" };
        _save.Click += (_, _) => Save(copy: false);
        _saveCopy = new Button { Content = T("Save as new"), MinWidth = 104, Margin = new Thickness(8, 0, 0, 0), ToolTip = "Ctrl+Shift+S" };
        _saveCopy.Click += (_, _) => Save(copy: true);
        var cancel = new Button { Content = T("Cancel"), MinWidth = 88, IsCancel = true };
        cancel.Click += (_, _) => Close();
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

        var footer = new Border
        {
            Padding = new Thickness(24, 16, 24, 16),
            BorderThickness = new Thickness(0, 1, 0, 0),
            Child = new Grid { Children = { looks, new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Right, Children = { cancel, _saveCopy, _save } } } },
        };
        footer.SetResourceReference(Border.BorderBrushProperty, "DividerStrokeColorDefaultBrush");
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
        OddSnapUiCaptureVisibility.Track(this);
        WindowReveal.ShowWhenDrawn(this);
        UiScale.ApplyToWindow(this, layout, scaleWindowBounds: true);
        SourceInitialized += (_, _) =>
        {
            var hwnd = new System.Windows.Interop.WindowInteropHelper(this).Handle;
            Native.Dwm.TrySetImmersiveDarkMode(hwnd, Theme.IsDark);
            Native.Dwm.TryBlendTitleBar(hwnd, Theme.Contrast is null && TryFindResource("SolidBackgroundFillColorBaseBrush") is SolidColorBrush background
                ? background.Color
                : null);
        };
        Closing += (_, e) => e.Cancel = !Saved && _save.IsEnabled && !ThemedConfirmDialog.Confirm(this, "Discard changes?", "Your changes to this image have not been saved.", "Discard", "Cancel");
        Choose(bringBack: sticker.HasSource);
        Update();
    }

    private static string T(string text) => LocalizationService.Translate(text);

    private static Button Tool(SymbolRegular icon, string name, string key, Action clicked, bool showText = false)
    {
        var button = new Button { Icon = new SymbolIcon(icon), MinWidth = 40, Margin = new Thickness(0, 0, 6, 0), Content = showText ? T(name) : null, ToolTip = $"{T(name)} ({key})" };
        AutomationProperties.SetName(button, T(name));
        button.Click += (_, _) => clicked();
        return button;
    }

    private ToggleSwitch Switch(string name, bool on, Action<bool> changed)
    {
        var toggle = new ToggleSwitch { Content = T(name), IsChecked = on, Margin = new Thickness(0, 0, 20, 0), VerticalAlignment = VerticalAlignment.Center };
        void Change()
        {
            changed(toggle.IsChecked == true);
            _canvas.RefreshFinished();
            Update();
        }

        toggle.Checked += (_, _) => Change();
        toggle.Unchecked += (_, _) => Change();
        return toggle;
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
