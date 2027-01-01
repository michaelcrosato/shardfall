//! The fonts lines are drawn with, per language (AI Hub Languages v1, docs/LANGUAGES.md).
//!
//! The fonts in `assets/fonts` (made by `scripts/fonts.py`) are semi-bold cuts: the game is read
//! from across a room, where egui's own light face breaks up. For a language, its own script's
//! font goes first, so a whole line, numbers and Latin names included, shapes as one run (egui
//! shapes with harfrust, which joins Arabic letters and builds Devanagari and Bengali ones);
//! the rest stay behind it for any character it lacks. Titles (`title`) have a face of their
//! own for Latin letters, and take the language's font for others.
//!
//! Native builds carry the fonts (`embedded`); a page carries the small ones and decodes only those
//! the language needs (pav_app's `platform::font`). Letters no font of its own has (Chinese, Japanese,
//! Korean, Amharic, a player's name in any script) the browser draws with the device's, and they are
//! traced into one more font (`traced`). Every build has `BASE`.

use std::collections::BTreeSet;

use egui::{FontFamily, FontId};

/// The display face for titles: Latin capitals and small capitals.
pub const TITLE: &str = "Cinzel";
/// Always at hand (ASCII, built in): the last resort for a page that carries no fonts.
const BASE: (&str, &[u8]) = ("Signs", include_bytes!("../../../assets/fonts/Signs.ttf"));

/// The one made of the device's letters.
const DEVICE: &str = "Device";

/// A letter of a font's own script.
fn sample(font: &str) -> char {
    match font {
        "NotoSansSC" | "NotoSansTC" | "NotoSansJP" => '\u{4E00}',
        "NotoSansKR" => '\u{AC00}',
        "NotoSansEthiopic" => '\u{1200}',
        _ => 'a',
    }
}

/// Every font a build or a page carries, by name (the file is `assets/fonts/<name>.ttf`).
pub const FONTS: [&str; 10] = [
    "NotoSans",
    TITLE,
    "NotoSansArabic",
    "NotoSansDevanagari",
    "NotoSansBengali",
    "NotoSansEthiopic",
    "NotoSansSC",
    "NotoSansTC",
    "NotoSansJP",
    "NotoSansKR",
];

/// Text in the display face: places, bosses, banners, the game's name.
pub fn title(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("title".into()))
}

/// The font a language's lines are drawn with first.
pub fn primary(lang: &str) -> &'static str {
    let l = lang.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
    match (l.as_str(), lang) {
        (_, "zh-Hant" | "zh-TW" | "zh-HK" | "zh-MO") => "NotoSansTC",
        ("zh", _) => "NotoSansSC",
        ("ja", _) => "NotoSansJP",
        ("ko", _) => "NotoSansKR",
        ("ar" | "ur" | "fa", _) => "NotoSansArabic",
        ("hi" | "mr" | "ne", _) => "NotoSansDevanagari",
        ("bn", _) => "NotoSansBengali",
        ("am", _) => "NotoSansEthiopic",
        _ => "NotoSans",
    }
}

/// The fonts to load for a language: its own first, then the fallbacks. `names` are other
/// text that will show (players' names from the AI Hub): the fonts their scripts need come too.
pub fn needed(lang: &str, names: &[String]) -> Vec<&'static str> {
    let mut v: Vec<&'static str> = vec![primary(lang)];
    for f in ["NotoSans", TITLE] {
        if !v.contains(&f) {
            v.push(f);
        }
    }
    for name in names {
        for c in name.chars() {
            let f = match c as u32 {
                0x0600..=0x06FF | 0x0750..=0x077F | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF => "NotoSansArabic",
                0x0900..=0x097F => "NotoSansDevanagari",
                0x0980..=0x09FF => "NotoSansBengali",
                0x1200..=0x139F | 0x2D80..=0x2DDF => "NotoSansEthiopic",
                0x3040..=0x30FF => "NotoSansJP",
                0x1100..=0x11FF | 0x3130..=0x318F | 0xAC00..=0xD7AF => "NotoSansKR",
                0x2E80..=0x9FFF | 0xF900..=0xFAFF => "NotoSansSC",
                _ => continue,
            };
            if !v.contains(&f) {
                v.push(f);
            }
        }
    }
    v
}

