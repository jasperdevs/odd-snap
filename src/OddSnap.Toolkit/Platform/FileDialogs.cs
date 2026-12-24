using Avalonia.Platform.Storage;

namespace OddSnap.Toolkit;

internal static class FileDialogs
{
    private static Avalonia.Controls.Window? _unseen;

    public static IStorageProvider Storage(Avalonia.Controls.Window? owner) => (owner ?? (_unseen ??= new Avalonia.Controls.Window())).StorageProvider;

    /// <summary>"Pictures|*.png;*.jpg|All files|*.*"</summary>
    public static List<FilePickerFileType> Types(string? filter)
    {
        var parts = (filter ?? "").Split('|');
        var types = new List<FilePickerFileType>();
        for (int i = 0; i + 1 < parts.Length; i += 2)
        {
            var patterns = parts[i + 1].Split(';', StringSplitOptions.TrimEntries | StringSplitOptions.RemoveEmptyEntries).Select(pattern => pattern == "*.*" ? "*" : pattern).ToArray();
            types.Add(new FilePickerFileType(parts[i]) { Patterns = patterns });
        }

        return types;
    }

}
