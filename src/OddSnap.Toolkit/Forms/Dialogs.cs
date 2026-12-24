using Avalonia.Platform.Storage;

namespace System.Windows.Forms;

public delegate void PreviewKeyDownEventHandler(object? sender, PreviewKeyDownEventArgs e);

public class PreviewKeyDownEventArgs(Keys keyData) : EventArgs
{
    public Keys KeyData { get; } = keyData;
    public Keys KeyCode => KeyData & Keys.KeyCode;
    public bool IsInputKey { get; set; }
}

/// <summary>Every window is on one thread here, and that one runs already.</summary>
public static class Application
{
    public static void EnableVisualStyles() { }
    public static void Run(Form form) => form.Show();
}

/// <summary>Asks where to save with the window that the system has for it.</summary>
public sealed class SaveFileDialog : IDisposable
{
    public string Filter { get; set; } = "";
    public string FileName { get; set; } = "";
    public string? InitialDirectory { get; set; }
    public bool OverwritePrompt { get; set; } = true;

    public DialogResult ShowDialog(IWin32Window? owner)
    {
        var form = owner as Form ?? (owner as Control)?.FindForm();
        var file = OddSnap.Toolkit.Clipboards.Wait(async () =>
        {
            var storage = OddSnap.Toolkit.FileDialogs.Storage(form?.Window);
            return await storage.SaveFilePickerAsync(new FilePickerSaveOptions
            {
                FileTypeChoices = OddSnap.Toolkit.FileDialogs.Types(Filter),
                SuggestedFileName = FileName,
                ShowOverwritePrompt = OverwritePrompt,
                SuggestedStartLocation = Directory.Exists(InitialDirectory) ? await storage.TryGetFolderFromPathAsync(InitialDirectory) : null
            });
        });
        if (file?.TryGetLocalPath() is not { } path)
            return DialogResult.Cancel;
        FileName = path;
        return DialogResult.OK;
    }

    public void Dispose() { }
}

/// <summary>Asks for a folder with the window that the system has for it.</summary>
public sealed class FolderBrowserDialog : IDisposable
{
    public string? Description { get; set; }
    public string SelectedPath { get; set; } = "";
    public bool ShowNewFolderButton { get; set; }

    /// <param name="owner">The dialog opens above the window that is in use, which is this one.</param>
    public DialogResult ShowDialog(IWin32Window? owner = null)
    {
        var dialog = new Microsoft.Win32.OpenFolderDialog { Title = Description, InitialDirectory = SelectedPath };
        if (dialog.ShowDialog() != true)
            return DialogResult.Cancel;
        SelectedPath = dialog.FolderName;
        return DialogResult.OK;
    }

    public void Dispose() { }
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
