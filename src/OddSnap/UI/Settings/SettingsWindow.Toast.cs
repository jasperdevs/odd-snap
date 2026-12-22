using System.IO;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Shapes;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;
using Color = System.Windows.Media.Color;
using KeyEventArgs = System.Windows.Input.KeyEventArgs;

namespace OddSnap.UI;

public partial class SettingsWindow
{
    private ToastButtonKind _selectedToastButton = ToastButtonKind.Close;
    private bool _toastButtonDragActive;
    private static readonly SolidColorBrush FreeSlotFill = Theme.Brush(System.Windows.Media.Color.FromArgb(0x40, 0xFF, 0xFF, 0xFF));
    // A click picks a button up (its free spots appear); clicking a spot puts it there.
    private bool _toastButtonPicked;
    private ToastButtonSlot? _dragHoverSlot;
    private Border? _toastDragSource;
    private ToastButtonKind _toastDragButton;
    private System.Windows.Point _toastDragStart;
    private ToastButtonKind _selectedBeforePress;

    private AppSettings.ToastButtonLayoutSettings ToastButtons
    {
        get
        {
            _settingsService.Settings.ToastButtons ??= new AppSettings.ToastButtonLayoutSettings();
            return _settingsService.Settings.ToastButtons;
        }
    }

    private void LoadToastButtonLayoutDesigner()
    {
        RefreshToastButtonLayoutDesigner();
    }

    private (Border Button, System.Windows.Controls.Image Icon, ToastButtonKind Kind)[] ToastLayoutButtons =>
    [
        (ToastLayoutCloseBtn, ToastLayoutCloseIcon, ToastButtonKind.Close),
        (ToastLayoutPinBtn, ToastLayoutPinIcon, ToastButtonKind.Pin),
        (ToastLayoutSaveBtn, ToastLayoutSaveIcon, ToastButtonKind.Save),
        (ToastLayoutCopyBtn, ToastLayoutCopyIcon, ToastButtonKind.Copy),
        (ToastLayoutShareBtn, ToastLayoutShareIcon, ToastButtonKind.Share),
        (ToastLayoutEditBtn, ToastLayoutEditIcon, ToastButtonKind.Edit),
        (ToastLayoutFloatBtn, ToastLayoutFloatIcon, ToastButtonKind.Float),
        (ToastLayoutOfficeBtn, ToastLayoutOfficeIcon, ToastButtonKind.Office),
        (ToastLayoutAiRedirectBtn, ToastLayoutAiRedirectIcon, ToastButtonKind.AiRedirect),
        (ToastLayoutDeleteBtn, ToastLayoutDeleteIcon, ToastButtonKind.Delete),
        .. _toastLayoutExtras ??= ToastButtonLayout.Extras.Select(CreateToastLayoutButton).ToArray(),
    ];

    private (Border Button, System.Windows.Controls.Image Icon, ToastButtonKind Kind)[]? _toastLayoutExtras;

