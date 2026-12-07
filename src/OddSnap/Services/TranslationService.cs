using System.IO;
using System.Globalization;
using System.Net.Http;
using System.Text.Json;

namespace OddSnap.Services;

public enum TranslationModel
{
    Argos = 0,
    Google = 1,
    OpenSourceLocal = 2
}

public static class TranslationService
{
    private const string ArgosTranslateVersion = "1.11.0";
    internal const string ArgosVersion = ArgosTranslateVersion;
    private const string ArgosTranslatePackage = "argostranslate==" + ArgosTranslateVersion;
    private const long MaxGoogleTranslateResponseBytes = 1L * 1024 * 1024;
    private static readonly TimeSpan ArgosProbeCacheTtl = TimeSpan.FromMinutes(10);
    private static readonly HttpClient GoogleHttp = CreateGoogleHttpClient();
    private static readonly string ArgosStateDir = AppStoragePaths.RuntimeDirectory("argos");
    internal static string ArgosDirectory => ArgosStateDir;
    private static readonly string ArgosMarkerPath = Path.Combine(ArgosStateDir, "runtime.marker");
    private static readonly string[] ArgosPackages = [ArgosTranslatePackage];
    private static readonly PrivatePythonEnvironment ArgosPython = new(Path.Combine(ArgosStateDir, "env"), "translation.python.start");
    private static readonly object ArgosProbeGate = new();
    private static bool? _cachedArgosReady;
    private static string _cachedArgosStatus = "Checking install state...";
    private static DateTime _cachedArgosCheckedUtc;

    public static string GetModelLabel(TranslationModel model) => model switch
    {
        TranslationModel.Argos => "Argos Translate",
        TranslationModel.Google => "Google Translate",
        TranslationModel.OpenSourceLocal => "Local model",
        _ => "Argos Translate"
    };

    public static readonly IReadOnlyList<(string Code, string Name)> SupportedLanguages = new[]
    {
        ("auto", "Auto-detect"),
        ("ar", "Arabic"),
        ("az", "Azerbaijani"),
        ("bg", "Bulgarian"),
        ("bn", "Bengali"),
        ("ca", "Catalan"),
        ("cs", "Czech"),
        ("da", "Danish"),
        ("de", "German"),
        ("el", "Greek"),
        ("en", "English"),
        ("eo", "Esperanto"),
        ("es", "Spanish"),
        ("et", "Estonian"),
        ("fa", "Persian"),
        ("fi", "Finnish"),
        ("fr", "French"),
        ("ga", "Irish"),
        ("he", "Hebrew"),
        ("hi", "Hindi"),
        ("hu", "Hungarian"),
        ("id", "Indonesian"),
        ("it", "Italian"),
        ("ja", "Japanese"),
        ("ko", "Korean"),
        ("lt", "Lithuanian"),
        ("lv", "Latvian"),
        ("ms", "Malay"),
        ("nb", "Norwegian"),
        ("nl", "Dutch"),
        ("pl", "Polish"),
        ("pt", "Portuguese"),
        ("ro", "Romanian"),
        ("ru", "Russian"),
        ("sk", "Slovak"),
        ("sl", "Slovenian"),
        ("sq", "Albanian"),
        ("sr", "Serbian"),
        ("sv", "Swedish"),
        ("th", "Thai"),
        ("tl", "Tagalog"),
        ("tr", "Turkish"),
        ("uk", "Ukrainian"),
        ("ur", "Urdu"),
        ("vi", "Vietnamese"),
        ("zh", "Chinese"),
    };

    public static string GetLanguageName(string code)
    {
        foreach (var (c, n) in SupportedLanguages)
            if (c.Equals(code, StringComparison.OrdinalIgnoreCase)) return n;
        return code;
    }

    public static string ResolveTargetLanguage(string? toCode, string? interfaceLanguageSetting = null, CultureInfo? systemCulture = null)
    {
        var requested = string.IsNullOrWhiteSpace(toCode) ? "auto" : toCode.Trim();
        if (!string.Equals(requested, "auto", StringComparison.OrdinalIgnoreCase))
            return NormalizeSupportedLanguage(requested) ?? "en";

        var preferred = LocalizationService.ResolveContentLanguageCode(interfaceLanguageSetting, systemCulture);
        return NormalizeSupportedLanguage(preferred) ?? "en";
    }

    public static string ResolveSourceLanguage(string? fromCode)
    {
        var requested = string.IsNullOrWhiteSpace(fromCode) ? "auto" : fromCode.Trim();
        if (string.Equals(requested, "auto", StringComparison.OrdinalIgnoreCase))
            return "auto";

        return NormalizeSupportedLanguage(requested) ?? "auto";
    }

