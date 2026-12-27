using System.Security.AccessControl;
using System.Security.Principal;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

/// <summary>A wrong "deleted" takes a capture out of history, so every answer is compared with asking about each file.</summary>
public sealed class CaptureFilesTests : IDisposable
{
    private const int Many = 40;
    private readonly string _directory = Directory.CreateTempSubdirectory("oddsnap-files-").FullName;

    [Fact]
    public void ManyInOneFolder_AreNotAskedAboutOneByOne()
    {
        var paths = Pictures("shots", Many);

        var files = new CaptureFiles(paths);

        // Seen before this, so an answer from now would be another one.
        paths.ForEach(File.Delete);
        Assert.All(paths, path => Assert.False(files.IsDeleted(path)));
        Assert.All(paths, path => Assert.Equal(7, files.Find(path)?.Length));
        Assert.All(paths, path => Assert.True(new CaptureFiles(paths).IsDeleted(path)));
    }

    [Theory]
    [InlineData(5, 0)] // few captures
    [InlineData(Many, 2000)] // very many other files
    public void OtherFolders_AreNotListedToTheEnd(int captures, int others)
    {
        var paths = Pictures("shots", captures, prefix: "z");
        Pictures("shots", others, prefix: "a");

        var files = new CaptureFiles(paths);

        paths.ForEach(File.Delete);
        Assert.All(paths, path => Assert.True(files.IsDeleted(path)));
    }

    [Fact]
    public void FolderWithVeryManyOtherFiles_IsOnlyTriedOnce()
    {
        var paths = Pictures("shots", Many, prefix: "z");
        var others = Pictures("shots", 2000, prefix: "a");
        _ = new CaptureFiles(paths);
        others.ForEach(File.Delete);

        var again = new CaptureFiles(paths);

        paths.ForEach(File.Delete);
        Assert.All(paths, path => Assert.True(again.IsDeleted(path)));
    }

    [Fact]
    public void WhatIsNotListed_IsAskedAbout()
    {
        var paths = Pictures("shots", Many);
        var late = Path.Combine(_directory, "shots", "late.png");

        var files = new CaptureFiles([.. paths, late]);
        File.WriteAllText(late, "picture");

        Assert.False(files.IsDeleted(late));
        Assert.NotNull(files.Find(late));
    }

    [Fact]
    public void EveryAnswer_IsWhatTheFileItselfSays()
    {
        var paths = Pictures("shots", Many);
        var folder = Path.Combine(_directory, "shots");
        File.SetAttributes(paths[0], FileAttributes.Hidden | FileAttributes.System);
        File.SetAttributes(paths[1], FileAttributes.ReadOnly | FileAttributes.Offline);
        File.Delete(paths[2]);
        File.SetLastWriteTimeUtc(paths[3], new DateTime(2001, 2, 3, 4, 5, 6, DateTimeKind.Utc));
        File.WriteAllBytes(paths[4], []);
        Directory.CreateDirectory(Path.Combine(folder, "folder.png"));
        var deep = Pictures(string.Join('\\', Enumerable.Repeat(new string('d', 60), 6)), Many);
        Assert.True(deep[0].Length > 300);
        var link = Path.Combine(_directory, "link");
        System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo("cmd", $"/c mklink /j \"{link}\" \"{folder}\"") { CreateNoWindow = true, UseShellExecute = false })!.WaitForExit();
        Assert.True(File.Exists(Path.Combine(link, "p5.png")));

        AssertSameAnswers([
            .. paths,
            .. paths.Select(path => path.ToUpperInvariant()),
            .. paths.Select(path => path + "."),
            .. paths.Select(path => path + " "),
            .. paths.Select(path => path.Replace('\\', '/')),
            .. paths.Select(path => path + ":stream"),
            .. paths.Select(path => Path.Combine(folder, "..", "shots", Path.GetFileName(path))),
            .. paths.Select(path => Path.Combine(folder + ".", Path.GetFileName(path))),
            .. paths.Select(path => Path.Combine(folder + " ", Path.GetFileName(path))),
            .. paths.Select(path => Path.Combine(link, Path.GetFileName(path))),
            .. paths.Select(path => @"\\?\" + path),
            .. paths.Select(path => Path.GetFileName(path)!),
            .. paths.Select(path => Path.GetRelativePath(Environment.CurrentDirectory, path)),
            .. paths.Select(path => Path.Combine(_directory, "no folder", Path.GetFileName(path))),
            .. paths.Select(path => Path.Combine(paths[5], Path.GetFileName(path))),
            .. paths.Select(path => Path.Combine(folder + "\0", Path.GetFileName(path))),
            .. paths.Select(path => Path.Combine(folder + "*", Path.GetFileName(path))),
            .. deep, .. deep.Select(path => path + ".gone.png"),
            Path.Combine(folder, "folder.png"), Path.Combine(folder, "*.png"), folder, "", " ", "C:"
        ]);
    }

