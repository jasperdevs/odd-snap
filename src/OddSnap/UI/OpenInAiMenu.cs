using System.Windows.Automation;
using System.Windows.Controls;
using OddSnap.Services;

namespace OddSnap.UI;

/// <summary>The "Open in" entry of a capture's menu. Works without any setup.</summary>
internal static class OpenInAiMenu
{
    private static readonly AiChatProvider[] Providers =
        [AiChatProvider.ChatGpt, AiChatProvider.Claude, AiChatProvider.Gemini, AiChatProvider.GoogleLens];

    public static MenuItem Create(HistoryEntry entry)
    {
        var menu = new MenuItem { Header = LocalizationService.Translate("Open in") };
        menu.SetResourceReference(System.Windows.FrameworkElement.StyleProperty, "HistoryActionsMenuItem");
        foreach (var provider in Providers)
        {
            var help = LocalizationService.Translate(provider == AiChatProvider.GoogleLens
                ? "Uploads the image to a public host, because Google Lens needs a link."
                : "Opens the site and copies the image, ready to paste.");
            var item = new MenuItem { Header = UploadService.GetAiChatProviderName(provider), ToolTip = help, Icon = ServiceLogo.CreateImage(GetLogoFile(provider), 16) };
            item.SetResourceReference(System.Windows.FrameworkElement.StyleProperty, "HistoryActionsMenuItem");
            AutomationProperties.SetHelpText(item, help);
            item.Click += (_, e) =>
            {
                e.Handled = true;
                (Application.Current as App)?.OpenInAiTool(entry, provider);
            };
            menu.Items.Add(item);
        }

        return menu;
    }

    /// <summary>The file with a tool's logo.</summary>
    public static string? GetLogoFile(AiChatProvider provider) => provider switch
    {
        AiChatProvider.ChatGpt => "chatgpt_sq.png",
        AiChatProvider.Claude => "claude_sq.png",
        AiChatProvider.Gemini => "gemini_sq.png",
        AiChatProvider.GoogleLens => "googlelens_sq.png",
        _ => null,
    };

}
