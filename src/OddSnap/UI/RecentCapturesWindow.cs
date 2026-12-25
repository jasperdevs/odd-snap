using System.IO;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using OddSnap.Helpers;
using OddSnap.Services;
using OddSnap.UI.Controls;
using Button = System.Windows.Controls.Button;
using Control = System.Windows.Controls.Control;
using Image = System.Windows.Controls.Image;
using ListBox = System.Windows.Controls.ListBox;
using MenuItem = System.Windows.Controls.MenuItem;
using Orientation = System.Windows.Controls.Orientation;
using Brushes = System.Windows.Media.Brushes;
using HorizontalAlignment = System.Windows.HorizontalAlignment;
using SelectionMode = System.Windows.Controls.SelectionMode;
using FontFamily = System.Windows.Media.FontFamily;

namespace OddSnap.UI;

internal enum RecentCaptureAction { Open, Edit, Float, Copy, CopyPath, Reveal, Delete }

internal sealed class RecentCapturesWindow : Window
{
    private readonly Func<Task<IReadOnlyList<HistoryEntry>>> _loadEntries;
    private readonly ListBox _items = new() { Margin = new Thickness(8, 0, 8, 0), BorderThickness = new Thickness(0), SelectionMode = SelectionMode.Single };
    private readonly TextBlock _status = new() { FontSize = 12, VerticalAlignment = VerticalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis };
    private readonly TextBlock _empty = new() { Text = T("No recent captures"), FontSize = 14, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center, Visibility = Visibility.Collapsed };
    private const string GlyphFont = "Segoe Fluent Icons, Segoe MDL2 Assets";
    private const int ThumbnailWidth = 256;
    private int _refreshVersion;
    private bool _closed;
    public event Action<string>? CommandRequested;
    public Func<HistoryEntry, RecentCaptureAction, Task>? RunActionAsync { get; set; }