    [Fact]
    public void FolderThatMayNotBeListed_LosesNothing()
    {
        var paths = Pictures("shots", Many);
        var gone = paths[7];
        File.Delete(gone);
        var folder = new DirectoryInfo(Path.Combine(_directory, "shots"));
        var rule = new FileSystemAccessRule(WindowsIdentity.GetCurrent().User!, FileSystemRights.ListDirectory, AccessControlType.Deny);
        var security = folder.GetAccessControl();
        security.AddAccessRule(rule);
        folder.SetAccessControl(security);
        try
        {
            Assert.Throws<UnauthorizedAccessException>(() => Directory.GetFiles(folder.FullName));

            var files = new CaptureFiles(paths);

            Assert.Equal([gone], paths.Where(files.IsDeleted));
            AssertSameAnswers(paths);
        }
        finally
        {
            security.RemoveAccessRule(rule);
            folder.SetAccessControl(security);
        }
    }

    [Fact]
    public void DriveThatIsNotThere_LosesNothing()
    {
        var drive = Enumerable.Range('D', 23).Select(letter => $"{(char)letter}:\\").First(root => !Directory.Exists(root));
        var paths = Enumerable.Range(0, Many).Select(i => $"{drive}shots\\p{i}.png").ToList();

        var files = new CaptureFiles(paths);

        Assert.DoesNotContain(paths, files.IsDeleted);
        Assert.All(paths, path => Assert.Null(files.Find(path)));
    }

    // Copying thousands of entries at every start, only to throw the copies away, took as long as reading them.
    [Fact]
    public void NothingFromAnEarlierVersion_KeepsTheEntriesAsTheyAre()
    {
        var entries = Pictures("shots", 3).Select(path => new HistoryEntry { FilePath = path }).ToList();
        var gone = Path.Combine(_directory, "earlier");

        LegacyHistoryMigrationPlan Prepare() => LegacyHistoryMigrator.Prepare(
            entries, [], [], [], _directory, Path.Combine(_directory, "stickers"), [new(_directory, false, false), new(gone, true)]);

        var plan = Prepare();
        Assert.False(plan.RequiresDestinationCommit);
        Assert.Equal(entries.Count, plan.Entries.Count);
        Assert.All(entries.Zip(plan.Entries), pair => Assert.Same(pair.First, pair.Second));

        Directory.CreateDirectory(gone);
        File.WriteAllText(Path.Combine(gone, "old.png"), "picture");
        Assert.True(Prepare().RequiresDestinationCommit);
    }

    /// <summary>As it was done before folders were listed.</summary>
    private static void AssertSameAnswers(List<string> paths)
    {
        var files = new CaptureFiles(paths);
        foreach (var path in paths)
        {
            Assert.True(File.Exists(path) == files.Exists(path), path);
            Assert.True(!File.Exists(path) == files.IsDeleted(path), path);
            if (!string.IsNullOrWhiteSpace(path) && !path.Contains('\0')) // these throw
                Assert.True(Ask(path) == files.Find(path), path);
        }
    }

    private static (long, long)? Ask(string path)
        => new FileInfo(path) is { Exists: true } file ? (file.Length, file.LastWriteTimeUtc.Ticks) : null;

    private List<string> Pictures(string folder, int count, string prefix = "p")
    {
        folder = Path.Combine(_directory, folder);
        Directory.CreateDirectory(folder);
        var paths = Enumerable.Range(0, count).Select(i => Path.Combine(folder, $"{prefix}{i}.png")).ToList();
        paths.ForEach(path => File.WriteAllText(path, "picture"));
        return paths;
    }

    public void Dispose()
    {
        foreach (var file in new DirectoryInfo(_directory).GetFiles("*", new EnumerationOptions { RecurseSubdirectories = true, AttributesToSkip = FileAttributes.ReparsePoint }))
            file.Attributes = FileAttributes.Normal;
        if (Directory.Exists(Path.Combine(_directory, "link")))
            Directory.Delete(Path.Combine(_directory, "link"));
        Directory.Delete(_directory, true);
    }
}
