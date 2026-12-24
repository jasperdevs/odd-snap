using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;
using OddSnap.Toolkit;

namespace System.Windows.Controls.Primitives
{
    public abstract class ButtonBase : ContentControl
    {
        static ButtonBase()
        {
            HorizontalContentAlignmentProperty.OverrideMetadata(typeof(ButtonBase), new PropertyMetadata(HorizontalAlignment.Center));
            VerticalContentAlignmentProperty.OverrideMetadata(typeof(ButtonBase), new PropertyMetadata(VerticalAlignment.Center));
        }

        public static readonly RoutedEvent ClickEvent = EventManager.RegisterRoutedEvent("Click", RoutingStrategy.Bubble, typeof(ButtonBase));
        public static readonly DependencyProperty IsPressedProperty = DependencyProperty.Register("IsPressed", typeof(bool), typeof(ButtonBase)),
            CommandProperty = DependencyProperty.Register("Command", typeof(ICommand), typeof(ButtonBase)), CommandParameterProperty = DependencyProperty.Register("CommandParameter", typeof(object), typeof(ButtonBase));

        public event RoutedEventHandler Click { add => AddHandler(ClickEvent, value); remove => RemoveHandler(ClickEvent, value); }
        public bool IsPressed { get => (bool)GetValue(IsPressedProperty)!; private protected set => SetValue(IsPressedProperty, value); }
        public ICommand? Command { get => (ICommand?)GetValue(CommandProperty); set => SetValue(CommandProperty, value); }
        public object? CommandParameter { get => GetValue(CommandParameterProperty); set => SetValue(CommandParameterProperty, value); }

        protected virtual void OnClick()
        {
            RaiseEvent(new RoutedEventArgs(ClickEvent));
            if (Command is RoutedCommand routed)
                routed.Execute(CommandParameter, this);
            else if (Command?.CanExecute(CommandParameter) == true)
                Command.Execute(CommandParameter);
        }

        internal void Press()
        {
            if (IsEnabled)
                OnClick();
        }

        protected override void OnMouseLeftButtonDown(MouseButtonEventArgs e)
        {
            e.Handled = true;
            // On a Mac, buttons leave the keyboard where it is.
            if (!SystemLook.IsMac)
                Focus();
            CaptureMouse();
            IsPressed = true;
        }

        protected override void OnMouseMove(MouseEventArgs e)
        {
            if (IsMouseCaptured)
                IsPressed = new Rect(RenderSize).Contains(e.GetPosition(this));
        }

        protected override void OnMouseLeftButtonUp(MouseButtonEventArgs e)
        {
            if (!IsMouseCaptured)
                return;
            e.Handled = true;
            bool pressed = IsPressed;
            ReleaseMouseCapture();
            if (pressed)
                OnClick();
        }

        protected override void OnLostMouseCapture(MouseEventArgs e) => IsPressed = false;

        protected override void OnKeyDown(KeyEventArgs e)
        {
            if (e.Key == Key.Space)
            {
                IsPressed = true;
                e.Handled = true;
            }
            else if (e.Key == Key.Enter && this is not ToggleButton)
            {
                e.Handled = true;
                OnClick();
            }
        }

        protected override void OnKeyUp(KeyEventArgs e)
        {
            if (e.Key != Key.Space || !IsPressed)
                return;
            IsPressed = false;
            e.Handled = true;
            OnClick();
        }

        protected override void OnLostKeyboardFocus(KeyboardFocusChangedEventArgs e)
        {
            if (!IsMouseCaptured)
                IsPressed = false;
        }
    }

    public class ToggleButton : ButtonBase, ISystemControlOwner
    {
        void ISystemControlOwner.Used(double value) => Press();

