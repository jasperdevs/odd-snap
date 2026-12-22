using OddSnap.Services;
using System.IO;
using System.Runtime.InteropServices;

namespace OddSnap.Native;

/// <summary>Moves files to the Recycle Bin the way Explorer does.</summary>
internal static class RecycleBin
{
    private const uint Delete = 3;
    private const ushort Silent = 0x4, NoConfirmation = 0x10, AllowUndo = 0x40, WarnBeforeDeletingForGood = 0x4000;
    private const int Cancelled = 0x75, CancelledByUser = 0x4C7;

    // On 32-bit Windows the fields after Flags sit two bytes earlier. They are not read, and passed as nothing.
    [StructLayout(LayoutKind.Sequential)]
    private struct FileOperation
    {
        public IntPtr Window;
        public uint Function;
        public IntPtr From;
        public IntPtr To;
        public ushort Flags;
        public int AnyAborted;
        public IntPtr NameMappings;
        public IntPtr ProgressTitle;
    }

    [DllImport("shell32.dll", ExactSpelling = true)]
    private static extern int SHFileOperationW(ref FileOperation operation);

    /// <exception cref="OperationCanceledException">Windows asked before deleting for good, and the answer was no.</exception>
    public static void Send(string path)
    {
        // The list of files ends with an empty one.
        var from = Marshal.StringToHGlobalUni(Path.GetFullPath(path) + '\0');
        try
        {
            var operation = new FileOperation
            {
                Function = Delete,
                From = from,
                Flags = Silent | NoConfirmation | AllowUndo | WarnBeforeDeletingForGood,
            };
            ThrowIfNotGone(path, SHFileOperationW(ref operation), File.Exists(path));
        }
        finally
        {
            Marshal.FreeHGlobal(from);
        }
    }

    /// <summary>Windows can report success after a cancel, so the file itself is what counts.</summary>
    internal static void ThrowIfNotGone(string path, int error, bool stillThere)
    {
        if (error is Cancelled or CancelledByUser || (error == 0 && stillThere))
            throw new OperationCanceledException(LocalizationService.Format("{0} was not deleted.", Path.GetFileName(path)));
        if (error != 0)
            throw new IOException(LocalizationService.Format("Windows could not move {0} to the Recycle Bin (error 0x{1:X}).", Path.GetFileName(path), error));
    }
}
