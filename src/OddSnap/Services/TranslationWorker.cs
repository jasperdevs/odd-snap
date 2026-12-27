using System.Diagnostics;
using System.IO;
using System.Text;
using System.Text.Json;

namespace OddSnap.Services;

/// <summary>
/// Keeps the Python of one offline translator open between translations, because loading its model takes
/// far longer than translating. It is asked one thing at a time: a line of JSON goes in and a line comes back.
/// </summary>
internal sealed class TranslationWorker
{
    // The open model holds up to 1 GB of memory, so it goes again soon after the last translation.
    private static readonly TimeSpan DefaultIdleTime = TimeSpan.FromMinutes(1);

    private readonly Func<ProcessCommand> _command;
    private readonly TimeSpan _idleTime;
    private readonly System.Threading.Timer _idleTimer;
    private readonly SemaphoreSlim _gate = new(1, 1);
    private volatile Running? _running;
    private int _stops;

    private bool IsStopping => Volatile.Read(ref _stops) > 0;

    public TranslationWorker(Func<ProcessCommand> command, TimeSpan? idleTime = null)
    {
        _command = command;
        _idleTime = idleTime ?? DefaultIdleTime;
        _idleTimer = new System.Threading.Timer(_ => CloseWhenIdle());
    }

    /// <summary>The answer looks like that of a program that ran for this one text.</summary>
    public async Task<ProcessRunResult> TranslateAsync(string text, string fromCode, string toCode, CancellationToken cancellationToken)
    {
        var request = JsonSerializer.Serialize(new[] { text, fromCode, toCode });
        await _gate.WaitAsync(cancellationToken).ConfigureAwait(false);
        try
        {
            for (var canRetry = true; ; canRetry = false)
            {
                if (!IsStopping && _running is not { HasExited: false })
                {
                    Close();
                    if (Running.Start(_command(), out var started) is { } failure)
                        return failure;
                    _running = started;
                }

                if (IsStopping)
                    return Close();

                // An error without a reason has it in stderr. Something broke, so the next translation starts fresh.
                if (await _running!.AskAsync(request).WaitAsync(cancellationToken).ConfigureAwait(false) is { } answer)
                    return answer.ExitCode == 0 || answer.StdErr.Length > 0 ? answer : Close();

                // It crashed, was stopped, or said something that is no answer.
                var ended = Close();
                if (!canRetry || IsStopping)
                    return ended;
            }
        }
        catch
        {
            // Canceled: it is still busy with a text nobody waits for.
            Close();
            throw;
        }
        finally
        {
            _gate.Release();
            _idleTimer.Change(_idleTime, Timeout.InfiniteTimeSpan);
        }
    }

    /// <summary>Changes the files of the translator. Windows does not let go of them while the worker is open.</summary>
    public async Task WhileStoppedAsync(Func<Task> work, CancellationToken cancellationToken)
    {
        Stop();
        try
        {
            await _gate.WaitAsync(cancellationToken).ConfigureAwait(false);
        }
        catch
        {
            Interlocked.Decrement(ref _stops);
            throw;
        }

        try
        {
            Close();
            await work().ConfigureAwait(false);
        }
        finally
        {
            // Before the next translation gets its turn.
            Interlocked.Decrement(ref _stops);
            _gate.Release();
        }
    }

    /// <summary>Stops it for good, for when OddSnap removes itself.</summary>
    public void Stop()
    {
        Interlocked.Increment(ref _stops);
        _running?.Stop();
    }

    private void CloseWhenIdle()
    {
        // The translation that is busy now starts the wait again.
        if (!_gate.Wait(0))
            return;
        try { Close(); }
        finally { _gate.Release(); }
    }

    private ProcessRunResult Close()
    {
        var running = _running;
        _running = null;
        return running?.Close() ?? new ProcessRunResult(-1, "", "");
    }

    private sealed class Running
    {
        private const int MaxErrorChars = 256 * 1024;

        private readonly Process _process;
        private readonly StringBuilder _errors = new();
        private readonly Task _errorReader;

        private Running(Process process)
        {
            _process = process;
            // Reading a pipe holds a thread, and this one is read for minutes: not one of the shared threads.
            _errorReader = Task.Factory.StartNew(ReadErrors, CancellationToken.None, TaskCreationOptions.LongRunning, TaskScheduler.Default);
        }

        public bool HasExited => _process.HasExited;

