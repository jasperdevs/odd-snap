using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;
using Button = System.Windows.Controls.Button;
using DataObject = System.Windows.DataObject;
using DragDropEffects = System.Windows.DragDropEffects;
using DragEventArgs = System.Windows.DragEventArgs;
using Image = System.Windows.Controls.Image;
using MouseEventArgs = System.Windows.Input.MouseEventArgs;
using Orientation = System.Windows.Controls.Orientation;
using Point = System.Windows.Point;
using WpfCursors = System.Windows.Input.Cursors;
using WpfFontFamily = System.Windows.Media.FontFamily;

namespace OddSnap.UI;

public partial class SettingsWindow
{
    private const string ToolbarDragFormat = "OddSnap.ToolbarItem";
    private string? _toolbarDragItemId;
    private Point _toolbarDragStart;

    private void LoadToolbarLayoutDesigner()
    {
        RefreshToolbarLayoutDesigner();
    }

    private void RefreshToolbarLayoutDesigner(string? focusToolId = null)
    {
        var (pinnedIds, moreIds) = GetToolbarSectionIds();
        var known = ToolDef.AllToolbarItems().ToDictionary(tool => tool.Id, StringComparer.OrdinalIgnoreCase);

        ToolbarPinnedList.Children.Clear();
        ToolbarMoreList.Children.Clear();
        OtherShortcutsList.Children.Clear();
        InvalidateSearchIndex(); // it points at the rows being replaced
        foreach (var id in pinnedIds)
            ToolbarPinnedList.Children.Add(CreateToolRow(known[id], pinned: true, first: ToolbarPinnedList.Children.Count == 0));
        foreach (var id in moreIds)
            ToolbarMoreList.Children.Add(CreateToolRow(known[id], pinned: false, first: ToolbarMoreList.Children.Count == 0));
        foreach (var tool in ToolDef.HotkeyOnlyActions)
            OtherShortcutsList.Children.Add(CreateToolRow(tool, pinned: null, first: OtherShortcutsList.Children.Count == 0));

        // Rows are rebuilt after a change; keep keyboard users on the row they moved.
        if (focusToolId is not null)
        {
            var row = ToolbarPinnedList.Children.OfType<Border>().Concat(ToolbarMoreList.Children.OfType<Border>())
                .FirstOrDefault(card => focusToolId.Equals(card.Tag as string, StringComparison.OrdinalIgnoreCase));
            if (row?.Child is Grid grid)
                Dispatcher.BeginInvoke(() => grid.Children.OfType<Wpf.Ui.Controls.Button>().LastOrDefault()?.Focus(), System.Windows.Threading.DispatcherPriority.Loaded);
        }
    }

