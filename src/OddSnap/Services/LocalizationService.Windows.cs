using System.Globalization;
using System.IO;
using System.Text.Json;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Documents;
using System.Windows.Markup;

namespace OddSnap.Services;

public static partial class LocalizationService
{
    private static readonly DependencyProperty SourceTextProperty =
        DependencyProperty.RegisterAttached("SourceText", typeof(string), typeof(LocalizationService));

    private static readonly DependencyProperty SourceContentProperty =
        DependencyProperty.RegisterAttached("SourceContent", typeof(string), typeof(LocalizationService));

    private static readonly DependencyProperty SourceHeaderProperty =
        DependencyProperty.RegisterAttached("SourceHeader", typeof(string), typeof(LocalizationService));

    private static readonly DependencyProperty SourceToolTipProperty =
        DependencyProperty.RegisterAttached("SourceToolTip", typeof(string), typeof(LocalizationService));

    private static readonly DependencyProperty SourceAutomationNameProperty =
        DependencyProperty.RegisterAttached("SourceAutomationName", typeof(string), typeof(LocalizationService));

    private static readonly DependencyProperty SourceAutomationHelpTextProperty =
        DependencyProperty.RegisterAttached("SourceAutomationHelpText", typeof(string), typeof(LocalizationService));

    private static readonly DependencyProperty SkipContentLocalizationProperty =
        DependencyProperty.RegisterAttached("SkipContentLocalization", typeof(bool), typeof(LocalizationService));

    private static readonly DependencyProperty LocalizationHookedProperty =
        DependencyProperty.RegisterAttached("LocalizationHooked", typeof(bool), typeof(LocalizationService));

    private static readonly DependencyProperty LocalizationPendingProperty =
        DependencyProperty.RegisterAttached("LocalizationPending", typeof(bool), typeof(LocalizationService));

    /// <summary>
    /// Set while our own callback is writing a translated value, so the value
    /// watcher does not treat our write as a fresh assignment from app code and
    /// try to translate the translation.
    /// </summary>
    private static readonly DependencyProperty SuppressHookProperty =
        DependencyProperty.RegisterAttached("SuppressHook", typeof(bool), typeof(LocalizationService));

    /// <summary>
    /// Remembers the template and arguments behind a runtime-composed string.
    /// A formatted string ("Use {0} as the default target." + "Bulgarian") is
    /// not a translation key, so it can never be re-translated by looking at the
    /// control's text. Storing the pieces lets the string be regenerated when
    /// the language changes.
    /// </summary>
    private static readonly DependencyProperty LocalizedTextSpecProperty =
        DependencyProperty.RegisterAttached(
            "LocalizedTextSpec",
            typeof(LocalizedTextSegment[]),
            typeof(LocalizationService));

    private static readonly DependencyProperty LocalizedToolTipSpecProperty =
        DependencyProperty.RegisterAttached(
            "LocalizedToolTipSpec",
            typeof(LocalizedTextSegment[]),
            typeof(LocalizationService));

    private static readonly DependencyProperty LocalizedAutomationNameSpecProperty =
        DependencyProperty.RegisterAttached(
            "LocalizedAutomationNameSpec",
            typeof(LocalizedTextSegment[]),
            typeof(LocalizationService));

    private static readonly DependencyProperty LocalizedAutomationHelpTextSpecProperty =
        DependencyProperty.RegisterAttached(
            "LocalizedAutomationHelpTextSpec",
            typeof(LocalizedTextSegment[]),
            typeof(LocalizationService));

    /// <summary>
    /// Assigns a runtime-composed string to a <see cref="TextBlock"/> and
    /// remembers how it was built. String arguments are translated as well,
    /// because they are usually English literals such as a provider name.
    /// </summary>
    public static void SetLocalizedText(TextBlock target, params LocalizedTextSegment[] segments)
    {
        target.SetValue(LocalizedTextSpecProperty, segments);
        target.SetValue(SuppressHookProperty, true);
        try
        {
            target.Text = RenderSegments(segments);
        }
        finally
        {
            target.SetValue(SuppressHookProperty, false);
        }
    }

