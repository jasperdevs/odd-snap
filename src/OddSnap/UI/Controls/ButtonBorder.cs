using System.Windows;
using System.Windows.Automation.Peers;
using System.Windows.Automation.Provider;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Threading;

namespace OddSnap.UI.Controls;

/// <summary>
/// A <see cref="Border"/> that acts as a button. A plain Border has no automation peer, so its name is
/// never announced and assistive technology cannot press it. This one reports itself as a button and
/// turns an automation press into the same event a mouse click raises.
/// </summary>
public sealed partial class ButtonBorder : Border
{
    /// <summary>The icon in it, for a system that draws such buttons itself.</summary>
    public string? IconId { get; set; }

    /// <summary>What it does is switched on.</summary>
    public bool IsOn { get; set; }

    protected override AutomationPeer OnCreateAutomationPeer() => new Peer(this);

    private void Press()
    {
        if (!IsEnabled)
            return;

        RaiseEvent(new MouseButtonEventArgs(Mouse.PrimaryDevice, Environment.TickCount, MouseButton.Left)
        {
            RoutedEvent = MouseLeftButtonDownEvent,
            Source = this
        });
    }

    private sealed class Peer(ButtonBorder owner) : FrameworkElementAutomationPeer(owner), IInvokeProvider
    {
        protected override AutomationControlType GetAutomationControlTypeCore() => AutomationControlType.Button;
        protected override string GetClassNameCore() => "Button";
        protected override bool IsControlElementCore() => true;
        protected override bool IsContentElementCore() => true;

        public override object? GetPattern(PatternInterface patternInterface)
            => patternInterface == PatternInterface.Invoke ? this : base.GetPattern(patternInterface);

        public void Invoke() => owner.Dispatcher.BeginInvoke(owner.Press, DispatcherPriority.Input);
    }
}
