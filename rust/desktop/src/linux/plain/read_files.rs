//! What the files of the desktops say about how things look.

/// COSMIC writes `Some(24)`, or `None`.
pub fn cosmic_cursor_size(text: &str) -> Option<u32> {
    text.trim().strip_prefix("Some(")?.strip_suffix(')')?.parse().ok().filter(|size| (1..=512).contains(size))
}

/// The theme that `index.theme` of the cursor theme "default" takes.
pub fn cursor_theme(text: &str) -> Option<&str> {
    let line = text.lines().find_map(|line| line.trim().strip_prefix("Inherits="))?;
    line.split(',').next().map(str::trim).filter(|name| !name.is_empty())
}

/// `'Adwaita Sans 11'`: the name, then the size.
pub fn gnome_font(value: &str) -> Option<&str> {
    let value = value.trim().trim_matches('\'');
    let name = value.rsplit_once(' ').filter(|(_, size)| size.parse::<f32>().is_ok()).map_or(value, |(name, _)| name);
    Some(name.trim()).filter(|name| !name.is_empty())
}

/// `font=Noto Sans,10,-1,5,…` in the part `[General]` of kdeglobals.
pub fn kde_font(file: &str) -> Option<&str> {
    let mut is_general = false;
    for line in file.lines() {
        if line.starts_with('[') {
            is_general = line.trim() == "[General]";
        } else if let Some(value) = line.strip_prefix("font=").filter(|_| is_general) {
            return value.split(',').next().filter(|name| !name.is_empty());
        }
    }
    None
}

/// The picture of the first desktop in the settings of Plasma.
pub fn kde_wallpaper(file: &str) -> Option<&str> {
    file.lines().find_map(|line| line.strip_prefix("Image=")).filter(|path| !path.is_empty())
}

/// How large the windows of X programs are, from the resources of the screen.
pub fn scale_of_dpi(dpi: &str) -> Option<f32> {
    dpi.trim().parse::<f32>().ok().filter(|dpi| (48.0..=960.0).contains(dpi)).map(|dpi| dpi / 96.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cursor_of_cosmic() {
        assert_eq!([cosmic_cursor_size("Some(32)\n"), cosmic_cursor_size("None"), cosmic_cursor_size("Some(0)")], [Some(32), None, None]);
        assert_eq!(cursor_theme("[Icon Theme]\nName=Default\n Inherits=Bibata, Adwaita\n"), Some("Bibata"));
        assert_eq!([cursor_theme("Inherits="), cursor_theme("")], [None, None]);
    }

    #[test]
    fn fonts() {
        assert_eq!([gnome_font("'Adwaita Sans 11'\n"), gnome_font("'Ubuntu'"), gnome_font("''")], [Some("Adwaita Sans"), Some("Ubuntu"), None]);
        let file = "[Colors]\nfont=Wrong,1\n[General]\nfixed=Hack,10\nfont=Noto Sans,10,-1,5\n";
        assert_eq!([kde_font(file), kde_font("[General]\nfont=\n")], [Some("Noto Sans"), None]);
    }

    #[test]
    fn wallpaper_and_scale() {
        assert_eq!(kde_wallpaper("[a]\nPreviewImage=x\nImage=file:///a.png\nImage=b"), Some("file:///a.png"));
        assert_eq!([scale_of_dpi("144"), scale_of_dpi("96\n"), scale_of_dpi("0"), scale_of_dpi("x")], [Some(1.5), Some(1.0), None, None]);
    }
}
