using AvaloniaDispatcher = Avalonia.Threading.Dispatcher;
using AvaloniaPriority = Avalonia.Threading.DispatcherPriority;

namespace System.Windows.Threading;

public enum DispatcherPriority { Inactive, SystemIdle, ApplicationIdle, ContextIdle, Background, Input, Loaded, Render, DataBind, Normal, Send }
public enum DispatcherOperationStatus { Pending, Aborted, Completed, Executing }

/// <summary>The thread of the windows, which Avalonia runs.</summary>
public sealed class Dispatcher
{
    internal static Dispatcher Main { get; } = new();
    public static Dispatcher CurrentDispatcher => Main;

    public bool HasShutdownStarted { get; private set; }
    public bool HasShutdownFinished => HasShutdownStarted;
    public event EventHandler? ShutdownStarted;

    internal static AvaloniaPriority ToAvalonia(DispatcherPriority priority) => priority switch
    {
        DispatcherPriority.Send => AvaloniaPriority.Send,
        DispatcherPriority.Normal or DispatcherPriority.DataBind => AvaloniaPriority.Normal,
        DispatcherPriority.Render => AvaloniaPriority.Render,
        DispatcherPriority.Loaded => AvaloniaPriority.Loaded,
        DispatcherPriority.Input => AvaloniaPriority.Input,
        DispatcherPriority.Background => AvaloniaPriority.Background,
        DispatcherPriority.ContextIdle => AvaloniaPriority.ContextIdle,
        DispatcherPriority.ApplicationIdle => AvaloniaPriority.ApplicationIdle,
        _ => AvaloniaPriority.SystemIdle
    };

    public bool CheckAccess() => AvaloniaDispatcher.UIThread.CheckAccess();
    public void VerifyAccess() => AvaloniaDispatcher.UIThread.VerifyAccess();

    public DispatcherOperation BeginInvoke(Delegate method, params object?[]? args) => BeginInvoke(DispatcherPriority.Normal, method, args);
    public DispatcherOperation BeginInvoke(Delegate method, DispatcherPriority priority, params object?[]? args) => BeginInvoke(priority, method, args);
    public DispatcherOperation BeginInvoke(DispatcherPriority priority, Delegate method) => BeginInvoke(priority, method, null);

    private DispatcherOperation BeginInvoke(DispatcherPriority priority, Delegate method, object?[]? args)
    {
        Action run = method as Action ?? (() => method.DynamicInvoke(args));
        return new DispatcherOperation(AvaloniaDispatcher.UIThread.InvokeAsync(run, ToAvalonia(priority)));
    }

    public DispatcherOperation InvokeAsync(Action action, DispatcherPriority priority = DispatcherPriority.Normal) => new(AvaloniaDispatcher.UIThread.InvokeAsync(action, ToAvalonia(priority)));
    public void Invoke(Action action, DispatcherPriority priority = DispatcherPriority.Send) => AvaloniaDispatcher.UIThread.Invoke(action, ToAvalonia(priority));
    public T Invoke<T>(Func<T> function) => AvaloniaDispatcher.UIThread.Invoke(function);

    public static void PushFrame(DispatcherFrame frame) => AvaloniaDispatcher.UIThread.PushFrame(frame.Frame);
    public static void Run() => AvaloniaDispatcher.UIThread.MainLoop(CancellationToken.None);

    public void BeginInvokeShutdown(DispatcherPriority priority) => BeginInvoke(InvokeShutdown, priority);

    public void InvokeShutdown()
    {
        if (HasShutdownStarted)
            return;
        HasShutdownStarted = true;
        ShutdownStarted?.Invoke(this, EventArgs.Empty);
        AvaloniaDispatcher.UIThread.InvokeShutdown();
    }
}

public sealed class DispatcherOperation(Avalonia.Threading.DispatcherOperation operation)
{
    public Task Task => operation.GetTask();
    public DispatcherOperationStatus Status => (DispatcherOperationStatus)operation.Status;
    public bool Abort() => operation.Abort();
    public Runtime.CompilerServices.TaskAwaiter GetAwaiter() => Task.GetAwaiter();
}

public sealed class DispatcherFrame
{
    internal Avalonia.Threading.DispatcherFrame Frame { get; } = new();
    public bool Continue { get => Frame.Continue; set => Frame.Continue = value; }
}

public abstract class DispatcherObject
{
    public Dispatcher Dispatcher => Dispatcher.Main;
    public bool CheckAccess() => Dispatcher.CheckAccess();
}

public class DispatcherTimer
{
    private readonly Avalonia.Threading.DispatcherTimer _timer;

    public DispatcherTimer() : this(DispatcherPriority.Background) { }
    public DispatcherTimer(DispatcherPriority priority)
    {
        _timer = new Avalonia.Threading.DispatcherTimer(Dispatcher.ToAvalonia(priority));
        _timer.Tick += (_, e) => Tick?.Invoke(this, e);
    }

    public DispatcherTimer(DispatcherPriority priority, Dispatcher dispatcher) : this(priority) { }

    public TimeSpan Interval { get => _timer.Interval; set => _timer.Interval = value; }
    public bool IsEnabled { get => _timer.IsEnabled; set => _timer.IsEnabled = value; }
    public object? Tag { get; set; }
    public event EventHandler? Tick;
    public void Start() => _timer.Start();
    public void Stop() => _timer.Stop();
}

public sealed class DispatcherUnhandledExceptionEventArgs(Exception exception) : EventArgs
{
    public Exception Exception { get; } = exception;
    public bool Handled { get; set; }
}
