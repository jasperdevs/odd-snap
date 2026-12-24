using System.Windows;
using System.Windows.Media;
using Wpf.Ui.Controls;

namespace OddSnap.Services;

public static partial class LocalizationService
{
    /// <summary>The texts are written for Windows.</summary>
    private const bool HasSystemWords = false;

    /// <summary>
    /// WPF writes numbers with the digits of the language, but only some of them, and "0.10.24" with signs that the font
    /// doesn't have. The capture tools and the other systems have the digits of English in every language.
    /// </summary>
    static partial void UseEnglishDigits(FrameworkElement element)
    {
        if (NumberSubstitution.GetSubstitution(element) != NumberSubstitutionMethod.European)
            NumberSubstitution.SetSubstitution(element, NumberSubstitutionMethod.European);
    }

    static partial void FindSystemArrow(string icon, ref bool leadsOn) =>
        leadsOn |= icon.Length == 1 && (SymbolRegular)icon[0] is SymbolRegular.ChevronRight12 or SymbolRegular.ChevronRight16
            or SymbolRegular.ChevronRight20 or SymbolRegular.ChevronRight24;
}
