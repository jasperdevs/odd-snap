using System.IO;
using System.Drawing.Drawing2D;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using HorizontalAlignment = System.Windows.HorizontalAlignment;
using VerticalAlignment = System.Windows.VerticalAlignment;
using Image = System.Windows.Controls.Image;
using FontFamily = System.Windows.Media.FontFamily;
using OddSnap.Models;
using OddSnap.Helpers;
using OddSnap.Native;
using OddSnap.Services;

namespace OddSnap.UI;

public partial class SettingsWindow
{
    private static readonly Lazy<BitmapSource> VideoPlaceholder = new(CreateVideoPlaceholder);
    private static readonly Lazy<BitmapSource> ImagePlaceholder = new(CreateImagePlaceholder);
    private const int HistoryThumbDecodePixelWidth = 336;

    private static bool TryGetThumbFromCache(string path, out BitmapSource? image) => SettingsMediaCache.TryGetThumb(path, out image);

    private static void StoreThumbInCache(string path, BitmapSource image) => SettingsMediaCache.StoreThumb(path, image);

    internal static void TrimThumbCache(int keepCount) => SettingsMediaCache.Trim(keepCount);

    internal static void CancelThumbWarmup() => SettingsMediaCache.CancelWarmup();

    internal static void WarmRecentHistoryThumbs(IEnumerable<HistoryEntry> entries, int maxCount = 24)
    {
        foreach (var entry in entries
                     .OrderByDescending(item => item.CapturedAt)
                     .Where(item => !string.IsNullOrWhiteSpace(item.FilePath))
                     .Take(maxCount))
        {
            PrimeThumbLoad(entry.FilePath, GetHistoryThumbPath(entry), entry.Kind);
        }
    }

    internal static void WarmHistoryThumbsInBackground(IEnumerable<HistoryEntry> entries, int maxCount = 96, int immediateCount = 18, int batchSize = 12) =>
        SettingsMediaCache.WarmHistoryThumbsInBackground(
            entries,
            (cacheKey, thumbPath, kind) => PrimeThumbLoad(cacheKey, GetHistoryThumbPath(cacheKey, kind), kind),
            maxCount,
            immediateCount,
            batchSize);

    private static string GetHistoryThumbPath(HistoryEntry entry) => GetHistoryThumbPath(entry.FilePath, entry.Kind);

    private static string GetHistoryThumbPath(string filePath, HistoryKind kind) =>
        kind == HistoryKind.Video ? GetVideoThumbnailPath(filePath) : filePath;


    private static BitmapSource? LoadThumbSource(string path, int width = HistoryThumbDecodePixelWidth)
    {
        try
        {
            using var fs = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
            var bmp = new BitmapImage();
            bmp.BeginInit();
            bmp.StreamSource = fs;
            bmp.CacheOption = BitmapCacheOption.OnLoad;
            bmp.CreateOptions = BitmapCreateOptions.IgnoreColorProfile;
            bmp.DecodePixelWidth = width;
            bmp.EndInit();
            bmp.Freeze();
            return bmp;
        }
        catch
        {
            try
            {
                // Also a WebP picture on a PC where Windows can't read those.
                using var bmp = BitmapPerf.LoadDetached(path);
                return ToThumbnail(bmp, width);
            }
            catch
            {
                return null;
            }
        }
    }

    /// <summary>As wide as Windows makes them when it reads the picture itself. Full size takes a hundred times the memory.</summary>
    internal static BitmapSource ToThumbnail(Bitmap picture, int width)
    {
        if (picture.Width <= width)
            return BitmapPerf.ToBitmapSource(picture);

        using var small = CaptureOutputService.PrepareBitmap(picture, (int)Math.Ceiling(Math.Max(picture.Width, picture.Height) * (double)width / picture.Width));
        return BitmapPerf.ToBitmapSource(small);
    }

    private static BitmapSource? LoadOrCreateThumbnailSource(string loadPath, string sourcePath, HistoryKind kind)
    {
        var bitmap = LoadThumbnailSource(loadPath, sourcePath, kind, out var save);
        save?.Invoke();
        return bitmap;
    }

    /// <summary>The saved thumbnail, <paramref name="savedWidth"/> wide. When there is none, one from the whole picture, and what saves it for the next time.</summary>
    internal static BitmapSource? LoadThumbnailSource(string loadPath, string sourcePath, HistoryKind kind, out Action? save, int savedWidth = HistoryThumbDecodePixelWidth)
    {
        save = null;
        var persistentPath = GetPersistentThumbnailPath(sourcePath, kind);
        if (!string.IsNullOrWhiteSpace(persistentPath) && File.Exists(persistentPath))
        {
            var cached = LoadThumbSource(persistentPath, savedWidth);
            if (cached is not null)
                return cached;

            AppDiagnostics.LogWarning("history.thumb-cache.read", $"Discarding unreadable thumbnail cache file {Path.GetFileName(persistentPath)}.");
            TryDeleteThumbnailCacheFile(persistentPath);
        }

        var bitmap = LoadThumbSource(loadPath);
        if (bitmap is not null && persistentPath is not null)
            save = () => SavePersistentThumbnail(bitmap, persistentPath, sourcePath, kind);

        return bitmap;
    }