    /// <summary>
    /// Assigns a runtime-composed tooltip and remembers how it was built, so
    /// <see cref="ApplyTo"/> can regenerate it on a language change.
    /// </summary>
    public static void SetLocalizedToolTip(FrameworkElement target, params LocalizedTextSegment[] segments)
    {
        target.SetValue(LocalizedToolTipSpecProperty, segments);
        target.SetValue(SuppressHookProperty, true);
        try
        {
            target.ToolTip = RenderSegments(segments);
        }
        finally
        {
            target.SetValue(SuppressHookProperty, false);
        }
    }

    /// <summary>
    /// Assigns a runtime-composed accessibility name and remembers how it was
    /// built, so <see cref="ApplyTo"/> can regenerate it on a language change.
    /// </summary>
    public static void SetLocalizedAutomationName(DependencyObject target, params LocalizedTextSegment[] segments)
    {
        target.SetValue(LocalizedAutomationNameSpecProperty, segments);
        AutomationProperties.SetName(target, RenderSegments(segments));
    }

    /// <summary>
    /// Assigns a runtime-composed accessibility help text and remembers how it
    /// was built, so <see cref="ApplyTo"/> can regenerate it on a language change.
    /// </summary>
    public static void SetLocalizedAutomationHelpText(DependencyObject target, params LocalizedTextSegment[] segments)
    {
        target.SetValue(LocalizedAutomationHelpTextSpecProperty, segments);
        AutomationProperties.SetHelpText(target, RenderSegments(segments));
    }

    /// <summary>
    /// Clears a previously registered composed string, for example when the
    /// control is switched back to a plain literal.
    /// </summary>
    public static void ClearLocalizedText(TextBlock target)
        => target.ClearValue(LocalizedTextSpecProperty);

    /// <summary>
    /// Marks a control whose <b>content</b> is data (a language name, a device
    /// name, a model name) so <see cref="ApplyTo"/> leaves that text alone.
    /// Tooltips and accessibility strings on the same control are still
    /// localized, because those are prose.
    /// </summary>
    /// <summary>The English text of a control whose text may already be translated.</summary>
    public static string GetEnglishContent(ContentControl control, string shown)
        => control.GetValue(SourceContentProperty) as string ?? shown;

    public static void SetSkipContentLocalization(DependencyObject element, bool value)
        => element.SetValue(SkipContentLocalizationProperty, value);

    /// <summary>
    /// Writes the per-language font stacks into the application resources so every
    /// <c>{DynamicResource UiFontFamily}</c> / <c>{DynamicResource UiDisplayFontFamily}</c>
    /// reference re-resolves. No-ops before the application exists.
    /// </summary>
    public static void PublishUiFontResources(string? languageCode = null)
    {
        var app = System.Windows.Application.Current;
        if (app is null)
            return;

        void Apply()
        {
            app.Resources["UiFontFamily"] = new System.Windows.Media.FontFamily(UiFontStack(languageCode));
            app.Resources["UiDisplayFontFamily"] = new System.Windows.Media.FontFamily(UiDisplayFontStack(languageCode));
        }

        if (app.Dispatcher.CheckAccess())
            Apply();
        else
            app.Dispatcher.BeginInvoke((Action)Apply);
    }

    public static void ApplyTo(DependencyObject root, string? languageSetting = null)
    {
        var languageCode = ResolveLanguageCode(languageSetting ?? CurrentLanguageCode);
        CurrentLanguageCode = languageCode;

        // From here on, anything added to this tree is localized the moment it
        // loads. Windows and panels build items in code at unpredictable times,
        // and without this the same control would show English or Chinese
        // depending on whether a later ApplyTo happened to run.
        if (root is FrameworkElement element)
            element.Loaded -= OnElementLoaded;
        if (root is FrameworkElement loadedRoot)
        {
            loadedRoot.Loaded += OnElementLoaded;
            loadedRoot.Loaded -= OnRootLoaded;
            if (!loadedRoot.IsLoaded)
                loadedRoot.Loaded += OnRootLoaded;
        }

        LocalizeTree(root, languageCode);
    }

    /// <summary>
    /// Cards, text boxes and lists only create their contents once they are shown, so a window that was
    /// localized before that needs a second pass. English text is already right.
    /// </summary>
    private static void OnRootLoaded(object sender, RoutedEventArgs e)
    {
        if (sender is not FrameworkElement root)
            return;

        root.Loaded -= OnRootLoaded;
        if (!string.Equals(CurrentLanguageCode, DefaultLanguageCode, StringComparison.OrdinalIgnoreCase))
            LocalizeTree(root, CurrentLanguageCode);
    }