    public RecentCapturesWindow(Func<Task<IReadOnlyList<HistoryEntry>>> loadEntries)
    {
        _loadEntries = loadEntries;
        Title = T("Recent captures");
        var monitor = WindowPlacement.AreaUnderMouse();
        var area = PopupWindowHelper.PhysicalPixelsToDips(monitor, monitor.Location);
        Width = Math.Min(400, area.Width - 24);
        MinWidth = Math.Min(340, Width);
        MaxWidth = 520;
        Height = Math.Min(640, area.Height - 24);
        MinHeight = Math.Min(320, Height);
        ShowInTaskbar = false;
        ShowActivated = false;
        Topmost = true;
        WindowStartupLocation = WindowStartupLocation.Manual;
        ResizeMode = ResizeMode.CanResize;
        SetResourceReference(FontFamilyProperty, "UiFontFamily");

        var layout = new Grid();
        layout.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        layout.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        layout.RowDefinitions.Add(new RowDefinition());
        layout.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        var titleBar = new OddSnapTitleBar { Title = "Recent captures" };
        titleBar.MinimizeRequested += (_, _) => Hide();
        titleBar.CloseRequested += (_, _) => Close();
        layout.Children.Add(titleBar);
        var commands = BuildCommandBar();
        Grid.SetRow(commands, 1);
        layout.Children.Add(commands);

        _items.Background = Brushes.Transparent;
        _items.SetResourceReference(Control.ForegroundProperty, "TextFillColorPrimaryBrush");
        _items.ItemContainerStyle = CreateRowStyle();
        ScrollViewer.SetHorizontalScrollBarVisibility(_items, ScrollBarVisibility.Disabled);
        AutomationProperties.SetName(_items, T("Recent captures"));
        _items.MouseDoubleClick += async (_, e) =>
        {
            if (!IsButtonSource(e.OriginalSource) && _items.SelectedItem is ListBoxItem { Tag: HistoryEntry entry })
                await RunAction(entry, RecentCaptureAction.Edit);
        };
        _items.PreviewKeyDown += async (_, e) =>
        {
            if (IsButtonSource(e.OriginalSource) || _items.SelectedItem is not ListBoxItem { Tag: HistoryEntry entry }) return;
            var action = e.Key switch
            {
                Key.Enter => RecentCaptureAction.Edit,
                Key.Delete => RecentCaptureAction.Delete,
                Key.C when Keyboard.Modifiers == ModifierKeys.Control => RecentCaptureAction.Copy,
                _ => (RecentCaptureAction?)null
            };
            if (action is null) return;
            e.Handled = true;
            await RunAction(entry, action.Value);
        };
        FileDrag.Attach(_items, GetFileAt,
            // Otherwise the list goes on selecting what the mouse passes.
            starting: () => Mouse.Capture(null),
            missing: () => _status.Text = T("This capture is no longer on disk."));
        var body = new Grid();
        body.Children.Add(_items);
        _empty.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorSecondaryBrush");
        body.Children.Add(_empty);
        Grid.SetRow(body, 2);
        layout.Children.Add(body);

        _status.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorSecondaryBrush");
        AutomationProperties.SetLiveSetting(_status, AutomationLiveSetting.Polite);
        var footer = new Grid { Margin = new Thickness(16, 8, 12, 12) };
        footer.ColumnDefinitions.Add(new ColumnDefinition());
        footer.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        footer.Children.Add(_status);
        // Windows hyperlink-style button.
        var history = CreateButton("Open full history");
        history.Appearance = Wpf.Ui.Controls.ControlAppearance.Transparent;
        history.SetResourceReference(Control.ForegroundProperty, "AccentTextFillColorPrimaryBrush");
        history.Click += (_, _) => CommandRequested?.Invoke("history");
        Grid.SetColumn(history, 1);
        footer.Children.Add(history);
        Grid.SetRow(footer, 3);
        layout.Children.Add(footer);
        var border = new Border { Child = layout, BorderThickness = Look.Outline };
        border.SetResourceReference(Border.BackgroundProperty, "SolidBackgroundFillColorBaseBrush");
        border.SetResourceReference(Border.BorderBrushProperty, "SurfaceStrokeColorFlyoutBrush");
        Content = border;
        LocalizationService.ApplyTo(this);
        OddSnapWindowChrome.Apply(this);
        StateChanged += (_, _) => { if (WindowState == WindowState.Minimized) Hide(); };
        void Place()
        {
            var room = WindowPlacement.MoveTo(this, monitor);
            WindowPlacement.Put(this, room.Right - Width - 12, room.Top + 12);
        }
        WindowPlacement.PlaceWhileOpening(this, Place);
        // Colors come from the app-wide Windows 11 brushes, so theme changes apply on their own.
        void ApplyScale(double _)
        {
            MaxWidth = 520 * UiScale.Current;
            UiScale.ApplyToWindow(this, border, scaleWindowBounds: true);
            if (IsLoaded)
                Place();
        }
        ApplyScale(UiScale.Current);
        UiScale.Changed += ApplyScale;
        Closed += (_, _) =>
        {
            _closed = true;
            _refreshVersion++;
            UiScale.Changed -= ApplyScale;
            _items.Items.Clear();
        };
        Loaded += async (_, _) => await RefreshAsync();
        PreviewKeyDown += (_, e) => { if (e.Key == Key.Escape) { e.Handled = true; Close(); } };
    }

