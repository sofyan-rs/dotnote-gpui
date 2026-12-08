//! The app's fonts: Geist for text and Geist Mono for code and labels, the same
//! families Dotnote for Android uses. GPUI doesn't apply the weight axis of a
//! variable font, so `assets/fonts/` holds static copies cut from Android's
//! variable fonts: Geist in Regular, Medium, SemiBold, Bold, Italic and Bold
//! Italic; Geist Mono in Regular, Bold and Italic; Doto in Bold. Geist has no italic design,
//! so the italics are the upright letters slanted 9 degrees. SIL Open Font License.

use std::borrow::Cow;

use gpui_kit::App;

/// Family name of the text font, as the font file spells it.
pub const TEXT: &str = "Geist";
/// Family name of the monospace font.
pub const MONO: &str = "Geist Mono";
/// Family name of the dot-matrix display font (Bold only), for big titles: Doto is
/// unreadable under about 24 px and never for body text.
pub const DISPLAY: &str = "Doto";

/// Makes the embedded fonts known to the text system. Call once at startup,
/// before any window is drawn. If it fails the theme's fonts name families that
/// don't exist, and GPUI falls back to the system font, so only log it.
pub fn register(cx: &mut App) {
    let fonts = vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-Regular.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-Medium.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-SemiBold.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-Bold.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-Italic.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-BoldItalic.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/GeistMono-Regular.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/GeistMono-Bold.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/GeistMono-Italic.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/Doto-Bold.ttf").as_slice()),
    ];
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        log::warn!("Couldn't load the Geist fonts: {error}");
    }
}