        public static readonly RoutedEvent CheckedEvent = EventManager.RegisterRoutedEvent("Checked", RoutingStrategy.Bubble, typeof(ToggleButton)), UncheckedEvent = EventManager.RegisterRoutedEvent("Unchecked", RoutingStrategy.Bubble, typeof(ToggleButton));
        public static readonly DependencyProperty IsCheckedProperty = DependencyProperty.Register("IsChecked", typeof(bool?), typeof(ToggleButton),
            new FrameworkPropertyMetadata((bool?)false, FrameworkPropertyMetadataOptions.BindsTwoWayByDefault, (d, e) => ((ToggleButton)d).OnIsCheckedChanged((bool?)e.NewValue)));

        public event RoutedEventHandler Checked { add => AddHandler(CheckedEvent, value); remove => RemoveHandler(CheckedEvent, value); }
        public event RoutedEventHandler Unchecked { add => AddHandler(UncheckedEvent, value); remove => RemoveHandler(UncheckedEvent, value); }
        public bool? IsChecked { get => (bool?)GetValue(IsCheckedProperty); set => SetValue(IsCheckedProperty, value); }

        private protected virtual void OnIsCheckedChanged(bool? value)
        {
            if (value is { } isOn)
                RaiseEvent(new RoutedEventArgs(isOn ? CheckedEvent : UncheckedEvent));
        }

        protected virtual void OnToggle() => IsChecked = IsChecked != true;

        protected override void OnClick()
        {
            OnToggle();
            base.OnClick();
        }
    }
}

namespace System.Windows.Controls
{
    using System.Windows.Controls.Primitives;

    public class Button : ButtonBase, ISystemControlOwner
    {
        void ISystemControlOwner.Used(double value) => Press();

        internal override SystemControl? ForSystemAs(Rect area) => !HasUsualColor || PlainContent.Of(Content) is not var (icon, text) || (icon + text).Length == 0 ? null
            : SystemControl.Of(this, ControlKind.Button, area) with { Icon = icon, Text = text, Look = MeaningForSystem };

        private protected virtual ControlLook MeaningForSystem => IsDefault ? ControlLook.Main : ControlLook.Normal;

        public static readonly DependencyProperty IsDefaultProperty = DependencyProperty.Register("IsDefault", typeof(bool), typeof(Button)), IsCancelProperty = DependencyProperty.Register("IsCancel", typeof(bool), typeof(Button));

        /// <summary>Enter presses it, from anywhere in the window.</summary>
        public bool IsDefault { get => (bool)GetValue(IsDefaultProperty)!; set => SetValue(IsDefaultProperty, value); }

        /// <summary>Escape presses it.</summary>
        public bool IsCancel { get => (bool)GetValue(IsCancelProperty)!; set => SetValue(IsCancelProperty, value); }

        protected override void OnClick()
        {
            var window = IsCancel ? Window.GetWindow(this) : null;
            base.OnClick();
            window?.CancelDialog();
        }
    }

    public class CheckBox : ToggleButton
    {
        internal override SystemControl? ForSystemAs(Rect area) => SystemControl.Of(this, ControlKind.CheckBox, area) with { Value = IsChecked == true ? 1 : 0 };

        static CheckBox()
        {
            HorizontalContentAlignmentProperty.OverrideMetadata(typeof(CheckBox), new PropertyMetadata(HorizontalAlignment.Left));
            VerticalContentAlignmentProperty.OverrideMetadata(typeof(CheckBox), new PropertyMetadata(VerticalAlignment.Center));
        }
    }

    public class RadioButton : ToggleButton
    {
        internal override SystemControl? ForSystemAs(Rect area) => SystemControl.Of(this, ControlKind.RadioButton, area) with { Value = IsChecked == true ? 1 : 0 };

        static RadioButton()
        {
            HorizontalContentAlignmentProperty.OverrideMetadata(typeof(RadioButton), new PropertyMetadata(HorizontalAlignment.Left));
            VerticalContentAlignmentProperty.OverrideMetadata(typeof(RadioButton), new PropertyMetadata(VerticalAlignment.Center));
        }

        private static readonly List<WeakReference<RadioButton>> Named = [];
        public static readonly DependencyProperty GroupNameProperty = DependencyProperty.Register("GroupName", typeof(string), typeof(RadioButton), new PropertyMetadata("", (d, _) => ((RadioButton)d).Register()));
        public string GroupName { get => (string)GetValue(GroupNameProperty)!; set => SetValue(GroupNameProperty, value); }

