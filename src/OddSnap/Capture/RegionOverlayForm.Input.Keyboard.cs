using System.Drawing;
using System.Windows.Forms;
using OddSnap.Models;

namespace OddSnap.Capture;

public sealed partial class RegionOverlayForm
{
    // ProcessCmdKey always receives ESC (OnKeyDown sometimes doesn't)
    protected override bool ProcessCmdKey(ref Message msg, Keys keyData)
    {
        if ((keyData & Keys.KeyCode) == Keys.Escape)
        {
            Cancel();
            return true;
        }
        if (_flyoutOpen && TryHandleAnnotationToolHotkey(keyData & Keys.KeyCode))
        {
            CloseMoreToolsDropdown();
            RefreshToolbar();
            Invalidate();
            return true;
        }
        return base.ProcessCmdKey(ref msg, keyData);
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        if (e.KeyCode == Keys.Escape)
        {
            e.SuppressKeyPress = true;
            e.Handled = true;
            Cancel();
            return;
        }

        if (HandleAdjustingKey(e) || HandleEditorViewKey(e) || HandleEditorImageKey(e))
            return;

        if (IsEditor && e is { KeyCode: Keys.S, Control: true })
        {
            e.SuppressKeyPress = true;
            e.Handled = true;
            SaveEditor(asCopy: e.Shift && CanSaveCopy);
            return;
        }

        // Undo must work in all states (emoji placing, typing, etc.)
        if (e is { KeyCode: Keys.Z, Control: true, Shift: false } && _past.Count > 0)
        {
            Undo();
            return;
        }

        if ((e.KeyCode == Keys.Y && e.Control || e.KeyCode == Keys.Z && e.Control && e.Shift) && _future.Count > 0)
        {
            Redo();
            return;
        }

        // All search/text input is handled by off-screen TextBoxes
        if (_emojiPickerOpen) return;

        // Emoji placing: Tab re-opens picker
        if (_mode == CaptureMode.Emoji && _isPlacingEmoji)
        {
            if (e.KeyCode == Keys.Tab) { _emojiPickerOpen = true; _isPlacingEmoji = false; ShowEmojiSearchBox(); QueueEmojiWarmup(); RefreshToolbar(); }
            return;
        }

        if (_fontPickerOpen) return;
        if (_isTyping) return;
        if (HandleSelectedDrawingKey(e)) return;
        if (TryHandleAnnotationToolHotkey(e.KeyCode))
        {
            e.SuppressKeyPress = true;
            e.Handled = true;
            RefreshToolbar();
            Invalidate();
            return;
        }

        // Done drawing: back to choosing what to capture.
        if (!IsEditor && e.KeyCode == Keys.Enter && ToolDef.IsAnnotationTool(_mode))
        {
            SetMode(CaptureMode.Rectangle);
            e.Handled = e.SuppressKeyPress = true;
        }
    }

    /// <summary>A for arrow, T for text: works next to the number keys.</summary>
    private ToolDef? FindToolByLetter(uint key) => key is < 'A' or > 'Z'
        ? null
        : _visibleTools.FirstOrDefault(tool => tool.Letter == key && (tool.Group == 1 || IsEditor));

    private bool TryHandleAnnotationToolHotkey(Keys keyCode)
    {
        uint mod = 0;
        if ((ModifierKeys & Keys.Control) != 0) mod |= Native.User32.MOD_CONTROL;
        if ((ModifierKeys & Keys.Alt) != 0) mod |= Native.User32.MOD_ALT;
        if ((ModifierKeys & Keys.Shift) != 0) mod |= Native.User32.MOD_SHIFT;
        uint vk = unchecked((uint)(keyCode & Keys.KeyCode));

        if (!_annotationHotkeysByChord.TryGetValue((mod, vk), out var tool))
            tool = mod == 0 ? FindToolByLetter(vk) : null;
        if (tool?.Mode is null)
            return false;

        SetTool(tool);
        return true;
    }
}
