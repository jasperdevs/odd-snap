using System.ComponentModel;
using System.Runtime.CompilerServices;
using System.Windows.Controls;
using System.Windows.Media;
using Avalonia.Platform.Storage;
using OddSnap.Toolkit;
using SkiaSharp;

namespace System.Windows.Automation
{
    public enum AutomationLiveSetting { Off, Polite, Assertive }
    public enum AutomationHeadingLevel { None, Level1, Level2, Level3, Level4, Level5, Level6, Level7, Level8, Level9 }

    /// <summary>What screen readers say.</summary>
    public static class AutomationProperties
    {
        private static DependencyProperty Property<T>(string name, T value) => DependencyProperty.RegisterAttached(name, typeof(T), typeof(AutomationProperties), new PropertyMetadata(value));
        public static readonly DependencyProperty NameProperty = Property("Name", ""), HelpTextProperty = Property("HelpText", ""), AutomationIdProperty = Property("AutomationId", ""),
            LiveSettingProperty = Property("LiveSetting", AutomationLiveSetting.Off), HeadingLevelProperty = Property("HeadingLevel", AutomationHeadingLevel.None);

        public static void SetName(DependencyObject element, string value) => element.SetValue(NameProperty, value);
        public static string GetName(DependencyObject element) => (string)element.GetValue(NameProperty)!;
        public static void SetHelpText(DependencyObject element, string value) => element.SetValue(HelpTextProperty, value);
        public static string GetHelpText(DependencyObject element) => (string)element.GetValue(HelpTextProperty)!;
        public static void SetLiveSetting(DependencyObject element, AutomationLiveSetting value) => element.SetValue(LiveSettingProperty, value);
        public static AutomationLiveSetting GetLiveSetting(DependencyObject element) => (AutomationLiveSetting)element.GetValue(LiveSettingProperty)!;
        public static void SetHeadingLevel(DependencyObject element, AutomationHeadingLevel value) => element.SetValue(HeadingLevelProperty, value);
    }
}

namespace System.Windows.Media.Imaging
{
    /// <summary>A picture of elements.</summary>
    public sealed class RenderTargetBitmap : BitmapSource
    {
        public RenderTargetBitmap(int width, int height, double dpiX, double dpiY, PixelFormat format)
        {
            (Format, DpiX, DpiY) = (format, dpiX, dpiY);
            Pixels = new SKBitmap(Describe(width, height, PixelFormats.Pbgra32));
            Pixels.Erase(SKColors.Transparent);
        }

        public void Render(Visual visual)
        {
            using var canvas = new SKCanvas(Pixels);
            canvas.Scale((float)(DpiX / 96), (float)(DpiY / 96));
            visual.RenderTo(canvas);
            canvas.Flush();
            PixelsChanged();
        }
    }
}

namespace System.ComponentModel
{
    /// <summary>Tells when a property of an element changes that has no event.</summary>
    public sealed class DependencyPropertyDescriptor
    {
        private static readonly ConditionalWeakTable<object, Dictionary<(Windows.DependencyProperty, EventHandler), Action<Windows.DependencyObject, Windows.DependencyPropertyChangedEventArgs>>> Watchers = new();
        private readonly Windows.DependencyProperty _property;
        private DependencyPropertyDescriptor(Windows.DependencyProperty property) => _property = property;
        public static DependencyPropertyDescriptor FromProperty(Windows.DependencyProperty property, Type type) => new(property);

        public void AddValueChanged(object component, EventHandler handler)
        {
            void Changed(Windows.DependencyObject source, Windows.DependencyPropertyChangedEventArgs e)
            {
                if (e.Property == _property)
                    handler(source, EventArgs.Empty);
            }

            if (!Watchers.GetOrCreateValue(component).TryAdd((_property, handler), Changed))
                return;
            ((Windows.DependencyObject)component).AnyPropertyChanged += Changed;
        }

        public void RemoveValueChanged(object component, EventHandler handler)
        {
            if (Watchers.TryGetValue(component, out var watchers) && watchers.Remove((_property, handler), out var changed))
                ((Windows.DependencyObject)component).AnyPropertyChanged -= changed;
        }
    }
}

namespace Microsoft.Win32
{
    using System.Windows;

    /// <summary>The dialogs of the system for choosing a file.</summary>
    public abstract class CommonDialog
    {
        public bool? ShowDialog() => ShowDialog(null);
        public bool? ShowDialog(Window? owner) => Run(FileDialogs.Storage(owner?.HostWindow ?? Application.ActiveWindow?.HostWindow));
        private protected abstract bool Run(IStorageProvider storage);
    }

    public abstract class CommonItemDialog : CommonDialog
    {
        public string? InitialDirectory { get; set; }
        public string? Title { get; set; }
        private protected async Task<IStorageFolder?> Start(IStorageProvider storage) => Directory.Exists(InitialDirectory) ? await storage.TryGetFolderFromPathAsync(InitialDirectory) : null;
    }

    public abstract class FileDialog : CommonItemDialog
    {
#nullable disable annotations // as in WPF
        public string FileName { get; set; } = "";
#nullable restore annotations
        public string? Filter { get; set; }
        public string? DefaultExt { get; set; }

        /// <summary>Counted from one.</summary>
        public int FilterIndex { get; set; } = 1;
        public bool AddExtension { get; set; } = true;
        public bool CheckFileExists { get; set; }
    }

    public sealed class OpenFileDialog : FileDialog
    {
        public bool Multiselect { get; set; }
        public string[] FileNames { get; private set; } = [];

        private protected override bool Run(IStorageProvider storage)
        {
            var files = Clipboards.Wait(async () => await storage.OpenFilePickerAsync(new FilePickerOpenOptions { Title = Title, AllowMultiple = Multiselect, FileTypeFilter = FileDialogs.Types(Filter), SuggestedStartLocation = await Start(storage) }));
            FileNames = files.Select(file => file.TryGetLocalPath()).OfType<string>().ToArray();
            if (FileNames.Length == 0)
                return false;
            FileName = FileNames[0];
            return true;
        }
    }

    public sealed class SaveFileDialog : FileDialog
    {
        public bool OverwritePrompt { get; set; } = true;

        private protected override bool Run(IStorageProvider storage)
        {
            var types = FileDialogs.Types(Filter);
            var file = Clipboards.Wait(async () => await storage.SaveFilePickerAsync(new FilePickerSaveOptions
            {
                Title = Title,
                SuggestedFileName = Path.GetFileName(FileName),
                DefaultExtension = AddExtension ? DefaultExt?.TrimStart('.') : null,
                FileTypeChoices = types,
                SuggestedFileType = types.ElementAtOrDefault(FilterIndex - 1),
                ShowOverwritePrompt = OverwritePrompt,
                SuggestedStartLocation = await Start(storage)
            }));
            if (file?.TryGetLocalPath() is not { } path)
                return false;
            // Not every system adds the ending of the kind that was chosen.
            if (AddExtension && Path.GetExtension(path).Length == 0 && DefaultExt is { Length: > 0 } extension)
                path += "." + extension.TrimStart('.');
            FileName = path;
            return true;
        }
    }

    public sealed class OpenFolderDialog : CommonItemDialog
    {
        public string FolderName { get; set; } = "";

        private protected override bool Run(IStorageProvider storage)
        {
            var folders = Clipboards.Wait(async () => await storage.OpenFolderPickerAsync(new FolderPickerOpenOptions { Title = Title, SuggestedStartLocation = await Start(storage) }));
            if (folders.FirstOrDefault()?.TryGetLocalPath() is not { } path)
                return false;
            FolderName = path;
            return true;
        }
    }
}