    /// <summary>
    /// One tool: name, shortcut, on/off and a menu with everything else. The rows of a section share one
    /// card. The drag handle and "Add shortcut" only show on the row being pointed at or tabbed to.
    /// </summary>
    /// <param name="pinned">On the toolbar, in the More menu, or null for a shortcut without a button.</param>
    private Border CreateToolRow(ToolDef tool, bool? pinned, bool first)
    {
        var name = tool.DisplayLabel;
        var card = new Border
        {
            Padding = new Thickness(4, 4, 8, 4),
            MinHeight = 44,
            BorderThickness = new Thickness(0, first ? 0 : 1, 0, 0),
            SnapsToDevicePixels = true,
            Background = System.Windows.Media.Brushes.Transparent,
            Tag = tool.Id,
            AllowDrop = pinned is not null,
        };
        card.SetResourceReference(Border.BorderBrushProperty, "DividerStrokeColorDefaultBrush");
        AutomationProperties.SetName(card, name);

        var grid = new Grid();
        foreach (var width in (GridLength[])[new(22), GridLength.Auto, new(1, GridUnitType.Star), GridLength.Auto, new(60), new(36)])
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = width });
        void Place(UIElement element, int column)
        {
            Grid.SetColumn(element, column);
            grid.Children.Add(element);
        }

        if (pinned is not null)
        {
            var grip = new TextBlock
            {
                Text = "\uE76F", // GripperBarHorizontal
                FontFamily = new WpfFontFamily("Segoe Fluent Icons, Segoe MDL2 Assets"),
                FontSize = 12,
                Opacity = 0,
                Cursor = WpfCursors.SizeNS,
                HorizontalAlignment = System.Windows.HorizontalAlignment.Center,
                VerticalAlignment = VerticalAlignment.Center,
                ToolTip = LocalizationService.Translate("Drag to reorder")
            };
            grip.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorTertiaryBrush");
            Place(grip, 0);
            card.MouseEnter += (_, _) => grip.Opacity = 1;
            card.MouseLeave += (_, _) => grip.Opacity = 0;
        }

        Place(ToolListBuilder.CreateRowIcon(tool.Id, tool.Icon), 1);

        var label = new TextBlock
        {
            Text = name,
            FontSize = 14,
            VerticalAlignment = VerticalAlignment.Center,
            TextTrimming = TextTrimming.CharacterEllipsis,
        };
        Place(label, 2);

        var shortcut = ToolListBuilder.CreateShortcutBox(tool.Id, name, _settingsService, this, () =>
        {
            HotkeyChanged?.Invoke();
            // Taking a shortcut from another tool changes that tool's row too.
            Dispatcher.BeginInvoke(() => RefreshToolbarLayoutDesigner());
        });
        Place(shortcut, 3);

        bool enabled = true;
        if (tool.Mode is not null)
        {
            enabled = ToolListBuilder.IsToolEnabled(_settingsService.Settings, tool.Id);
            var toggle = new Wpf.Ui.Controls.ToggleSwitch
            {
                IsChecked = enabled,
                HorizontalAlignment = System.Windows.HorizontalAlignment.Right,
                VerticalAlignment = VerticalAlignment.Center,
                ToolTip = LocalizationService.Translate("Enable tool"),
            };
            AutomationProperties.SetName(toggle, $"{LocalizationService.Translate("Enable tool")}: {name}");
            toggle.Click += (_, _) =>
            {
                if (ToolListBuilder.TrySetToolEnabled(_settingsService, tool.Id, toggle.IsChecked == true))
                    ApplyLabelState(toggle.IsChecked == true);
                else
                    toggle.IsChecked = toggle.IsChecked != true;
            };
            Place(toggle, 4);
        }

        void ApplyLabelState(bool on)
            => label.SetResourceReference(TextBlock.ForegroundProperty, on ? "TextFillColorPrimaryBrush" : "TextFillColorSecondaryBrush");
        ApplyLabelState(enabled);

        var more = new Wpf.Ui.Controls.Button
        {
            Content = new TextBlock { Text = "\uE712", FontFamily = new WpfFontFamily("Segoe Fluent Icons, Segoe MDL2 Assets"), FontSize = 14 },
            Appearance = Wpf.Ui.Controls.ControlAppearance.Transparent,
            BorderThickness = new Thickness(0),
            Width = 32,
            Height = 32,
            MinWidth = 0,
            Padding = new Thickness(0),
            HorizontalAlignment = System.Windows.HorizontalAlignment.Right,
            ToolTip = LocalizationService.Translate("More options"),
        };
        AutomationProperties.SetName(more, $"{LocalizationService.Translate("More options")}: {name}");
        more.Click += (_, _) =>
        {
            var menu = CreateToolMenu(tool, pinned, shortcut);
            menu.PlacementTarget = more;
            menu.Placement = System.Windows.Controls.Primitives.PlacementMode.Bottom;
            menu.IsOpen = true;
        };
        Place(more, 5);
        card.Child = grid;

        if (pinned is not { } isPinned)
            return card;

        card.ContextMenuOpening += (_, _) => card.ContextMenu = CreateToolMenu(tool, pinned, shortcut);
        card.ContextMenu = new ContextMenu();
        card.PreviewMouseLeftButtonDown += ToolbarItemCard_PreviewMouseLeftButtonDown;
        card.MouseMove += ToolbarItemCard_MouseMove;
        card.DragOver += ToolbarList_DragOver;
        card.DragEnter += (_, _) => card.SetResourceReference(Border.BackgroundProperty, "SubtleFillColorSecondaryBrush");
        card.DragLeave += (_, _) => card.Background = System.Windows.Media.Brushes.Transparent;
        card.Drop += (_, e) => DropToolbarItem(tool.Id, isPinned, e);
        card.PreviewKeyDown += (_, e) =>
        {
            if ((Keyboard.Modifiers & ModifierKeys.Alt) == 0 || e.SystemKey is not (Key.Up or Key.Down) || e.OriginalSource is System.Windows.Controls.TextBox)
                return;

            e.Handled = true;
            MoveToolbarItem(tool.Id, isPinned, e.SystemKey == Key.Up ? -1 : 1);
        };
        return card;
    }

    private ContextMenu CreateToolMenu(ToolDef tool, bool? pinned, System.Windows.Controls.TextBox shortcut)
    {
        var menu = new ContextMenu();
        void Add(string text, bool isEnabled, Action action, string? gesture = null)
        {
            var item = new MenuItem { Header = LocalizationService.Translate(text), IsEnabled = isEnabled, InputGestureText = gesture ?? "" };
            item.Click += (_, _) => action();
            menu.Items.Add(item);
        }

        if (pinned is { } isPinned)
        {
            var (pinnedIds, moreIds) = GetToolbarSectionIds();
            var list = isPinned ? pinnedIds : moreIds;
            int index = list.IndexOf(tool.Id);
            Add("Move up", index > 0, () => MoveToolbarItem(tool.Id, isPinned, -1), "Alt+Up");
            Add("Move down", index < list.Count - 1, () => MoveToolbarItem(tool.Id, isPinned, 1), "Alt+Down");
            if (isPinned)
                Add("Move to More menu", true, () => UnpinToolbarItem(tool.Id));
            else
                Add("Pin to toolbar", true, () => PinToolbarItem(tool.Id));
            menu.Items.Add(new Separator());
        }

        bool hasShortcut = _settingsService.Settings.GetToolHotkey(tool.Id).key != 0;
        Add(hasShortcut ? "Change shortcut" : "Add shortcut", true, () =>
            Dispatcher.BeginInvoke(() => shortcut.Focus(), System.Windows.Threading.DispatcherPriority.Input));
        Add("Clear shortcut", hasShortcut, () =>
        {
            if (ToolListBuilder.TryClearShortcut(tool.Id, _settingsService))
                HotkeyChanged?.Invoke();
            RefreshToolbarLayoutDesigner();
        });
        return menu;
    }

    internal void OpenToolShortcuts()
    {
        HotkeysTab.IsChecked = true;
        HotkeysPanel.ScrollToTop();
    }

    private (List<string> PinnedIds, List<string> MoreIds) GetToolbarSectionIds()
    {
        var order = NormalizeToolbarOrderForUi(_settingsService.Settings.ToolbarToolOrderIds);
        var pinned = NormalizeToolbarPinnedForUi(_settingsService.Settings.ToolbarPinnedToolIds);

        var pinnedIds = order.Where(id => pinned.Contains(id)).ToList();
        var moreIds = order.Where(id => !pinned.Contains(id)).ToList();
        return (pinnedIds, moreIds);
    }

    private static List<string> NormalizeToolbarOrderForUi(List<string>? ids)
    {
        var known = ToolDef.AllToolbarItems().ToDictionary(tool => tool.Id, StringComparer.OrdinalIgnoreCase);
        var result = new List<string>();
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        foreach (var id in ids ?? ToolDef.DefaultToolbarOrderIds())
        {
            if (!string.IsNullOrWhiteSpace(id) && known.TryGetValue(id.Trim(), out var tool) && seen.Add(tool.Id))
                result.Add(tool.Id);
        }

        foreach (var tool in ToolDef.AllToolbarItems())
        {
            if (seen.Add(tool.Id))
                result.Add(tool.Id);
        }

        return result;
    }

    private static HashSet<string> NormalizeToolbarPinnedForUi(List<string>? ids)
    {
        var known = ToolDef.AllToolbarItems().ToDictionary(tool => tool.Id, StringComparer.OrdinalIgnoreCase);
        var pinned = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        foreach (var id in ids ?? ToolDef.DefaultPinnedToolbarIds())
        {
            if (!string.IsNullOrWhiteSpace(id) && known.TryGetValue(id.Trim(), out var tool))
                pinned.Add(tool.Id);
        }

        return pinned;
    }

    private void PinToolbarItem(string toolId)
    {
        var (pinned, more) = GetToolbarSectionIds();
        if (!more.Remove(toolId))
            return;

        pinned.Add(toolId);
        PersistToolbarLayout(pinned, more, toolId);
    }

    private void UnpinToolbarItem(string toolId)
    {
        var (pinned, more) = GetToolbarSectionIds();
        if (!pinned.Remove(toolId))
            return;

        more.Add(toolId);
        PersistToolbarLayout(pinned, more, toolId);
    }

    private void MoveToolbarItem(string toolId, bool pinnedSection, int delta)
    {
        var (pinned, more) = GetToolbarSectionIds();
        var list = pinnedSection ? pinned : more;
        int index = list.FindIndex(id => string.Equals(id, toolId, StringComparison.OrdinalIgnoreCase));
        int next = index + delta;
        if (index < 0 || next < 0 || next >= list.Count)
            return;

        (list[index], list[next]) = (list[next], list[index]);
        PersistToolbarLayout(pinned, more, toolId);
    }

    private void DropToolbarItem(string targetId, bool targetPinned, DragEventArgs e)
    {
        if (!TryGetDraggedToolbarItem(e, out var sourceId) ||
            string.Equals(sourceId, targetId, StringComparison.OrdinalIgnoreCase))
        {
            return;
        }

        var (pinned, more) = GetToolbarSectionIds();
        pinned.Remove(sourceId);
        more.Remove(sourceId);

        var targetList = targetPinned ? pinned : more;
        int insertIndex = targetList.FindIndex(id => string.Equals(id, targetId, StringComparison.OrdinalIgnoreCase));
        if (insertIndex < 0)
            insertIndex = targetList.Count;
        targetList.Insert(insertIndex, sourceId);

        PersistToolbarLayout(pinned, more);
        e.Handled = true;
    }

    private void ToolbarPinnedList_Drop(object sender, DragEventArgs e)
    {
        if (!TryGetDraggedToolbarItem(e, out var sourceId))
            return;

        var (pinned, more) = GetToolbarSectionIds();
        pinned.Remove(sourceId);
        more.Remove(sourceId);
        pinned.Add(sourceId);
        PersistToolbarLayout(pinned, more);
        e.Handled = true;
    }

    private void ToolbarMoreList_Drop(object sender, DragEventArgs e)
    {
        if (!TryGetDraggedToolbarItem(e, out var sourceId))
            return;

        var (pinned, more) = GetToolbarSectionIds();
        pinned.Remove(sourceId);
        more.Remove(sourceId);
        more.Add(sourceId);
        PersistToolbarLayout(pinned, more);
        e.Handled = true;
    }

    private void ToolbarList_DragOver(object sender, DragEventArgs e)
    {
        if (e.Data.GetDataPresent(ToolbarDragFormat))
        {
            e.Effects = DragDropEffects.Move;
            e.Handled = true;
        }
    }

    private static bool TryGetDraggedToolbarItem(DragEventArgs e, out string toolId)
    {
        toolId = e.Data.GetData(ToolbarDragFormat) as string ?? string.Empty;
        return !string.IsNullOrWhiteSpace(toolId);
    }

    private void ToolbarItemCard_PreviewMouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        if (sender is not Border { Tag: string toolId })
            return;

        _toolbarDragItemId = toolId;
        _toolbarDragStart = e.GetPosition(this);
    }

    private void ToolbarItemCard_MouseMove(object sender, MouseEventArgs e)
    {
        if (e.LeftButton != MouseButtonState.Pressed ||
            sender is not Border card ||
            string.IsNullOrWhiteSpace(_toolbarDragItemId))
        {
            return;
        }

        var pos = e.GetPosition(this);
        if (Math.Abs(pos.X - _toolbarDragStart.X) < SystemParameters.MinimumHorizontalDragDistance &&
            Math.Abs(pos.Y - _toolbarDragStart.Y) < SystemParameters.MinimumVerticalDragDistance)
        {
            return;
        }

        var data = new DataObject(ToolbarDragFormat, _toolbarDragItemId);
        DragDrop.DoDragDrop(card, data, DragDropEffects.Move);
        _toolbarDragItemId = null;
    }

    private void PersistToolbarLayout(List<string> pinnedIds, List<string> moreIds, string? focusToolId = null)
    {
        var previousPinned = _settingsService.Settings.ToolbarPinnedToolIds?.ToList();
        var previousOrder = _settingsService.Settings.ToolbarToolOrderIds?.ToList();

        try
        {
            _settingsService.Settings.ToolbarPinnedToolIds = pinnedIds.ToList();
            _settingsService.Settings.ToolbarToolOrderIds = pinnedIds.Concat(moreIds).ToList();
            _settingsService.Save();
            SetToolbarLayoutStatus(string.Empty);
            RefreshToolbarLayoutDesigner(focusToolId);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("settings.toolbar-layout", ex);
            _settingsService.Settings.ToolbarPinnedToolIds = previousPinned;
            _settingsService.Settings.ToolbarToolOrderIds = previousOrder;
            try
            {
                _settingsService.Save();
            }
            catch (Exception rollbackEx)
            {
                AppDiagnostics.LogError("settings.toolbar-layout-rollback", rollbackEx);
            }

            SetToolbarLayoutStatus("Toolbar layout was not saved. Previous layout restored.");
            ToastWindow.ShowError(
                "Toolbar layout failed",
                $"The previous toolbar layout was restored. Check Settings -> Toolbar and try again.\n{ex.Message}");
            RefreshToolbarLayoutDesigner();
        }
    }

    private void ResetToolbarLayoutBtn_Click(object sender, RoutedEventArgs e)
    {
        var previousPinned = _settingsService.Settings.ToolbarPinnedToolIds?.ToList();
        var previousOrder = _settingsService.Settings.ToolbarToolOrderIds?.ToList();

        try
        {
            _settingsService.Settings.ToolbarPinnedToolIds = null;
            _settingsService.Settings.ToolbarToolOrderIds = null;
            _settingsService.Save();
            SetToolbarLayoutStatus(string.Empty);
            RefreshToolbarLayoutDesigner();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("settings.toolbar-layout-reset", ex);
            _settingsService.Settings.ToolbarPinnedToolIds = previousPinned;
            _settingsService.Settings.ToolbarToolOrderIds = previousOrder;
            try
            {
                _settingsService.Save();
            }
            catch (Exception rollbackEx)
            {
                AppDiagnostics.LogError("settings.toolbar-layout-reset-rollback", rollbackEx);
            }

            SetToolbarLayoutStatus("Toolbar layout reset failed. Previous layout restored.");
            ToastWindow.ShowError(
                "Toolbar reset failed",
                $"The previous toolbar layout was restored. Check Settings -> Toolbar and try again.\n{ex.Message}");
            RefreshToolbarLayoutDesigner();
        }
    }

    private void SetToolbarLayoutStatus(string message)
    {
        ToolbarLayoutStatusText.Text = message;
        ToolbarLayoutStatusText.Visibility = string.IsNullOrWhiteSpace(message)
            ? Visibility.Collapsed
            : Visibility.Visible;
    }
}