        public static ProcessRunResult? Start(ProcessCommand command, out Running? running)
        {
            using var errorMode = WindowsErrorModeScope.SuppressSystemDialogs();
            var failure = ProcessRunner.TryStart(command, redirectStandardInput: true, out var process);
            running = failure is null ? new Running(process) : null;
            return failure;
        }

        /// <summary>Null when it ended or said something that is no answer.</summary>
        public async Task<ProcessRunResult?> AskAsync(string request)
        {
            lock (_errors)
                _errors.Clear();
            try
            {
                await _process.StandardInput.WriteAsync(request + "\n").ConfigureAwait(false);
                var line = await _process.StandardOutput.ReadLineAsync().ConfigureAwait(false);
                return line is null ? null : ReadAnswer(line);
            }
            catch (Exception ex) when (ex is IOException or ObjectDisposedException or InvalidOperationException)
            {
                return null;
            }
        }

        public void Stop()
        {
            try
            {
                if (_process.HasExited)
                    return;
                // It ends by itself then. A launcher that started the real Python ends after it, so its files
                // are free when this returns, and after killing both they are not.
                _process.StandardInput.Close();
                if (_process.WaitForExit(1000))
                    return;
            }
            catch (Exception ex) when (ex is IOException or InvalidOperationException)
            {
            }

            ProcessRunner.Terminate(_process);
            // Windows can hold on to files of a stopped process for a moment.
            Thread.Sleep(500);
        }

        public ProcessRunResult Close()
        {
            Stop();
            // This ends when the last program of the worker let go, also when a launcher started the real Python.
            _errorReader.Wait(TimeSpan.FromSeconds(2));
            var exitCode = _process.HasExited && _process.ExitCode != 0 ? _process.ExitCode : -1;
            _process.Dispose();
            lock (_errors)
                return new ProcessRunResult(exitCode, "", _errors.ToString());
        }

        private static ProcessRunResult? ReadAnswer(string line)
        {
            try
            {
                using var answer = JsonDocument.Parse(line);
                return answer.RootElement.TryGetProperty("text", out var text)
                    ? new ProcessRunResult(0, text.GetString() ?? "", "")
                    : new ProcessRunResult(1, "", answer.RootElement.GetProperty("error").GetString() ?? "");
            }
            catch (Exception ex) when (ex is JsonException or InvalidOperationException or KeyNotFoundException)
            {
                return null;
            }
        }

        private void ReadErrors()
        {
            var buffer = new char[4096];
            try
            {
                while (_process.StandardError.Read(buffer, 0, buffer.Length) is > 0 and var read)
                    lock (_errors)
                        _errors.Append(buffer, 0, Math.Min(read, MaxErrorChars - _errors.Length));
            }
            catch (Exception ex) when (ex is IOException or ObjectDisposedException or InvalidOperationException)
            {
            }
        }
    }

    /// <summary>
    /// The script of a worker. The translator has a load() for everything that takes long, and a
    /// translate(text, from_code, to_code).
    /// </summary>
    public static string BuildScript(string translator) => $$"""
import json
import os
import queue
import sys
import threading
import traceback

# Libraries print too. What they print goes to stderr, so nothing but answers reaches OddSnap.
# They also look at stdin while they load, and on Windows that waits for the read below, so they get an empty one.
requests = os.fdopen(os.dup(0), "r", encoding="utf-8")
answers = os.fdopen(os.dup(1), "w", encoding="utf-8")
os.dup2(os.open(os.devnull, os.O_RDONLY), 0)
os.dup2(2, 1)

{{translator}}

waiting = queue.Queue()

def read_requests():
    for line in requests:
        waiting.put(line)
    # OddSnap closed or crashed. This also stops a translation that is busy.
    os._exit(0)

threading.Thread(target=read_requests, daemon=True).start()

loaded = False
while True:
    text, from_code, to_code = json.loads(waiting.get())
    try:
        if not loaded:
            load()
            loaded = True
        translated = translate(text.replace("\r\n", "\n").replace("\r", "\n"), from_code, to_code)
        answer = {"text": str(translated).replace("\n", os.linesep)}
    except SystemExit as stop:
        answer = {"error": str(stop)}
    except BaseException:
        traceback.print_exc()
        answer = {"error": ""}
    answers.write(json.dumps(answer) + "\n")
    answers.flush()
""";
}
