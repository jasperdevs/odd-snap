using System.Windows.Controls;

namespace OddSnap.UI;

public partial class SettingsWindow
{
    /// <param name="isTitle">True for a row's title; its description line uses the secondary text color.</param>
    private void SetLoadingTextShimmer(TextBlock textBlock, bool active, bool isTitle = false)
    {
        if (active)
            LoadingTextShimmer.Start(textBlock, Theme.TextPrimary);
        else
            LoadingTextShimmer.Stop(textBlock, Theme.Brush(isTitle ? Theme.TextPrimary : Theme.TextSecondary), 1);
    }
}
