using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using OddSnap.Models;
using OddSnap.Services;
using TextBlock = System.Windows.Controls.TextBlock;

namespace OddSnap.UI;

/// <summary>
/// The captions of a recording under each other. An hour of speech has over a thousand, and a box for each takes
/// seconds to make, so there are only boxes for those that can be seen. The others have a guessed height until then.
/// </summary>
internal sealed class CaptionList : System.Windows.Controls.Panel
{
    /// <summary>How far above and below what can be seen there are rows already.</summary>
    private const double Spare = 150;

    private readonly List<Caption> _captions;
    private double[] _heights = [];
    private double[] _tops = [0]; // of every row, and where the last one ends
    private double _width;
    private double? _scrollingTo;
    private int _current = -1;

    /// <summary>What the list scrolls in.</summary>
    public ScrollViewer View { get; }

    /// <summary>The user corrected a text.</summary>
    public event Action? Edited;

    /// <summary>The user went to this caption.</summary>
    public event Action<int>? Entered;

    public CaptionList(List<Caption> captions)
    {
        _captions = captions;
        View = new ScrollViewer { VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Content = this, Padding = new Thickness(0, 0, 12, 0), Margin = new Thickness(0, 0, -12, 0) };
        View.ScrollChanged += (_, e) =>
        {
            if (e.OriginalSource != View)
                return; // a text box scrolls too
            _scrollingTo = null;
            BuildVisible();
        };
    }

    private static string T(string text) => LocalizationService.Translate(text);

    /// <summary>There are other captions now.</summary>
    public void Reload()
    {
        Children.Clear();
        _current = -1;
        _scrollingTo = null;
        _heights = new double[_captions.Count];
        GuessHeights();
        InvalidateMeasure();
        BuildVisible();
    }

    private sealed class Row : StackPanel
    {
        public readonly TextBlock Time = new() { FontSize = 12, Margin = new Thickness(2, 0, 0, 4) };
        public readonly Wpf.Ui.Controls.TextBox Box = new() { TextWrapping = TextWrapping.Wrap, TextAlignment = TextAlignment.Left, AcceptsReturn = false, ClearButtonEnabled = false, MaxLength = 300 };
        public int Index;

        /// <summary>The user was in it. It keeps its caret and what can be undone, so it is never given to another caption.</summary>
        public bool IsUsed;
    }

    private Row CreateRow()
    {
        var row = new Row { Margin = new Thickness(0, 8, 0, 0) };
        row.Time.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorSecondaryBrush");
        row.Children.Add(row.Time);
        row.Children.Add(row.Box);
        row.Box.GotKeyboardFocus += (_, _) =>
        {
            row.IsUsed = true;
            _current = row.Index;
            BuildVisible();
            Entered?.Invoke(row.Index);
        };
        row.Box.TextChanged += (_, _) =>
        {
            if (_captions[row.Index].Text == row.Box.Text)
                return; // it was given to another caption
            row.IsUsed = true;
            _captions[row.Index] = _captions[row.Index] with { Text = row.Box.Text };
            Edited?.Invoke();
        };
        row.Box.PreviewKeyDown += (_, e) =>
        {
            if (e.Key is not (Key.Enter or Key.Return))
                return;
            row.Box.MoveFocus(new TraversalRequest(FocusNavigationDirection.Next));
            e.Handled = true;
        };
        return row;
    }

    private void Fill(Row row, int index)
    {
        row.Index = index;
        var time = TimelineBar.Format(_captions[index].From);
        row.Time.Text = time;
        row.Box.IsUndoEnabled = false; // forgets the text of another caption
        row.Box.Text = _captions[index].Text;
        row.Box.IsUndoEnabled = true;
        AutomationProperties.SetName(row.Box, string.Format(T("Caption at {0}"), time));
        MeasureAgain(row);
        row.Measure(new System.Windows.Size(_width, double.PositiveInfinity));
        _heights[index] = row.DesiredSize.Height;
        InvalidateMeasure(); // it has another place now, also when it is as high as before
    }

