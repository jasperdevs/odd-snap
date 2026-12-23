using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Threading;
using OddSnap.Services;

namespace OddSnap.UI;

/// <summary>
/// The cards of every list in History. One takes a millisecond or two to make and up to a third of a megabyte with its
/// picture, and thousands can be scrolled past. So only those near the view are there. An empty space of the same size
/// keeps the place of each of the others, below their dates.
/// </summary>
public partial class SettingsWindow
{
    private const double HistoryViewsAhead = 1;
    private const double HistoryViewsKept = 2;
    private const int HistoryCardsStepMs = 14;
    // Only until a card has been there: then its space is as high as it was.
    private const double EstimatedPictureCardHeight = 152;
    private const double EstimatedTextCardHeight = 92;
    private const double EstimatedColorCardHeight = 60;
    private const double EstimatedCodeCardHeight = 80;

    private bool _historyCardsQueued;
    private readonly Dictionary<ScrollViewer, string> _shownHistoryFilters = [];

    /// <summary>As light as WPF allows, because there can be thousands, and all of them are measured when the window is resized.</summary>
    private sealed class HistoryCardSpace(object item, System.Windows.Size size) : UIElement
    {
        public object Item { get; } = item;

        /// <summary>With the room around the card.</summary>
        public System.Windows.Size Size { get; private set; } = size;

        public void Resize(double cardWidth)
        {
            double width = cardWidth + HistoryCardHorizontalGap;
            if (Math.Abs(width - Size.Width) <= 0.5)
                return;

            Size = new System.Windows.Size(width, Size.Height + GetHistoryCardImageHeight(cardWidth) - GetHistoryCardImageHeight(Size.Width - HistoryCardHorizontalGap));
            InvalidateMeasure();
        }

        protected override System.Windows.Size MeasureCore(System.Windows.Size availableSize) => Size;
    }

    private static HistoryCardSpace TextCardSpace(object entry, double height) => new(entry, new System.Windows.Size(0, height + 4));

    /// <summary>
    /// After something was deleted, a list stays where it was, which takes as many items as there were down to there.
    /// Another search or filter starts at the top.
    /// </summary>
    private int CountToShow(ScrollViewer view, int shown, int total, string filter)
    {
        bool isSame = _shownHistoryFilters.TryGetValue(view, out var last) && last == filter;
        _shownHistoryFilters[view] = filter;
        if (!isSame)
            view.ScrollToVerticalOffset(0);
        double part = isSame && view.ExtentHeight > 0
            ? Math.Min(1, (view.VerticalOffset + 3 * view.ViewportHeight) / view.ExtentHeight)
            : 0;
        return Math.Min(total, Math.Max(HistoryInitialPageSize, (int)Math.Ceiling(shown * part)));
    }

    private string UploadFilterText() => $"{GetHistoryUploadStateFilter()} {GetHistoryUploadProviderFilter()}";

    private sealed record HistoryCardList(ScrollViewer View, StackPanel Stack, Func<object, Border> Create, Action<object> Release);

    private HistoryCardList? CurrentHistoryCardList() => HistoryCategoryCombo.SelectedIndex switch
    {
        0 when !_useVirtualizedImageHistory =>
            new(ImagesPanel, HistoryStack, item => CreateHistoryCard((HistoryItemVM)item), item => ReleaseHistoryCard((HistoryItemVM)item)),
        1 => new(TextPanel, OcrStack, item => GetOrCreateOcrHistoryCard((OcrHistoryEntry)item), item => _ocrHistoryCardCache.Remove((OcrHistoryEntry)item)),
        2 => new(GifsPanel, GifStack, item => CreateMediaCard((HistoryItemVM)item), item => ReleaseHistoryCard((HistoryItemVM)item)),
        3 => new(ColorsPanel, ColorStack, item => GetOrCreateColorHistoryCard((ColorHistoryEntry)item), item => _colorHistoryCardCache.Remove((ColorHistoryEntry)item)),
        4 => new(StickersPanel, StickerStack, item => CreateHistoryCard((HistoryItemVM)item), item => ReleaseHistoryCard((HistoryItemVM)item)),
        5 => new(CodesPanel, CodeStack, item => GetOrCreateCodeHistoryCard((CodeHistoryEntry)item), item =>
        {
            _codeHistoryCardCache.Remove((CodeHistoryEntry)item);
            _codePreviewCache.Remove((CodeHistoryEntry)item);
        }),
        _ => null
    };

    /// <summary>What a card is for, or null for the lines and dates between them.</summary>
    private static object? HistoryItemOf(UIElement element) => element switch
    {
        HistoryCardSpace space => space.Item,
        Border { Tag: HistoryItemVM vm } => vm,
        Border { Child: not null, DataContext: OcrHistoryEntry or ColorHistoryEntry or CodeHistoryEntry } card => card.DataContext,
        _ => null
    };

