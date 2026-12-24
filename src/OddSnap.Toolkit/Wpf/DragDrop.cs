using System.Collections.Specialized;
using System.Windows.Input;
using System.Windows.Media;
using Avalonia.Input;
using Avalonia.Platform.Storage;
using OddSnap.Toolkit;
using IInputElement = System.Windows.Input.IInputElement;
using AvaloniaDrag = Avalonia.Input.DragDrop;

namespace System.Windows
{
    [Flags] public enum DragDropEffects { None = 0, Copy = 1, Move = 2, Link = 4, Scroll = int.MinValue, All = Copy | Move | Scroll }

    public static class DataFormats
    {
        public const string FileDrop = "FileDrop", Text = "Text", UnicodeText = "UnicodeText", Bitmap = "Bitmap", Html = "HTML Format";
    }

    public interface IDataObject
    {
        bool GetDataPresent(string format);
        object? GetData(string format);
    }

    public sealed class DataObject : IDataObject
    {
        private readonly Dictionary<string, object> _data = [];
        public DataObject() { }
        public DataObject(string format, object data) => SetData(format, data);
        public void SetData(string format, object data) => _data[format] = data;
        public void SetText(string text) => SetData(DataFormats.UnicodeText, text);
        public void SetFileDropList(StringCollection files) => SetData(DataFormats.FileDrop, files.Cast<string>().ToArray());
        public bool GetDataPresent(string format) => _data.ContainsKey(format);
        public object? GetData(string format) => _data.GetValueOrDefault(format);
        internal IReadOnlyDictionary<string, object> All => _data;
    }

    public sealed class DragEventArgs(IDataObject data, Func<IInputElement?, Point> position) : RoutedEventArgs
    {
        public IDataObject Data { get; } = data;
        public DragDropEffects Effects { get; set; } = DragDropEffects.Copy;
        public DragDropEffects AllowedEffects { get; init; } = DragDropEffects.All;
        public Point GetPosition(IInputElement relativeTo) => position(relativeTo);
        private protected override void CallTyped(Delegate handler, object sender) => ((DragEventHandler)handler)(sender, this);
    }

    public sealed class GiveFeedbackEventArgs(DragDropEffects effects) : RoutedEventArgs
    {
        public DragDropEffects Effects { get; } = effects;
        public bool UseDefaultCursors { get; set; } = true;
        private protected override void CallTyped(Delegate handler, object sender) => ((GiveFeedbackEventHandler)handler)(sender, this);
    }

    public static class DragDrop
    {
        /// <summary>What is dragged inside the app, with its own kinds of data.</summary>
        internal static DataObject? Own { get; private set; }

        /// <summary>Lasts until the mouse is let go. The mouse button has to be down.</summary>
        public static DragDropEffects DoDragDrop(DependencyObject source, object data, DragDropEffects allowed)
        {
            if ((source as Visual)?.Surface is not ViewSurface { View.LastPress: { } press })
                return DragDropEffects.None;
            var own = data as DataObject ?? new DataObject(data is string ? DataFormats.UnicodeText : data.GetType().FullName!, data);
            Own = own;
            if (source is UIElement element)
                element.RaiseEvent(new GiveFeedbackEventArgs(allowed) { RoutedEvent = UIElement.GiveFeedbackEvent });
            try
            {
                var effect = Clipboards.Wait(async () => await AvaloniaDrag.DoDragDropAsync(press, await ToTransfer(own), (Avalonia.Input.DragDropEffects)((int)allowed & 7)));
                return (DragDropEffects)effect;
            }
            finally
            {
                Own = null;
                Mouse.WasTaken();
            }
        }

        private static async Task<DataTransfer> ToTransfer(DataObject data)
        {
            var transfer = new DataTransfer();
            var item = new DataTransferItem();
            item.SetText(data.GetData(DataFormats.UnicodeText) as string ?? data.GetData(DataFormats.Text) as string ?? (data.GetDataPresent(DataFormats.FileDrop) ? string.Join('\n', (string[])data.GetData(DataFormats.FileDrop)!) : ""));
            var files = new List<DataTransferItem>();
            foreach (var path in data.GetData(DataFormats.FileDrop) as string[] ?? [])
                if (await FileDialogs.Storage(null).TryGetFileFromPathAsync(path) is { } file)
                    files.Add(DataTransferItem.CreateFile(file));
            if (files.Count == 0)
                transfer.Add(item);
            foreach (var file in files)
                transfer.Add(file);
            return transfer;
        }
    }

    /// <summary>What another program drags over a window.</summary>
    internal sealed class DropTarget(ViewSurface surface)
    {
        private UIElement? _over;

        private sealed class Dropped(IDataTransfer data) : IDataObject
        {
            public bool GetDataPresent(string format) => GetData(format) is not null;

            public object? GetData(string format) => format switch
            {
                DataFormats.FileDrop => data.TryGetFiles()?.Select(file => file.Path.LocalPath).ToArray() is { Length: > 0 } files ? files : null,
                DataFormats.Text or DataFormats.UnicodeText => data.TryGetText(),
                DataFormats.Bitmap => data.TryGetBitmap() is { } picture ? Clipboards.FromAvalonia(picture) : null,
                _ => null
            };
        }

        private static UIElement? Accepting(UIElement? element)
        {
            while (element is { AllowDrop: false })
                element = element.RouteParent;
            return element;
        }

        private DragEventArgs Make(Avalonia.Input.DragEventArgs e, RoutedEvent happening)
        {
            var at = e.GetPosition(surface.View);
            var point = new Point(at.X, at.Y);
            return new DragEventArgs(DragDrop.Own ?? (IDataObject)new Dropped(e.DataTransfer), relativeTo => relativeTo is Visual visual ? surface.Root.TransformToDescendantPoint(visual, point) : point) { RoutedEvent = happening, AllowedEffects = (DragDropEffects)e.DragEffects };
        }

        public void Over(Avalonia.Input.DragEventArgs e)
        {
            var at = e.GetPosition(surface.View);
            var over = Accepting(surface.Root.HitTest(new Point(at.X, at.Y)));
            DragEventArgs? entered = null;
            if (over != _over)
            {
                Leave();
                _over = over;
                over?.RaiseEvent(entered = Make(e, UIElement.DragEnterEvent));
            }

            var args = Make(e, UIElement.DragOverEvent);
            if (entered is not null)
                args.Effects = entered.Effects;
            over?.RaiseEvent(args);
            e.DragEffects = over is null ? Avalonia.Input.DragDropEffects.None : (Avalonia.Input.DragDropEffects)((int)args.Effects & 7);
            e.Handled = true;
        }

        public void Leave()
        {
            _over?.RaiseEvent(new DragEventArgs(DragDrop.Own ?? new DataObject(), _ => default) { RoutedEvent = UIElement.DragLeaveEvent });
            _over = null;
        }

        public void Drop(Avalonia.Input.DragEventArgs e)
        {
            var over = _over;
            _over = null;
            var args = Make(e, UIElement.DropEvent);
            over?.RaiseEvent(args);
            e.DragEffects = over is null ? Avalonia.Input.DragDropEffects.None : (Avalonia.Input.DragDropEffects)((int)args.Effects & 7);
            e.Handled = true;
        }
    }
}
