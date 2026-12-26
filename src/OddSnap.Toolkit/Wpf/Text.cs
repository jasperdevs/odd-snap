using System.Collections.ObjectModel;
using System.Text;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Markup;
using System.Windows.Media;

namespace System.Windows
{
    /// <summary>What is in a window without being an element of its own: pieces of text.</summary>
    public abstract class FrameworkContentElement : DependencyObject
    {
        public DependencyObject? Parent { get; internal set; }
    }
}

namespace System.Windows.Documents
{
    /// <summary>A piece of the text of a <see cref="TextBlock"/>.</summary>
    public abstract class TextElement : FrameworkContentElement
    {
        private static DependencyProperty Property<T>(string name, T value, FrameworkPropertyMetadataOptions options = FrameworkPropertyMetadataOptions.AffectsMeasure) =>
            DependencyProperty.RegisterAttached(name, typeof(T), typeof(TextElement), new FrameworkPropertyMetadata(value, options | FrameworkPropertyMetadataOptions.Inherits));

        public static readonly DependencyProperty ForegroundProperty = Property<Brush?>("Foreground", Brushes.Black, FrameworkPropertyMetadataOptions.AffectsRender),
            FontFamilyProperty = Property("FontFamily", new FontFamily("Segoe UI")), FontSizeProperty = Property("FontSize", 12.0),
            FontWeightProperty = Property("FontWeight", FontWeights.Normal), FontStyleProperty = Property("FontStyle", FontStyles.Normal);
        public static readonly DependencyProperty TagProperty = FrameworkElement.TagProperty, ToolTipProperty = FrameworkElement.ToolTipProperty;

        public static void SetForeground(DependencyObject element, Brush? value) => element.SetValue(ForegroundProperty, value);
        public Brush? Foreground { get => (Brush?)GetValue(ForegroundProperty); set => SetValue(ForegroundProperty, value); }
        public FontFamily FontFamily { get => (FontFamily)GetValue(FontFamilyProperty)!; set => SetValue(FontFamilyProperty, value); }
        public double FontSize { get => (double)GetValue(FontSizeProperty)!; set => SetValue(FontSizeProperty, value); }
        public FontWeight FontWeight { get => (FontWeight)GetValue(FontWeightProperty)!; set => SetValue(FontWeightProperty, value); }
        public object? Tag { get => GetValue(TagProperty); set => SetValue(TagProperty, value); }
        public object? ToolTip { get => GetValue(ToolTipProperty); set => SetValue(ToolTipProperty, value); }
        private AppliedSetters? _applied;

        public Style? Style
        {
            get;
            set
            {
                _applied?.Remove();
                field = value;
                _applied = value is null ? null : AppliedSetters.Of(this, value, ValueLayer.Style, ValueLayer.StyleTrigger);
            }
        }

        public string Name { get; set; } = "";

        internal override DependencyObject? InheritanceParent => Parent;
        internal TextBlock? Host => Parent as TextBlock ?? (Parent as TextElement)?.Host;
        public void SetResourceReference(DependencyProperty property, object key) => SetValue(property, new ResourceReference(key));

        internal void Joined(DependencyObject? parent)
        {
            var before = Parent;
            Parent = parent;
            InheritFrom(before, parent);
        }

        protected override void OnPropertyChanged(DependencyPropertyChangedEventArgs e)
        {
            base.OnPropertyChanged(e);
            Host?.TextChanged();
        }
    }

    public abstract class Inline : TextElement
    {
        internal abstract void AddTo(List<TextRun> runs, bool underlined, object? source);
        private protected TextRun Make(string text, bool underlined, object? source) => new(text, FontFamily, FontSize, FontWeight, (FontStyle)GetValue(FontStyleProperty)!, Foreground, underlined, source);
    }

    [ContentProperty(nameof(Text))]
    public class Run : Inline
    {
        public static readonly DependencyProperty TextProperty = DependencyProperty.Register("Text", typeof(string), typeof(Run), new PropertyMetadata(""));
        public Run() { }
        public Run(string text) => Text = text;
#nullable disable annotations // as in WPF
        public string Text { get => (string)GetValue(TextProperty)!; set => SetValue(TextProperty, value ?? ""); }
#nullable restore annotations
        internal override void AddTo(List<TextRun> runs, bool underlined, object? source) => runs.Add(Make(Text, underlined, source));
    }

