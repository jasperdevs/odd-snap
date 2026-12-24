using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;
using TextBox = System.Windows.Controls.TextBox;

namespace OddSnap.UI;

/// <summary>Shared pieces of a tool row: its icon, shortcut box and on/off state.</summary>
public static class ToolListBuilder
{
    public static readonly (string id, string label, char icon)[] ExtraTools =
        ToolDef.ToolbarActions.Concat(ToolDef.HotkeyOnlyActions)
            .Select(tool => (tool.Id, tool.Label, tool.Icon)).ToArray();

    /// <summary>
    /// Row icon for a tool, sized and colored like the Segoe Fluent glyphs on every other
    /// settings row (20px, primary text color) so all rows read the same.
    /// </summary>
    public static FrameworkElement CreateRowIcon(string toolId, char glyph)
    {
        _ = glyph;
        var icon = ToolIcons.CreateToolIconElement(toolId, 20);
        icon.HorizontalAlignment = System.Windows.HorizontalAlignment.Center;
        icon.VerticalAlignment = VerticalAlignment.Center;
        return new Border
        {
            Width = 28,
            Height = 28,
            Margin = new Thickness(0, 0, 8, 0),
            VerticalAlignment = VerticalAlignment.Center,
            Child = icon,
        };
    }

    /// <summary>Text box that shows a tool's shortcut and records a new one when focused.</summary>
    public static TextBox CreateShortcutBox(string toolId, string label, SettingsService settingsService, FrameworkElement owner, Action? hotkeyChanged)
    {
        var box = new TextBox();
        box.SetResourceReference(FrameworkElement.StyleProperty, "ShortcutPill");
        LocalizationService.SetIsLeftToRight(box, true);
        System.Windows.Automation.AutomationProperties.SetName(box, $"{LocalizationService.Translate("Keyboard shortcuts")}: {label}");
        WireHotkeyBox(box, toolId, settingsService, owner, hotkeyChanged);
        return box;
    }

    /// <summary>Removes a tool's shortcut. Restores it and reports the problem when saving fails.</summary>
    public static bool TryClearShortcut(string toolId, SettingsService settingsService)
    {
        var (previousMod, previousKey) = settingsService.Settings.GetToolHotkey(toolId);
        try
        {
            settingsService.Settings.SetToolHotkey(toolId, 0, 0);
            settingsService.Save();
            return true;
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("settings.tool-hotkey-clear", ex);
            settingsService.Settings.SetToolHotkey(toolId, previousMod, previousKey);
            try
            {
                settingsService.Save();
            }
            catch (Exception rollbackEx)
            {
                AppDiagnostics.LogError("settings.tool-hotkey-clear-rollback", rollbackEx);
            }

            ShowToolHotkeySaveFailed(restoredConflict: false, ex);
            return false;
        }
    }

    public static bool IsToolEnabled(AppSettings settings, string toolId)
        => (settings.EnabledTools ?? ToolDef.DefaultEnabledIds()).Contains(toolId, StringComparer.OrdinalIgnoreCase);

    /// <summary>Turns a tool on or off. Returns false, with nothing changed, when that is not possible.</summary>
    public static bool TrySetToolEnabled(SettingsService svc, string toolId, bool enabled)
    {
        var previous = svc.Settings.EnabledTools;
        var enabledIds = (previous ?? ToolDef.DefaultEnabledIds())
            .Where(id => !id.Equals(toolId, StringComparison.OrdinalIgnoreCase))
            .ToList();
        if (enabled)
            enabledIds.Add(toolId);

        if (!enabledIds.Any(id => ToolDef.AllTools.Any(t => t.Id == id && t.Group == 0)))
        {
            ToastWindow.ShowError("Tool required", "Keep at least one capture tool enabled.");
            return false;
        }

        try
        {
            svc.Settings.EnabledTools = enabledIds;
            svc.Save();
            return true;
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

            ShowEnabledToolsSaveFailed(ex);
            return false;
        }
    }

    private static void ShowEnabledToolsSaveFailed(Exception ex)
    {
        ToastWindow.ShowError(
            "Tool setting failed",
            $"The previous enabled tools were restored. Check Settings -> Tools and try again.\n{ex.Message}");
    }

    private static void WireHotkeyBox(TextBox box, string toolId, SettingsService svc, FrameworkElement owner, Action? hotkeyChanged)
    {
        var (mod0, key0) = svc.Settings.GetToolHotkey(toolId);
        bool isRecording = false;

        // The style hides an empty shortcut until its row is pointed at.
        void ShowShortcut(uint mod, uint key)
        {
            box.Tag = key == 0 ? "Empty" : null;
            box.Text = key == 0 ? LocalizationService.Translate("Add shortcut") : HotkeyFormatter.Format(mod, key);
        }

        ShowShortcut(mod0, key0);
        WindowsShortcutRecording.Attach(box);

        void StartRecording()
        {
            isRecording = true;
            box.Text = LocalizationService.Translate("Press keys...");
        }

        void RestoreHotkeyText()
        {
            var (m, k) = svc.Settings.GetToolHotkey(toolId);
            ShowShortcut(m, k);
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
                        LocalizationService.Format("{0} is already used by \"{1}\".", combo, LocalizationService.Translate(conflict.Label)) + "\n\nReplace it?",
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
                ShowShortcut(mod, vk);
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
                ShowToolHotkeySaveFailed(clearedConflict.HasValue, ex);
            }
        }

        box.PreviewKeyDown += (_, e) =>
        {
            if (!isRecording || HotkeyFormatter.IsTab(e)) return;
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

    private static void ShowToolHotkeySaveFailed(bool restoredConflict, Exception ex)
    {
        var conflictCopy = restoredConflict
            ? " " + LocalizationService.Translate("Any replaced hotkey was restored.")
            : string.Empty;
        ToastWindow.ShowError(
            "Hotkey failed",
            LocalizationService.Translate("The previous hotkey was restored.") + conflictCopy + " " +
                LocalizationService.Translate("Check Settings -> Tools and try again.") + "\n" + ex.Message);
    }

    private static bool IsModifierOnly(Key key) =>
        key is Key.LeftAlt or Key.RightAlt or Key.LeftCtrl or Key.RightCtrl
            or Key.LeftShift or Key.RightShift or Key.LWin or Key.RWin;

    // Annotation tools are overlay-local quick keys (defaults are bare 1..9); they are never
    // registered system-wide, so a modifierless key is safe for them.
    private static bool IsOverlayOnlyTool(string toolId) =>
        ToolDef.AllTools.Any(t => t.Group == 1 && string.Equals(t.Id, toolId, StringComparison.OrdinalIgnoreCase));

}