    private static void OnElementLoaded(object sender, RoutedEventArgs e)
    {
        if (sender is not FrameworkElement element)
            return;

        RefreshSourceFromCurrentValues(element);
        EnsureHooked(element);
        var code = CurrentLanguageCode;
        if (string.Equals(code, DefaultLanguageCode, StringComparison.OrdinalIgnoreCase))
            return;

        var language = GetLanguage(code);
        var flowDirection = language.IsRightToLeft
            ? System.Windows.FlowDirection.RightToLeft
            : System.Windows.FlowDirection.LeftToRight;

        ApplyToElement(element, code, flowDirection);
    }

    private static void LocalizeTree(DependencyObject root, string languageCode)
    {
        var language = GetLanguage(languageCode);
        var flowDirection = language.IsRightToLeft ? System.Windows.FlowDirection.RightToLeft : System.Windows.FlowDirection.LeftToRight;
        foreach (var element in Enumerate(root))
        {
            try
            {
                ApplyToElement(element, languageCode, flowDirection);
                EnsureHooked(element);
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning("localization.apply-element", ex.Message, ex);
            }
        }
    }

    /// <summary>
    /// Watches the localizable dependency properties on <paramref name="element"/>
    /// so that text assigned by app code <i>after</i> the initial pass is
    /// translated as well. Without this the UI would show English or Chinese
    /// depending on whether the assignment happened before or after the last
    /// <see cref="ApplyTo"/> call — the flicker between translated and untranslated
    /// labels. WPF keeps watched elements alive, so only loaded ones are watched and unloading stops it.
    /// Anything else, such as a menu that was never opened, would keep its whole window in memory;
    /// it is translated when it loads instead.
    /// </summary>
    private static void EnsureHooked(DependencyObject element)
    {
        if (element is not FrameworkElement frameworkElement)
            return;

        if (element.GetValue(LocalizationHookedProperty) is bool hooked && hooked)
            return;

        frameworkElement.Loaded -= OnElementLoaded;
        frameworkElement.Loaded += OnElementLoaded;
        if (!frameworkElement.IsLoaded)
            return;

        var ownerType = element.GetType();
        var any = false;
        foreach (var property in GetWatchedProperties(element))
            any |= TryHook(element, ownerType, property);

        if (any)
        {
            element.SetValue(LocalizationHookedProperty, true);
            frameworkElement.Unloaded -= OnElementUnloaded;
            frameworkElement.Unloaded += OnElementUnloaded;
        }
    }

    private static IEnumerable<DependencyProperty> GetWatchedProperties(DependencyObject element)
    {
        if (element is ContentControl) yield return ContentControl.ContentProperty;
        if (element is HeaderedContentControl) yield return HeaderedContentControl.HeaderProperty;
        if (element is HeaderedItemsControl) yield return HeaderedItemsControl.HeaderProperty;
        if (element is TextBlock) yield return TextBlock.TextProperty;
        if (element is Window) yield return Window.TitleProperty;
        yield return ToolTipService.ToolTipProperty;
        yield return AutomationProperties.NameProperty;
        yield return AutomationProperties.HelpTextProperty;
    }

    private static void OnElementUnloaded(object sender, RoutedEventArgs e)
    {
        if (sender is not FrameworkElement element)
            return;

        foreach (var property in GetWatchedProperties(element))
            System.ComponentModel.DependencyPropertyDescriptor.FromProperty(property, element.GetType())
                ?.RemoveValueChanged(element, OnWatchedValueChanged);
        element.SetValue(LocalizationHookedProperty, false);
    }

    private static bool TryHook(DependencyObject element, Type ownerType, DependencyProperty property)
    {
        try
        {
            var descriptor = System.ComponentModel.DependencyPropertyDescriptor.FromProperty(property, ownerType);
            if (descriptor is null)
                return false;

            descriptor.RemoveValueChanged(element, OnWatchedValueChanged);
            descriptor.AddValueChanged(element, OnWatchedValueChanged);
            return true;
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("localization.hook-property", ex.Message, ex);
            return false;
        }
    }