    public sealed class LineBreak : Inline
    {
        internal override void AddTo(List<TextRun> runs, bool underlined, object? source) => runs.Add(Make("\n", underlined, source));
    }

    public class TextElementCollection<T> : Collection<T> where T : TextElement
    {
        private readonly DependencyObject _owner;
        private readonly Action _changed;
        internal TextElementCollection(DependencyObject owner, Action changed) => (_owner, _changed) = (owner, changed);

        protected override void InsertItem(int index, T item)
        {
            base.InsertItem(index, item);
            item.Joined(_owner);
            _changed();
        }

        protected override void SetItem(int index, T item)
        {
            this[index].Joined(null);
            base.SetItem(index, item);
            item.Joined(_owner);
            _changed();
        }

        protected override void RemoveItem(int index)
        {
            this[index].Joined(null);
            base.RemoveItem(index);
            _changed();
        }

        protected override void ClearItems()
        {
            foreach (var item in this)
                item.Joined(null);
            base.ClearItems();
            _changed();
        }
    }

    public sealed class InlineCollection : TextElementCollection<Inline>
    {
        internal InlineCollection(DependencyObject owner, Action changed) : base(owner, changed) { }
        public void Add(string text) => Add(new Run(text));
    }

    [ContentProperty(nameof(Inlines))]
    public class Span : Inline
    {
        public Span() => Inlines = new InlineCollection(this, () => Host?.TextChanged());
        public Span(Inline inline) : this() => Inlines.Add(inline);
        public InlineCollection Inlines { get; }
        internal override IEnumerable<DependencyObject> InheritanceChildren => Inlines;

        internal override void AddTo(List<TextRun> runs, bool underlined, object? source)
        {
            foreach (var inline in Inlines)
                inline.AddTo(runs, underlined, source);
        }
    }

    public sealed class Hyperlink : Span
    {
        public static readonly DependencyProperty IsMouseOverProperty = UIElement.IsMouseOverProperty.AddOwner(typeof(Hyperlink));
        public Hyperlink() => SetLayer(ForegroundProperty, ValueLayer.SystemStyle, new ResourceReference("HyperlinkForeground"));
        public Hyperlink(Inline inline) : this() => Inlines.Add(inline);
        public Uri? NavigateUri { get; set; }
        public event RoutedEventHandler? Click;
        public event Navigation.RequestNavigateEventHandler? RequestNavigate;

        internal override void AddTo(List<TextRun> runs, bool underlined, object? source) => base.AddTo(runs, true, this);

        internal void Press()
        {
            Click?.Invoke(this, new RoutedEventArgs { Source = this });
            if (NavigateUri is not null)
                RequestNavigate?.Invoke(this, new Navigation.RequestNavigateEventArgs(NavigateUri));
        }
    }

    public sealed class TextPointer(TextBlock host, bool atEnd)
    {
        internal TextBlock Host { get; } = host;
        internal bool AtEnd { get; } = atEnd;
    }

    public sealed class TextRange(TextPointer start, TextPointer end)
    {
        public string Text => start.Host == end.Host ? start.Host.AllText : "";
    }
}

namespace System.Windows.Navigation
{
    public delegate void RequestNavigateEventHandler(object sender, RequestNavigateEventArgs e);

    public sealed class RequestNavigateEventArgs(Uri uri) : RoutedEventArgs
    {
        public Uri Uri { get; } = uri;
    }
}

namespace System.Windows.Controls
{
    using System.Windows.Documents;

    [ContentProperty(nameof(Inlines))]
    public class TextBlock : FrameworkElement
    {
        private const FrameworkPropertyMetadataOptions Measures = FrameworkPropertyMetadataOptions.AffectsMeasure;

        private static DependencyProperty Property<T>(string name, T value, FrameworkPropertyMetadataOptions options = Measures, PropertyChangedCallback? changed = null) =>
            DependencyProperty.Register(name, typeof(T), typeof(TextBlock), new FrameworkPropertyMetadata(value, options, changed));

