using System.IO;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using HorizontalAlignment = System.Windows.HorizontalAlignment;
using VerticalAlignment = System.Windows.VerticalAlignment;
using Cursors = System.Windows.Input.Cursors;
using Brushes = System.Windows.Media.Brushes;
using FontFamily = System.Windows.Media.FontFamily;
using Image = System.Windows.Controls.Image;
using OddSnap.Models;
using OddSnap.Helpers;
using OddSnap.Services;

namespace OddSnap.UI;

public partial class SettingsWindow
{
    private sealed record MediaCardShell(Border Card, Grid ImageContainer, StackPanel InfoPanel, Border CopyButton, System.Windows.Controls.Image Image, Border SelectionBadge);

    private static bool IsDraggableFile(string? path) =>
        !string.IsNullOrWhiteSpace(path) && File.Exists(path);

    private static bool HasHistoryFilePath(string? path) =>
        !string.IsNullOrWhiteSpace(path);

    private static void DetachElementFromParent(FrameworkElement element)
    {
        switch (element.Parent)
        {
            case System.Windows.Controls.Panel panel:
                panel.Children.Remove(element);
                break;
            case Decorator decorator when ReferenceEquals(decorator.Child, element):
                decorator.Child = null;
                break;
            case ContentControl contentControl when ReferenceEquals(contentControl.Content, element):
                contentControl.Content = null;
                break;
        }
    }

    private static readonly System.Windows.Media.FontFamily CardGlyphFont = new("Segoe Fluent Icons, Segoe MDL2 Assets");