    private (Border, System.Windows.Controls.Image, ToastButtonKind) CreateToastLayoutButton(ToastButtonKind kind)
    {
        var icon = new System.Windows.Controls.Image { Width = 20, Height = 20, Stretch = Stretch.Uniform, HorizontalAlignment = System.Windows.HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
        RenderOptions.SetBitmapScalingMode(icon, BitmapScalingMode.HighQuality);
        var button = new Border { Width = 32, Height = 32, AllowDrop = true, Tag = kind.ToString(), Child = icon };
        button.MouseLeftButtonDown += ToastLayoutButton_MouseLeftButtonDown;
        button.MouseMove += ToastLayoutButton_MouseMove;
        button.MouseLeftButtonUp += ToastLayoutButton_MouseLeftButtonUp;
        button.DragEnter += ToastLayoutButton_DragEnter;
        button.Drop += ToastLayoutButton_Drop;
        ((System.Windows.Controls.Panel)ToastLayoutDeleteBtn.Parent).Children.Add(button);
        return (button, icon, kind);
    }

    private void RefreshToastButtonLayoutDesigner()
    {
        var selectionText = _toastButtonDragActive
            ? string.Format(LocalizationService.Translate("Moving {0}. Drop it on a spot on the preview, or on the right to take it off."), LocalizationService.Translate(FormatToastButtonLabel(_selectedToastButton)))
            : string.Format(LocalizationService.Translate("Selected: {0}"), LocalizationService.Translate(FormatToastButtonLabel(_selectedToastButton)));
        ToastLayoutSelectionText.Text = selectionText;
        ToastLayoutSelectionText.ToolTip = selectionText;
        AutomationProperties.SetHelpText(ToastLayoutSelectionText, selectionText);
        foreach (var (button, icon, kind) in ToastLayoutButtons)
            UpdateToastLayoutButton(button, icon, kind);
        UpdateToastLayoutSlot(ToastSlotTopLeft, ToastButtonSlot.TopLeft);
        UpdateToastLayoutSlot(ToastSlotTopInnerLeft, ToastButtonSlot.TopInnerLeft);
        UpdateToastLayoutSlot(ToastSlotTopInnerRight, ToastButtonSlot.TopInnerRight);
        UpdateToastLayoutSlot(ToastSlotTopRight, ToastButtonSlot.TopRight);
        UpdateToastLayoutSlot(ToastSlotBottomLeft, ToastButtonSlot.BottomLeft);
        UpdateToastLayoutSlot(ToastSlotBottomInnerLeft, ToastButtonSlot.BottomInnerLeft);
        UpdateToastLayoutSlot(ToastSlotBottomInnerRight, ToastButtonSlot.BottomInnerRight);
        UpdateToastLayoutSlot(ToastSlotTopCenter, ToastButtonSlot.TopCenter);
        UpdateToastLayoutSlot(ToastSlotBottomCenter, ToastButtonSlot.BottomCenter);
        UpdateToastLayoutSlot(ToastSlotBottomRight, ToastButtonSlot.BottomRight);
        RefreshToastHiddenShelf();
    }

    private void UpdateToastLayoutButton(Border border, System.Windows.Controls.Image icon, ToastButtonKind button)
    {
        var label = FormatToastButtonLabel(button);
        var translatedLabel = LocalizationService.Translate(label);
        border.Focusable = true;
        border.ToolTip = string.Format(LocalizationService.Translate("{0}: drag it to move it"), translatedLabel);
        AutomationProperties.SetName(border, string.Format(LocalizationService.Translate("{0} button"), translatedLabel));
        AutomationProperties.SetHelpText(border, LocalizationService.Translate("Press Enter or Space, then choose a spot."));
        border.KeyDown -= ToastLayoutButton_KeyDown;
        border.KeyDown += ToastLayoutButton_KeyDown;

        border.Visibility = ToastButtonLayout.IsVisible(ToastButtons, button) ? Visibility.Visible : Visibility.Collapsed;

        var placement = ToastButtonLayout.ToPlacement(ToastButtonLayout.GetSlot(ToastButtons, button));
        border.HorizontalAlignment = placement.horizontal;
        border.VerticalAlignment = placement.vertical;
        border.Margin = placement.margin;

        bool selected = _toastButtonPicked && button == _selectedToastButton;
        // Same look as on the real preview; the one being moved gets the accent ring.
        border.CornerRadius = new CornerRadius(4);
        border.SetResourceReference(Border.BackgroundProperty, "SolidBackgroundFillColorQuarternaryBrush");
        border.SetResourceReference(Border.BorderBrushProperty, selected ? "AccentFillColorDefaultBrush" : "ControlStrokeColorDefaultBrush");
        border.BorderThickness = selected ? new Thickness(2) : Look.Outline;
        border.Opacity = ToastButtonLayout.IsVisible(ToastButtons, button)
            ? (_toastButtonDragActive && button == _toastDragButton ? 0.18 : 1)
            : 0.45;
        icon.Source = Helpers.FluentIcons.GetImage(ToastButtonLayout.GetIcon(button), GetToastLayoutIconColor(), selected);
    }

    private void UpdateToastLayoutSlot(Border slotBorder, ToastButtonSlot slot)
    {
        var label = FormatToastSlotLabel(slot);
        slotBorder.Focusable = true;
        slotBorder.ToolTip = string.Format(LocalizationService.Translate("Put the selected button here ({0})"), LocalizationService.Translate(label));
        AutomationProperties.SetName(slotBorder, string.Format(LocalizationService.Translate("{0} spot"), LocalizationService.Translate(label)));
        AutomationProperties.SetHelpText(slotBorder, LocalizationService.Translate("Press Enter or Space to put the selected button here."));
        slotBorder.KeyDown -= ToastLayoutSlot_KeyDown;
        slotBorder.KeyDown += ToastLayoutSlot_KeyDown;

        bool selectedTarget = _dragHoverSlot == slot;
        var placement = ToastButtonLayout.ToPlacement(slot);
        slotBorder.HorizontalAlignment = placement.horizontal;
        slotBorder.VerticalAlignment = placement.vertical;
        slotBorder.Margin = placement.margin;

        // Free spots only matter while a button is being moved. Hidden, not collapsed: dragging hit-tests them.
        slotBorder.Visibility = _toastButtonPicked || _toastButtonDragActive ? Visibility.Visible : Visibility.Collapsed;
        slotBorder.CornerRadius = new CornerRadius(4);
        if (selectedTarget)
            slotBorder.SetResourceReference(Border.BackgroundProperty, "SubtleFillColorSecondaryBrush");
        else
            slotBorder.Background = FreeSlotFill;
        if (selectedTarget)
            slotBorder.SetResourceReference(Border.BorderBrushProperty, "AccentFillColorDefaultBrush");
        else
            slotBorder.BorderBrush = System.Windows.Media.Brushes.White;
        slotBorder.BorderThickness = selectedTarget ? new Thickness(2) : new Thickness(1);
        slotBorder.Opacity = 1;
    }

    private void ToastLayoutButton_MouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        e.Handled = true;
        if (sender is not Border border || border.Tag is not string raw)
            return;

        var clickedButton = ParseToastButton(raw);
        _selectedBeforePress = _selectedToastButton;
        _selectedToastButton = clickedButton;
        _toastDragSource = border;
        _toastDragButton = clickedButton;
        _toastDragStart = e.GetPosition(this);
        border.CaptureMouse();
        RefreshToastButtonLayoutDesigner();
    }