        private bool _isRegistered;

        private void Register()
        {
            if (_isRegistered)
                return;
            _isRegistered = true;
            Named.RemoveAll(entry => !entry.TryGetTarget(out _));
            Named.Add(new WeakReference<RadioButton>(this));
        }

        private static DependencyObject Top(FrameworkElement element)
        {
            DependencyObject top = element;
            while ((top as FrameworkElement)?.RouteParent is { } parent)
                top = parent;
            return top;
        }

        private IEnumerable<RadioButton> Others()
        {
            if (GroupName.Length == 0)
                return (Parent as FrameworkElement)?.LogicalChildren.OfType<RadioButton>().Where(other => other.GroupName.Length == 0) ?? [];
            var top = Top(this);
            return Named.Select(entry => entry.TryGetTarget(out var button) ? button : null).OfType<RadioButton>().Where(other => other.GroupName == GroupName && Top(other) == top);
        }

        private protected override void OnIsCheckedChanged(bool? value)
        {
            if (value == true)
                foreach (var other in Others().Where(other => other != this && other.IsChecked == true).ToArray())
                    other.IsChecked = false;
            base.OnIsCheckedChanged(value);
        }

        protected override void OnToggle() => IsChecked = true;

        protected override void OnKeyDown(KeyEventArgs e)
        {
            // The arrow keys choose, like everywhere.
            int step = AsRead(e.Key) switch { Key.Down or Key.Right => 1, Key.Up or Key.Left => -1, _ => 0 };
            if (step == 0)
            {
                base.OnKeyDown(e);
                return;
            }

            var all = Others().Append(this).Distinct().Where(button => button is { IsVisible: true, IsEnabled: true })
                .OrderBy(button => button.TranslatePoint(default, this) is var at ? at.Y * 10_000 + at.X : 0).ToList();
            var next = all[(all.IndexOf(this) + step + all.Count) % all.Count];
            next.Focus();
            next.Press();
            e.Handled = true;
        }
    }
}

namespace Wpf.Ui.Controls
{
    using System.Windows;
    using System.Windows.Controls;
    using System.Windows.Controls.Primitives;
    using System.Windows.Documents;

    public enum ControlAppearance { Primary, Secondary, Info, Dark, Light, Danger, Success, Caution, Transparent }
    public enum WindowBackdropType { None, Auto, Mica, Acrylic, Tabbed }

    public class Button : System.Windows.Controls.Button
    {
        private static DependencyProperty Property<T>(string name, T value, FrameworkPropertyMetadataOptions options = 0) => DependencyProperty.Register(name, typeof(T), typeof(Button), new FrameworkPropertyMetadata(value, options));
        public static readonly DependencyProperty AppearanceProperty = Property("Appearance", ControlAppearance.Secondary), IconProperty = DependencyProperty.Register("Icon", typeof(object), typeof(Button), new FrameworkPropertyMetadata(null, FrameworkPropertyMetadataOptions.AffectsMeasure, (d, e) =>
            {
                ((Button)d).RemoveLogicalChild(e.OldValue);
                ((Button)d).AddLogicalChild(e.NewValue);
            })),
            MouseOverBackgroundProperty = Property<Brush?>("MouseOverBackground", null), PressedBackgroundProperty = Property<Brush?>("PressedBackground", null), PressedForegroundProperty = Property<Brush?>("PressedForeground", null);

        private protected override ControlLook MeaningForSystem => Appearance switch
        {
            ControlAppearance.Primary => ControlLook.Main,
            ControlAppearance.Danger => ControlLook.Danger,
            _ => base.MeaningForSystem
        };