    private Grid BuildCommandBar()
    {
        var bar = new Grid { Margin = new Thickness(16, 8, 12, 12) };
        bar.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        bar.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        bar.ColumnDefinitions.Add(new ColumnDefinition());
        bar.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        bar.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        // Split button, like Snipping Tool's "New": accent action plus a chevron for options.
        var capture = CreateButton("New capture");
        capture.Appearance = Wpf.Ui.Controls.ControlAppearance.Primary;
        var label = new StackPanel { Orientation = Orientation.Horizontal };
        label.Children.Add(CreateGlyph("\uE710", 14));
        label.Children.Add(new TextBlock { Text = T("New capture"), Margin = new Thickness(8, 0, 0, 0), VerticalAlignment = VerticalAlignment.Center });
        capture.Content = label;
        capture.Click += (_, _) => CommandRequested?.Invoke("rect");
        bar.Children.Add(capture);
        var choose = CreateButton("Capture options");
        choose.Appearance = Wpf.Ui.Controls.ControlAppearance.Primary;
        choose.Content = CreateGlyph("\uE70D", 12);
        choose.Width = 32;
        choose.MinWidth = 32;
        choose.Padding = new Thickness(0);
        choose.Margin = new Thickness(1, 0, 0, 0);
        var menu = CreateMenu();
        AddCommand(menu, "Screenshot", "rect");
        AddCommand(menu, "Record", "_record");
        choose.ContextMenu = menu;
        choose.Click += (_, _) => { menu.PlacementTarget = choose; menu.IsOpen = true; };
        Grid.SetColumn(choose, 1);
        bar.Children.Add(choose);
        var folder = CreateIconButton("Open capture folder", "\uE838");
        folder.Click += (_, _) => CommandRequested?.Invoke("folder");
        Grid.SetColumn(folder, 3);
        bar.Children.Add(folder);
        var settings = CreateIconButton("Settings", "\uE713");
        settings.Click += (_, _) => CommandRequested?.Invoke("settings");
        Grid.SetColumn(settings, 4);
        bar.Children.Add(settings);
        return bar;
    }

    private static Wpf.Ui.Controls.Button CreateButton(string label)
    {
        var button = new Wpf.Ui.Controls.Button
        {
            Content = T(label),
            ToolTip = T(label),
            Height = 32,
            FontSize = 14,
            VerticalAlignment = VerticalAlignment.Center,
        };
        AutomationProperties.SetName(button, T(label));
        return button;
    }

    private static Wpf.Ui.Controls.Button CreateIconButton(string label, string glyph)
    {
        var button = CreateButton(label);
        button.Appearance = Wpf.Ui.Controls.ControlAppearance.Transparent;
        button.BorderThickness = new Thickness(0);
        button.Width = 32;
        button.MinWidth = 32;
        button.Padding = new Thickness(0);
        button.Content = CreateGlyph(glyph, 16);
        return button;
    }

    private static TextBlock CreateGlyph(string glyph, double size) => new()
    {
        Text = glyph,
        FontFamily = new FontFamily(GlyphFont),
        FontSize = size,
        HorizontalAlignment = HorizontalAlignment.Center,
        VerticalAlignment = VerticalAlignment.Center,
    };

    // Windows 11 list item: subtle fill on hover/selection plus the accent pill on the left.
    private static Style CreateRowStyle()
    {
        var style = new Style(typeof(ListBoxItem));
        style.Setters.Add(new Setter(Control.HorizontalContentAlignmentProperty, HorizontalAlignment.Stretch));
        style.Setters.Add(new Setter(Control.PaddingProperty, new Thickness(12, 8, 8, 8)));
        style.Setters.Add(new Setter(MarginProperty, new Thickness(0, 0, 0, 2)));
        style.Setters.Add(new Setter(FocusVisualStyleProperty, null));
        style.Setters.Add(new Setter(Control.TemplateProperty, XamlReader.Parse("""
            <ControlTemplate xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
                             xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" TargetType="ListBoxItem">
                <Grid>
                    <Border x:Name="Row" CornerRadius="4" Background="Transparent" Padding="{TemplateBinding Padding}">
                        <ContentPresenter HorizontalAlignment="Stretch" VerticalAlignment="Center"/>
                    </Border>
                    <Border x:Name="Pill" Width="3" Height="16" CornerRadius="1.5" HorizontalAlignment="Left"
                            VerticalAlignment="Center" Visibility="Collapsed"
                            Background="{DynamicResource AccentFillColorDefaultBrush}"/>
                </Grid>
                <ControlTemplate.Triggers>
                    <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="Row" Property="Background" Value="{DynamicResource SubtleFillColorSecondaryBrush}"/></Trigger>
                    <Trigger Property="IsSelected" Value="True">
                        <Setter TargetName="Row" Property="Background" Value="{DynamicResource SubtleFillColorSecondaryBrush}"/>
                        <Setter TargetName="Pill" Property="Visibility" Value="Visible"/>
                    </Trigger>
                </ControlTemplate.Triggers>
            </ControlTemplate>
            """)));
        return style;
    }

