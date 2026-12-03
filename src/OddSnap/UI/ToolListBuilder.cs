using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;
using Button = System.Windows.Controls.Button;
using CheckBox = System.Windows.Controls.CheckBox;
using Cursors = System.Windows.Input.Cursors;
using Orientation = System.Windows.Controls.Orientation;
using TextBox = System.Windows.Controls.TextBox;

namespace OddSnap.UI;

/// <summary>
/// Shared builder that creates the unified tool list (icon + checkbox + hotkey box)
/// used by both SettingsWindow and SetupWizard.
/// </summary>
public static class ToolListBuilder
{
    public static readonly (string id, string label, char icon)[] ExtraTools =
        ToolDef.ToolbarActions.Concat(ToolDef.HotkeyOnlyActions)
            .Select(tool => (tool.Id, tool.Label, tool.Icon)).ToArray();

    private static readonly HashSet<StackPanel> RestoringEnabledToolPanels = new();

    /// <summary>
    /// Row icon for a tool, sized and colored like the Segoe Fluent glyphs on every other
    /// settings row (18px, primary text color) so all rows read the same.
    /// </summary>
    public static FrameworkElement CreateRowIcon(string toolId, char glyph)
    {
        _ = glyph;
        var icon = ToolIcons.CreateToolIconElement(toolId, 20);
        icon.Opacity = 0.92;
        icon.HorizontalAlignment = System.Windows.HorizontalAlignment.Center;
        icon.VerticalAlignment = VerticalAlignment.Center;
        return new Border
        {
            Width = 28,
            Height = 28,
            Margin = new Thickness(0, 0, 10, 0),
            VerticalAlignment = VerticalAlignment.Center,
            Child = icon,
        };
    }

    public static void Build(StackPanel panel, SettingsService settingsService, FrameworkElement owner, Action? hotkeyChanged = null)
    {
        panel.Children.Clear();
        var s = settingsService.Settings;
        var enabled = s.EnabledTools ?? ToolDef.DefaultEnabledIds();
        // Icon color for rendering Fluent glyphs to bitmaps
        var segoe = UiChrome.UiFontFamily;

        void AddHeader(string text)
        {
            // Same section header style as the XAML pages.
            var header = new TextBlock { Text = text };
            header.SetResourceReference(FrameworkElement.StyleProperty, "SectionLabel");
            if (panel.Children.Count > 0)
                header.Margin = new Thickness(0, 18, 0, 6);
            panel.Children.Add(header);
        }

        void AddToolRow(string toolId, string label, char icon, bool hasToolbarToggle, bool showHotkey)
        {
            // Same card as every other Settings row (Windows 11 settings card).
            var card = new Border
            {
                Padding = new Thickness(16, 8, 16, 8),
                Margin = new Thickness(0, 0, 0, 4),
                MinHeight = 68,
                BorderThickness = new Thickness(1),
                SnapsToDevicePixels = true,
            };
            card.SetResourceReference(Border.CornerRadiusProperty, "ControlCornerRadius");
            card.SetResourceReference(Border.BackgroundProperty, "CardBackgroundFillColorDefaultBrush");
            card.SetResourceReference(Border.BorderBrushProperty, "CardStrokeColorDefaultBrush");

            var grid = new Grid();
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var left = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };

            if (icon != '\0')
            {
                left.Children.Add(CreateRowIcon(toolId, icon));
            }

            var labelBlock = new TextBlock
            {
                Text = label,
                FontSize = 14,
                FontFamily = segoe,
                VerticalAlignment = VerticalAlignment.Center,
            };
            labelBlock.SetResourceReference(TextBlock.ForegroundProperty, "ThemeTextPrimaryBrush");
            left.Children.Add(labelBlock);

            Grid.SetColumn(left, 0);
            grid.Children.Add(left);

            Wpf.Ui.Controls.ToggleSwitch CreateToolbarToggle(string id)
            {
                // "Show in toolbar", on the right like every other settings toggle.
                var toggle = new Wpf.Ui.Controls.ToggleSwitch
                {
                    IsChecked = enabled.Contains(id),
                    Tag = id,
                    OffContent = LocalizationService.Translate("Off"),
                    OnContent = LocalizationService.Translate("On"),
                    LabelPosition = Wpf.Ui.Controls.ElementPlacement.Left,
                    VerticalAlignment = VerticalAlignment.Center,
                    Margin = new Thickness(16, 0, 0, 0),
                    ToolTip = LocalizationService.Translate("Show in toolbar"),
                };
                System.Windows.Automation.AutomationProperties.SetName(toggle, $"{LocalizationService.Translate("Show in toolbar")}: {label}");
                toggle.Checked += (_, _) => SaveEnabledTools(panel, settingsService);
                toggle.Unchecked += (_, _) => SaveEnabledTools(panel, settingsService);
                return toggle;
            }

            if (showHotkey)
            {
                var right = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };

                var hkBox = new TextBox();
                hkBox.SetResourceReference(TextBox.StyleProperty, "HotkeyBox");
                WireHotkeyBox(hkBox, toolId, settingsService, owner, hotkeyChanged);

                var clearBtn = new Button
                {
                    ToolTip = LocalizationService.Translate("Clear shortcut"),
                };
                System.Windows.Automation.AutomationProperties.SetName(clearBtn, LocalizationService.Translate("Clear shortcut"));
                clearBtn.SetResourceReference(Button.StyleProperty, "ClearBtn");
                var capturedBox = hkBox;
                var capturedId = toolId;
                clearBtn.Click += (_, _) =>
                {
                    var (previousMod, previousKey) = settingsService.Settings.GetToolHotkey(capturedId);
                    try
                    {
                        settingsService.Settings.SetToolHotkey(capturedId, 0, 0);
                        settingsService.Save();
                        capturedBox.Text = HotkeyFormatter.Format(0, 0);
                        hotkeyChanged?.Invoke();
                    }
                    catch (Exception ex)
                    {
                        AppDiagnostics.LogError("settings.tool-hotkey-clear", ex);
                        settingsService.Settings.SetToolHotkey(capturedId, previousMod, previousKey);
                        try
                        {
                            settingsService.Save();
                        }
                        catch (Exception rollbackEx)
                        {
                            AppDiagnostics.LogError("settings.tool-hotkey-clear-rollback", rollbackEx);
                        }

                        capturedBox.Text = HotkeyFormatter.Format(previousMod, previousKey);
                        ShowToolHotkeySaveFailed("clear", restoredConflict: false, ex);
                    }
                };

                right.Children.Add(hkBox);
                right.Children.Add(clearBtn);
                if (hasToolbarToggle)
                    right.Children.Add(CreateToolbarToggle(toolId));

                Grid.SetColumn(right, 1);
                grid.Children.Add(right);
            }