    private void ToastLayoutButton_MouseMove(object sender, System.Windows.Input.MouseEventArgs e)
    {
        UpdateToastDrag(e.GetPosition(this), e.LeftButton);
    }

    private void ToastLayoutButton_MouseLeftButtonUp(object sender, MouseButtonEventArgs e)
    {
        if (sender is Border border)
            border.ReleaseMouseCapture();

        if (_toastDragSource is null)
            return;

        var pos = e.GetPosition(this);
        if (_toastButtonDragActive)
        {
            if (TryApplyToastDropAt(pos))
            {
                ClearToastPointerState();
                RefreshToastButtonLayoutDesigner();
                return;
            }
        }
        else
        {
            _toastButtonPicked = !_toastButtonPicked || _toastDragButton != _selectedBeforePress;
        }

        ClearToastPointerState();
        RefreshToastButtonLayoutDesigner();
    }

    private void ToastLayoutSlot_DragEnter(object sender, System.Windows.DragEventArgs e)
    {
        if (!e.Data.GetDataPresent(System.Windows.DataFormats.Text) || sender is not Border border || border.Tag is not string raw)
            return;

        _dragHoverSlot = ParseToastSlot(raw);
        e.Effects = System.Windows.DragDropEffects.Move;
        RefreshToastButtonLayoutDesigner();
    }

