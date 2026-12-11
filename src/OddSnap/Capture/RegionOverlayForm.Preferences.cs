using System.Drawing;
using OddSnap.Models;

namespace OddSnap.Capture;

/// <summary>Remembered annotation choices: last color/text style/font, saved colors, starred fonts.</summary>
public sealed partial class RegionOverlayForm
{
    private const int MaxSavedColors = 6;
    private const float MinTextFontSize = 10f;
    private const float MaxTextFontSize = 120f;

    private readonly List<Color> _savedColors = new();
    private readonly HashSet<string> _favoriteFonts = new(StringComparer.OrdinalIgnoreCase);

    public void ApplyAnnotationPreferences(AnnotationPreferences? prefs)
    {
        if (prefs is null)
            return;

        _savedColors.Clear();
        foreach (var argb in prefs.SavedColors.Take(MaxSavedColors))
            _savedColors.Add(Color.FromArgb(255, Color.FromArgb(argb)));

        _favoriteFonts.Clear();
        foreach (var font in prefs.FavoriteFonts)
            if (!string.IsNullOrWhiteSpace(font))
                _favoriteFonts.Add(font);
        _filteredFonts = null;

        if (prefs.ToolColorArgb is int color)
            SetToolColor(Color.FromArgb(255, Color.FromArgb(color)));
        // It used to be the color of text too.
        if ((prefs.TextColorArgb ?? prefs.ToolColorArgb) is int textColor)
            _textColor = Color.FromArgb(255, Color.FromArgb(textColor));
        if (prefs.LineWeight is float weight && LineWeights.Contains(weight))
            _lineWeight = weight;
        _fillShapes = prefs.FillShapes ?? _fillShapes;
        _handDrawn = prefs.HandDrawn ?? _handDrawn;
        if (!string.IsNullOrWhiteSpace(prefs.TextFontFamily) &&
            GetSystemFonts().Contains(prefs.TextFontFamily, StringComparer.OrdinalIgnoreCase))
            _textFontFamily = prefs.TextFontFamily;
        if (prefs.TextFontSize is float size && float.IsFinite(size))
            _textFontSize = Math.Clamp(size, MinTextFontSize, MaxTextFontSize);
        _textBold = prefs.TextBold ?? _textBold;
        _textItalic = prefs.TextItalic ?? _textItalic;
        _textStroke = prefs.TextStroke ?? _textStroke;
        _textShadow = prefs.TextShadow ?? _textShadow;
        _textBackground = prefs.TextBackground ?? _textBackground;
        if (prefs.TextStrokeWidth is float strokeWidth && float.IsFinite(strokeWidth))
            _textStrokeWidth = Math.Clamp(strokeWidth, TextStyleDefaults.MinStrokeWidth, TextStyleDefaults.MaxStrokeWidth);
        if (prefs.TextBackgroundStyle is TextBackgroundStyle backgroundStyle && Enum.IsDefined(backgroundStyle))
            _textBackgroundStyle = backgroundStyle;
    }

    public AnnotationPreferences GetAnnotationPreferences() => new()
    {
        ToolColorArgb = _toolColor.ToArgb(),
        TextColorArgb = _textColor.ToArgb(),
        LineWeight = _lineWeight,
        FillShapes = _fillShapes,
        HandDrawn = _handDrawn,
        TextFontFamily = _textFontFamily,
        TextFontSize = _textFontSize,
        TextBold = _textBold,
        TextItalic = _textItalic,
        TextStroke = _textStroke,
        TextShadow = _textShadow,
        TextBackground = _textBackground,
        TextStrokeWidth = _textStrokeWidth,
        TextBackgroundStyle = _textBackgroundStyle,
        SavedColors = _savedColors.Select(c => c.ToArgb()).ToList(),
        FavoriteFonts = _favoriteFonts.OrderBy(f => f, StringComparer.OrdinalIgnoreCase).ToList(),
    };

    private void SaveCurrentColor()
    {
        int argb = ChosenColor.ToArgb();
        _savedColors.RemoveAll(c => c.ToArgb() == argb);
        _savedColors.Insert(0, ChosenColor);
        if (_savedColors.Count > MaxSavedColors)
            _savedColors.RemoveRange(MaxSavedColors, _savedColors.Count - MaxSavedColors);
    }

    private bool IsFavoriteFont(string font) => _favoriteFonts.Contains(font);

    private void ToggleFavoriteFont(string font)
    {
        if (!_favoriteFonts.Remove(font))
            _favoriteFonts.Add(font);
        _filteredFonts = null;
    }
}