            card.Child = grid;
            panel.Children.Add(card);
        }

        AddHeader("Capture tools");
        foreach (var t in ToolDef.AllTools.Where(t => t.Group == 0))
            AddToolRow(t.Id, t.Label, t.Icon, true, true);

        AddHeader("Capture actions");
        foreach (var (id, label, icon) in ExtraTools)
            AddToolRow(id, label, icon, false, true);

        AddHeader("Annotation tools");
        foreach (var t in ToolDef.AllTools.Where(t => t.Group == 1))
            AddToolRow(t.Id, t.Label, t.Icon, true, true);

        LocalizationService.ApplyTo(panel, settingsService.Settings.InterfaceLanguage);
    }

    private static void SaveEnabledTools(StackPanel panel, SettingsService svc)
    {
        if (RestoringEnabledToolPanels.Contains(panel))
            return;

        var previous = (svc.Settings.EnabledTools ?? ToolDef.DefaultEnabledIds()).ToList();
        var enabledIds = new System.Collections.Generic.List<string>();
        foreach (var card in panel.Children.OfType<Border>())
        {
            if (card.Child is not Grid g) continue;
            foreach (var sp in g.Children.OfType<StackPanel>())
                foreach (var cb in sp.Children.OfType<System.Windows.Controls.Primitives.ToggleButton>())
                {
                    if (cb.Tag is string id && cb.IsChecked == true)
                        enabledIds.Add(id);
                }
        }
        if (!enabledIds.Any(id => ToolDef.AllTools.Any(t => t.Id == id && t.Group == 0)))
        {
            RestoreEnabledToolChecks(panel, previous);
            ToastWindow.ShowError("Tool required", "Keep at least one capture tool enabled.");
            return;
        }

        try
        {
            svc.Settings.EnabledTools = enabledIds;
            svc.Save();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("settings.enabled-tools", ex);
            svc.Settings.EnabledTools = previous;
            try
            {
                svc.Save();
            }
            catch (Exception rollbackEx)
            {
                AppDiagnostics.LogError("settings.enabled-tools-rollback", rollbackEx);
            }

            RestoreEnabledToolChecks(panel, previous);
            ShowEnabledToolsSaveFailed(ex);
        }
    }

    private static void ShowEnabledToolsSaveFailed(Exception ex)
    {
        ToastWindow.ShowError(
            "Tool setting failed",
            $"The previous enabled tools were restored. Check Settings -> Tools and try again.\n{ex.Message}");
    }

    private static void RestoreEnabledToolChecks(StackPanel panel, IReadOnlyCollection<string> enabledIds)
    {
        RestoringEnabledToolPanels.Add(panel);
        try
        {
            foreach (var card in panel.Children.OfType<Border>())
            {
                if (card.Child is not Grid g) continue;
                foreach (var sp in g.Children.OfType<StackPanel>())
                    foreach (var cb in sp.Children.OfType<System.Windows.Controls.Primitives.ToggleButton>())
                    {
                        if (cb.Tag is string id)
                            cb.IsChecked = enabledIds.Contains(id);
                    }
            }
        }
        finally
        {
            RestoringEnabledToolPanels.Remove(panel);
        }
    }

    private static void WireHotkeyBox(TextBox box, string toolId, SettingsService svc, FrameworkElement owner, Action? hotkeyChanged)
    {
        var (mod0, key0) = svc.Settings.GetToolHotkey(toolId);
        box.Text = HotkeyFormatter.Format(mod0, key0);
        bool isRecording = false;

        void StartRecording()
        {
            isRecording = true;
            box.Text = LocalizationService.Translate("Press keys...");
        }

        void RestoreHotkeyText()
        {
            var (m, k) = svc.Settings.GetToolHotkey(toolId);
            box.Text = HotkeyFormatter.Format(m, k);
        }

        void StopRecording()
        {
            isRecording = false;
            Keyboard.ClearFocus();
        }

        box.PreviewMouseDown += (_, e) =>
        {
            if (!box.IsKeyboardFocusWithin)
            {
                e.Handled = true;
                box.Focus();
            }

            StartRecording();
        };
        box.GotFocus += (_, _) =>
        {
            StartRecording();
        };
        box.LostFocus += (_, _) =>
        {
            isRecording = false;
            RestoreHotkeyText();
        };
        box.Unloaded += (_, _) => isRecording = false;
        void AcceptKey(Key rawKey)
        {
            if (!isRecording) return;
            if (rawKey == Key.Escape)
            {
                RestoreHotkeyText();
                StopRecording();
                return;
            }

            if (IsModifierOnly(rawKey))
                return;

            uint mod = HotkeyFormatter.GetActiveModifiers();
            uint vk = (uint)KeyInterop.VirtualKeyFromKey(rawKey);
            if (vk == 0) return;
            if (!IsOverlayOnlyTool(toolId) && HotkeyFormatter.IsUnsafeModifierlessGlobalHotkey(mod, vk))
            {
                ToastWindow.ShowError(
                    "Hotkey needs a modifier",
                    "Use Ctrl, Alt, Shift, or Win with this key. Print Screen and F1-F24 can be used by themselves.");
                RestoreHotkeyText();
                StopRecording();
                return;
            }
            if (!IsOverlayOnlyTool(toolId) && !ModifierlessHotkeyConfirmation.Confirm(owner, mod, vk))
            {
                RestoreHotkeyText();
                StopRecording();
                return;
            }

            var previous = svc.Settings.GetToolHotkey(toolId);
            var conflict = HotkeyConflictResolver.Find(svc.Settings, toolId, mod, vk);
            (uint Modifiers, uint Key)? clearedConflict = null;
            if (conflict != null)
            {
                var combo = HotkeyFormatter.Format(mod, vk);
                if (!ThemedConfirmDialog.Confirm(
                        Window.GetWindow(owner),
                        "Hotkey conflict",
                        $"{combo} is already used by \"{conflict.Label}\".\n\nReplace it?",
                        "Replace",
                        "Cancel",
                        danger: false))
                {
                    RestoreHotkeyText();
                    StopRecording();
                    return;
                }

                clearedConflict = HotkeyConflictResolver.Clear(svc.Settings, conflict);
            }

            try
            {
                svc.Settings.SetToolHotkey(toolId, mod, vk);
                svc.Save();
                box.Text = HotkeyFormatter.Format(mod, vk);
                StopRecording();
                hotkeyChanged?.Invoke();
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogError("settings.tool-hotkey", ex);
                svc.Settings.SetToolHotkey(toolId, previous.mod, previous.key);
                if (conflict != null)
                    HotkeyConflictResolver.Restore(svc.Settings, conflict, clearedConflict);

                try
                {
                    svc.Save();
                }
                catch (Exception rollbackEx)
                {
                    AppDiagnostics.LogError("settings.tool-hotkey-rollback", rollbackEx);
                }

                RestoreHotkeyText();
                StopRecording();
                ShowToolHotkeySaveFailed("change", clearedConflict.HasValue, ex);
            }
        }

        box.PreviewKeyDown += (_, e) =>
        {
            if (!isRecording) return;
            e.Handled = true;
            var key = HotkeyFormatter.NormalizeKey(e);
            AcceptKey(key);
        };
        box.PreviewKeyUp += (_, e) =>
        {
            if (!isRecording) return;
            var key = HotkeyFormatter.NormalizeKey(e);
            if (key is Key.Snapshot or Key.Pause or Key.Cancel)
            {
                e.Handled = true;
                AcceptKey(key);
            }
        };
    }

    private static void ShowToolHotkeySaveFailed(string action, bool restoredConflict, Exception ex)
    {
        var conflictCopy = restoredConflict
            ? " Any replaced hotkey was restored."
            : string.Empty;
        ToastWindow.ShowError(
            "Hotkey failed",
            $"The previous hotkey was restored after the failed {action}.{conflictCopy} Check Settings -> Tools and try again.\n{ex.Message}");
    }

    private static bool IsModifierOnly(Key key) =>
        key is Key.LeftAlt or Key.RightAlt or Key.LeftCtrl or Key.RightCtrl
            or Key.LeftShift or Key.RightShift or Key.LWin or Key.RWin;

    // Annotation tools are overlay-local quick keys (defaults are bare 1..9); they are never
    // registered system-wide, so a modifierless key is safe for them.
    private static bool IsOverlayOnlyTool(string toolId) =>
        ToolDef.AllTools.Any(t => t.Group == 1 && string.Equals(t.Id, toolId, StringComparison.OrdinalIgnoreCase));

}