    /// <summary>
    /// Fires whenever a watched property is assigned. Re-entrant writes made by
    /// the localization pass itself are ignored via <see cref="SuppressHookProperty"/>.
    /// </summary>
    private static void OnWatchedValueChanged(object? sender, EventArgs e)
    {
        if (sender is not DependencyObject element)
            return;

        if (element.GetValue(SuppressHookProperty) is bool suppressed && suppressed)
            return;

        if (element is TextBlock textBlock)
        {
            if (element.GetValue(LocalizationPendingProperty) is true)
                return;

            element.SetValue(LocalizationPendingProperty, true);
            _ = textBlock.Dispatcher.InvokeAsync(() =>
            {
                element.SetValue(LocalizationPendingProperty, false);
                if (element.GetValue(LocalizationHookedProperty) is true)
                    LocalizeWatchedElement(element);
            }, System.Windows.Threading.DispatcherPriority.DataBind);
            return;
        }

        LocalizeWatchedElement(element);
    }

    private static void LocalizeWatchedElement(DependencyObject element)
    {
        // This is a fresh assignment from app code, so whatever it just wrote is
        // the new source text. Refresh the remembered originals first, otherwise
        // GetOrSetSource would hand back the value from the previous assignment
        // and the control would snap back to it (a Select button that toggles to
        // Done would immediately revert to Select).
        RefreshSourceFromCurrentValues(element);

        var code = CurrentLanguageCode;
        if (string.Equals(code, DefaultLanguageCode, StringComparison.OrdinalIgnoreCase))
            return;

        var language = GetLanguage(code);
        var flowDirection = language.IsRightToLeft
            ? System.Windows.FlowDirection.RightToLeft
            : System.Windows.FlowDirection.LeftToRight;

        try
        {
            ApplyToElement(element, code, flowDirection);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("localization.hook-value", ex.Message, ex);
        }
    }

    /// <summary>
    /// Re-reads the localizable properties on <paramref name="element"/> and
    /// stores their current values as the new English originals.
    /// </summary>
    private static void RefreshSourceFromCurrentValues(DependencyObject element)
    {
        if (element is Window window)
        {
            if (!string.IsNullOrWhiteSpace(window.Title))
                window.SetValue(SourceTextProperty, ToSourceKey(window.Title));
        }

        if (element is HeaderedContentControl headered && headered.Header is string header)
            headered.SetValue(SourceHeaderProperty, ToSourceKey(header));

        if (element is HeaderedItemsControl headeredItems && headeredItems.Header is string itemHeader)
            headeredItems.SetValue(SourceHeaderProperty, ToSourceKey(itemHeader));

        if (element is TextBlock text && !HasTextBinding(text))
            text.SetValue(SourceTextProperty, ToSourceKey(text.Text));

        if (element is ContentControl contentControl && contentControl.Content is string content)
            contentControl.SetValue(SourceContentProperty, ToSourceKey(content));

        if (element is FrameworkElement { ToolTip: string toolTip } toolTipElement)
            toolTipElement.SetValue(SourceToolTipProperty, ToSourceKey(toolTip));

        if (AutomationProperties.GetName(element) is { Length: > 0 } autoName)
            element.SetValue(SourceAutomationNameProperty, ToSourceKey(autoName));

        if (AutomationProperties.GetHelpText(element) is { Length: > 0 } helpText)
            element.SetValue(SourceAutomationHelpTextProperty, ToSourceKey(helpText));
    }

    private static void ApplyToElement(DependencyObject element, string languageCode, System.Windows.FlowDirection flowDirection)
    {
        // Guard the whole pass: every write below raises the value watcher, and
        // without this flag the watcher would immediately translate the value we
        // just wrote (and could loop).
        if (element.GetValue(SuppressHookProperty) is not bool suppressed || !suppressed)
        {
            element.SetValue(SuppressHookProperty, true);
            try
            {
                ApplyToElementCore(element, languageCode, flowDirection);
            }
            finally
            {
                element.SetValue(SuppressHookProperty, false);
            }
        }
        else
        {
            ApplyToElementCore(element, languageCode, flowDirection);
        }
    }