    public async Task RefreshAsync()
    {
        if (_closed) return;
        var version = ++_refreshVersion;
        try
        {
            var entries = await _loadEntries();
            if (_closed || version != _refreshVersion) return;
            _items.Items.Clear();
            _empty.Visibility = entries.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
            _status.Text = SettingsWindow.SingularIfOne(entries.Count, string.Format(T("{0} captures"), entries.Count));
            var pictures = new List<(HistoryEntry Entry, Image Image, TextBlock Placeholder)>();
            foreach (var entry in entries)
            {
                var row = new Grid { MinHeight = 52 };
                row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
                row.ColumnDefinitions.Add(new ColumnDefinition());
                row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
                // Thumbnail tile; shows a glyph until the image loads (or for videos).
                var image = new Image { Stretch = Stretch.UniformToFill };
                var placeholder = CreateGlyph(entry.Kind == HistoryKind.Video ? "\uE714" : "\uE91B", 18);
                placeholder.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorTertiaryBrush");
                var thumbGrid = new Grid();
                thumbGrid.Children.Add(placeholder);
                thumbGrid.Children.Add(image);
                var thumb = new Border { Width = 64, Height = 44, CornerRadius = new CornerRadius(4), ClipToBounds = true, Child = thumbGrid };
                thumb.SetResourceReference(Border.BackgroundProperty, "SubtleFillColorSecondaryBrush");
                row.Children.Add(thumb);
                var details = new StackPanel { Margin = new Thickness(12, 0, 8, 0), VerticalAlignment = VerticalAlignment.Center };
                var name = new TextBlock { Text = Path.GetFileName(entry.FilePath), FontSize = 14, TextTrimming = TextTrimming.CharacterEllipsis, HorizontalAlignment = HorizontalAlignment.Left };
                LocalizationService.SetIsLeftToRight(name, true);
                name.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorPrimaryBrush");
                details.Children.Add(name);
                var metadata = entry.CapturedAt.ToString("g", LocalizationService.CurrentCulture);
                var detail = new TextBlock { Text = metadata, FontSize = 12, Margin = new Thickness(0, 2, 0, 0), TextTrimming = TextTrimming.CharacterEllipsis };
                detail.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorSecondaryBrush");
                details.Children.Add(detail);
                Grid.SetColumn(details, 1);
                row.Children.Add(details);
                var actions = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
                var copy = CreateIconButton("Copy capture", "\uE8C8");
                copy.Click += async (_, _) => await RunAction(entry, RecentCaptureAction.Copy);
                actions.Children.Add(copy);
                var more = CreateIconButton("More capture actions", "\uE712");
                var menu = CreateMenu();
                AddAction(menu, "Edit", entry, RecentCaptureAction.Edit);
                if (entry.Kind is not (HistoryKind.Video or HistoryKind.Gif))
                    AddAction(menu, "Pin on top", entry, RecentCaptureAction.Float);
                AddAction(menu, "Copy", entry, RecentCaptureAction.Copy);
                AddAction(menu, "Copy file path", entry, RecentCaptureAction.CopyPath);
                AddAction(menu, "Show in folder", entry, RecentCaptureAction.Reveal);
                AddAction(menu, "Open in default app", entry, RecentCaptureAction.Open);
                if (entry.Kind is not (HistoryKind.Video or HistoryKind.Gif))
                    menu.Items.Add(OpenInAiMenu.Create(entry));
                menu.Items.Add(new Separator());
                AddAction(menu, "Delete", entry, RecentCaptureAction.Delete);
                more.ContextMenu = menu;
                more.Click += (_, _) => { menu.PlacementTarget = more; menu.IsOpen = true; };
                actions.Children.Add(more);
                Grid.SetColumn(actions, 2);
                row.Children.Add(actions);
                var item = new ListBoxItem { Content = row, Tag = entry, ContextMenu = menu, ToolTip = entry.FileName };
                AutomationProperties.SetName(item, entry.FileName);
                LocalizationService.ApplyTo(item);
                _items.Items.Add(item);
                if (entry.Kind != HistoryKind.Video)
                    pictures.Add((entry, image, placeholder));
            }
            if (_items.Items.Count > 0) _items.SelectedIndex = 0;

            // After the rows, so that a slow disk doesn't hold them up.
            foreach (var (entry, image, placeholder) in pictures)
            {
                var thumbnail = await Task.Run(() => LoadThumbnail(entry.FilePath));
                if (_closed || version != _refreshVersion) return;
                if (thumbnail is not null)
                {
                    image.Source = thumbnail;
                    placeholder.Visibility = Visibility.Collapsed;
                }
            }
        }
        catch (Exception exception)
        {
            if (!_closed && version == _refreshVersion) _status.Text = T("Could not load recent captures") + ": " + exception.Message;
        }
    }

