using System.Drawing;
using System.IO;
using System.Runtime.InteropServices;
using OddSnap.Models;

namespace OddSnap.Services;

public enum OfficeExportTarget
{
    Word,
    PowerPoint,
    Excel
}

public static class OfficeExportService
{
    internal const int OpenWithTemporaryFileCleanupDelayMilliseconds = 10 * 60 * 1000;
    internal const int OpenWithTemporaryFileCleanupRetryDelayMilliseconds = 60 * 1000;
    internal const int OpenWithTemporaryFileCleanupAttempts = 3;

    public static IReadOnlyList<string> SupportedOpenWithExtensions { get; } =
    [
        ".png",
        ".jpg",
        ".jpeg",
        ".bmp",
        ".gif",
        ".mp4",
        ".webm",
        ".mkv"
    ];

    public static IReadOnlyList<OfficeExportTarget> Targets { get; } =
    [
        OfficeExportTarget.Word,
        OfficeExportTarget.PowerPoint,
        OfficeExportTarget.Excel
    ];

    public static IEnumerable<OfficeExportTarget> GetInstalledTargets()
        => Targets.Where(IsTargetInstalled);

    public static string GetTargetName(OfficeExportTarget target) => target switch
    {
        OfficeExportTarget.PowerPoint => "PowerPoint",
        OfficeExportTarget.Excel => "Excel",
        _ => "Word"
    };

    public static string GetProgId(OfficeExportTarget target) => target switch
    {
        OfficeExportTarget.PowerPoint => "PowerPoint.Application",
        OfficeExportTarget.Excel => "Excel.Application",
        _ => "Word.Application"
    };

    public static bool IsTargetInstalled(OfficeExportTarget target)
        => OperatingSystem.IsWindows() && Type.GetTypeFromProgID(GetProgId(target)) is not null;

    public static string? NormalizeExtension(string? extension)
    {
        if (string.IsNullOrWhiteSpace(extension))
            return null;

        var normalized = extension.Trim().ToLowerInvariant();
        if (!normalized.StartsWith('.'))
            normalized = "." + normalized;

        return SupportedOpenWithExtensions.Contains(normalized, StringComparer.OrdinalIgnoreCase)
            ? normalized
            : null;
    }

    public static string GetOpenWithLabel(string extension)
        => extension.TrimStart('.').ToUpperInvariant();

    public static bool TryGetConfiguredApp(AppSettings settings, string? extension, out string appPath)
    {
        appPath = "";
        var normalized = NormalizeExtension(extension);
        if (normalized is null || settings.OpenWithApps is null)
            return false;

        if (!settings.OpenWithApps.TryGetValue(normalized, out var configured) ||
            string.IsNullOrWhiteSpace(configured) ||
            !File.Exists(configured))
        {
            return false;
        }

        appPath = configured;
        return true;
    }

