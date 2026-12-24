//! Language of a segment when the engine reports none : the majority script decides. the known scope is
//! Russian and English, so Cyrillic is `ru` and Latin is `en` (other Latin-script languages are tagged `en`, a known limit).

/// `ru`, `en` or `und` (no letters at all).
pub fn detect(text: &str) -> &'static str {
    let (mut cyrillic, mut latin) = (0usize, 0usize);
    for c in text.chars().filter(|c| c.is_alphabetic()) {
        match c as u32 {
            0x0400..=0x052F | 0x1C80..=0x1C8F | 0x2DE0..=0x2DFF | 0xA640..=0xA69F => cyrillic += 1,
            0x41..=0x5A | 0x61..=0x7A | 0xC0..=0x24F | 0x1E00..=0x1EFF => latin += 1,
            _ => {}
        }
    }
    match (cyrillic, latin) {
        (0, 0) => "und",
        (c, l) if c > l => "ru",
        _ => "en",
    }
}