    private MediaCardShell BuildMediaCardShell(HistoryItemVM vm, Action copyAction)
    {
        bool suppressOpenAction = false;
        var kindLabel = GetHistoryKindLabel(vm.Entry.Kind);
        if (vm.ThumbnailLoaded && IsStaleHistoryPlaceholder(vm.ThumbnailSource, vm.Entry.Kind))
        {
            vm.ThumbnailLoaded = false;
            vm.ThumbnailSource = null;
        }
        if ((vm.ThumbnailSource is null || !vm.ThumbnailLoaded) &&
            TryGetThumbFromCache(vm.Entry.FilePath, out var cachedThumb))
        {
            vm.ThumbnailSource = cachedThumb;
            vm.ThumbnailLoaded = true;
        }
        var img = new System.Windows.Controls.Image
        {
            // A sticker is a cut-out shape, so it is shown whole instead of filling the card.
            Stretch = vm.Entry.Kind == HistoryKind.Sticker ? Stretch.Uniform : Stretch.UniformToFill,
            Margin = vm.Entry.Kind == HistoryKind.Sticker ? new Thickness(8) : default,
            Opacity = 1
        };
        vm.ThumbnailImage = img;
        img.Source = vm.ThumbnailSource ?? GetHistoryPlaceholder(vm.Entry.Kind);
        RenderOptions.SetBitmapScalingMode(img, BitmapScalingMode.HighQuality);

        img.Loaded += (_, _) => RefreshCardThumbnail(vm);

        // Windows 11 "More" button: opaque control surface so it reads over any thumbnail.
        var moreGlyph = new TextBlock
        {
            Text = "\uE712",
            FontFamily = CardGlyphFont,
            FontSize = 16,
            HorizontalAlignment = HorizontalAlignment.Center,
            VerticalAlignment = VerticalAlignment.Center,
        };
        moreGlyph.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorPrimaryBrush");
        var actionMenuBtn = new Border
        {
            Width = 32,
            Height = 32,
            CornerRadius = new CornerRadius(4),
            BorderThickness = Look.Outline,
            HorizontalAlignment = HorizontalAlignment.Right,
            VerticalAlignment = VerticalAlignment.Top,
            Margin = new Thickness(0, 8, 8, 0),
            Opacity = 0,
            IsHitTestVisible = true,
            Focusable = true,
            ToolTip = "Open history item actions",
            FocusVisualStyle = null,
            Child = moreGlyph
        };
        actionMenuBtn.SetResourceReference(Border.BackgroundProperty, "SolidBackgroundFillColorQuarternaryBrush");
        actionMenuBtn.SetResourceReference(Border.BorderBrushProperty, "ControlStrokeColorDefaultBrush");
        actionMenuBtn.MouseEnter += (_, _) => actionMenuBtn.SetResourceReference(Border.BackgroundProperty, "SolidBackgroundFillColorTertiaryBrush");
        actionMenuBtn.MouseLeave += (_, _) => actionMenuBtn.SetResourceReference(Border.BackgroundProperty, "SolidBackgroundFillColorQuarternaryBrush");
        AutomationProperties.SetName(actionMenuBtn, $"{kindLabel} actions");
        AutomationProperties.SetHelpText(actionMenuBtn, "Press Enter or Space to open this history item's actions.");

        // A menu with a dozen entries for every card is most of what drawing a card costs, and nearly all of
        // them are never opened. So it is made when it is first asked for.
        ContextMenu? openedMenu = null;
        var buttonPlacement = System.Windows.Controls.Primitives.PlacementMode.Bottom;
        ContextMenu ActionMenu() => openedMenu ??= BuildActionMenu();
        ContextMenu BuildActionMenu()
        {
            var actionMenu = CreateCardActionMenu();
            var hasUploadUrl = !string.IsNullOrWhiteSpace(vm.Entry.UploadUrl);
            actionMenu.Items.Add(CreateCardActionMenuItem(GetHistoryCopyMenuLabel(vm.Entry), () =>
            {
                suppressOpenAction = true;
                copyAction();
            }, GetHistoryCopyMenuHelpText(vm.Entry, kindLabel)));
            if (hasUploadUrl)
            {
                actionMenu.Items.Add(CreateCardActionMenuItem(GetHistoryOpenUrlMenuLabel(vm.Entry), () =>
                {
                    suppressOpenAction = true;
                    OpenExternal(vm.Entry.UploadUrl!);
                }, GetHistoryOpenUrlMenuHelpText(vm.Entry)));
            }
            if (IsDraggableFile(vm.Entry.FilePath))
            {
                var uploadInProgress = IsHistoryUploadInProgress(vm.Entry.FilePath);
                var uploadHelpText = GetHistoryUploadMenuHelpText(vm.Entry, uploadInProgress);
                MenuItem? uploadItem = null;
                uploadItem = CreateCardActionMenuItem(GetHistoryUploadMenuLabel(vm.Entry, uploadInProgress), () =>
                {
                    suppressOpenAction = true;
                    _ = RunHistoryUploadFromMenuAsync(vm, uploadItem!);
                }, uploadHelpText);
                uploadItem.IsEnabled = !uploadInProgress;
                if (uploadInProgress)
                {
                    AutomationProperties.SetName(uploadItem, "Uploading history item");
                    AutomationProperties.SetHelpText(uploadItem, uploadHelpText);
                }
                actionMenu.Items.Add(uploadItem);
            }
            if (vm.Entry.Kind == HistoryKind.Image && HasHistoryFilePath(vm.Entry.FilePath))
            {
                actionMenu.Items.Add(OpenInAiMenu.Create(vm.Entry));
                actionMenu.Items.Add(CreateCardActionMenuItem("Edit", () =>
                {
                    suppressOpenAction = true;
                    (System.Windows.Application.Current as App)?.OpenImageEditor(vm.Entry.FilePath);
                }, "Draw on this capture, or change what is already drawn on it."));
                actionMenu.Items.Add(CreateCardActionMenuItem("Pin on top", () =>
                {
                    suppressOpenAction = true;
                    (System.Windows.Application.Current as App)?.PinCapture(vm.Entry.FilePath);
                }, "Keep this capture above other windows at full size."));
                actionMenu.Items.Add(CreateCardActionMenuItem("Print", () =>
                {
                    suppressOpenAction = true;
                    App.PrintCapture(vm.Entry.FilePath);
                }, "Print this capture."));
            }
            if (vm.Entry.Kind == HistoryKind.Sticker && HasHistoryFilePath(vm.Entry.FilePath))
            {
                actionMenu.Items.Add(CreateCardActionMenuItem("Edit", () =>
                {
                    suppressOpenAction = true;
                    (System.Windows.Application.Current as App)?.OpenStickerEditor(vm.Entry.FilePath);
                }, "Bring back or erase parts of this sticker."));
            }
            if (vm.Entry.Kind is HistoryKind.Video or HistoryKind.Gif && HasHistoryFilePath(vm.Entry.FilePath))
            {
                actionMenu.Items.Add(CreateCardActionMenuItem("Edit", () =>
                {
                    suppressOpenAction = true;
                    (System.Windows.Application.Current as App)?.OpenRecordingEditor(vm.Entry.FilePath);
                }, "Cut this recording, change its speed, or add captions."));
            }
            if (vm.Entry.Kind is HistoryKind.Image or HistoryKind.Video or HistoryKind.Gif && HasHistoryFilePath(vm.Entry.FilePath))
            {
                actionMenu.Items.Add(CreateCardActionMenuItem("Make smaller", () =>
                {
                    suppressOpenAction = true;
                    (System.Windows.Application.Current as App)?.MakeSmaller(vm.Entry.FilePath);
                }, "Save a copy that fits into the size you choose."));
            }
            if (HasHistoryFilePath(vm.Entry.FilePath))
            {
                actionMenu.Items.Add(CreateCardActionMenuItem("Open in default app", () =>
                {
                    suppressOpenAction = true;
                    OpenFileWithDefaultApp(vm.Entry.FilePath);
                }, "Open this file outside of OddSnap."));
                actionMenu.Items.Add(CreateCardActionMenuItem("Show in folder", () =>
                {
                    suppressOpenAction = true;
                    ShowFileInFolder(vm.Entry.FilePath);
                }, "Show this file in File Explorer."));
            }
            actionMenu.Items.Add(new Separator());
            actionMenu.Items.Add(CreateCardActionMenuItem("Delete", () =>
            {
                suppressOpenAction = true;
                DeleteHistoryItem(vm);
            }, "Delete"));

            actionMenuBtn.ContextMenu = actionMenu;
            buttonPlacement = actionMenu.Placement;
            actionMenu.Closed += (_, _) =>
            {
                if (!actionMenuBtn.IsKeyboardFocusWithin && !actionMenuBtn.IsMouseOver)
                    actionMenuBtn.BeginAnimation(OpacityProperty, Motion.To(0, 120, Motion.SmoothOut));
            };
            return actionMenu;
        }

        void OpenActionMenu()
        {
            suppressOpenAction = true;
            actionMenuBtn.BeginAnimation(OpacityProperty, Motion.To(1, 100, Motion.SmoothOut));
            var actionMenu = ActionMenu();
            actionMenu.PlacementTarget = actionMenuBtn;
            actionMenu.Placement = buttonPlacement;
            actionMenu.IsOpen = true;
        }

        actionMenuBtn.PreviewMouseLeftButtonUp += (_, e) =>
        {
            e.Handled = true;
            OpenActionMenu();
        };
        actionMenuBtn.KeyDown += (_, e) =>
        {
            if (!IsHistoryCardActivationKey(e))
                return;

            e.Handled = true;
            OpenActionMenu();
        };
        actionMenuBtn.GotKeyboardFocus += (_, _) =>
        {
            actionMenuBtn.BeginAnimation(OpacityProperty, Motion.To(1, 100, Motion.SmoothOut));
        };
        actionMenuBtn.LostKeyboardFocus += (_, _) =>
        {
            if (openedMenu?.IsOpen != true)
                actionMenuBtn.BeginAnimation(OpacityProperty, Motion.To(0, 120, Motion.SmoothOut));
        };

        var selectionBadge = CreateSelectionBadge(IsSelected(vm));

        var root = new Grid();
        var imageRow = new RowDefinition { Height = new GridLength(GetHistoryCardImageHeight(HistoryCardPreferredWidth)) };
        root.RowDefinitions.Add(imageRow);
        root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });

        var imgContainer = new Grid();
        imgContainer.Children.Add(img);
        imgContainer.Children.Add(selectionBadge);
        imgContainer.Children.Add(actionMenuBtn);
        Grid.SetRow(imgContainer, 0);
        root.Children.Add(imgContainer);

        var info = new StackPanel { Margin = new Thickness(12, 8, 12, 12) };
        Grid.SetRow(info, 1);
        root.Children.Add(info);

        var card = new Border
        {
            Width = HistoryCardPreferredWidth,
            MinWidth = HistoryCardMinWidth,
            MaxWidth = HistoryCardMaxWidth,
            Margin = new Thickness(HistoryCardMargin),
            CornerRadius = new CornerRadius(Look.ControlRadius),
            BorderThickness = Look.Outline,
            FocusVisualStyle = null,
            Focusable = true,
            Child = root,
            Tag = vm,
        };
        // Windows 11 card: default fill, secondary fill on hover/focus.
        card.SetResourceReference(Border.BackgroundProperty, "CardBackgroundFillColorDefaultBrush");
        card.SetResourceReference(Border.BorderBrushProperty, "CardStrokeColorDefaultBrush");
        void SetCardHot(bool hot) => card.SetResourceReference(Border.BackgroundProperty,
            hot ? "CardBackgroundFillColorSecondaryBrush" : "CardBackgroundFillColorDefaultBrush");
        LocalizationService.SetLocalizedToolTip(card, new LocalizedTextSegment("Open this {0} history item", kindLabel));
        LocalizationService.SetLocalizedAutomationName(card, new LocalizedTextSegment("{0} history item", kindLabel));
        AutomationProperties.SetHelpText(card, "Press Enter or Space to open this history item. Press Ctrl+C to copy it or its upload link. In select mode, press Enter or Space to select it.");

        var cardClip = new System.Windows.Media.RectangleGeometry
        {
            RadiusX = Look.ControlRadius,
            RadiusY = Look.ControlRadius
        };
        card.Clip = cardClip;
        card.SizeChanged += (s, e) =>
        {
            var b = (Border)s!;
            if (e.WidthChanged)
            {
                var imageHeight = GetHistoryCardImageHeight(b.ActualWidth);
                if (Math.Abs(imageRow.Height.Value - imageHeight) > 0.5)
                    imageRow.Height = new GridLength(imageHeight);
            }

            cardClip.Rect = new System.Windows.Rect(0, 0, b.ActualWidth, b.ActualHeight);
        };

        card.MouseEnter += (s, _) =>
        {
            SetCardHot(true);
            actionMenuBtn.BeginAnimation(OpacityProperty,
                Motion.To(1, 150, Motion.SmoothOut));
        };
        card.MouseLeave += (s, _) =>
        {
            if (!card.IsKeyboardFocusWithin)
                SetCardHot(false);

            if (!card.IsKeyboardFocusWithin && openedMenu?.IsOpen != true)
            {
                actionMenuBtn.BeginAnimation(OpacityProperty,
                    Motion.To(0, 150, Motion.SmoothOut));
            }
        };
        card.GotKeyboardFocus += (_, _) =>
        {
            SetCardHot(true);
            actionMenuBtn.BeginAnimation(OpacityProperty, Motion.To(1, 100, Motion.SmoothOut));
        };
        card.LostKeyboardFocus += (_, _) =>
        {
            if (card.IsKeyboardFocusWithin || openedMenu?.IsOpen == true)
                return;

            SetCardHot(false);
            if (!card.IsMouseOver)
                actionMenuBtn.BeginAnimation(OpacityProperty, Motion.To(0, 120, Motion.SmoothOut));
        };

        void ActivateCard(RoutedEventArgs e)
        {
            if (suppressOpenAction)
            {
                suppressOpenAction = false;
                e.Handled = true;
                return;
            }

            if (!_selectMode)
            {
                OpenHistoryItem(vm.Entry);
                e.Handled = true;
                return;
            }

            if (!_selectedFiles.Remove(vm.Entry.FilePath))
                _selectedFiles.Add(vm.Entry.FilePath);
            UpdateCardSelection(vm);
            UpdateImageSearchActionButtons();
            UpdateHistoryActionButtons();
            e.Handled = true;
        }

        card.MouseLeftButtonUp += (_, e) => ActivateCard(e);
        card.MouseRightButtonUp += (_, e) =>
        {
            var actionMenu = ActionMenu();
            actionMenu.Placement = System.Windows.Controls.Primitives.PlacementMode.MousePoint;
            actionMenu.IsOpen = true;
            e.Handled = true;
        };
        card.KeyDown += (_, e) =>
        {
            if (e.Key == Key.C && (Keyboard.Modifiers & ModifierKeys.Control) == ModifierKeys.Control)
            {
                e.Handled = true;
                copyAction();
                return;
            }

            if (e.Key == Key.Delete)
            {
                e.Handled = true;
                if (_selectMode)
                    DeleteSelectedClick(card, e);
                else
                    DeleteHistoryItem(vm);
                return;
            }

            if (!IsHistoryCardActivationKey(e))
                return;

            suppressOpenAction = false;
            ActivateCard(e);
        };

        // Drag-and-drop support: drag the file out of the history card
        System.Windows.Point? dragStart = null;
        card.PreviewMouseLeftButtonDown += (_, e) =>
        {
            dragStart = e.GetPosition(card);
            suppressOpenAction = false; // only for the click it was set in
        };
        card.PreviewMouseMove += (_, e) =>
        {
            if (dragStart is null || e.LeftButton != MouseButtonState.Pressed)
                return;

            var pos = e.GetPosition(card);
            var diff = pos - dragStart.Value;
            if (Math.Abs(diff.X) < 5 && Math.Abs(diff.Y) < 5)
                return;

            var filePath = vm.Entry.FilePath;
            if (!IsDraggableFile(filePath))
                return;

            dragStart = null;
            suppressOpenAction = true;
            var data = new System.Windows.DataObject();
            data.SetFileDropList(new System.Collections.Specialized.StringCollection { filePath });
            System.Windows.DragDrop.DoDragDrop(card, data, System.Windows.DragDropEffects.Copy);
        };
        card.PreviewMouseLeftButtonUp += (_, _) => { dragStart = null; };

        vm.Card = card;
        vm.SelectionBadge = selectionBadge;
        UpdateCardSelection(vm);

        return new MediaCardShell(card, imgContainer, info, actionMenuBtn, img, selectionBadge);
    }

    private void OpenHistoryItem(HistoryEntry entry)
    {
        if (System.Windows.Application.Current is not App app || !app.TryOpenEditor(entry))
            OpenFileWithDefaultApp(entry.FilePath);
    }

    private async Task RunHistoryUploadFromMenuAsync(HistoryItemVM vm, MenuItem uploadItem)
    {
        try
        {
            UpdateHistoryUploadMenuItem(uploadItem, vm, isUploadInProgress: true);
            await RunHistoryUploadActionAsync(
                () => RetryHistoryUploadAsync(vm),
                () => UpdateHistoryUploadMenuItem(uploadItem, vm));
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("history.upload.menu", ex);
        }
    }

    internal static async Task RunHistoryUploadActionAsync(Func<Task> uploadAction, Action refreshMenuItem)
    {
        ArgumentNullException.ThrowIfNull(uploadAction);
        ArgumentNullException.ThrowIfNull(refreshMenuItem);

        try
        {
            await uploadAction();
        }
        finally
        {
            refreshMenuItem();
        }
    }

    private void UpdateHistoryUploadMenuItem(MenuItem uploadItem, HistoryItemVM vm, bool? isUploadInProgress = null)
    {
        var inProgress = isUploadInProgress ?? IsHistoryUploadInProgress(vm.Entry.FilePath);
        var label = GetHistoryUploadMenuLabel(vm.Entry, inProgress);
        var helpText = GetHistoryUploadMenuHelpText(vm.Entry, inProgress);

        uploadItem.Header = label;
        uploadItem.ToolTip = helpText;
        uploadItem.IsEnabled = !inProgress;
        AutomationProperties.SetName(uploadItem, label);
        AutomationProperties.SetHelpText(uploadItem, helpText);
    }

    private static string GetHistoryUploadMenuLabel(HistoryEntry entry, bool isUploadInProgress)
    {
        if (isUploadInProgress)
            return LocalizationService.Translate("Uploading...");

        if (!string.IsNullOrWhiteSpace(entry.UploadError))
            return LocalizationService.Translate("Retry upload");

        if (!string.IsNullOrWhiteSpace(entry.UploadUrl))
            return LocalizationService.Translate("Re-upload");

        return LocalizationService.Translate("Upload now");
    }

    private static string GetHistoryUploadMenuHelpText(HistoryEntry entry, bool isUploadInProgress)
    {
        if (isUploadInProgress)
            return LocalizationService.Translate("This history item upload is already running.");

        if (!string.IsNullOrWhiteSpace(entry.UploadError))
            return LocalizationService.Translate("Retry uploading this file with the current Uploads settings.");

        if (!string.IsNullOrWhiteSpace(entry.UploadUrl))
            return LocalizationService.Translate("Upload this file again with the current Uploads settings.");

        return LocalizationService.Translate("Upload this file with the current Uploads settings.");
    }

    private static string GetHistoryKindLabel(HistoryKind kind) => kind switch
    {
        HistoryKind.Gif => LocalizationService.Translate("GIF"),
        HistoryKind.Video => LocalizationService.Translate("video"),
        HistoryKind.Sticker => LocalizationService.Translate("sticker"),
        _ => LocalizationService.Translate("screenshot")
    };

    private static string GetHistoryCopyMenuLabel(HistoryEntry entry)
    {
        if (!string.IsNullOrWhiteSpace(entry.UploadUrl))
        {
            if (!string.IsNullOrWhiteSpace(entry.UploadError))
                return LocalizationService.Translate("Copy previous link");

            return LocalizationService.Translate("Copy link");
        }

        return LocalizationService.Translate(entry.Kind switch
        {
            HistoryKind.Gif => "Copy GIF",
            HistoryKind.Video => "Copy video",
            HistoryKind.Image or HistoryKind.Sticker => "Copy image",
            _ => "Copy"
        });
    }

    private static string GetHistoryCopyMenuHelpText(HistoryEntry entry, string kindLabel)
    {
        if (!string.IsNullOrWhiteSpace(entry.UploadUrl))
        {
            if (!string.IsNullOrWhiteSpace(entry.UploadError))
                return LocalizationService.Translate("Copy the previous upload link for this history item.");

            return LocalizationService.Translate("Copy this history item's upload link.");
        }

        return string.Format(LocalizationService.Translate("Copy this {0} history item."), kindLabel);
    }

    private static string GetHistoryOpenUrlMenuLabel(HistoryEntry entry)
        => LocalizationService.Translate(!string.IsNullOrWhiteSpace(entry.UploadError) ? "Open previous link" : "Open URL");

    private static string GetHistoryOpenUrlMenuHelpText(HistoryEntry entry)
        => LocalizationService.Translate(!string.IsNullOrWhiteSpace(entry.UploadError)
            ? "Open the previous upload link for this history item."
            : "Open this history item's upload URL.");

    private static void AddUploadInfo(StackPanel panel, HistoryEntry entry)
    {
        if (!string.IsNullOrWhiteSpace(entry.UploadError))
        {
            var errorBlock = new TextBlock
            {
                Text = entry.UploadError,
                FontSize = 12,
                FontFamily = UiChrome.UiFontFamily,
                TextTrimming = TextTrimming.CharacterEllipsis,
                ToolTip = entry.UploadError
            };
            errorBlock.SetResourceReference(TextBlock.ForegroundProperty, "SystemFillColorCriticalBrush");
            AutomationProperties.SetName(errorBlock, "Upload error");
            AutomationProperties.SetHelpText(errorBlock, entry.UploadError);
            panel.Children.Add(errorBlock);
            return;
        }

        if (!string.IsNullOrWhiteSpace(entry.UploadUrl))
        {
            var urlBlock = new TextBlock
            {
                Text = entry.UploadUrl,
                FontSize = 12,
                FontFamily = UiChrome.UiFontFamily,
                Foreground = Theme.Brush(Theme.TextSecondary),
                TextTrimming = TextTrimming.CharacterEllipsis,
                ToolTip = entry.UploadUrl
            };
            AutomationProperties.SetName(urlBlock, "Upload URL");
            AutomationProperties.SetHelpText(urlBlock, entry.UploadUrl);
            panel.Children.Add(urlBlock);
        }
    }

    private ContextMenu CreateCardActionMenu()
    {
        var menu = new ContextMenu();
        menu.SetResourceReference(ContextMenu.StyleProperty, "HistoryActionsMenuStyle");
        return menu;
    }

    private void DeleteHistoryItem(HistoryItemVM vm)
    {
        if (!ThemedConfirmDialog.Confirm(this, LocalizationService.Translate("Delete capture?"), vm.Entry.FileName,
                LocalizationService.Translate("Delete"), LocalizationService.Translate("Cancel")))
            return;

        try
        {
            CancelImageSearchWork();
            _historyService.DeleteEntries([vm.Entry]);
            LoadCurrentHistoryTab(preserveTransientState: true);
            UpdateHistoryActionButtons();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("settings.history-delete-item", ex);
            ToastWindow.ShowError(LocalizationService.Translate("Delete failed"), ex.Message);
        }
    }

    private MenuItem CreateCardActionMenuItem(string label, Action action, string? helpText = null)
    {
        helpText ??= "Run this history action.";
        // Context menus live in their own popup tree, which ApplyTo never walks,
        // so each item translates its own header and help text here.
        var localizedLabel = LocalizationService.Translate(label);
        var localizedHelp = LocalizationService.Translate(helpText);
        var item = new MenuItem
        {
            Header = localizedLabel,
            ToolTip = localizedHelp
        };
        item.SetResourceReference(MenuItem.StyleProperty, "HistoryActionsMenuItem");
        AutomationProperties.SetName(item, localizedLabel);
        AutomationProperties.SetHelpText(item, localizedHelp);
        item.Click += (_, e) =>
        {
            e.Handled = true;
            action();
        };
        return item;
    }

    /// <summary>Windows 11 corner checkbox shown on each card in select mode.</summary>
    private static Border CreateSelectionBadge(bool isSelected)
    {
        var check = new TextBlock
        {
            Text = "\uE73E",
            FontFamily = new System.Windows.Media.FontFamily("Segoe Fluent Icons, Segoe MDL2 Assets"),
            FontSize = 12,
            HorizontalAlignment = HorizontalAlignment.Center,
            VerticalAlignment = VerticalAlignment.Center,
            Visibility = isSelected ? Visibility.Visible : Visibility.Hidden
        };
        check.SetResourceReference(TextBlock.ForegroundProperty, "TextOnAccentFillColorPrimaryBrush");

        var badge = new Border
        {
            Width = 20,
            Height = 20,
            CornerRadius = new CornerRadius(4),
            BorderThickness = new Thickness(1),
            HorizontalAlignment = HorizontalAlignment.Left,
            VerticalAlignment = VerticalAlignment.Top,
            Margin = new Thickness(8, 8, 0, 0),
            IsHitTestVisible = false,
            Visibility = isSelected ? Visibility.Visible : Visibility.Collapsed,
            Child = check,
            Tag = check
        };
        ApplySelectionBadgeState(badge, isSelected);
        UpdateSelectionBadgeAccessibility(badge, isSelected);
        System.Windows.Controls.Panel.SetZIndex(badge, 20);
        return badge;
    }

    private static readonly SolidColorBrush UncheckedBadgeFill = CreateFrozenBrush(System.Windows.Media.Color.FromArgb(0x99, 0x1C, 0x1C, 0x1C));
    private static readonly SolidColorBrush UncheckedBadgeStroke = CreateFrozenBrush(System.Windows.Media.Color.FromArgb(0xE6, 0xFF, 0xFF, 0xFF));

    private static SolidColorBrush CreateFrozenBrush(System.Windows.Media.Color color)
    {
        var brush = new SolidColorBrush(color);
        brush.Freeze();
        return brush;
    }

    private static void ApplySelectionBadgeState(Border badge, bool isSelected)
    {
        if (isSelected)
        {
            badge.SetResourceReference(Border.BackgroundProperty, "AccentFillColorDefaultBrush");
            badge.SetResourceReference(Border.BorderBrushProperty, "AccentFillColorDefaultBrush");
        }
        else
        {
            // Over a thumbnail, like the Photos app: dark translucent box, light outline.
            badge.Background = UncheckedBadgeFill;
            badge.BorderBrush = UncheckedBadgeStroke;
        }
    }

    private static void UpdateSelectionBadgeAccessibility(FrameworkElement badge, bool isSelected)
    {
        badge.ToolTip = LocalizationService.Translate(isSelected ? "Selected history item" : "History item selection marker");
        AutomationProperties.SetName(badge, isSelected ? "Selected history item" : "History item selection marker");
        AutomationProperties.SetHelpText(badge, isSelected
            ? "This history item is selected."
            : "Shows whether this history item is selected in select mode.");
    }

    private static bool ShowFileInFolder(string filePath)
    {
        if (!File.Exists(filePath))
        {
            ShowHistoryFileMissingError(filePath);
            return false;
        }

        try
        {
            using var process = System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo
            {
                FileName = "explorer.exe",
                Arguments = $"/select,\"{filePath}\"",
                UseShellExecute = true
            });
            if (process is null)
            {
                ToastWindow.ShowError("Open failed", "Windows did not open the file location. Try again from Settings -> History, or open the folder manually.", filePath);
                return false;
            }

            return true;
        }
        catch (Exception ex)
        {
            ToastWindow.ShowError(
                "Open failed",
                $"OddSnap could not open the file location. Try again from Settings -> History, or open the folder manually.\n{ex.Message}",
                filePath);
            return false;
        }
    }

    private static bool OpenFileWithDefaultApp(string filePath)
    {
        if (!File.Exists(filePath))
        {
            ShowHistoryFileMissingError(filePath);
            return false;
        }

        try
        {
            using var process = System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo
            {
                FileName = filePath,
                UseShellExecute = true,
                Verb = "open"
            });
            if (process is null)
            {
                ToastWindow.ShowError("Open failed", "Windows did not open the saved file. Try again from Settings -> History, or open it from disk manually.", filePath);
                return false;
            }

            return true;
        }
        catch (Exception ex)
        {
            ToastWindow.ShowError(
                "Open failed",
                $"OddSnap could not open the saved file. Try again from Settings -> History, or open it from disk manually.\n{ex.Message}",
                filePath);
            return false;
        }
    }

    private static bool OpenExternal(string target)
    {
        if (string.IsNullOrWhiteSpace(target))
        {
            ToastWindow.ShowError("Open failed", "No URL is available for this history item.");
            return false;
        }

        if (!Uri.TryCreate(target.Trim(), UriKind.Absolute, out var uri) ||
            (uri.Scheme != Uri.UriSchemeHttp && uri.Scheme != Uri.UriSchemeHttps))
        {
            ToastWindow.ShowError("Open failed", "The upload URL is not a valid web link.");
            return false;
        }

        try
        {
            using var process = System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo
            {
                FileName = uri.AbsoluteUri,
                UseShellExecute = true
            });
            if (process is null)
            {
                ToastWindow.ShowError("Open failed", "Windows did not open the upload URL. Copy the link from Settings -> History and open it manually.");
                return false;
            }

            return true;
        }
        catch (Exception ex)
        {
            ToastWindow.ShowError(
                "Open failed",
                $"OddSnap could not open the upload URL. Copy the link from Settings -> History and open it manually.\n{ex.Message}");
            return false;
        }
    }

}