    public static void OpenFileWithApp(string imagePath, string appPath)
    {
        if (string.IsNullOrWhiteSpace(imagePath) || !File.Exists(imagePath))
            throw new FileNotFoundException("The file to open is no longer on disk.", imagePath);

        var normalizedAppPath = NormalizeAppPath(appPath);
        if (string.IsNullOrWhiteSpace(normalizedAppPath) || !File.Exists(normalizedAppPath))
        {
            throw new FileNotFoundException(
                "The configured app is no longer on disk. Choose another app from Open with.",
                normalizedAppPath);
        }

        System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo
        {
            FileName = normalizedAppPath,
            Arguments = QuoteArgument(imagePath),
            UseShellExecute = true
        });
    }

    public static string NormalizeAppPath(string appPath)
    {
        var trimmed = appPath.Trim().Trim('"');
        return Environment.ExpandEnvironmentVariables(trimmed);
    }

    private static IEnumerable<string> EnumerateFilesSafe(string folder, string pattern, int maxDepth)
    {
        if (maxDepth < 0)
            yield break;

        IEnumerable<string> files;
        try { files = Directory.EnumerateFiles(folder, pattern); }
        catch { yield break; }

        foreach (var file in files)
            yield return file;

        IEnumerable<string> directories;
        try { directories = Directory.EnumerateDirectories(folder); }
        catch { yield break; }

        foreach (var directory in directories)
        {
            foreach (var file in EnumerateFilesSafe(directory, pattern, maxDepth - 1))
                yield return file;
        }
    }

    public static void SendFile(string imagePath, OfficeExportTarget target)
    {
        if (string.IsNullOrWhiteSpace(imagePath) || !File.Exists(imagePath))
            throw new FileNotFoundException("The image file is no longer on disk.", imagePath);

        SendImageFile(imagePath, target);
    }

    public static void ScheduleTemporaryOpenWithCleanup(string? tempPath)
    {
        if (string.IsNullOrWhiteSpace(tempPath))
            return;

        _ = DeleteTemporaryFileAfterDelayAsync(tempPath);
    }

    private static async Task DeleteTemporaryFileAfterDelayAsync(string tempPath)
    {
        try
        {
            await Task.Delay(OpenWithTemporaryFileCleanupDelayMilliseconds).ConfigureAwait(false);
        }
        catch
        {
            return;
        }

        for (var attempt = 0; attempt < OpenWithTemporaryFileCleanupAttempts; attempt++)
        {
            try
            {
                if (!File.Exists(tempPath))
                    return;

                File.Delete(tempPath);
                return;
            }
            catch when (attempt < OpenWithTemporaryFileCleanupAttempts - 1)
            {
                try
                {
                    await Task.Delay(OpenWithTemporaryFileCleanupRetryDelayMilliseconds).ConfigureAwait(false);
                }
                catch
                {
                    return;
                }
            }
            catch
            {
                AppDiagnostics.LogWarning(
                    "office.temp-cleanup",
                    $"Failed to delete delayed Open With temporary file {Path.GetFileName(tempPath)} after {OpenWithTemporaryFileCleanupAttempts} attempts.");
                return;
            }
        }
    }

    public static void ShowOpenWithDialog(string imagePath)
    {
        try
        {
            ShowOpenWithDialogApi(imagePath);
            return;
        }
        catch
        {
            StartShellOpenAs(imagePath);
        }
    }

    private static void StartShellOpenAs(string imagePath)
    {
        System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo
        {
            FileName = imagePath,
            Verb = "openas",
            UseShellExecute = true
        });
    }

    private static void ShowOpenWithDialogApi(string imagePath)
    {
        var info = new OpenAsInfo
        {
            File = imagePath,
            Class = null,
            Flags = OpenAsInfoFlags.AllowRegistration | OpenAsInfoFlags.Exec
        };

        var result = SHOpenWithDialog(IntPtr.Zero, ref info);
        if (result < 0)
            Marshal.ThrowExceptionForHR(result);
    }

    private static void SendImageFile(string imagePath, OfficeExportTarget target)
    {
        dynamic app = GetOrCreateApplication(target);
        app.Visible = true;

        switch (target)
        {
            case OfficeExportTarget.PowerPoint:
                SendToPowerPoint(app, imagePath);
                break;
            case OfficeExportTarget.Excel:
                SendToExcel(app, imagePath);
                break;
            default:
                SendToWord(app, imagePath);
                break;
        }
    }

    private static void SendToWord(dynamic app, string imagePath)
    {
        dynamic documents = app.Documents;
        dynamic document = documents.Count > 0 ? app.ActiveDocument : documents.Add();
        dynamic selection = app.Selection;
        selection.InlineShapes.AddPicture(imagePath, false, true);
        _ = document;
    }

    private static void SendToPowerPoint(dynamic app, string imagePath)
    {
        dynamic presentations = app.Presentations;
        dynamic presentation = presentations.Count > 0 ? app.ActivePresentation : presentations.Add();
        dynamic slide = presentation.Slides.Count > 0
            ? app.ActiveWindow.View.Slide
            : presentation.Slides.Add(1, 12);

        const float left = 36f;
        const float top = 36f;
        float maxWidth = (float)presentation.PageSetup.SlideWidth - 72f;
        float maxHeight = (float)presentation.PageSetup.SlideHeight - 72f;
        using var image = Image.FromFile(imagePath);
        var scale = Math.Min(maxWidth / image.Width, maxHeight / image.Height);
        slide.Shapes.AddPicture(imagePath, false, true, left, top, image.Width * scale, image.Height * scale);
    }

    private static void SendToExcel(dynamic app, string imagePath)
    {
        dynamic workbooks = app.Workbooks;
        dynamic workbook = workbooks.Count > 0 ? app.ActiveWorkbook : workbooks.Add();
        dynamic sheet = app.ActiveSheet;
        sheet.Pictures().Insert(imagePath);
        _ = workbook;
    }

    private static dynamic GetOrCreateApplication(OfficeExportTarget target)
    {
        var progId = GetProgId(target);
        if (TryGetActiveObject(progId, out var active) && active is not null)
            return active;

        var type = (OperatingSystem.IsWindows() ? Type.GetTypeFromProgID(progId) : null)
            ?? throw new InvalidOperationException($"{GetTargetName(target)} is not installed.");

        return Activator.CreateInstance(type)
            ?? throw new InvalidOperationException($"Couldn't start {GetTargetName(target)}.");
    }

    private static bool TryGetActiveObject(string progId, out object? instance)
    {
        instance = null;
        if (CLSIDFromProgID(progId, out var clsid) != 0)
            return false;

        var result = GetActiveObject(ref clsid, IntPtr.Zero, out instance);
        return result == 0 && instance is not null;
    }

    [DllImport("ole32.dll", CharSet = CharSet.Unicode)]
    private static extern int CLSIDFromProgID(string progId, out Guid clsid);

    [DllImport("oleaut32.dll", PreserveSig = true)]
    private static extern int GetActiveObject(ref Guid rclsid, IntPtr reserved, [MarshalAs(UnmanagedType.IUnknown)] out object? ppunk);

    [DllImport("shell32.dll", CharSet = CharSet.Unicode, PreserveSig = true)]
    private static extern int SHOpenWithDialog(IntPtr hwndParent, ref OpenAsInfo openAsInfo);

    private static string QuoteArgument(string value)
        => "\"" + value.Replace("\"", "\\\"", StringComparison.Ordinal) + "\"";

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct OpenAsInfo
    {
        [MarshalAs(UnmanagedType.LPWStr)]
        public string File;

        [MarshalAs(UnmanagedType.LPWStr)]
        public string? Class;

        public OpenAsInfoFlags Flags;
    }

    [Flags]
    private enum OpenAsInfoFlags
    {
        AllowRegistration = 0x00000001,
        Exec = 0x00000004
    }
}
