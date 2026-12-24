using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.WindowsRuntime;
using Windows.Graphics.Imaging;
using Windows.Media.Ocr;

namespace OddSnap.Services;

public static partial class OcrService
{
    /// <summary>A new one makes History read every picture again, in the background.</summary>
    public const string EngineId = "winocr-v2";

    private const string NoLanguageMessage = "Windows has no text recognition language installed.";

    private static IReadOnlyList<string> FindLanguages() => OcrEngine.AvailableRecognizerLanguages.Select(l => l.LanguageTag).ToList();

    internal static string GetLanguageName(string tag) => new Windows.Globalization.Language(tag).DisplayName;

    private static ITextReader? CreateEngineUncached(string? languageTag) => CreateWindowsEngine(languageTag) is { } engine ? new WindowsTextReader(engine) : null;

    private sealed class WindowsTextReader(OcrEngine engine) : ITextReader
    {
        public string LanguageTag => engine.RecognizerLanguage.LanguageTag;
        public bool IsRightToLeft => engine.RecognizerLanguage.LayoutDirection == Windows.Globalization.LanguageLayoutDirection.Rtl;
        public int MaxImageDimension => (int)OcrEngine.MaxImageDimension;

        public Task<ReadText> ReadAsync(Bitmap picture, ref byte[] staging) => ReadAsync(ToSoftwareBitmap(picture, ref staging));

        private async Task<ReadText> ReadAsync(SoftwareBitmap picture)
        {
            using (picture)
            {
                var result = await engine.RecognizeAsync(picture);
                return result is null ? new ReadText("", []) : new ReadText(result.Text, [.. result.Lines.Select(line => new ReadLine(
                    line.Text ?? "",
                    [.. line.Words.Select(word => new ReadWord(word.Text ?? "", new RectangleD(word.BoundingRect.X, word.BoundingRect.Y, word.BoundingRect.Width, word.BoundingRect.Height)))]))]);
            }
        }
    }

    internal static SoftwareBitmap ToSoftwareBitmap(Bitmap bitmap, ref byte[] pixels)
    {
        var data = bitmap.LockBits(new Rectangle(0, 0, bitmap.Width, bitmap.Height), ImageLockMode.ReadOnly, PixelFormat.Format32bppPArgb);
        try
        {
            // The software bitmap owns its copy, so the next strip can reuse this staging buffer.
            int length = checked(data.Stride * data.Height);
            if (pixels.Length < length)
                pixels = new byte[length];
            Marshal.Copy(data.Scan0, pixels, 0, length);
            return SoftwareBitmap.CreateCopyFromBuffer(pixels.AsBuffer(0, length), BitmapPixelFormat.Bgra8, bitmap.Width, bitmap.Height, BitmapAlphaMode.Premultiplied);
        }
        finally
        {
            bitmap.UnlockBits(data);
        }
    }

    private static OcrEngine? CreateWindowsEngine(string? languageTag)
    {
        // If specific language requested, try it
        if (!string.IsNullOrWhiteSpace(languageTag) && languageTag != "auto")
        {
            try
            {
                var lang = new Windows.Globalization.Language(languageTag);
                var engine = OcrEngine.TryCreateFromLanguage(lang);
                if (engine != null) return engine;
            }
            catch { }
        }

        // Auto: prefer the active app/system UI language when installed, then user profile languages.
        try
        {
            var uiLanguage = LocalizationService.ResolveContentLanguageCode();
            if (!string.IsNullOrWhiteSpace(uiLanguage))
            {
                var lang = new Windows.Globalization.Language(uiLanguage);
                var engine = OcrEngine.TryCreateFromLanguage(lang);
                if (engine != null) return engine;
            }
        }
        catch { }

        var userEngine = OcrEngine.TryCreateFromUserProfileLanguages();
        if (userEngine != null) return userEngine;

        // Last resort: first available language
        var available = OcrEngine.AvailableRecognizerLanguages;
        if (available.Count > 0)
            return OcrEngine.TryCreateFromLanguage(available[0]);

        return null;
    }
}