        internal override SystemControl? ForSystemAs(System.Windows.Rect area)
        {
            if (Appearance == ControlAppearance.Transparent || !HasUsualColor || PlainContent.Of(Icon) is not { } icon || PlainContent.Of(Content) is not { } content)
                return null;
            var (picture, text) = (icon.Icon ?? content.Icon, content.Text);
            return picture is null && text.Length == 0 ? null : SystemControl.Of(this, ControlKind.Button, area) with { Icon = picture, Text = text, Look = MeaningForSystem };
        }

        public ControlAppearance Appearance { get => (ControlAppearance)GetValue(AppearanceProperty)!; set => SetValue(AppearanceProperty, value); }
        public object? Icon { get => GetValue(IconProperty); set => SetValue(IconProperty, value); }
        public Brush? MouseOverBackground { get => (Brush?)GetValue(MouseOverBackgroundProperty); set => SetValue(MouseOverBackgroundProperty, value); }
        public Brush? PressedBackground { get => (Brush?)GetValue(PressedBackgroundProperty); set => SetValue(PressedBackgroundProperty, value); }
        public Brush? PressedForeground { get => (Brush?)GetValue(PressedForegroundProperty); set => SetValue(PressedForegroundProperty, value); }
    }

    /// <summary>A whole row that can be clicked.</summary>
    public class CardAction : ButtonBase
    {
        public static readonly DependencyProperty IconProperty = DependencyProperty.Register("Icon", typeof(object), typeof(CardAction)), IsChevronVisibleProperty = DependencyProperty.Register("IsChevronVisible", typeof(bool), typeof(CardAction), new PropertyMetadata(true));
        public object? Icon { get => GetValue(IconProperty); set => SetValue(IconProperty, value); }
        public bool IsChevronVisible { get => (bool)GetValue(IsChevronVisibleProperty)!; set => SetValue(IsChevronVisibleProperty, value); }
    }

    /// <summary>Where these are in the icon font of the toolkit: see Fonts/build-icons.py.</summary>
    public enum SymbolRegular
    {
        Empty,
        ArrowMinimize20 = 0xF501, ArrowRedo20, ArrowUndo20, ClosedCaption20, Delete20, Eraser20, PaintBrush20, Pause20, Play16, Play20, Search16, SplitVertical20, TopSpeed20, ZoomFit20
    }

    /// <summary>One of the icons above, as text.</summary>
    public sealed class SymbolIcon : TextBlock
    {
        public static readonly DependencyProperty SymbolProperty = DependencyProperty.Register("Symbol", typeof(SymbolRegular), typeof(SymbolIcon), new PropertyMetadata(default(SymbolRegular), (d, _) => ((SymbolIcon)d).Show()));

        public SymbolIcon()
        {
            FontFamily = new FontFamily("Segoe Fluent Icons");
            VerticalAlignment = VerticalAlignment.Center;
            HorizontalAlignment = HorizontalAlignment.Center;
        }

        public SymbolIcon(SymbolRegular symbol, double fontSize = 14, bool filled = false) : this() => (Symbol, FontSize) = (symbol, fontSize);
        public SymbolRegular Symbol { get => (SymbolRegular)GetValue(SymbolProperty)!; set => SetValue(SymbolProperty, value); }
        private void Show() => Text = Symbol == SymbolRegular.Empty ? "" : ((char)Symbol).ToString();
    }

    /// <summary>A switch, drawn with the sizes and colors of the system.</summary>
    public class ToggleSwitch : ToggleButton
    {
        private static readonly DependencyProperty PositionProperty = DependencyProperty.Register("Position", typeof(double), typeof(ToggleSwitch), new FrameworkPropertyMetadata(0.0, FrameworkPropertyMetadataOptions.AffectsRender));
        public static readonly DependencyProperty OnContentProperty = DependencyProperty.Register("OnContent", typeof(object), typeof(ToggleSwitch)), OffContentProperty = DependencyProperty.Register("OffContent", typeof(object), typeof(ToggleSwitch));

        static ToggleSwitch() => TemplateProperty.OverrideMetadata(typeof(ToggleSwitch), new PropertyMetadata((object?)null));

