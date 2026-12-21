using System.IO;
using System.Runtime.InteropServices;

namespace OddSnap.Native;

/// <summary>Moves files to the Recycle Bin the way Explorer does.</summary>
internal static class RecycleBin
{
    private const uint Delete = 3;
    private const ushort Silent = 0x4, NoConfirmation = 0x10, AllowUndo = 0x40, WarnBeforeDeletingForGood = 0x4000;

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
            int error = SHFileOperationW(ref operation);
            if (error != 0)
                throw new IOException($"Windows could not move {Path.GetFileName(path)} to the Recycle Bin (error 0x{error:X}).");
        }
        finally
        {
            Marshal.FreeHGlobal(from);
        }
    }
}
