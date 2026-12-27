using System.Diagnostics;
using System.IO;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class TranslationWorkerTests
{
    // Does what the text says, so no Python is needed. Every normal answer holds the process id.
    private const string FakeScript = """
        while ($null -ne ($line = [Console]::In.ReadLine())) {
            $request = ConvertFrom-Json $line; $text, $from, $to = $request
            switch -Wildcard ($text) {
                'crash' { [Console]::Error.WriteLine('it broke'); exit 7 }
                'garbage' { [Console]::Out.WriteLine('hello') }
                'number' { [Console]::Out.WriteLine('5') }
                'wrong' { [Console]::Out.WriteLine('{"error":"wrong language"}') }
                'hang*' { [IO.File]::WriteAllText($text.Substring(5), $PID); Start-Sleep 600 }
                default { [Console]::Out.WriteLine((ConvertTo-Json -Compress @{ text = "$PID|$from|$to|" + $text.Length })) }
            }
        }
        """;

    private int _starts;

    private TranslationWorker Create(TimeSpan? idleTime = null) => new(() =>
    {
        Interlocked.Increment(ref _starts);
        return new ProcessCommand("powershell", ["-NoProfile", "-NonInteractive", "-InputFormat", "None", "-Command", FakeScript]);
    }, idleTime);

    // Of its own for every test: one for all of them runs out on a busy computer.
    private CancellationToken Limit { get; } = new CancellationTokenSource(TimeSpan.FromMinutes(1)).Token;

    private async Task<int> AskForProcessAsync(TranslationWorker worker)
    {
        var result = await worker.TranslateAsync("hi", "en", "fr", Limit);
        Assert.Equal(0, result.ExitCode);
        return int.Parse(result.StdOut.Split('|')[0]);
    }

    private async Task WaitForEndAsync(int processId)
    {
        try
        {
            using var process = Process.GetProcessById(processId);
            await process.WaitForExitAsync(Limit);
        }
        catch (ArgumentException)
        {
            // It is gone already.
        }
    }

    [Fact]
    public async Task OneProcessAnswersEverything()
    {
        var worker = Create();
        string[] texts = ["hi", "two\r\nlines", new string('é', 300_000)];
        // At the same time and with changing languages: every text gets its own answer.
        var answers = await Task.WhenAll(texts.Select((text, i) => worker.TranslateAsync(text, "en", "l" + i, Limit)));

        Assert.All(answers, answer => Assert.Equal(0, answer.ExitCode));
        Assert.Equal(["en|l0|2", "en|l1|10", "en|l2|300000"], answers.Select(answer => answer.StdOut.Split('|', 2)[1]));
        Assert.Equal(1, _starts);
        worker.Stop();
    }

    [Fact]
    public async Task AnErrorIsReportedAndTheProcessStays()
    {
        var worker = Create();
        Assert.Equal(new ProcessRunResult(1, "", "wrong language"), await worker.TranslateAsync("wrong", "en", "fr", Limit));
        await AskForProcessAsync(worker);
        Assert.Equal(1, _starts);
        worker.Stop();
    }

    [Theory]
    [InlineData("crash", "it broke")]
    [InlineData("garbage", "")]
    [InlineData("number", "")]
    public async Task ACrashOrNonsenseIsTriedOnceMore(string text, string error)
    {
        var worker = Create();
        var result = await worker.TranslateAsync(text, "en", "fr", Limit);

        Assert.NotEqual(0, result.ExitCode);
        Assert.Equal(error, result.StdErr.Trim());
        Assert.Equal(2, _starts);
        await AskForProcessAsync(worker);
        Assert.Equal(3, _starts);
        worker.Stop();
    }

    [Fact]
    public async Task AProcessThatWasKilledIsReplaced()
    {
        var worker = Create();
        var first = await AskForProcessAsync(worker);
        using (var process = Process.GetProcessById(first))
            process.Kill();
        await WaitForEndAsync(first);

        Assert.NotEqual(first, await AskForProcessAsync(worker));
        Assert.Equal(2, _starts);
        worker.Stop();
    }

    [Fact]
    public async Task CancelingEndsTheProcessAndTheNextOneWorks()
    {
        var worker = Create();
        var (busy, processId, cancel) = await StartHangingAsync(worker);
        cancel.Cancel();

        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => busy);
        await WaitForEndAsync(processId);
        await AskForProcessAsync(worker);
        worker.Stop();
    }

    [Fact]
    public async Task CancelingOneThatWaitsLeavesTheBusyOneAlone()
    {
        var worker = Create();
        var (busy, _, cancel) = await StartHangingAsync(worker);
        using var second = new CancellationTokenSource();
        var waiting = worker.TranslateAsync("hi", "en", "fr", second.Token);
        second.Cancel();

        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => waiting);
        Assert.False(busy.IsCompleted);
        cancel.Cancel();
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => busy);
    }

    [Fact]
    public async Task ItIsClosedWhileItsFilesChange()
    {
        var worker = Create();
        var (busy, processId, _) = await StartHangingAsync(worker);
        Task<int>? next = null;
        await worker.WhileStoppedAsync(async () =>
        {
            await WaitForEndAsync(processId);
            next = AskForProcessAsync(worker);
            Assert.Equal(1, _starts);
        }, Limit);

        // The one that was busy is not started again behind the back of the change.
        Assert.NotEqual(0, (await busy).ExitCode);
        // One that was asked meanwhile waits for the change and then works.
        await next!;
        Assert.Equal(2, _starts);
        worker.Stop();
    }

    [Fact]
    public async Task ItClosesWhenNothingIsAsked()
    {
        var worker = Create(TimeSpan.FromMilliseconds(50));
        await WaitForEndAsync(await AskForProcessAsync(worker));
        await AskForProcessAsync(worker);
        Assert.Equal(2, _starts);
    }

    [Fact]
    public async Task AProgramThatIsMissingGivesTheUsualMessage()
    {
        var worker = new TranslationWorker(() => new ProcessCommand("oddsnap-no-such-program", [], StartFailureMessage: "Could not start Python."));
        var result = await worker.TranslateAsync("hi", "en", "fr", Limit);
        Assert.Equal(-1, result.ExitCode);
        Assert.StartsWith("Could not start Python. ", result.StdErr);
    }

    /// <summary>The real script with a small translator in it, on computers that have Python.</summary>
    [Fact]
    public async Task ScriptKeepsWhatLibrariesPrintOutOfTheAnswers()
    {
        var starts = 0;
        var script = TranslationWorker.BuildScript("""
            loads = 0
            def load():
                global loads
                loads += 1
                print("loading")
                os.system("echo from another program")
                assert sys.stdin.read() == ""
            def translate(text, from_code, to_code):
                print("noise")
                os.write(1, b"more noise\n")
                if text == "exit":
                    raise SystemExit("Not supported.")
                if text == "fail":
                    raise RuntimeError("No pack.")
                return f"{loads} {from_code} {to_code} {text!r}\n{text}"
            """);
        var worker = new TranslationWorker(() =>
        {
            starts++;
            return PythonRuntimeEnvironment.Utf8LauncherCommand(["-3", "-c", script], "test");
        });
        var probe = await PythonRuntimeEnvironment.RunLauncherAsync(["-3", "--version"], Limit);
        Assert.SkipWhen(probe.ExitCode != 0, "Python is not installed.");

        // Line ends are the same as with a program that reads and prints the text itself.
        Assert.Equal(new ProcessRunResult(0, "1 en fr 'é\\n日本 😀'\r\né\r\n日本 😀", ""), await worker.TranslateAsync("é\r\n日本 😀", "en", "fr", Limit));
        Assert.Equal(new ProcessRunResult(1, "", "Not supported."), await worker.TranslateAsync("exit", "en", "fr", Limit));
        Assert.StartsWith("1 de zh", (await worker.TranslateAsync("a", "de", "zh", Limit)).StdOut);
        Assert.Equal(1, starts);

        var failed = await worker.TranslateAsync("fail", "en", "fr", Limit);
        Assert.NotEqual(0, failed.ExitCode);
        Assert.Contains("noise", failed.StdErr);
        Assert.EndsWith("RuntimeError: No pack.", failed.StdErr.Trim());
        Assert.Equal(0, (await worker.TranslateAsync("a", "en", "fr", Limit)).ExitCode);
        Assert.Equal(2, starts);
        worker.Stop();
    }

    private async Task<(Task<ProcessRunResult> Busy, int ProcessId, CancellationTokenSource Cancel)> StartHangingAsync(TranslationWorker worker)
    {
        var path = Path.Combine(Path.GetTempPath(), "OddSnap worker " + Guid.NewGuid().ToString("N"));
        var cancel = CancellationTokenSource.CreateLinkedTokenSource(Limit);
        var busy = worker.TranslateAsync("hang " + path, "en", "fr", cancel.Token);
        try
        {
            while (true)
            {
                try
                {
                    if (File.Exists(path) && int.TryParse(File.ReadAllText(path), out var processId))
                        return (busy, processId, cancel);
                }
                catch (IOException)
                {
                    // It is still being written.
                }
                await Task.Delay(20, Limit);
            }
        }
        finally
        {
            File.Delete(path);
        }
    }
}