/// The fonts native builds carry.
#[cfg(not(target_arch = "wasm32"))]
pub fn embedded(name: &str) -> Option<&'static [u8]> {
    macro_rules! font {
        ($n:literal) => {
            include_bytes!(concat!("../../../assets/fonts/", $n, ".ttf")).as_slice()
        };
    }
    Some(match name {
        "NotoSans" => font!("NotoSans"),
        "Cinzel" => font!("Cinzel"),
        "NotoSansArabic" => font!("NotoSansArabic"),
        "NotoSansDevanagari" => font!("NotoSansDevanagari"),
        "NotoSansBengali" => font!("NotoSansBengali"),
        "NotoSansEthiopic" => font!("NotoSansEthiopic"),
        "NotoSansSC" => font!("NotoSansSC"),
        "NotoSansTC" => font!("NotoSansTC"),
        "NotoSansJP" => font!("NotoSansJP"),
        "NotoSansKR" => font!("NotoSansKR"),
        _ => return None,
    })
}

/// Whether the fonts of our own have a letter (`scripts/fonts.py`, but for its big ones).
fn ours(c: char) -> bool {
    matches!(c as u32,
        0..=0x052F | 0x1E00..=0x218F
        | 0x0600..=0x06FF | 0x0750..=0x077F | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF
        | 0x0900..=0x09FF | 0xA8E0..=0xA8FF)
}

/// Draws letters with the device's fonts: a font of them, or None where that can't be.
pub type Draw<'a> = &'a dyn Fn(&BTreeSet<char>, &str) -> Option<Vec<u8>>;

/// Sets egui's fonts for a language: its own script's font first, the others behind it. `get`
/// gives a font's bytes by name (None: not at hand, skipped); `draw` makes one of the letters that no
/// font of ours has. Returns the fonts set.
pub fn install(
    ctx: &egui::Context,
    lang: &str,
    names: &[String],
    get: &dyn Fn(&str) -> Option<Vec<u8>>,
    draw: Draw,
) -> Vec<&'static str> {
    use egui::{FontData, FontDefinitions};
    let mut defs = FontDefinitions::empty();
    let mut text: Vec<String> = Vec::new();
    let mut set = Vec::new();
    for name in needed(lang, names) {
        let Some(bytes) = get(name) else { continue };
        defs.font_data.insert(name.to_string(), std::sync::Arc::new(FontData::from_owned(bytes)));
        if name != TITLE {
            text.push(name.to_string());
        }
        set.push(name);
    }
    // What only a big font would have, where there is none.
    let big = set.iter().any(|f| f.starts_with("NotoSans") && !ours(sample(f)));
    let mut lacking = pav_core::lines::letters();
    lacking.extend(names.iter().flat_map(|n| n.chars()));
    lacking.retain(|c| !ours(*c) && !c.is_control());
    if !big && !lacking.is_empty() {
        match draw(&lacking, lang) {
            Some(bytes) => {
                defs.font_data.insert(DEVICE.to_string(), std::sync::Arc::new(FontData::from_owned(bytes)));
                text.push(DEVICE.to_string());
                set.push(DEVICE);
            }
            None => log::warn!("{} letters have no font: they may not show", lacking.len()),
        }
    }
    defs.font_data.insert(BASE.0.to_string(), std::sync::Arc::new(FontData::from_static(BASE.1)));
    text.push(BASE.0.to_string());
    // Titles: a language in Latin letters takes the display face; the others' titles are in
    // their own script's.
    let mut titles = text.clone();
    if set.contains(&TITLE) {
        let latin = primary(lang) == "NotoSans";
        titles.insert(if latin { 0 } else { titles.len() }, TITLE.to_string());
    }
    defs.families.insert(FontFamily::Name("title".into()), titles);
    defs.families.insert(FontFamily::Proportional, text.clone());
    defs.families.insert(FontFamily::Monospace, text);
    ctx.set_fonts(defs);
    set
}

/// Installs the fonts native builds carry.
#[cfg(not(target_arch = "wasm32"))]
pub fn install_embedded(ctx: &egui::Context, lang: &str, names: &[String]) -> Vec<&'static str> {
    install(ctx, lang, names, &|n| embedded(n).map(|b| b.to_vec()), &|_, _| None)
}
