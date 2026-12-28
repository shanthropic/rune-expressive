use rune::Provided;
use rune_expressive::{ColorScheme, MaterialExpressiveTheme};

// build-web.sh shares these pairs with both HTML hosts. Leave
// unspecified roles (including errors and fixed colors) to Rune Expressive.
pub(super) fn for_mode(dark: bool) -> Provided<MaterialExpressiveTheme> {
    let pair = |day: &str, night: &str| {
        rune::color::hex(if dark { night } else { day }).expect("playground color")
    };
    let base = if dark {
        ColorScheme::dark()
    } else {
        ColorScheme::expressive_light()
    };
    let scheme = ColorScheme {
        primary: pair("#5c43b4", "#bfb5d6"),
        on_primary: pair("#ffffff", "#2c2638"),
        primary_container: pair("#e6dff9", "#4d445f"),
        on_primary_container: pair("#412d82", "#eee8f7"),
        secondary: pair("#5d5376", "#c2bbd0"),
        on_secondary: pair("#ffffff", "#2e2938"),
        secondary_container: pair("#ece8f8", "#383441"),
        on_secondary_container: pair("#423369", "#e4ddf1"),
        tertiary: pair("#8d4761", "#cfa5af"),
        on_tertiary: pair("#ffffff", "#37242a"),
        tertiary_container: pair("#f6e0e7", "#533c42"),
        on_tertiary_container: pair("#632b40", "#f1dfe4"),
        background: pair("#efedf3", "#18181a"),
        on_background: pair("#211f27", "#edeced"),
        surface: pair("#fdfcfe", "#18181a"),
        on_surface: pair("#211f27", "#edeced"),
        on_surface_variant: pair("#585660", "#b7b6be"),
        surface_variant: pair("#e6e3eb", "#424146"),
        surface_container_lowest: pair("#ffffff", "#111113"),
        surface_container_low: pair("#f8f7fb", "#212124"),
        surface_container: pair("#f2f1f6", "#252528"),
        surface_container_high: pair("#eeedf2", "#2c2c30"),
        surface_container_highest: pair("#e6e5eb", "#37373c"),
        outline: pair("#77737f", "#929096"),
        outline_variant: pair("#ceccd5", "#49484f"),
        ..base
    };
    Provided::new(
        MaterialExpressiveTheme::default()
            .with_color_scheme(scheme.with_surface_tint(scheme.primary)),
    )
}
