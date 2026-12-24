using System.Windows;
using OddSnap.Toolkit;

namespace OddSnap.UI.Controls;

/// <summary>On a Mac with Liquid Glass, the buttons on a preview are the round glass ones of Apple.</summary>
public partial class ButtonBorder : ISystemControlOwner
{
    internal override SystemControl? ForSystem => IconId is null ? null : SystemControl.Of(this, ControlKind.GlassButton, new Rect(RenderSize)) with { Icon = IconId, Value = IsOn ? 1 : 0 };

    void ISystemControlOwner.Used(double value) => Press();
}
