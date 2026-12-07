using System.Drawing;
using System.Windows.Forms;
using OddSnap.Helpers;

namespace OddSnap.Capture;

public sealed partial class RegionOverlayForm
{
    private void UpdateToolbarTooltip(Point cursor)
    {
        if (!IsToolbarInteractive() || _flyoutOpen || _hoveredButton < 0 || _hoveredButton >= _toolbarLabels.Length)
        {
            HideToolbarTooltip();
            return;
        }

        if (_tooltipButton == _hoveredButton)
            return;

        _tooltipButton = _hoveredButton;
        _toolbarToolTip ??= new WindowsToolTip();

        var text = GetToolbarTooltipText(_hoveredButton);
        if (string.IsNullOrWhiteSpace(text))
        {
            HideToolbarTooltip();
            return;
        }

        var anchor = _toolbarButtons[_hoveredButton];
        var anchorScreen = new Rectangle(
            _virtualBounds.X + anchor.X,
            _virtualBounds.Y + anchor.Y,
            anchor.Width,
            anchor.Height);
        _toolbarToolTip.ShowNear(this, text, anchorScreen, IsBottomDock);
    }

    private string? GetToolbarTooltipText(int button)
    {
        if (button < 0 || button >= _toolbarLabels.Length)
            return null;

        var text = _toolbarLabels[button];
        if (button < _mainBarTools.Length)
        {
            var tool = _mainBarTools[button];
            var hotkey = GetCachedToolHotkey(tool.Id);
            string? letter = tool.Letter != 0 && (tool.Group == 1 || IsEditor) ? tool.Letter.ToString() : null;
            string? shortcut = hotkey.Key != 0 && !(IsEditor && tool.Group == 0) ? HotkeyFormatter.Format(hotkey.Modifiers, hotkey.Key) : null;
            if ((letter ?? shortcut) is not null)
                text += $"  ({string.Join(", ", new[] { letter, shortcut }.OfType<string>())})";
        }

        return text;
    }

    private void UpdateTextToolbarTooltip()
    {
        if (_hoveredTextBtn < 0 || _fontPickerOpen || _textStylePopupOpen || _colorPickerOpen)
        {
            HideToolbarTooltip();
            return;
        }

        _tooltipButton = -1;
        _toolbarToolTip ??= new WindowsToolTip();
        var anchor = Rectangle.Round(GetTextToolbarButtonRect(_hoveredTextBtn));
        anchor.Offset(_virtualBounds.Location);
        _toolbarToolTip.ShowNear(this, GetTextToolbarTooltip(_hoveredTextBtn), anchor, above: true);
    }

    protected override AccessibleObject CreateAccessibilityInstance()
        => new ChromeAccessibleObject(this, "OddSnap", GetAccessibleToolbarItems);

    /// <summary>The toolbar is drawn on a click-through window, so this window reports its buttons.</summary>
    private IReadOnlyList<ChromeAccessibleItem> GetAccessibleToolbarItems()
    {
        var items = new List<ChromeAccessibleItem>();
        if (IsToolbarInteractive())
        {
            for (int i = 0; i < BtnCount; i++)
            {
                int index = i;
                var bounds = _toolbarButtons[i];
                bounds.Offset(_virtualBounds.Location);
                bool selected = _toolbarModes[i] is not null &&
                    string.Equals(_toolbarToolIds[i], _activeToolId, StringComparison.OrdinalIgnoreCase);
                items.Add(new ChromeAccessibleItem(_toolbarLabels[i], null, bounds, selected, () => InvokeToolbarButton(index)));
            }
        }

        if (_isTyping)
        {
            for (int i = 0; i < TextToolbarButtonCount; i++)
            {
                int index = i;
                var bounds = Rectangle.Round(GetTextToolbarButtonRect(i));
                bounds.Offset(_virtualBounds.Location);
                items.Add(new ChromeAccessibleItem(GetTextToolbarTooltip(i), null, bounds, IsTextToolbarButtonOn(i),
                    () => InvokeTextToolbarButton(index)));
            }
        }

        return items;
    }

    private void HideToolbarTooltip()
    {
        _tooltipButton = -1;
        try { _toolbarToolTip?.Hide(); } catch { }
    }

    private bool IsToolbarInteractive()
        => !_isSelecting && _toolbarForm is { IsDisposed: false, Visible: true };
}