        public object? OnContent { get => GetValue(OnContentProperty); set => SetValue(OnContentProperty, value); }
        public object? OffContent { get => GetValue(OffContentProperty); set => SetValue(OffContentProperty, value); }
        public string LabelPosition { get; set; } = "Right";
        internal override SystemControl? ForSystem => SystemControl.Of(this, ControlKind.Switch, new Rect(RenderSize)) with { Value = IsChecked == true ? 1 : 0 };
        internal override double FocusRadius => RenderSize.Height / 2;

        private double Number(string key, double other) => TryFindResource(key) is double value ? value : other;
        private Brush? Paint(string key) => TryFindResource(key) as Brush;

        protected override System.Windows.Size MeasureOverride(System.Windows.Size availableSize) => new(Number("ToggleSwitchWidth", 40), Number("ToggleSwitchHeight", 20));

        private protected override void OnIsCheckedChanged(bool? value)
        {
            double to = value == true ? 1 : 0;
            if (IsLoaded && System.Windows.SystemParameters.ClientAreaAnimation)
                BeginAnimation(PositionProperty, new DoubleAnimation(to, new Duration(TimeSpan.FromMilliseconds(160))) { EasingFunction = new CubicEase() });
            else
            {
                BeginAnimation(PositionProperty, null);
                SetValue(PositionProperty, to);
            }

            base.OnIsCheckedChanged(value);
        }

        protected override void OnRender(DrawingContext drawingContext)
        {
            double width = Math.Min(RenderSize.Width, Number("ToggleSwitchWidth", 40)), height = Math.Min(RenderSize.Height, Number("ToggleSwitchHeight", 20)), margin = Number("ToggleSwitchThumbMargin", 2), at = (double)GetValue(PositionProperty)!, size = height - margin * 2, wide = Math.Max(size, Number("ToggleSwitchThumbWidth", 0));
            if (size <= 0 || width < wide)
                return;
            // Never stretched: it stays its size in the middle of the row.
            double left = RenderSize.Width - width, top = (RenderSize.Height - height) / 2;
            var track = new Rect(left, top, width, height);
            drawingContext.PushOpacity(IsEnabled ? 1 : 0.5);
            drawingContext.DrawRoundedRectangle(Paint(IsMouseOver ? "ToggleSwitchOffHoverBrush" : "ToggleSwitchOffBrush"), null, track, height / 2, height / 2);
            if (at > 0)
            {
                drawingContext.PushOpacity(at);
                drawingContext.DrawRoundedRectangle(Paint("AccentFillColorDefaultBrush"), null, track, height / 2, height / 2);
                drawingContext.Pop();
            }

            if (IsPressed)
                drawingContext.DrawRoundedRectangle(Paint("ToggleSwitchPressedBrush"), null, track, height / 2, height / 2);
            var thumb = new Rect(left + margin + at * (width - wide - margin * 2), top + margin, wide, size);
            // A soft shadow below the knob, as both systems have it.
            var shadow = new SolidColorBrush(Color.FromArgb(28, 0, 0, 0));
            for (int i = 3; i > 0; i--)
                drawingContext.DrawRoundedRectangle(shadow, null, new Rect(thumb.X - i * 0.5, thumb.Y + 0.7 - i * 0.5, wide + i, size + i), (size + i) / 2, (size + i) / 2);
            drawingContext.DrawRoundedRectangle(Paint("ToggleSwitchThumbBrush") ?? Brushes.White, null, thumb, size / 2, size / 2);
            drawingContext.Pop();
        }

        private protected override bool HitTestCore(Point point) => new Rect(RenderSize).Contains(point);

        protected override void OnPropertyChanged(DependencyPropertyChangedEventArgs e)
        {
            base.OnPropertyChanged(e);
            if (e.Property == IsMouseOverProperty || e.Property == IsPressedProperty || e.Property == IsEnabledNowProperty)
                InvalidateVisual();
        }
    }
}

namespace Wpf.Ui.Appearance
{
    public enum ApplicationTheme { Unknown, Dark, Light, HighContrast }
}