    private void QueueHistoryCardsNearView(DispatcherPriority priority = DispatcherPriority.Render)
    {
        if (_historyCardsQueued)
            return;

        _historyCardsQueued = TryPostToSettingsDispatcher(() =>
        {
            _historyCardsQueued = false;
            UpdateHistoryCardsNearView();
        }, priority, "settings.history-cards-post");
    }

    /// <summary>Makes the missing cards near the view, those in it first, and takes away those far from it.</summary>
    private void UpdateHistoryCardsNearView()
    {
        if (_isClosed || CurrentHistoryCardList() is not { } list || !list.Stack.IsDescendantOf(list.View))
            return;

        list.View.UpdateLayout();
        double view = list.View.ViewportHeight;
        if (view <= 0 || !list.View.IsVisible)
            return;

        double viewTop = -list.Stack.TranslatePoint(default, list.View).Y;
        // The keyboard goes on from the card that has it, also when it was scrolled out of the view.
        double? focus = Keyboard.FocusedElement is Visual focused && focused.IsDescendantOf(list.Stack)
            ? focused.TransformToAncestor(list.Stack).Transform(default).Y
            : null;
        double DistanceFromView(double top, double height) => Math.Max(0, Math.Max(viewTop - (top + height), top - (viewTop + view)));
        bool IsNear(double top, double height, double views) =>
            DistanceFromView(top, height) <= view * views ||
            focus is { } y && top + height >= y - view * views && top <= y + view * views;

        var missing = new List<(double Distance, double Top, HistoryCardSpace Space)>();
        var unneeded = new List<Border>();
        FrameworkElement? anchor = null;
        void Scan(System.Windows.Controls.Panel panel, double panelTop)
        {
            foreach (UIElement child in panel.Children)
            {
                double top = panelTop + VisualTreeHelper.GetOffset(child).Y;
                if (child is WrapPanel wrap)
                {
                    Scan(wrap, top);
                    continue;
                }

                if (child is HistoryCardSpace space)
                {
                    if (IsNear(top, space.Size.Height, HistoryViewsAhead))
                        missing.Add((DistanceFromView(top, space.Size.Height), top, space));
                    continue;
                }

                if (child is not Border { ActualHeight: > 0 } card || HistoryItemOf(card) is null)
                    continue;

                if (anchor is null && top + card.ActualHeight > viewTop && top < viewTop + view)
                    anchor = card;
                if (!IsNear(top, card.ActualHeight, HistoryViewsKept) && !card.IsMouseCaptureWithin)
                    unneeded.Add(card);
            }
        }
        Scan(list.Stack, 0);
        if (missing.Count == 0 && unneeded.Count == 0)
            return;

        foreach (var card in unneeded)
        {
            var item = HistoryItemOf(card)!;
            Replace(card, new HistoryCardSpace(item, card.DesiredSize));
            list.Release(item);
        }

        // Not all at once, or scrolling fast would stutter. The rest follows when nothing else is waiting.
        var time = System.Diagnostics.Stopwatch.StartNew();
        bool isTranslated = LocalizationService.CurrentLanguageCode != LocalizationService.DefaultLanguageCode;
        double? anchorTop = anchor?.TranslatePoint(default, list.View).Y;
        bool madeAbove = false;
        missing.Sort((a, b) => a.Distance.CompareTo(b.Distance));
        foreach (var (_, top, space) in missing)
        {
            var card = list.Create(space.Item);
            if (space.Item is HistoryItemVM)
                card.Width = space.Size.Width - HistoryCardHorizontalGap;
            Replace(space, card);
            if (isTranslated)
                LocalizationService.ApplyTo(card, _settingsService.Settings.InterfaceLanguage);
            madeAbove |= top < viewTop;
            if (time.ElapsedMilliseconds >= HistoryCardsStepMs)
                break;
        }

        list.View.UpdateLayout();
        // A card can be higher than the space it had. What is being looked at stays where it is.
        if (madeAbove && anchorTop is { } before && anchor!.TranslatePoint(default, list.View).Y - before is var moved && Math.Abs(moved) > 0.5)
            list.View.ScrollToVerticalOffset(list.View.VerticalOffset + moved);
        if (missing.Count > 0)
            QueueHistoryCardsNearView(DispatcherPriority.Background);
    }

    private static void Replace(UIElement old, UIElement replacement)
    {
        var children = ((System.Windows.Controls.Panel)VisualTreeHelper.GetParent(old)).Children;
        int index = children.IndexOf(old);
        children.RemoveAt(index);
        children.Insert(index, replacement);
    }
}