    private static string? NormalizeSupportedLanguage(string languageCode)
    {
        var normalized = languageCode.Trim().Replace('_', '-');
        foreach (var (code, _) in SupportedLanguages)
        {
            if (string.Equals(code, normalized, StringComparison.OrdinalIgnoreCase))
                return code;
        }

        var neutral = normalized.Split('-', 2)[0];
        foreach (var (code, _) in SupportedLanguages)
        {
            if (string.Equals(code, neutral, StringComparison.OrdinalIgnoreCase) && code != "auto")
                return code;
        }

        return null;
    }

    // --- Install (Argos only — Google needs no install) ---

    public static async Task EnsureInstalledAsync(IProgress<string>? progress = null, CancellationToken cancellationToken = default)
    {
        if (await IsArgosReadyAsync(cancellationToken).ConfigureAwait(false))
            return;

        progress?.Report("Installing Argos Translate...");
        await ArgosPython.InstallAsync(ArgosPackages, cancellationToken).ConfigureAwait(false);
        TryWriteArgosMarker();
        UpdateArgosProbeCache(true, "Installed");
    }

    public static async Task UninstallAsync(IProgress<string>? progress = null, CancellationToken cancellationToken = default)
    {
        progress?.Report("Uninstalling Argos Translate...");
        if (ArgosPython.IsInstalled(ArgosPackages))
        {
            try
            {
                Directory.Delete(ArgosStateDir, recursive: true);
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogError("translation.argos.uninstall", ex);
                throw new InvalidOperationException($"Couldn't uninstall Argos Translate. {ex.Message}", ex);
            }

            UpdateArgosProbeCache(false, "Not installed");
            return;
        }

        var result = await RunPythonAsync(["-m", "pip", "uninstall", "-y", "argostranslate"], cancellationToken).ConfigureAwait(false);

        if (result.ExitCode != 0)
        {
            var message = ProcessRunner.GetFailureMessage(result, "Couldn't uninstall Argos Translate.");
            AppDiagnostics.LogWarning("translation.argos.uninstall", message);
            throw new InvalidOperationException(message);
        }

        if (!TryDeleteArgosMarker())
            throw new InvalidOperationException("Argos Translate was uninstalled, but OddSnap couldn't clear its local install marker.");

        UpdateArgosProbeCache(false, "Not installed");
    }

    public static async Task<bool> IsArgosReadyAsync(CancellationToken cancellationToken = default)
    {
        if (TryGetArgosCachedStatus(out var cachedReady, out _))
            return cachedReady;

        if (IsArgosMarkerCurrent())
        {
            UpdateArgosProbeCache(true, "Installed");
            return true;
        }

        if (!await IsPythonLauncherAvailableAsync(cancellationToken).ConfigureAwait(false))
        {
            UpdateArgosProbeCache(false, "Python not found");
            return false;
        }

        var result = await RunPythonAsync(new[]
        {
            "-c",
            $"import argostranslate, importlib.metadata as m; raise SystemExit(0 if m.version('argostranslate') == '{ArgosTranslateVersion}' else 1)"
        }, cancellationToken).ConfigureAwait(false);

        var ready = result.ExitCode == 0;
        if (ready)
            TryWriteArgosMarker();
        UpdateArgosProbeCache(ready, ready ? "Installed" : "Not installed");
        return ready;
    }

    public static bool TryGetArgosCachedStatus(out bool isReady, out string status)
    {
        if (IsArgosMarkerCurrent())
        {
            UpdateArgosProbeCache(true, "Installed");
            isReady = true;
            status = "Installed";
            return true;
        }

        lock (ArgosProbeGate)
        {
            if (_cachedArgosReady.HasValue && DateTime.UtcNow - _cachedArgosCheckedUtc <= ArgosProbeCacheTtl)
            {
                isReady = _cachedArgosReady.Value;
                status = _cachedArgosStatus;
                return true;
            }
        }

        isReady = false;
        status = "Checking install state...";
        return false;
    }

    // --- Translate ---

