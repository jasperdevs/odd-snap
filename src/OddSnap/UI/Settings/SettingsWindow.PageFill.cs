using OddSnap.Services;
using OddSnap.UI.Controls;

namespace OddSnap.UI;

/// <summary>
/// Every page but General is built the first time it is shown or used (see <see cref="LazyPage"/>). Whatever fills
/// in a page that is not built yet waits for it, and runs exactly as it would have while the window was loading.
/// </summary>
public partial class SettingsWindow
{
    private readonly Dictionary<LazyPage, Dictionary<string, Action>> _pendingPageFills = [];
    private int _fillingPage;

    /// <summary>
    /// The handlers of every setting ignore what changes while the window is loading, which is when the pages
    /// used to be built and filled in. A page built later is built and filled in while the window is already
    /// loaded, so this also says "not loaded" then, and the handlers stay out of it the same way.
    /// </summary>
    private new bool IsLoaded => base.IsLoaded && _fillingPage == 0 && !IsBuildingAPage();

    private bool IsBuildingAPage()
    {
        foreach (var page in SettingsPages)
        {
            if (page.IsBuilding)
                return true;
        }

        return false;
    }

    private LazyPage[]? _settingsPages;

    private LazyPage[] SettingsPages => _settingsPages ??=
    [
        ToastPanelPage, HotkeysPanelPage, CapturePanelPage, RecordingPanelPage, OcrPanelPage,
        StickerSettingsPanelPage, HistoryPanelPage, UploadsPanelPage, AboutPanelPage,
    ];

    private void HookSettingsPages()
    {
        foreach (var page in SettingsPages)
            page.Realized += SettingsPage_Realized;
        ContentRendered += (_, _) => BuildNextPageWhenIdle();
    }

    /// <summary>
    /// Once the window is up, the other pages are built and laid out one at a time whenever it has nothing else to do, so
    /// switching to them is instant again. The ones opened most come first.
    /// </summary>
    private void BuildNextPageWhenIdle()
    {
        Dispatcher.BeginInvoke(System.Windows.Threading.DispatcherPriority.ApplicationIdle, () =>
        {
            if (_isClosed)
                return;

            LazyPage[] byUse = [CapturePanelPage, RecordingPanelPage, HotkeysPanelPage, HistoryPanelPage, UploadsPanelPage,
                ToastPanelPage, OcrPanelPage, StickerSettingsPanelPage, AboutPanelPage];
            if (byUse.FirstOrDefault(page => page.Page is null || !page.IsLaidOut) is not { } next)
                return;

            try
            {
                // One step at a time, so that the window reacts in between.
                if (next.Page is null)
                    next.Realize();
                else
                    next.LayOutAhead();
            }
            catch (Exception ex)
            {
                // Building ahead only saves time later, so a page that fails here must not take the app down.
                AppDiagnostics.LogError("settings.build-page-ahead", ex);
                return;
            }

            BuildNextPageWhenIdle();
        });
    }

    /// <summary>
    /// Runs <paramref name="fill"/> now if <paramref name="page"/> is built, or else once it is. A later call with
    /// the same <paramref name="key"/> replaces one that is still waiting.
    /// </summary>
    private void WhenPageBuilt(LazyPage page, string key, Action fill)
    {
        if (page.Page is not null)
        {
            fill();
            return;
        }

        if (!_pendingPageFills.TryGetValue(page, out var fills))
            _pendingPageFills[page] = fills = new Dictionary<string, Action>(StringComparer.Ordinal);
        fills[key] = fill;
    }

    private void SettingsPage_Realized(object? sender, EventArgs e)
    {
        if (sender is not LazyPage page || page.Page is null)
            return;

        _fillingPage++;
        try
        {
            if (_pendingPageFills.Remove(page, out var fills))
            {
                foreach (var fill in fills.Values)
                    fill();
            }

            ApplyThemeToVisualTree(page.Page);
            LocalizationService.ApplyTo(page.Page, _settingsService.Settings.InterfaceLanguage);
            RefreshComboItemLocalization(page.Page);
            FitPagesToWidth();
        }
        finally
        {
            _fillingPage--;
        }
    }
}
