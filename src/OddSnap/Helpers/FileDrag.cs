using System.Collections.Specialized;
using System.IO;
using System.Windows;
using System.Windows.Input;
using DataObject = System.Windows.DataObject;
using DragDrop = System.Windows.DragDrop;
using DragDropEffects = System.Windows.DragDropEffects;
using Point = System.Windows.Point;

namespace OddSnap.Helpers;

/// <summary>Dragging a file out of a window into another app.</summary>
internal static class FileDrag
{
    /// <summary>How far the mouse has to move with its button down, so that a click stays a click.</summary>
    private const double Threshold = 5;

    /// <summary>Starts the drag itself. Tests put their own here.</summary>
    internal static Action<UIElement, string> Start { get; set; } = StartWithSystem;

    /// <param name="getFile">The file under what was pressed, or null when nothing can be dragged there.</param>
    /// <param name="starting">Runs right before the drag.</param>
    /// <param name="missing">Runs instead when the file is gone.</param>
    public static void Attach(UIElement surface, Func<object, string?> getFile, Action? starting = null, Action? missing = null)
    {
        Point from = default;
        string? file = null;
        surface.PreviewMouseLeftButtonDown += (_, e) =>
        {
            from = e.GetPosition(surface);
            file = getFile(e.OriginalSource);
        };
        surface.PreviewMouseLeftButtonUp += (_, _) => file = null;
        surface.PreviewMouseMove += (_, e) =>
        {
            if (file is null || e.LeftButton != MouseButtonState.Pressed)
                return;
            var moved = e.GetPosition(surface) - from;
            if (Math.Abs(moved.X) < Threshold && Math.Abs(moved.Y) < Threshold)
                return;

            string path = file;
            file = null;
            if (!File.Exists(path))
            {
                missing?.Invoke();
                return;
            }
            starting?.Invoke();
            Start(surface, path);
        };
    }

    internal static void StartWithSystem(UIElement surface, string path)
    {
        var data = new DataObject();
        data.SetFileDropList(new StringCollection { path });
        DragDrop.DoDragDrop(surface, data, DragDropEffects.Copy);
    }
}