    public static async Task<string> TranslateAsync(string text, string fromCode, string toCode, TranslationModel model, CancellationToken cancellationToken = default)
    {
        fromCode = ResolveSourceLanguage(fromCode);
        toCode = ResolveTargetLanguage(toCode);

        if (model == TranslationModel.Google)
        {
            var apiKey = _googleApiKey;
            if (string.IsNullOrWhiteSpace(apiKey))
                throw new InvalidOperationException("Google Translate API key not set. Add it in Settings → OCR.");

            try
            {
                return await TranslateWithGoogleAsync(text, fromCode, toCode, apiKey, cancellationToken).ConfigureAwait(false);
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogError("translation.google.translate", ex);
                throw;
            }
        }

        if (model == TranslationModel.OpenSourceLocal)
        {
            try
            {
                return await OpenSourceTranslationRuntimeService.TranslateAsync(text, fromCode, toCode, cancellationToken).ConfigureAwait(false);
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogError("translation.local.translate", ex);
                throw;
            }
        }

        // Argos Translate
        var result = await RunPythonAsync(new[]
        {
            "-c", BuildArgosTranslateScript(), fromCode, toCode
        }, cancellationToken, standardInput: text).ConfigureAwait(false);

        if (result.ExitCode != 0)
        {
            var message = !string.IsNullOrWhiteSpace(result.StdErr)
                ? result.StdErr.Trim()
                : result.StdOut.Trim();

            if (message.Contains("No module named", StringComparison.OrdinalIgnoreCase))
            {
                TryDeleteArgosMarker();
                UpdateArgosProbeCache(false, "Not installed");
            }

            AppDiagnostics.LogWarning("translation.argos.translate", string.IsNullOrWhiteSpace(message) ? "Argos translation failed." : message);

            throw new InvalidOperationException(string.IsNullOrWhiteSpace(message)
                ? "Translation failed."
                : message);
        }

        return result.StdOut.TrimEnd();
    }

    private static string? _googleApiKey;

    public static void SetGoogleApiKey(string? key)
    {
        _googleApiKey = key;
    }

    public static bool HasGoogleApiKey => !string.IsNullOrWhiteSpace(_googleApiKey);

    public static bool SupportsAutoDetect(TranslationModel model) =>
        model is TranslationModel.Google or TranslationModel.OpenSourceLocal;

    public static async Task<string?> GetConfigurationErrorAsync(string fromCode, TranslationModel model, CancellationToken cancellationToken = default)
    {
        if (model == TranslationModel.Google)
            return string.IsNullOrWhiteSpace(_googleApiKey)
                ? "Google Translate API key not set. Add it in Settings -> OCR."
                : null;

        if (model == TranslationModel.OpenSourceLocal)
        {
            if (OpenSourceTranslationRuntimeService.TryGetCachedStatus(out var localReady, out _))
                return localReady ? null : "Open-source local translation is not installed. Install it in Settings -> OCR.";

            return await OpenSourceTranslationRuntimeService.IsRuntimeReadyAsync(cancellationToken).ConfigureAwait(false)
                ? null
                : "Open-source local translation is not installed. Install it in Settings -> OCR.";
        }

        if (string.Equals(fromCode, "auto", StringComparison.OrdinalIgnoreCase))
            return "Argos Translate does not support auto-detect. Pick a source language or use Google Translate.";

        if (TryGetArgosCachedStatus(out var argosReady, out _))
            return argosReady ? null : "Argos Translate is not installed. Install it in Settings -> OCR.";

        return await IsArgosReadyAsync(cancellationToken).ConfigureAwait(false)
            ? null
            : "Argos Translate is not installed. Install it in Settings -> OCR.";
    }

    private static void UpdateArgosProbeCache(bool ready, string status)
    {
        lock (ArgosProbeGate)
        {
            _cachedArgosReady = ready;
            _cachedArgosStatus = status;
            _cachedArgosCheckedUtc = DateTime.UtcNow;
        }
    }

    public static async Task EnsureReadyAsync(string fromCode, TranslationModel model, CancellationToken cancellationToken = default)
    {
        var error = await GetConfigurationErrorAsync(fromCode, model, cancellationToken).ConfigureAwait(false);
        if (!string.IsNullOrWhiteSpace(error))
            throw new InvalidOperationException(error);
    }

    private static async Task<string> TranslateWithGoogleAsync(string text, string fromCode, string toCode, string apiKey, CancellationToken cancellationToken)
    {
        using var request = new HttpRequestMessage(
            HttpMethod.Post,
            $"language/translate/v2?key={Uri.EscapeDataString(apiKey)}")
        {
            Content = new FormUrlEncodedContent(BuildGoogleForm(text, fromCode, toCode))
        };

        using var response = await GoogleHttp.SendAsync(request, HttpCompletionOption.ResponseHeadersRead, cancellationToken).ConfigureAwait(false);
        var payload = await HttpContentReader.ReadLimitedStringAsync(
            response.Content,
            MaxGoogleTranslateResponseBytes,
            cancellationToken).ConfigureAwait(false);
        if (!response.IsSuccessStatusCode)
            throw new InvalidOperationException(ExtractGoogleError(payload) ?? $"Google Translate request failed ({(int)response.StatusCode}).");

        using var doc = JsonDocument.Parse(payload);
        return doc.RootElement
            .GetProperty("data")
            .GetProperty("translations")[0]
            .GetProperty("translatedText")
            .GetString() ?? "";
    }