    /// <summary>A picture of a recording that shows nothing is thrown away, so a new one is made.</summary>
    private static void DiscardUnusableVideoThumbnail(string thumbPath, HistoryKind kind)
    {
        if (kind == HistoryKind.Video && File.Exists(thumbPath) && !IsUsableVideoThumbnail(thumbPath))
            TryDeleteVideoThumbnailFile(thumbPath, "cached unusable video thumbnail");
    }

    private static string? GetPersistentThumbnailPath(string sourcePath, HistoryKind kind)
    {
        if (kind is not (HistoryKind.Image or HistoryKind.Gif or HistoryKind.Sticker))
            return null;

        try
        {
            var info = new FileInfo(sourcePath);
            if (!info.Exists)
                return null;

            var pathKey = HistoryEntryUtilities.GetStablePathKey(sourcePath);
            return Path.Combine(HistoryService.ImageThumbnailDir, $"{pathKey}-{info.Length:X16}-{info.LastWriteTimeUtc.Ticks:X16}.png");
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("history.thumb-cache.path", $"Failed to resolve thumbnail cache path for {Path.GetFileName(sourcePath)}: {ex.Message}", ex);
            return null;
        }
    }

    private static void SavePersistentThumbnail(BitmapSource bitmap, string thumbPath, string sourcePath, HistoryKind kind)
    {
        // Not when the capture was changed or deleted since it was read.
        if (GetPersistentThumbnailPath(sourcePath, kind) != thumbPath || File.Exists(thumbPath))
            return;

        try
        {
            Directory.CreateDirectory(Path.GetDirectoryName(thumbPath)!);
            // Under another name first, so that nothing reads half of it.
            var unfinished = Path.ChangeExtension(thumbPath, ".new.png");
            using (var stream = new FileStream(unfinished, FileMode.Create, FileAccess.Write, FileShare.None))
            {
                var encoder = new PngBitmapEncoder();
                encoder.Frames.Add(BitmapFrame.Create(bitmap));
                encoder.Save(stream);
            }
            File.Move(unfinished, thumbPath, overwrite: true);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("history.thumb-cache.save", $"Failed to save thumbnail cache file {Path.GetFileName(thumbPath)}: {ex.Message}", ex);
        }
    }

    private static void TryDeleteThumbnailCacheFile(string thumbPath)
    {
        try
        {
            File.Delete(thumbPath);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("history.thumb-cache.delete", $"Failed to delete thumbnail cache file {Path.GetFileName(thumbPath)}: {ex.Message}", ex);
        }
    }

    private static BitmapSource CreateVideoPlaceholder()
    {
        using var bmp = new Bitmap(320, 180, System.Drawing.Imaging.PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(bmp))
        {
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.Clear(System.Drawing.Color.FromArgb(30, 30, 30));

            using var badgeBg = new SolidBrush(System.Drawing.Color.FromArgb(180, 0, 0, 0));

            using var badgeText = new SolidBrush(System.Drawing.Color.FromArgb(235, 255, 255, 255));
            using var font = new System.Drawing.Font(System.Drawing.SystemFonts.DefaultFont.FontFamily, 13f, System.Drawing.FontStyle.Bold, GraphicsUnit.Point);
            var text = LocalizationService.Translate("video").ToUpperInvariant();
            var size = g.MeasureString(text, font);
            float width = Math.Max(92, size.Width + 24);
            var badgeRect = new RectangleF((bmp.Width - width) / 2f, bmp.Height / 2f - 22, width, 44);
            g.FillRoundedRectangle(badgeBg, badgeRect, Look.SurfaceRadius);
            g.DrawString(text, font, badgeText, badgeRect.X + (badgeRect.Width - size.Width) / 2f,
                badgeRect.Y + (badgeRect.Height - size.Height) / 2f - 1f);
        }

        return BitmapPerf.ToBitmapSource(bmp);
    }

    private static BitmapSource CreateImagePlaceholder()
    {
        using var bmp = new Bitmap(320, 180, System.Drawing.Imaging.PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(bmp))
        {
            g.SmoothingMode = SmoothingMode.AntiAlias;
            using var top = new SolidBrush(System.Drawing.Color.FromArgb(54, 54, 54));
            using var bottom = new SolidBrush(System.Drawing.Color.FromArgb(42, 42, 42));
            g.FillRectangle(top, 0, 0, bmp.Width, bmp.Height / 2);
            g.FillRectangle(bottom, 0, bmp.Height / 2, bmp.Width, bmp.Height / 2);

            using var mountain = new SolidBrush(System.Drawing.Color.FromArgb(78, 78, 78));
            g.FillPolygon(mountain, new[]
            {
                new System.Drawing.Point(26, 138),
                new System.Drawing.Point(108, 78),
                new System.Drawing.Point(162, 122),
                new System.Drawing.Point(214, 92),
                new System.Drawing.Point(292, 138)
            });

            using var sun = new SolidBrush(System.Drawing.Color.FromArgb(145, 145, 145));
            g.FillEllipse(sun, 216, 34, 34, 34);
        }

        return BitmapPerf.ToBitmapSource(bmp);
    }