    private static void ApplyToElementCore(DependencyObject element, string languageCode, System.Windows.FlowDirection flowDirection)
    {
        // Content marked as data (a language name, a device name, a model name)
        // keeps its authored text, but the tooltip and accessibility strings on
        // the same element are prose and still need localizing.
        var skipContent = element.GetValue(SkipContentLocalizationProperty) is bool skip && skip;

        if (element is FrameworkElement frameworkElement)
        {
            // Both are passed down to children, and parents come first, so most elements already have the
            // right value. Writing it anyway made every element re-check everything below it.
            var direction = ShouldPreserveLeftToRight(frameworkElement)
                ? System.Windows.FlowDirection.LeftToRight
                : flowDirection;
            if (frameworkElement.FlowDirection != direction)
                frameworkElement.FlowDirection = direction;
            try
            {
                var language = XmlLanguage.GetLanguage(languageCode);
                if (!string.Equals(frameworkElement.Language?.IetfLanguageTag, language.IetfLanguageTag, StringComparison.OrdinalIgnoreCase))
                    frameworkElement.Language = language;
            }
            catch { }
        }

        if (element is Window window)
        {
            window.FlowDirection = flowDirection;
            if (!string.IsNullOrWhiteSpace(window.Title))
            {
                var source = GetOrSetSource(window, SourceTextProperty, window.Title);
                window.Title = TranslateField(window, "Title", languageCode, source);
            }
        }

        if (element is TextBlock textBlock)
        {
            if (IsIconTextBlock(textBlock))
            {
                textBlock.FlowDirection = System.Windows.FlowDirection.LeftToRight;
                return;
            }

            if (textBlock.GetValue(LocalizedTextSpecProperty) is LocalizedTextSegment[] spec && spec.Length > 0)
            {
                textBlock.Text = RenderSegments(spec);
            }
            else if (textBlock.Inlines.Count > 0)
            {
                foreach (var inline in textBlock.Inlines.ToArray())
                    ApplyToInline(inline, languageCode);
            }
            else if (!string.IsNullOrEmpty(textBlock.Text) && !HasTextBinding(textBlock))
            {
                var source = GetOrSetSource(textBlock, SourceTextProperty, textBlock.Text);
                textBlock.Text = TranslateField(textBlock, "Text", languageCode, source);
            }
        }

        if (element is HeaderedContentControl headered && headered.Header is string header)
        {
            var source = GetOrSetSource(headered, SourceHeaderProperty, header);
            headered.Header = TranslateField(headered, "Header", languageCode, source);
        }

        // MenuItem and other HeaderedItemsControl hosts keep their caption in
        // Header too, but they do not derive from HeaderedContentControl, so
        // they need their own branch (the Filters menu and card action menus).
        if (element is System.Windows.Controls.HeaderedItemsControl headeredItems &&
            element is not HeaderedContentControl &&
            headeredItems.Header is string itemsHeader)
        {
            var source = GetOrSetSource(headeredItems, SourceHeaderProperty, itemsHeader);
            headeredItems.Header = TranslateField(headeredItems, "Header", languageCode, source);
        }

        if (element is ContentControl contentControl && contentControl.Content is string content && !skipContent)
        {
            var source = GetOrSetSource(contentControl, SourceContentProperty, content);
            contentControl.Content = TranslateField(contentControl, "Content", languageCode, source);
        }

        if (element is FrameworkElement toolTipElement)
        {
            if (toolTipElement.GetValue(LocalizedToolTipSpecProperty) is LocalizedTextSegment[] toolTipSpec && toolTipSpec.Length > 0)
            {
                toolTipElement.ToolTip = RenderSegments(toolTipSpec);
            }
            else if (toolTipElement.ToolTip is string toolTip)
            {
                var source = GetOrSetSource(toolTipElement, SourceToolTipProperty, toolTip);
                toolTipElement.ToolTip = TranslateField(toolTipElement, "ToolTip", languageCode, source);
            }
        }

        // Accessibility strings are user-facing too (screen readers, narrator),
        // and they are frequently built in code, so they need the same
        // original-text-then-retranslate treatment as Text and ToolTip.
        if (element is DependencyObject accessible)
        {
            if (accessible.GetValue(LocalizedAutomationNameSpecProperty) is LocalizedTextSegment[] nameSpec && nameSpec.Length > 0)
            {
                AutomationProperties.SetName(accessible, RenderSegments(nameSpec));
            }
            else if (AutomationProperties.GetName(accessible) is { Length: > 0 } autoName)
            {
                var source = GetOrSetSource(accessible, SourceAutomationNameProperty, autoName);
                AutomationProperties.SetName(accessible, TranslateField(accessible, "AutomationName", languageCode, source));
            }

            if (accessible.GetValue(LocalizedAutomationHelpTextSpecProperty) is LocalizedTextSegment[] helpSpec && helpSpec.Length > 0)
            {
                AutomationProperties.SetHelpText(accessible, RenderSegments(helpSpec));
            }
            else if (AutomationProperties.GetHelpText(accessible) is { Length: > 0 } helpText)
            {
                var source = GetOrSetSource(accessible, SourceAutomationHelpTextProperty, helpText);
                AutomationProperties.SetHelpText(accessible, TranslateField(accessible, "AutomationHelpText", languageCode, source));
            }
        }
    }

