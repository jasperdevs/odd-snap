using System.Diagnostics;
using System.IO;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class UninstallProgramsTests
{
    // The translator of another OddSnap that is still running holds its files, so uninstalling could not delete them.
    [Fact]
    public void ProgramsInAFolder_AreStoppedAndOthersAreNot()
    {
        var root = Directory.CreateTempSubdirectory("oddsnap-uninstall-").FullName;
        var system = Environment.GetFolderPath(Environment.SpecialFolder.System);
        var (removed, kept) = (Path.Combine(root, "env"), Path.Combine(root, "env-other"));
        using var inside = StartCopy(Path.Combine(removed, "Scripts"));
        using var outside = StartCopy(kept);
        try
        {
            UninstallService.StopProgramsIn(removed);

            Assert.True(inside.WaitForExit(5000));
            Directory.Delete(removed, recursive: true);
            Assert.False(outside.HasExited);
        }
        finally
        {
            foreach (var process in new[] { inside, outside })
            {
                if (!process.HasExited)
                    process.Kill();
                process.WaitForExit(5000);
            }

            Directory.Delete(root, recursive: true);
        }

        Process StartCopy(string folder)
        {
            Directory.CreateDirectory(folder);
            var program = Path.Combine(folder, "wait.exe");
            File.Copy(Path.Combine(system, "PING.EXE"), program);
            return Process.Start(new ProcessStartInfo(program, "-n 60 127.0.0.1") { CreateNoWindow = true, UseShellExecute = false, RedirectStandardOutput = true })!;
        }
    }
}