    private void ToastLayoutSlot_DragOver(object sender, System.Windows.DragEventArgs e)
    {
        if (!e.Data.GetDataPresent(System.Windows.DataFormats.Text) || sender is not Border border || border.Tag is not string raw)
            return;

        _dragHoverSlot = ParseToastSlot(raw);
        e.Effects = System.Windows.DragDropEffects.Move;
        e.Handled = true;
        RefreshToastButtonLayoutDesigner();
    }

    private void ToastLayoutSlot_Drop(object sender, System.Windows.DragEventArgs e)
    {
        if (!TryGetDraggedToastButton(e, out var draggedButton) ||
            sender is not Border border ||
            border.Tag is not string raw)
            return;

        _selectedToastButton = draggedButton;
        MoveSelectedButtonToSlot(ParseToastSlot(raw));
        _dragHoverSlot = null;
        _toastButtonDragActive = false;
        RefreshToastButtonLayoutDesigner();
    }

    private void ToastLayoutSlot_DragLeave(object sender, System.Windows.DragEventArgs e)
    {
        _dragHoverSlot = null;
        RefreshToastButtonLayoutDesigner();
    }

    private void ToastLayoutSlot_MouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        e.Handled = true;
        if (sender is not Border border || border.Tag is not string raw)
            return;