        public static readonly DependencyProperty ForegroundProperty = TextElement.ForegroundProperty.AddOwner(typeof(TextBlock)), FontFamilyProperty = TextElement.FontFamilyProperty.AddOwner(typeof(TextBlock)),
            FontSizeProperty = TextElement.FontSizeProperty.AddOwner(typeof(TextBlock)), FontWeightProperty = TextElement.FontWeightProperty.AddOwner(typeof(TextBlock)), FontStyleProperty = TextElement.FontStyleProperty.AddOwner(typeof(TextBlock)),
            TextProperty = Property("Text", "", 0, (d, e) => ((TextBlock)d).TextWasSet((string?)e.NewValue ?? "")), BackgroundProperty = Property<Brush?>("Background", null, FrameworkPropertyMetadataOptions.AffectsRender),
            TextWrappingProperty = Property("TextWrapping", TextWrapping.NoWrap, FrameworkPropertyMetadataOptions.Inherits | Measures), TextTrimmingProperty = Property("TextTrimming", TextTrimming.None), TextAlignmentProperty = Property("TextAlignment", TextAlignment.Left, FrameworkPropertyMetadataOptions.AffectsRender),
            LineHeightProperty = Property("LineHeight", double.NaN), LineStackingStrategyProperty = Property("LineStackingStrategy", LineStackingStrategy.MaxHeight), PaddingProperty = Property("Padding", default(Thickness));

        private bool _settingText;
        private string? _plain;
        private TextLayout? _layout;
        private (double Width, double Height) _layoutFor;

        public TextBlock() => Inlines = new InlineCollection(this, InlinesChanged);
        public TextBlock(Inline inline) : this() => Inlines.Add(inline);

        public InlineCollection Inlines { get; }
#nullable disable annotations // as in WPF
        public string Text { get => _plain ?? (Inlines.Count == 0 ? "" : AllText); set => SetValue(TextProperty, value ?? ""); }
#nullable restore annotations
        public Brush? Foreground { get => (Brush?)GetValue(ForegroundProperty); set => SetValue(ForegroundProperty, value); }
        public Brush? Background { get => (Brush?)GetValue(BackgroundProperty); set => SetValue(BackgroundProperty, value); }
        public FontFamily FontFamily { get => (FontFamily)GetValue(FontFamilyProperty)!; set => SetValue(FontFamilyProperty, value); }
        public double FontSize { get => (double)GetValue(FontSizeProperty)!; set => SetValue(FontSizeProperty, value); }
        public FontWeight FontWeight { get => (FontWeight)GetValue(FontWeightProperty)!; set => SetValue(FontWeightProperty, value); }
        public FontStyle FontStyle { get => (FontStyle)GetValue(FontStyleProperty)!; set => SetValue(FontStyleProperty, value); }
        public TextWrapping TextWrapping { get => (TextWrapping)GetValue(TextWrappingProperty)!; set => SetValue(TextWrappingProperty, value); }
        public TextTrimming TextTrimming { get => (TextTrimming)GetValue(TextTrimmingProperty)!; set => SetValue(TextTrimmingProperty, value); }
        public TextAlignment TextAlignment { get => (TextAlignment)GetValue(TextAlignmentProperty)!; set => SetValue(TextAlignmentProperty, value); }
        public double LineHeight { get => (double)GetValue(LineHeightProperty)!; set => SetValue(LineHeightProperty, value); }
        public LineStackingStrategy LineStackingStrategy { get => (LineStackingStrategy)GetValue(LineStackingStrategyProperty)!; set => SetValue(LineStackingStrategyProperty, value); }
        public Thickness Padding { get => (Thickness)GetValue(PaddingProperty)!; set => SetValue(PaddingProperty, value); }
        public TextPointer ContentStart => new(this, false);
        public TextPointer ContentEnd => new(this, true);

        internal override IEnumerable<DependencyObject> InheritanceChildren => Inlines.Concat(base.InheritanceChildren);

        internal string AllText
        {
            get
            {
                var text = new StringBuilder();
                foreach (var run in Runs())
                    text.Append(run.Text);
                return text.ToString();
            }
        }

        private void TextWasSet(string text)
        {
            if (!_settingText)
            {
                // Most text is one piece. It doesn't need an element for it.
                _settingText = true;
                Inlines.Clear();
                _settingText = false;
                _plain = text;
            }

            TextChanged();
        }

        private void InlinesChanged()
        {
            if (_settingText)
                return;
            _plain = null;
            _settingText = true;
            SetValue(TextProperty, AllText);
            _settingText = false;
            TextChanged();
        }

        internal void TextChanged()
        {
            _layout = null;
            InvalidateMeasure();
            InvalidateVisual();
        }

