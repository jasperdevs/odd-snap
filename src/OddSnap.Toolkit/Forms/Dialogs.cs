using Avalonia.Platform.Storage;

namespace System.Windows.Forms;

public delegate void PreviewKeyDownEventHandler(object? sender, PreviewKeyDownEventArgs e);

public class PreviewKeyDownEventArgs(Keys keyData) : EventArgs
{
    public Keys KeyData { get; } = keyData;
    public Keys KeyCode => KeyData & Keys.KeyCode;
    public bool IsInputKey { get; set; }
}

/// <summary>Asks for a file with the window that the system has for it.</summary>
public sealed class OpenFileDialog : IDisposable
{
    public string Filter { get; set; } = "";
    public string FileName { get; set; } = "";

    public DialogResult ShowDialog(IWin32Window? owner)
    {
        var form = owner as Form ?? (owner as Control)?.FindForm();
        var files = OddSnap.Toolkit.Clipboards.Wait(() => OddSnap.Toolkit.FileDialogs.Storage(form?.Window)
            .OpenFilePickerAsync(new FilePickerOpenOptions { FileTypeFilter = OddSnap.Toolkit.FileDialogs.Types(Filter) }));
        if (files.FirstOrDefault()?.TryGetLocalPath() is not { } path)
            return DialogResult.Cancel;
        FileName = path;
        return DialogResult.OK;
    }

    public void Dispose() { }
}