    private static BitmapSource GetHistoryPlaceholder(HistoryKind kind) =>
        kind == HistoryKind.Image || kind == HistoryKind.Sticker
            ? ImagePlaceholder.Value
            : VideoPlaceholder.Value;

    private static bool IsStaleHistoryPlaceholder(BitmapSource? source, HistoryKind kind) =>
        source is not null &&
        (kind == HistoryKind.Image || kind == HistoryKind.Gif || kind == HistoryKind.Sticker || kind == HistoryKind.Video) &&
        ReferenceEquals(source, GetHistoryPlaceholder(kind));

    /// <summary>A small label in the corner of a picture. It has a color of its own below it, so it can be read on any picture.</summary>
    private static Border CreatePictureBadge(object content, string name, string helpText)
    {
        if (content is string text)
        {
            var label = new TextBlock
            {
                Text = text,
                FontSize = 12,
                FontWeight = FontWeights.SemiBold,
                HorizontalAlignment = HorizontalAlignment.Center,
                VerticalAlignment = VerticalAlignment.Center,
                Margin = new Thickness(4, 0, 4, 0)
            };
            label.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorPrimaryBrush");
            content = label;
        }

        var badge = new Border
        {
            MinWidth = 24,
            Height = 24,
            CornerRadius = new CornerRadius(Look.ControlRadius),
            Margin = new Thickness(8, 0, 0, 8),
            HorizontalAlignment = HorizontalAlignment.Left,
            VerticalAlignment = VerticalAlignment.Bottom,
            ToolTip = helpText,
            Child = (UIElement)content
        };
        badge.SetResourceReference(Border.BackgroundProperty, "SolidBackgroundFillColorQuarternaryBrush");
        AutomationProperties.SetName(badge, name);
        AutomationProperties.SetHelpText(badge, helpText);
        return badge;
    }

    private static FrameworkElement? CreateProviderBadge(string? providerOrPath, bool isPath = false)
    {
        string logoPath = isPath ? (providerOrPath ?? string.Empty) : UploadService.GetHistoryLogoPath(providerOrPath);
        var providerName = string.IsNullOrWhiteSpace(providerOrPath)
            ? LocalizationService.Translate("Unknown provider")
            : isPath
                ? Path.GetFileNameWithoutExtension(providerOrPath)
                : providerOrPath.Trim();
        var helpText = LocalizationService.Format("Uploaded with {0}.", providerName);
        if (ServiceLogo.CreateImage(logoPath, 16) is not { } logo)
        {
            if (string.IsNullOrWhiteSpace(providerOrPath)) return null;

            string text = providerOrPath.Trim();
            if (!isPath)
            {
                text = text switch
                {
                    "Remove.bg" => "RBG",
                    "Photoroom" => "PR",
                    "Local" => "LCL",
                    _ => text.Length <= 4 ? text.ToUpperInvariant() : text[..4].ToUpperInvariant()
                };
            }

            return CreatePictureBadge(text, $"{LocalizationService.Translate("Upload provider")}: {providerName}", helpText);
        }

        return CreatePictureBadge(logo, $"{LocalizationService.Translate("Upload provider")}: {providerName}", helpText);
    }

    private static string FormatStorageSize(long bytes)
    {
        if (bytes < 1024) return $"{bytes} B";
        if (bytes < 1024 * 1024) return $"{bytes / 1024.0:F1} KB";
        if (bytes < 1024L * 1024 * 1024) return $"{bytes / (1024.0 * 1024):F1} MB";
        return $"{bytes / (1024.0 * 1024 * 1024):F2} GB";
    }

    private static string FormatTimeAgo(DateTime dt)
    {
        var span = DateTime.Now - dt;
        if (span.TotalMinutes < 1) return LocalizationService.Translate("Just now");
        if (span.TotalMinutes < 60)
            return string.Format(LocalizationService.Translate("{0}m ago"), (int)span.TotalMinutes);
        if (span.TotalHours < 24)
            return string.Format(LocalizationService.Translate("{0}h ago"), (int)span.TotalHours);
        if (span.TotalDays < 7)
            return string.Format(LocalizationService.Translate("{0}d ago"), (int)span.TotalDays);
        return dt.ToString("MMM d", LocalizationService.CurrentCulture);
    }
}

internal static class GraphicsExtensions
{
    public static void FillRoundedRectangle(this Graphics g, System.Drawing.Brush brush, RectangleF rect, float radius)
    {
        using var path = new GraphicsPath();
        float d = radius * 2f;
        path.AddArc(rect.X, rect.Y, d, d, 180, 90);
        path.AddArc(rect.Right - d, rect.Y, d, d, 270, 90);
        path.AddArc(rect.Right - d, rect.Bottom - d, d, d, 0, 90);
        path.AddArc(rect.X, rect.Bottom - d, d, d, 90, 90);
        path.CloseFigure();
        g.FillPath(brush, path);
    }
}
