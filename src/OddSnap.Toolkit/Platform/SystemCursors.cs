using Avalonia.Input;

namespace OddSnap.Toolkit;

/// <summary>The cursors of the system, for the windows and the forms.</summary>
internal static class SystemCursors
{
    private static readonly Dictionary<StandardCursorType, Cursor> Made = [];

    public static Cursor Get(StandardCursorType type) => Made.TryGetValue(type, out var cursor) ? cursor : Made[type] = new Cursor(type);

    /// <summary>The system has other pictures for them now.</summary>
    public static void Reload()
    {
        Made.Clear();
        System.Windows.Input.Mouse.ShowCursor();
        foreach (var form in System.Windows.Forms.Form.OpenForms)
            form.ShowCursor();
    }
}