        MoveSelectedButtonToSlot(ParseToastSlot(raw));
    }

    private void ToastLayoutButton_KeyDown(object sender, KeyEventArgs e)
    {
        if (!IsToastLayoutActivationKey(e) || sender is not Border border || border.Tag is not string raw)
            return;

        e.Handled = true;
        var button = ParseToastButton(raw);
        _toastButtonPicked = !_toastButtonPicked || button != _selectedToastButton;
        _selectedToastButton = button;

        RefreshToastButtonLayoutDesigner();
    }

    private void ToastLayoutSlot_KeyDown(object sender, KeyEventArgs e)
    {
        if (!IsToastLayoutActivationKey(e) || sender is not Border border || border.Tag is not string raw)
            return;

        e.Handled = true;
        MoveSelectedButtonToSlot(ParseToastSlot(raw));
    }

    private void ToastLayoutButton_DragEnter(object sender, System.Windows.DragEventArgs e)
    {
        if (!e.Data.GetDataPresent(System.Windows.DataFormats.Text))
            return;
        e.Effects = System.Windows.DragDropEffects.Move;
    }

    private void ToastLayoutButton_Drop(object sender, System.Windows.DragEventArgs e)
    {
        if (!TryGetDraggedToastButton(e, out var draggedButton) ||
            sender is not Border border ||
            border.Tag is not string raw)
            return;

        _selectedToastButton = draggedButton;
        MoveSelectedButtonToButton(ParseToastButton(raw));
    }

    private void ToastShelf_DragEnter(object sender, System.Windows.DragEventArgs e)
    {
        if (!e.Data.GetDataPresent(System.Windows.DataFormats.Text))
            return;

        ToastHiddenShelf.SetResourceReference(Border.BorderBrushProperty, "AccentFillColorDefaultBrush");
        e.Effects = System.Windows.DragDropEffects.Move;
    }

    private void ToastShelf_DragOver(object sender, System.Windows.DragEventArgs e)
    {
        if (!e.Data.GetDataPresent(System.Windows.DataFormats.Text))
            return;

        ToastHiddenShelf.SetResourceReference(Border.BorderBrushProperty, "AccentFillColorDefaultBrush");
        e.Effects = System.Windows.DragDropEffects.Move;
        e.Handled = true;
    }

    private void ToastShelf_DragLeave(object sender, System.Windows.DragEventArgs e)
    {
        ToastHiddenShelf.SetResourceReference(Border.BorderBrushProperty, "CardStrokeColorDefaultBrush");
    }

    private void ToastShelf_Drop(object sender, System.Windows.DragEventArgs e)
    {
        if (!TryGetDraggedToastButton(e, out var button))
            return;

        _selectedToastButton = button;
        HideSelectedButton();
        ToastHiddenShelf.SetResourceReference(Border.BorderBrushProperty, "CardStrokeColorDefaultBrush");
        _toastButtonDragActive = false;
        _dragHoverSlot = null;
        RefreshToastButtonLayoutDesigner();
    }

    private void ToastHiddenShelf_KeyDown(object sender, KeyEventArgs e)
    {
        if (!IsToastLayoutActivationKey(e))
            return;

        e.Handled = true;
        HideSelectedButton();
    }

    private void ResetToastButtonsBtn_Click(object sender, RoutedEventArgs e)
    {
        _settingsService.Settings.ToastButtons = new AppSettings.ToastButtonLayoutSettings();
        _settingsService.Save();
        ToastWindow.SetButtonLayout(ToastButtons);
        _dragHoverSlot = null;
        _toastButtonDragActive = false;
        LoadToastButtonLayoutDesigner();
    }

    private static ToastButtonKind ParseToastButton(string raw)
        => Enum.TryParse<ToastButtonKind>(raw, out var button) ? button : ToastButtonKind.Close;

    private static bool TryGetDraggedToastButton(
        System.Windows.DragEventArgs e,
        out ToastButtonKind button)
    {
        if (e.Data.GetDataPresent(System.Windows.DataFormats.Text) &&
            e.Data.GetData(System.Windows.DataFormats.Text) is string raw &&
            Enum.TryParse(raw, ignoreCase: false, out button) &&
            Enum.IsDefined(button))
            return true;

        button = default;
        return false;
    }

    private static ToastButtonSlot ParseToastSlot(string raw) => raw switch
    {
        "TopInnerLeft" => ToastButtonSlot.TopInnerLeft,
        "TopInnerRight" => ToastButtonSlot.TopInnerRight,
        "TopRight" => ToastButtonSlot.TopRight,
        "BottomLeft" => ToastButtonSlot.BottomLeft,
        "BottomInnerLeft" => ToastButtonSlot.BottomInnerLeft,
        "BottomInnerRight" => ToastButtonSlot.BottomInnerRight,
        "TopCenter" => ToastButtonSlot.TopCenter,
        "BottomCenter" => ToastButtonSlot.BottomCenter,
        "BottomRight" => ToastButtonSlot.BottomRight,
        _ => ToastButtonSlot.TopLeft
    };

    private void RefreshToastHiddenShelf()
    {
        ToastHiddenShelf.Focusable = true;
        ToastHiddenShelf.ToolTip = LocalizationService.Translate("Drag a button here to take it off the preview.");
        AutomationProperties.SetName(ToastHiddenShelf, LocalizationService.Translate("More buttons"));
        AutomationProperties.SetHelpText(ToastHiddenShelf, LocalizationService.Translate("Press Enter or Space to take the selected button off the preview."));
        ToastHiddenShelf.KeyDown -= ToastHiddenShelf_KeyDown;
        ToastHiddenShelf.KeyDown += ToastHiddenShelf_KeyDown;

        ToastHiddenShelf.SetResourceReference(Border.BorderBrushProperty, "CardStrokeColorDefaultBrush");
        ToastHiddenShelfDropCue.Visibility = Visibility.Collapsed;
        ToastHiddenButtonsPanel.Children.Clear();

        foreach (var (_, _, button) in ToastLayoutButtons)
        {
            if (ToastButtonLayout.IsVisible(ToastButtons, button))
                continue;

            ToastHiddenButtonsPanel.Children.Add(CreateHiddenToastButtonChip(button));
        }

        ToastHiddenShelfEmpty.Visibility = ToastHiddenButtonsPanel.Children.Count == 0
            ? Visibility.Visible
            : Visibility.Collapsed;
    }

    private Border CreateHiddenToastButtonChip(ToastButtonKind button)
    {
        var label = FormatToastButtonLabel(button);
        var translatedLabel = LocalizationService.Translate(label);
        var chip = new Border
        {
            Width = 32,
            Height = 32,
            CornerRadius = new CornerRadius(4),
            Margin = new Thickness(0, 0, 8, 8),
            BorderThickness = Look.Outline,
            Focusable = true,
            ToolTip = string.Format(LocalizationService.Translate("{0}: drag it onto the preview to add it"), translatedLabel),
            Tag = button.ToString()
        };

        chip.SetResourceReference(Border.BackgroundProperty, "ControlFillColorDefaultBrush");
        chip.SetResourceReference(Border.BorderBrushProperty, "ControlStrokeColorDefaultBrush");
        AutomationProperties.SetName(chip, string.Format(LocalizationService.Translate("{0}, not on the preview"), translatedLabel));
        AutomationProperties.SetHelpText(chip, LocalizationService.Translate("Press Enter or Space, then choose a spot."));

        chip.Child = BuildToastButtonIcon(button);

        chip.MouseLeftButtonDown += ToastHiddenButton_MouseLeftButtonDown;
        chip.MouseMove += ToastHiddenButton_MouseMove;
        chip.MouseLeftButtonUp += ToastHiddenButton_MouseLeftButtonUp;
        chip.KeyDown += ToastHiddenButton_KeyDown;
        return chip;
    }

    private void ToastHiddenButton_KeyDown(object sender, KeyEventArgs e)
    {
        if (!IsToastLayoutActivationKey(e) || sender is not Border border || border.Tag is not string raw)
            return;

        e.Handled = true;
        _selectedToastButton = ParseToastButton(raw);
        _toastButtonPicked = true;
        RefreshToastButtonLayoutDesigner();
    }

    private void ToastHiddenButton_MouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        e.Handled = true;
        if (sender is not Border border || border.Tag is not string raw)
            return;

        _selectedBeforePress = _selectedToastButton;
        _selectedToastButton = ParseToastButton(raw);
        _toastDragSource = border;
        _toastDragButton = _selectedToastButton;
        _toastDragStart = e.GetPosition(this);
        border.CaptureMouse();
        RefreshToastButtonLayoutDesigner();
    }

    private void ToastHiddenButton_MouseMove(object sender, System.Windows.Input.MouseEventArgs e)
        => UpdateToastDrag(e.GetPosition(this), e.LeftButton);

    private void ToastHiddenButton_MouseLeftButtonUp(object sender, MouseButtonEventArgs e)
        => ToastLayoutButton_MouseLeftButtonUp(sender, e);

    private void ClearToastPointerState()
    {
        _toastButtonDragActive = false;
        _dragHoverSlot = null;
        _toastDragSource = null;
        UpdateShelfHover(false);
        ToastDragGhost.Visibility = Visibility.Collapsed;
    }

    private bool TryApplyToastDropAt(System.Windows.Point pos)
    {
        if (IsPointOverElement(ToastHiddenShelf, pos))
        {
            HideSelectedButton();
            return true;
        }

        var button = HitTestToastButton(pos);
        if (button.HasValue)
        {
            MoveSelectedButtonToButton(button.Value);
            return true;
        }

        var slot = HitTestToastSlot(pos);
        if (slot.HasValue)
        {
            MoveSelectedButtonToSlot(slot.Value);
            return true;
        }

        return false;
    }

    private ToastButtonKind? HitTestToastButton(System.Windows.Point pos)
    {
        foreach (var (button, _, kind) in ToastLayoutButtons)
        {
            if (button.Visibility == Visibility.Visible && IsPointOverElement(button, pos))
                return kind;
        }

        return null;
    }

    private ToastButtonSlot? HitTestToastSlot(System.Windows.Point pos)
    {
        if (IsPointOverElement(ToastSlotTopLeft, pos)) return ToastButtonSlot.TopLeft;
        if (IsPointOverElement(ToastSlotTopInnerLeft, pos)) return ToastButtonSlot.TopInnerLeft;
        if (IsPointOverElement(ToastSlotTopInnerRight, pos)) return ToastButtonSlot.TopInnerRight;
        if (IsPointOverElement(ToastSlotTopRight, pos)) return ToastButtonSlot.TopRight;
        if (IsPointOverElement(ToastSlotBottomLeft, pos)) return ToastButtonSlot.BottomLeft;
        if (IsPointOverElement(ToastSlotBottomInnerLeft, pos)) return ToastButtonSlot.BottomInnerLeft;
        if (IsPointOverElement(ToastSlotBottomInnerRight, pos)) return ToastButtonSlot.BottomInnerRight;
        if (IsPointOverElement(ToastSlotTopCenter, pos)) return ToastButtonSlot.TopCenter;
        if (IsPointOverElement(ToastSlotBottomCenter, pos)) return ToastButtonSlot.BottomCenter;
        if (IsPointOverElement(ToastSlotBottomRight, pos)) return ToastButtonSlot.BottomRight;
        return null;
    }

    private bool IsPointOverElement(FrameworkElement element, System.Windows.Point pos)
    {
        if (!element.IsVisible || element.ActualWidth <= 0 || element.ActualHeight <= 0)
            return false;

        var bounds = element.TransformToAncestor(this)
            .TransformBounds(new Rect(0, 0, element.ActualWidth, element.ActualHeight));
        return bounds.Contains(pos);
    }

    private void UpdateShelfHover(bool hovered)
    {
        ToastHiddenShelf.SetResourceReference(Border.BorderBrushProperty, hovered ? "AccentFillColorDefaultBrush" : "CardStrokeColorDefaultBrush");
        ToastHiddenShelfDropCue.Visibility = hovered ? Visibility.Visible : Visibility.Collapsed;
        ToastHiddenShelfEmpty.Visibility = hovered || ToastHiddenButtonsPanel.Children.Count > 0
            ? Visibility.Collapsed
            : Visibility.Visible;
    }

    private void ShowToastDragGhost(ToastButtonKind button, System.Windows.Point pos)
    {
        if (ToastDragGhostGlyphHost.Children.Count == 0 || !Equals(ToastDragGhost.Tag, button))
        {
            ToastDragGhostGlyphHost.Children.Clear();
            ToastDragGhostGlyphHost.Children.Add(BuildToastButtonIcon(button));
            ToastDragGhost.Tag = button;
        }

        var layerPos = TranslatePoint(pos, ToastLayoutSurfaceRoot);
        Canvas.SetLeft(ToastDragGhost, layerPos.X - 15);
        Canvas.SetTop(ToastDragGhost, layerPos.Y - 15);
        ToastDragGhost.Visibility = Visibility.Visible;
    }

    private void ToastPanel_PreviewMouseMove(object sender, System.Windows.Input.MouseEventArgs e)
    {
        if (_toastDragSource is null)
            return;

        UpdateToastDrag(e.GetPosition(this), e.LeftButton);
    }

    private void ToastPanel_PreviewMouseLeftButtonUp(object sender, MouseButtonEventArgs e)
    {
        if (_toastDragSource is null)
            return;

        ToastLayoutButton_MouseLeftButtonUp(_toastDragSource, e);
    }

    private void UpdateToastDrag(System.Windows.Point pos, MouseButtonState leftButton)
    {
        if (_toastDragSource is null || leftButton != MouseButtonState.Pressed)
            return;

        if (Math.Abs(pos.X - _toastDragStart.X) < 2 && Math.Abs(pos.Y - _toastDragStart.Y) < 2)
            return;

        _toastButtonDragActive = true;
        _dragHoverSlot = HitTestToastSlot(pos);
        UpdateShelfHover(IsPointOverElement(ToastHiddenShelf, pos));
        ShowToastDragGhost(_toastDragButton, pos);
        RefreshToastButtonLayoutDesigner();
    }

    private void MoveSelectedButtonToSlot(ToastButtonSlot slot)
    {
        ToastButtonLayout.Place(ToastButtons, _selectedToastButton, slot);
        PersistToastButtonLayout();
    }

    private void MoveSelectedButtonToButton(ToastButtonKind targetButton)
    {
        ToastButtonLayout.Place(ToastButtons, _selectedToastButton, ToastButtonLayout.GetSlot(ToastButtons, targetButton));
        PersistToastButtonLayout();
    }

    private void HideSelectedButton()
    {
        ToastButtonLayout.SetVisible(ToastButtons, _selectedToastButton, false);
        PersistToastButtonLayout();
    }

    private void PersistToastButtonLayout()
    {
        _toastButtonPicked = false;
        _settingsService.Save();
        ToastWindow.SetButtonLayout(ToastButtons);
        RefreshToastButtonLayoutDesigner();
    }

    private static bool IsToastLayoutActivationKey(KeyEventArgs e)
        => e.Key is Key.Enter or Key.Space;

    private static string FormatToastButtonLabel(ToastButtonKind button) => button switch
    {
        ToastButtonKind.Close => "Close",
        ToastButtonKind.Pin => "Keep open",
        ToastButtonKind.Save => "Save",
        ToastButtonKind.Copy => "Copy",
        ToastButtonKind.Office => "Office export",
        ToastButtonKind.AiRedirect => "AI redirect",
        ToastButtonKind.Delete => "Delete",
        ToastButtonKind.Share => "Share",
        ToastButtonKind.Edit => "Edit",
        ToastButtonKind.Float => "Pin on top",
        ToastButtonKind.Upload => "Upload",
        ToastButtonKind.Folder => "Show in folder",
        ToastButtonKind.CopyText => "Copy text",
        ToastButtonKind.Print => "Print",
        ToastButtonKind.Smaller => "Make smaller",
        ToastButtonKind.Pdf => "Save as PDF",
        ToastButtonKind.CopyPath => "Copy file path",
        _ => "toast"
    };

    private static string FormatToastSlotLabel(ToastButtonSlot slot) => slot switch
    {
        ToastButtonSlot.TopLeft => "top-left",
        ToastButtonSlot.TopInnerLeft => "top inner-left",
        ToastButtonSlot.TopInnerRight => "top inner-right",
        ToastButtonSlot.TopRight => "top-right",
        ToastButtonSlot.BottomLeft => "bottom-left",
        ToastButtonSlot.BottomInnerLeft => "bottom inner-left",
        ToastButtonSlot.BottomInnerRight => "bottom inner-right",
        ToastButtonSlot.TopCenter => "top center",
        ToastButtonSlot.BottomCenter => "bottom center",
        ToastButtonSlot.BottomRight => "bottom-right",
        _ => "selected"
    };

    private static System.Windows.Controls.Image BuildToastButtonIcon(ToastButtonKind button)
    {
        var icon = new System.Windows.Controls.Image
        {
            Source = Helpers.FluentIcons.GetImage(ToastButtonLayout.GetIcon(button), GetToastLayoutIconColor()),
            Width = 20,
            Height = 20,
            Stretch = Stretch.Uniform,
            HorizontalAlignment = System.Windows.HorizontalAlignment.Center,
            VerticalAlignment = System.Windows.VerticalAlignment.Center
        };
        RenderOptions.SetBitmapScalingMode(icon, BitmapScalingMode.HighQuality);
        return icon;
    }

    private static System.Drawing.Color GetToastLayoutIconColor()
        => Theme.IsDark
            ? System.Drawing.Color.FromArgb(255, 255, 255, 255)
            : System.Drawing.Color.FromArgb(255, 24, 24, 24);
}