    /// <summary>
    /// Translates one field of one element and records the element type and
    /// field name when no translation exists, so an in-app English label inside
    /// a translated UI can be traced back to the control that produced it.
    /// </summary>
    private static string TranslateField(DependencyObject element, string field, string languageCode, string source)
    {
        var result = Translate(languageCode, source);
        if (ReferenceEquals(result, source) && !string.IsNullOrWhiteSpace(source))
            NoteMiss($"<{element.GetType().Name}>.{field}", languageCode, source);
        return result;
    }

    private static string GetOrSetSource(DependencyObject element, DependencyProperty property, string currentValue)
    {
        if (element.GetValue(property) is string existing)
            return existing;

        // The value on the control may already be a translation, because a
        // text assignment elsewhere could have localized it first. Store the
        // English key instead, otherwise switching back to English would keep
        // showing the translated text.
        var source = ToSourceKey(currentValue);
        element.SetValue(property, source);
        return source;
    }

    private static bool ShouldPreserveLeftToRight(FrameworkElement element) =>
        element is TextBlock textBlock && IsIconTextBlock(textBlock);

    private static bool IsIconTextBlock(TextBlock textBlock)
    {
        if (IsIconFont(textBlock.FontFamily))
            return true;

        return IsPrivateUseGlyph(textBlock.Text);
    }

    /// <summary>
    /// True when the text is supplied by a binding. Writing to such a property
    /// would overwrite the binding, so the value has to be localized at its
    /// source instead (for example <c>OddSnapTitleBar</c> translates its own
    /// Title and the binding then shows the translated value).
    /// </summary>
    private static bool HasTextBinding(TextBlock textBlock) =>
        System.Windows.Data.BindingOperations.GetBindingExpression(
            textBlock, TextBlock.TextProperty) is not null;

    private static bool IsIconFont(System.Windows.Media.FontFamily? fontFamily)
    {
        var family = fontFamily?.ToString();
        return !string.IsNullOrWhiteSpace(family) &&
               (family.Contains("Segoe Fluent Icons", StringComparison.OrdinalIgnoreCase) ||
                family.Contains("Segoe MDL2 Assets", StringComparison.OrdinalIgnoreCase));
    }

    private static void ApplyToInline(Inline inline, string languageCode)
    {
        if (inline is Run run)
        {
            if (string.IsNullOrEmpty(run.Text))
                return;

            var source = GetOrSetSource(run, SourceTextProperty, run.Text);
            run.Text = Translate(languageCode, source);
            return;
        }

        if (inline is Span span)
        {
            foreach (var child in span.Inlines.ToArray())
                ApplyToInline(child, languageCode);
        }
    }

    private static IEnumerable<DependencyObject> Enumerate(DependencyObject root)
    {
        var seen = new HashSet<DependencyObject>();
        var stack = new Stack<DependencyObject>();
        stack.Push(root);

        while (stack.Count > 0)
        {
            var current = stack.Pop();
            if (!seen.Add(current))
                continue;

            yield return current;

            DependencyObject[] logicalChildren;
            try
            {
                logicalChildren = LogicalTreeHelper.GetChildren(current)
                    .OfType<DependencyObject>()
                    .ToArray();
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning("localization.enumerate-logical", ex.Message, ex);
                logicalChildren = [];
            }

            foreach (var child in logicalChildren)
                stack.Push(child);

            // A ContextMenu is not part of the logical or visual tree of its
            // owner — it lives in its own popup tree — so its items would never
            // be visited. Push it explicitly so menu captions get localized.
            if (current is FrameworkElement { ContextMenu: { } contextMenu })
                stack.Push(contextMenu);

            int visualChildren;
            try { visualChildren = System.Windows.Media.VisualTreeHelper.GetChildrenCount(current); }
            catch { visualChildren = 0; }

            for (int i = visualChildren - 1; i >= 0; i--)
            {
                try { stack.Push(System.Windows.Media.VisualTreeHelper.GetChild(current, i)); }
                catch { }
            }
        }
    }
}