    private static ContextMenu CreateMenu()
    {
        var menu = new ContextMenu();
        menu.SetResourceReference(ContextMenu.StyleProperty, "HistoryActionsMenuStyle");
        return menu;
    }

    private void AddCommand(ContextMenu menu, string label, string id)
    {
        var item = new MenuItem { Header = T(label) };
        item.SetResourceReference(MenuItem.StyleProperty, "HistoryActionsMenuItem");
        item.Click += (_, _) => CommandRequested?.Invoke(id);
        menu.Items.Add(item);
    }

    private void AddAction(ContextMenu menu, string label, HistoryEntry entry, RecentCaptureAction action)
    {
        var item = new MenuItem { Header = T(label) };
        item.SetResourceReference(MenuItem.StyleProperty, "HistoryActionsMenuItem");
        item.Click += async (_, _) => await RunAction(entry, action);
        menu.Items.Add(item);
    }

    private async Task RunAction(HistoryEntry entry, RecentCaptureAction action)
    {
        if (RunActionAsync is null || _closed) return;
        if (action == RecentCaptureAction.Delete && !ThemedConfirmDialog.Confirm(this, "Delete capture?", entry.FileName, "Delete", "Cancel")) return;
        try
        {
            await RunActionAsync(entry, action);
            if (!_closed && action is RecentCaptureAction.Copy or RecentCaptureAction.CopyPath) _status.Text = T("Copied");
        }
        catch (Exception exception) { if (!_closed) _status.Text = exception.Message; }
    }

    /// <summary>The capture whose row this is part of. Not for its buttons, nor for the scroll bar.</summary>
    private static string? GetFileAt(object source)
    {
        if (IsButtonSource(source))
            return null;
        var current = source as DependencyObject;
        while (current is not null and not ListBoxItem)
            current = current is Visual ? VisualTreeHelper.GetParent(current) : LogicalTreeHelper.GetParent(current);
        return current is ListBoxItem { Tag: HistoryEntry entry } ? entry.FilePath : null;
    }

    private static bool IsButtonSource(object source)
    {
        var current = source as DependencyObject;
        while (current is not null)
        {
            if (current is Button) return true;
            current = current is Visual ? VisualTreeHelper.GetParent(current) : LogicalTreeHelper.GetParent(current);
        }
        return false;
    }

    private static BitmapSource? LoadThumbnail(string path)
    {
        try
        {
            using var stream = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
            var bitmap = new BitmapImage();
            bitmap.BeginInit();
            bitmap.CacheOption = BitmapCacheOption.OnLoad;
            bitmap.DecodePixelWidth = ThumbnailWidth;
            bitmap.StreamSource = stream;
            bitmap.EndInit();
            bitmap.Freeze();
            return bitmap;
        }
        catch (Exception exception) when (exception is IOException or ArgumentException or NotSupportedException or System.Runtime.InteropServices.COMException)
        {
            if (!WebpCodec.IsWebp(path))
                return null;

            // Windows can't read WebP on every PC.
            try
            {
                using var picture = Helpers.BitmapPerf.LoadDetached(path);
                return SettingsWindow.ToThumbnail(picture, ThumbnailWidth);
            }
            catch (Exception) { return null; }
        }
    }

    private static string T(string text) => LocalizationService.Translate(text);
}
