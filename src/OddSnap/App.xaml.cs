using System.Windows;
using System.Windows.Threading;
#if !STORE
using Velopack;
#endif
using OddSnap.Services;
using OddSnap.UI;

namespace OddSnap;

public partial class App : Application
{
    [STAThread]
    public static void Main()
    {
#if !STORE
        if (!PackagedApp.IsPackaged)
        {
            var velopack = VelopackApp.Build();
            // Velopack removes its own files and Apps & features entry; clean up what
            // OddSnap itself registered so nothing points at the deleted exe afterwards.
            if (OperatingSystem.IsWindows())
                velopack.OnBeforeUninstallFastCallback(_ =>
                {
                    try { UninstallService.RemoveStartupEntry(); } catch { }
                    try { UninstallService.RemoveStartMenuShortcut(); } catch { }
                    try { UninstallService.RemoveInstalledAppEntry(); } catch { }
                });
            velopack.Run();
        }
#endif

        // In this order: where the settings are depends on whether this copy is installed, which Velopack knows.
        SettingsService.ReadAhead();
        PrepareSystem();

        var app = new App();
        app.InitializeComponent();
        app.Run();
    }

    /// <summary>Nothing on Windows. Linux and macOS start here what their windows and pictures need.</summary>
    static partial void PrepareSystem();

    /// <summary>
    /// For tests, which need its styles. WPF calls OnStartup by itself as soon as the thread handles messages, and that
    /// would take the keys, the settings and the history of whoever runs them, or call the OddSnap that is running.
    /// </summary>
    internal bool OnlyHasResources { get; init; }

    private static Mutex? _mutex;
    private static bool _ownsMutex;
    private HotkeyService? _hotkeyService;
    private SettingsService? _settingsService;
    private HistoryService? _historyService;
    private ImageSearchIndexService? _imageSearchIndexService;
    private readonly object _historyGate = new();
    private TrayIcon? _trayIcon;
    private SettingsWindow? _settingsWindow;
    private DispatcherTimer? _idleTrimTimer;
    private DispatcherTimer? _captureDelayTimer;
    private int _activeUploadCount;
    private int _isCapturing;
    private bool _historyChangedHooked;
    private bool _historyMaintenanceScheduled;
    private long? _lastHistoryMaintenance;
    private int _historyIndexRefreshScheduled;
    private int _settingsWindowOpening;
    private int _settingsHiddenForCapture;
    private string? _captureForegroundProcessName;
    private int _idleTrimInProgress;
    private int _isShuttingDown;
    private bool _readyToastShown;
    private long _captureRequestedTimestamp;
    private DateTime _lastIdleTrimUtc = DateTime.MinValue;
    private int _openHistoryWhenSettingsReady;

    private bool TryPostToAppDispatcher(
        Action action,
        DispatcherPriority priority = DispatcherPriority.Normal,
        string diagnosticKey = "app.dispatcher-post")
    {
        if (Volatile.Read(ref _isShuttingDown) != 0 ||
            Dispatcher.HasShutdownStarted ||
            Dispatcher.HasShutdownFinished)
        {
            return false;
        }

        try
        {
            _ = Dispatcher.BeginInvoke(action, priority);
            return true;
        }
        catch (InvalidOperationException ex)
        {
            AppDiagnostics.LogWarning(diagnosticKey, ex.Message, ex);
            return false;
        }
    }

    private bool TryPostToAppDispatcherAsync(
        Func<Task> action,
        DispatcherPriority priority = DispatcherPriority.Normal,
        string diagnosticKey = "app.dispatcher-post-async")
    {
        if (Volatile.Read(ref _isShuttingDown) != 0 ||
            Dispatcher.HasShutdownStarted ||
            Dispatcher.HasShutdownFinished)
        {
            return false;
        }

        try
        {
            Action wrapped = async () =>
            {
                try
                {
                    await action();
                }
                catch (Exception ex)
                {
                    AppDiagnostics.LogError(diagnosticKey, ex);
                }
            };
            _ = Dispatcher.BeginInvoke(wrapped, priority);
            return true;
        }
        catch (InvalidOperationException ex)
        {
            AppDiagnostics.LogWarning(diagnosticKey, ex.Message, ex);
            return false;
        }
    }

    private void ResetCapturingWithoutUiRestore()
    {
        Volatile.Write(ref _isCapturing, 0);
        Interlocked.Exchange(ref _settingsHiddenForCapture, 0);
    }
}
