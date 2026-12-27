using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Text;

namespace OddSnap.Services;

internal sealed record ProcessRunResult(int ExitCode, string StdOut, string StdErr);

/// <summary>A program and how to start it.</summary>
internal sealed record ProcessCommand(
    string FileName,
    IEnumerable<string> Arguments,
    Action<ProcessStartInfo>? Configure = null,
    string? StartFailureMessage = null,
    Action<string>? OnStartFailure = null);

internal static class ProcessRunner
{
    private const int MaxCapturedOutputChars = 256 * 1024;

    public static Task<ProcessRunResult> RunAsync(
        string fileName,
        IEnumerable<string> arguments,
        CancellationToken cancellationToken,
        string? standardInput = null,
        Action<ProcessStartInfo>? configure = null,
        string? startFailureMessage = null,
        Action<string>? onStartFailure = null)
        => RunAsync(new ProcessCommand(fileName, arguments, configure, startFailureMessage, onStartFailure), cancellationToken, standardInput);

    public static async Task<ProcessRunResult> RunAsync(ProcessCommand command, CancellationToken cancellationToken, string? standardInput = null)
    {
        using var errorMode = WindowsErrorModeScope.SuppressSystemDialogs();
        var failure = TryStart(command, redirectStandardInput: standardInput is not null, out var process);
        using var ended = process;
        if (failure is not null)
            return failure;

        var stdoutTask = ReadLimitedOutputAsync(process.StandardOutput, "stdout", cancellationToken);
        var stderrTask = ReadLimitedOutputAsync(process.StandardError, "stderr", cancellationToken);
        var stdinTask = standardInput is null
            ? Task.CompletedTask
            : WriteStandardInputAsync(process, standardInput, cancellationToken);
        try
        {
            await stdinTask.ConfigureAwait(false);
            await process.WaitForExitAsync(cancellationToken).ConfigureAwait(false);
        }
        catch (OperationCanceledException) when (cancellationToken.IsCancellationRequested)
        {
            Terminate(process);
            await ObserveProcessIoTasksAfterCancellationAsync(stdinTask, stdoutTask, stderrTask).ConfigureAwait(false);
            throw;
        }

        var stdout = await stdoutTask.ConfigureAwait(false);
        var stderr = await stderrTask.ConfigureAwait(false);
        return new ProcessRunResult(process.ExitCode, stdout, stderr);
    }

    /// <summary>Null when it started, else what went wrong.</summary>
    internal static ProcessRunResult? TryStart(ProcessCommand command, bool redirectStandardInput, out Process process)
    {
        var psi = CreateStartInfo(command.FileName, redirectStandardInput);
        command.Configure?.Invoke(psi);
        foreach (var arg in command.Arguments)
            psi.ArgumentList.Add(arg);

        process = new Process { StartInfo = psi };
        var message = command.StartFailureMessage ?? $"Could not start process '{command.FileName}'.";
        try
        {
            if (process.Start())
                return null;
        }
        catch (Exception ex) when (ex is Win32Exception or FileNotFoundException or DirectoryNotFoundException)
        {
            command.OnStartFailure?.Invoke(message);
            return new ProcessRunResult(-1, "", $"{message} {ex.Message}".Trim());
        }

        command.OnStartFailure?.Invoke(message);
        return new ProcessRunResult(-1, "", message);
    }

    internal static ProcessStartInfo CreateStartInfo(string fileName, bool redirectStandardInput)
    {
        var psi = new ProcessStartInfo
        {
            FileName = fileName,
            UseShellExecute = false,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            RedirectStandardInput = redirectStandardInput,
            CreateNoWindow = true
        };

        if (redirectStandardInput)
            psi.StandardInputEncoding = new UTF8Encoding(encoderShouldEmitUTF8Identifier: false);
        return psi;
    }

    private static async Task<string> ReadLimitedOutputAsync(StreamReader reader, string streamName, CancellationToken cancellationToken)
    {
        var builder = new StringBuilder(capacity: Math.Min(MaxCapturedOutputChars, 4096));
        var buffer = new char[4096];
        var truncated = false;

        while (true)
        {
            var read = await reader.ReadAsync(buffer.AsMemory(0, buffer.Length), cancellationToken).ConfigureAwait(false);
            if (read <= 0)
                break;

            if (builder.Length < MaxCapturedOutputChars)
            {
                var remaining = MaxCapturedOutputChars - builder.Length;
                if (read <= remaining)
                {
                    builder.Append(buffer, 0, read);
                }
                else
                {
                    builder.Append(buffer, 0, remaining);
                    truncated = true;
                }
            }
            else
            {
                truncated = true;
            }
        }

        if (truncated)
            builder.AppendLine().Append("[OddSnap truncated ").Append(streamName).Append(" after ").Append(MaxCapturedOutputChars).Append(" characters]");

        return builder.ToString();
    }

    private static async Task WriteStandardInputAsync(Process process, string standardInput, CancellationToken cancellationToken)
    {
        try
        {
            await process.StandardInput.WriteAsync(standardInput.AsMemory(), cancellationToken).ConfigureAwait(false);
        }
        catch (IOException)
        {
        }
        catch (ObjectDisposedException)
        {
        }
        finally
        {
            try { process.StandardInput.Close(); } catch { }
        }
    }

    private static async Task ObserveProcessIoTasksAfterCancellationAsync(params Task[] tasks)
    {
        var combined = Task.WhenAll(tasks);
        try
        {
            await combined.WaitAsync(TimeSpan.FromSeconds(2)).ConfigureAwait(false);
        }
        catch
        {
            if (!combined.IsCompleted)
            {
                _ = combined.ContinueWith(
                    task => _ = task.Exception,
                    CancellationToken.None,
                    TaskContinuationOptions.OnlyOnFaulted | TaskContinuationOptions.ExecuteSynchronously,
                    TaskScheduler.Default);
            }
        }
    }

    public static string GetFailureMessage(ProcessRunResult result, string fallbackMessage)
    {
        if (!string.IsNullOrWhiteSpace(result.StdErr))
            return result.StdErr.Trim();
        if (!string.IsNullOrWhiteSpace(result.StdOut))
            return result.StdOut.Trim();
        return fallbackMessage;
    }

    public static void Terminate(Process process)
    {
        try
        {
            if (!process.HasExited)
                process.Kill(entireProcessTree: true);
        }
        catch
        {
        }

        try
        {
            process.WaitForExit(5000);
        }
        catch
        {
        }
    }
}