    /// <summary>
    /// Makes the rows that can be seen, from the one at the top on. That one stays where it is on the screen
    /// when rows above it turn out to have another height than was guessed.
    /// </summary>
    private void BuildVisible()
    {
        int count = _captions.Count;
        if (count == 0 || _width <= 0)
            return;

        double offset = _scrollingTo ?? View.VerticalOffset, end = offset + (View.ViewportHeight > 0 ? View.ViewportHeight : 600);
        bool atEnd = offset > 0 && end >= _tops[count] - 1;
        int fixedRow = atEnd ? count - 1 : RowAt(offset);
        double before = atEnd ? _tops[count] : _tops[fixedRow];
        ReuseRows(RowAt(offset - Spare), RowAt(end + Spare));

        int first = fixedRow, last = fixedRow;
        Build(fixedRow);
        double top = atEnd ? before - _heights[fixedRow] : before, bottom = top + _heights[fixedRow];
        while (last < count - 1 && bottom < end + Spare)
        {
            Build(++last);
            bottom += _heights[last];
        }
        while (first > 0 && top > offset - Spare)
        {
            Build(--first);
            top -= _heights[first];
        }

        // Where the Tab key can go: into the list from both sides, and on from where the user is.
        Build(0);
        Build(count - 1);
        if (_current > 0)
            Build(_current - 1);
        if (_current >= 0 && _current < count - 1)
            Build(_current + 1);

        PlaceRows();
        double moved = (atEnd ? _tops[count] : _tops[fixedRow]) - before;
        if (Math.Abs(moved) < 0.01)
            return;
        _scrollingTo = offset + moved;
        View.ScrollToVerticalOffset(offset + moved);
    }

    /// <summary>
    /// Gives the rows that went out of sight to the captions from first to last. They stay in order, for the Tab key
    /// and screen readers, and moving one costs more than a new one. So those in the wrong place are removed.
    /// </summary>
    private void ReuseRows(int first, int last)
    {
        int next = first, inSight = Children.Cast<Row>().Count(IsInSight);
        bool all = inSight * 4 < (last - first + 1) * 3; // far enough that giving all of them away is less work
        for (int i = 0; i < Children.Count; i++)
        {
            var row = (Row)Children[i];
            if (IsNeeded(row))
            {
                next = Math.Max(next, row.Index + 1);
                continue;
            }

            int after = i + 1;
            while (after < Children.Count && !IsNeeded((Row)Children[after]))
                after++;
            if (next <= last && (after == Children.Count || next < ((Row)Children[after]).Index))
                Fill(row, next++);
            else
                Children.RemoveAt(i--);
        }

        bool IsInSight(Row row) => row.Index >= first && row.Index <= last;
        bool IsNeeded(Row row) => row.IsUsed || !all && IsInSight(row) || row.Index == 0 || row.Index == _captions.Count - 1 || _current >= 0 && Math.Abs(row.Index - _current) == 1;
    }

    private void Build(int index)
    {
        int place = 0;
        while (place < Children.Count && ((Row)Children[place]).Index < index)
            place++;
        if (place < Children.Count && ((Row)Children[place]).Index == index)
            return;
        var row = CreateRow();
        Children.Insert(place, row);
        Fill(row, index);
    }

    /// <summary>Only the text itself knows that it changed. What it is in would keep its old height until the next layout.</summary>
    private static void MeasureAgain(DependencyObject part)
    {
        (part as UIElement)?.InvalidateMeasure();
        for (int i = 0; i < VisualTreeHelper.GetChildrenCount(part); i++)
            MeasureAgain(VisualTreeHelper.GetChild(part, i));
    }

    private int RowAt(double offset)
    {
        int found = Array.BinarySearch(_tops, offset);
        return Math.Clamp(found >= 0 ? found : ~found - 1, 0, _captions.Count - 1);
    }

    private void GuessHeights()
    {
        // In whole pixels like the real ones, or the rows would be a pixel off.
        double letters = Math.Max(1, (_width - 24) / 7), pixels = VisualTreeHelper.GetDpi(this).PixelsPerDip;
        for (int i = 0; i < _heights.Length; i++)
            _heights[i] = Math.Round((64 + 19 * Math.Max(0, Math.Ceiling(_captions[i].Text.Length / letters) - 1)) * pixels) / pixels;
        PlaceRows();
    }

    private void PlaceRows()
    {
        if (_tops.Length != _heights.Length + 1)
            _tops = new double[_heights.Length + 1];
        for (int i = 0; i < _heights.Length; i++)
            _tops[i + 1] = _tops[i] + _heights[i];
    }

    protected override System.Windows.Size MeasureOverride(System.Windows.Size availableSize)
    {
        if (_width != availableSize.Width)
        {
            _width = availableSize.Width;
            GuessHeights();
        }

        double widest = 0;
        foreach (Row row in Children)
        {
            row.Measure(new System.Windows.Size(_width, double.PositiveInfinity));
            _heights[row.Index] = row.DesiredSize.Height;
            widest = Math.Max(widest, row.DesiredSize.Width);
        }

        PlaceRows();
        return new System.Windows.Size(widest, _tops[^1]);
    }

    protected override System.Windows.Size ArrangeOverride(System.Windows.Size finalSize)
    {
        foreach (Row row in Children)
            row.Arrange(new Rect(0, _tops[row.Index], Math.Max(finalSize.Width, row.DesiredSize.Width), row.DesiredSize.Height));
        return finalSize;
    }
}