    private static async Task<bool> IsPythonLauncherAvailableAsync(CancellationToken cancellationToken)
    {
        var result = await RunPythonAsync(["--version"], cancellationToken).ConfigureAwait(false);
        return result.ExitCode == 0;
    }

    private static Task<ProcessRunResult> RunPythonAsync(IEnumerable<string> arguments, CancellationToken cancellationToken, string? standardInput = null)
        => ArgosPython.IsInstalled(ArgosPackages)
            ? ArgosPython.RunAsync(arguments, cancellationToken, standardInput)
            // Installed by an older version, which put the package in the user's own Python.
            : PythonRuntimeEnvironment.RunUtf8LauncherAsync(
                arguments.Prepend(PythonRuntimeEnvironment.DefaultLauncherArgument),
                cancellationToken,
                "translation.python.start",
                standardInput);

    private static HttpClient CreateGoogleHttpClient()
    {
        var client = new HttpClient
        {
            BaseAddress = new Uri("https://translation.googleapis.com/"),
            Timeout = TimeSpan.FromSeconds(30)
        };
        client.DefaultRequestHeaders.UserAgent.ParseAdd("OddSnap/1.0");
        return client;
    }

    private static IEnumerable<KeyValuePair<string, string>> BuildGoogleForm(string text, string fromCode, string toCode)
    {
        yield return new("q", text);
        yield return new("target", toCode);
        if (!string.Equals(fromCode, "auto", StringComparison.OrdinalIgnoreCase))
            yield return new("source", fromCode);
        yield return new("format", "text");
    }

    private static string? ExtractGoogleError(string payload)
    {
        try
        {
            using var doc = JsonDocument.Parse(payload);
            if (doc.RootElement.TryGetProperty("error", out var error))
            {
                if (error.TryGetProperty("message", out var message))
                    return message.GetString();
                return error.ToString();
            }
        }
        catch
        {
        }

        return string.IsNullOrWhiteSpace(payload) ? null : payload.Trim();
    }

    private static string BuildArgosTranslateScript() => """
import sys
import argostranslate.translate as tr

from_code = sys.argv[1]
to_code = sys.argv[2]
text = sys.stdin.read()

# Check if language pack is installed, install if needed
installed = tr.get_installed_languages()
from_lang = next((l for l in installed if l.code == from_code), None)
to_lang = next((l for l in installed if l.code == to_code), None)

if not from_lang or not to_lang or not from_lang.get_translation(to_lang):
    import argostranslate.package as pkg
    pkg.update_package_index()
    available = pkg.get_available_packages()
    match = next((p for p in available if p.from_code == from_code and p.to_code == to_code), None)
    if not match:
        raise RuntimeError("No Argos language pack is available for this language pair.")
    download_path = match.download()
    pkg.install_from_path(download_path)
    installed = tr.get_installed_languages()
    from_lang = next((l for l in installed if l.code == from_code), None)
    to_lang = next((l for l in installed if l.code == to_code), None)
    if not from_lang or not to_lang or not from_lang.get_translation(to_lang):
        raise RuntimeError("Argos language pack install completed, but the translation pair is still unavailable.")

translated = tr.translate(text, from_code, to_code)
print(translated)
""";

    private static void TryWriteArgosMarker()
    {
        try
        {
            Directory.CreateDirectory(ArgosStateDir);
            File.WriteAllText(ArgosMarkerPath, ArgosTranslatePackage);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("translation.argos.marker-write", ex.Message, ex);
        }
    }

    private static bool IsArgosMarkerCurrent()
    {
        try
        {
            return File.Exists(ArgosMarkerPath) &&
                   string.Equals(File.ReadAllText(ArgosMarkerPath).Trim(), ArgosTranslatePackage, StringComparison.Ordinal);
        }
        catch
        {
            return false;
        }
    }

    private static bool TryDeleteArgosMarker()
    {
        try
        {
            if (File.Exists(ArgosMarkerPath))
                File.Delete(ArgosMarkerPath);
            return true;
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("translation.argos.marker-delete", ex.Message, ex);
            return false;
        }
    }
}