        private List<TextRun> Runs()
        {
            var runs = new List<TextRun>();
            if (_plain is not null)
                runs.Add(new TextRun(_plain, FontFamily, FontSize, FontWeight, FontStyle, Foreground));
            foreach (var inline in Inlines)
                inline.AddTo(runs, false, null);
            if (runs.Count == 0)
                runs.Add(new TextRun("", FontFamily, FontSize, FontWeight, FontStyle, Foreground));
            return runs;
        }

        private TextLayout LayoutFor(double width, double height)
        {
            if (_layout is null || _layoutFor != (width, height))
                (_layout, _layoutFor) = (new TextLayout(Runs(), width, TextWrapping, TextTrimming, lineHeight: double.IsNaN(LineHeight) ? null : LineHeight, maxHeight: height, rightToLeft: IsRightToLeft), (width, height));
            return _layout;
        }

        protected override Size MeasureOverride(Size availableSize)
        {
            _layout = null;
            var padding = Padding;
            double sides = padding.Left + padding.Right, ends = padding.Top + padding.Bottom;
            // Lines that don't fit are only left out when the text may end with dots.
            var layout = LayoutFor(Math.Max(0, availableSize.Width - sides), TextTrimming == TextTrimming.None ? double.PositiveInfinity : Math.Max(0, availableSize.Height - ends));
            return new Size(Math.Min(layout.Width + sides, availableSize.Width), Math.Min(layout.Height + ends, availableSize.Height));
        }

        private (TextLayout Layout, Point At, double Width) Shown
        {
            get
            {
                var padding = Padding;
                double width = Math.Max(0, RenderSize.Width - padding.Left - padding.Right), height = TextTrimming == TextTrimming.None ? double.PositiveInfinity : Math.Max(0, RenderSize.Height - padding.Top - padding.Bottom);
                // What was measured fits, also when rounding made the element a hair narrower.
                var layout = _layout is not null && _layout.Width <= width + 0.5 && _layout.Height <= height + 0.5 && _layoutFor.Width <= width + 0.5 ? _layout : LayoutFor(width, height);
                return (layout, new Point(IsRightToLeft ? padding.Right : padding.Left, padding.Top), width);
            }
        }

        private TextAlignment Alignment => OnScreen(TextAlignment);

        protected override void OnRender(DrawingContext drawingContext)
        {
            if (Background is not null)
                drawingContext.DrawRectangle(Background, null, new Rect(RenderSize));
            var (layout, at, width) = Shown;
            PushReadable(drawingContext);
            layout.Draw(drawingContext, at, width, Alignment);
            drawingContext.Pop();
        }

        private protected override bool HitTestCore(Point point) => new Rect(RenderSize).Contains(point);

        private Hyperlink? LinkAt(MouseEventArgs e)
        {
            var (layout, at, width) = Shown;
            var point = Readable(e.GetPosition(this));
            return layout.RunAt(new Point(point.X - at.X, point.Y - at.Y), width, Alignment)?.Source as Hyperlink;
        }

        private Hyperlink? _pressed, _over;

        protected override void OnMouseMove(MouseEventArgs e) => PointAt(Inlines.Count > 0 ? LinkAt(e) : null);
        protected override void OnMouseLeave(MouseEventArgs e) => PointAt(null);

        private void PointAt(Hyperlink? link)
        {
            if (link == _over)
                return;
            _over?.SetValue(Hyperlink.IsMouseOverProperty, false);
            _over = link;
            link?.SetValue(Hyperlink.IsMouseOverProperty, true);
            if (link is not null)
                Cursor = Cursors.Hand;
            else
                ClearValue(CursorProperty);
        }

        protected override void OnMouseLeftButtonDown(MouseButtonEventArgs e)
        {
            _pressed = Inlines.Count > 0 ? LinkAt(e) : null;
            e.Handled |= _pressed is not null;
        }

        protected override void OnMouseLeftButtonUp(MouseButtonEventArgs e)
        {
            var pressed = _pressed;
            _pressed = null;
            if (pressed is null || LinkAt(e) != pressed)
                return;
            e.Handled = true;
            pressed.Press();
        }

        protected override void OnPropertyChanged(DependencyPropertyChangedEventArgs e)
        {
            base.OnPropertyChanged(e);
            if (e.Property == ForegroundProperty)
                _layout = null;
        }
    }
}
