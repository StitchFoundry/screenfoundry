//! Ink name on the film: a short label printed in the margin under the artwork, so a printer can match each
//! film to its screen without opening the job sheet.
//!
//! The label sits in the gap band between the artwork and the film edge, between the left and right
//! registration marks (never over a mark or the artwork). It uses a 3 × 5 pixel capital-letter font drawn in
//! code, scaled by a whole number of pixels; text that is too wide or too tall for the band is scaled down,
//! and refused if even one pixel per font pixel does not fit.

use crate::error::{Result, ScError};
use crate::image::Bitmap1;
use crate::marks::{MarkSpec, Rect, frame_with_marks};

/// Longest label that is drawn; the rest is cut off.
pub const MAX_LABEL_CHARS: usize = 48;

/// Largest pixels-per-font-pixel size tried.
pub const MAX_SCALE: usize = 64;

/// 3 × 5 pixel glyphs, one row of three bits (left bit first) per line. Letters are capitals.
fn glyph(ch: char) -> Option<[u8; 5]> {
    Some(match ch.to_ascii_uppercase() {
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b001, 0b001, 0b001],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
        'B' => [0b110, 0b101, 0b110, 0b101, 0b110],
        'C' => [0b011, 0b100, 0b100, 0b100, 0b011],
        'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
        'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
        'G' => [0b011, 0b100, 0b101, 0b101, 0b011],
        'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
        'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
        'J' => [0b001, 0b001, 0b001, 0b101, 0b010],
        'K' => [0b101, 0b101, 0b110, 0b101, 0b101],
        'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
        'M' => [0b101, 0b111, 0b111, 0b101, 0b101],
        'N' => [0b110, 0b101, 0b101, 0b101, 0b101],
        'O' => [0b010, 0b101, 0b101, 0b101, 0b010],
        'P' => [0b110, 0b101, 0b110, 0b100, 0b100],
        'Q' => [0b010, 0b101, 0b101, 0b111, 0b011],
        'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
        'S' => [0b011, 0b100, 0b010, 0b001, 0b110],
        'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        'U' => [0b101, 0b101, 0b101, 0b101, 0b111],
        'V' => [0b101, 0b101, 0b101, 0b101, 0b010],
        'W' => [0b101, 0b101, 0b111, 0b111, 0b101],
        'X' => [0b101, 0b101, 0b010, 0b101, 0b101],
        'Y' => [0b101, 0b101, 0b010, 0b010, 0b010],
        'Z' => [0b111, 0b001, 0b010, 0b100, 0b111],
        '-' => [0b000, 0b000, 0b111, 0b000, 0b000],
        '.' => [0b000, 0b000, 0b000, 0b000, 0b010],
        '#' => [0b101, 0b111, 0b101, 0b111, 0b101],
        '_' => [0b000, 0b000, 0b000, 0b000, 0b111],
        ' ' => [0; 5],
        _ => return None,
    })
}

/// Whole pixels per font pixel for a film at `dpi`: about 0.013 inch, so 300 dpi gives 4 (a label about 0.07 inch tall).
pub fn scale_for_dpi(dpi: f64) -> usize {
    if !dpi.is_finite() || dpi <= 0.0 { 1 } else { ((dpi / 75.0).round().min(64.0) as usize).max(1) }
}

/// Width and height of `n` characters at `k` pixels per font pixel.
fn extent(n: usize, k: usize) -> Option<(usize, usize)> {
    Some((n.checked_mul(4)?.checked_sub(1)?.checked_mul(k)?, k.checked_mul(5)?))
}

/// Print `text` centred under the artwork `art`, inside the `gap_px` band below it, at no more than `scale` pixels per
/// font pixel (smaller if it has to fit). An empty text draws nothing. Characters outside A-Z, 0-9, space and `- . # _`
/// are left blank. Errors with [`ScError::MarksDontFit`] if even the smallest size does not fit the band or the film.
pub fn draw_label(film: &mut Bitmap1, art: Rect, gap_px: usize, text: &str, scale: usize) -> Result<()> {
    let chars: Vec<char> = text.chars().take(MAX_LABEL_CHARS).collect();
    if chars.is_empty() {
        return Ok(());
    }
    let y1 = art.y.saturating_add(art.height);
    let band = gap_px.min(film.height().saturating_sub(y1));
    let mut k = scale.clamp(1, MAX_SCALE);
    let (w, h) = loop {
        match extent(chars.len(), k) {
            Some((w, h)) if w <= art.width && h < band => break (w, h),
            _ if k > 1 => k -= 1,
            _ => return Err(ScError::MarksDontFit),
        }
    };
    let left = art.x + (art.width - w) / 2;
    let top = y1 + 1 + (band - 1 - h) / 2;
    for (i, ch) in chars.iter().enumerate() {
        let Some(rows) = glyph(*ch) else { continue };
        for (row, bits) in rows.iter().enumerate() {
            for col in 0..3 {
                if bits & (0b100 >> col) != 0 {
                    for dy in 0..k {
                        for dx in 0..k {
                            film.set((left + i * 4 * k + col * k + dx) as i64, (top + row * k + dy) as i64, true);
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

/// [`frame_with_marks`] plus the ink name printed under the artwork. `label` of `None` or empty gives the plain framed film.
pub fn frame_with_label(film: &Bitmap1, m: &MarkSpec, label: Option<&str>, scale: usize) -> Result<Bitmap1> {
    let mut out = frame_with_marks(film, m)?;
    if let Some(text) = label {
        let margin = (out.width() - film.width()) / 2;
        let art = Rect { x: margin, y: margin, width: film.width(), height: film.height() };
        draw_label(&mut out, art, m.gap_px, text, scale)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> MarkSpec {
        MarkSpec { size_px: 20, line_px: 2, gap_px: 16 }
    }

    fn art_film() -> Bitmap1 {
        Bitmap1::new(120, 60).unwrap()
    }

    fn ink_in(f: &Bitmap1, x0: usize, y0: usize, x1: usize, y1: usize) -> usize {
        (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| f.get(x, y)).count()
    }

    #[test]
    fn three_inks_give_three_distinct_labels() {
        let (m, film) = (spec(), art_film());
        let outs: Vec<Bitmap1> = ["RED", "NAVY", "WHITE"].iter().map(|t| frame_with_label(&film, &m, Some(t), 1).unwrap()).collect();
        assert_ne!(outs[0].bits(), outs[1].bits());
        assert_ne!(outs[1].bits(), outs[2].bits());
        assert_ne!(outs[0].bits(), outs[2].bits());
    }

    #[test]
    fn label_stays_out_of_the_artwork_and_clear_of_the_marks() {
        let (m, film) = (spec(), art_film());
        let plain = frame_with_marks(&film, &m).unwrap();
        let labeled = frame_with_label(&film, &m, Some("SPOT 1 - BLACK"), 2).unwrap();
        let margin = (plain.width() - film.width()) / 2;
        let (x0, y0, x1, y1) = (margin, margin, margin + film.width(), margin + film.height());
        // The artwork area is untouched.
        assert_eq!(ink_in(&labeled, x0, y0, x1, y1), 0);
        // Every extra pixel is below the artwork, inside the gap band and between the corner marks.
        let mut extra = 0;
        for y in 0..plain.height() {
            for x in 0..plain.width() {
                if labeled.get(x, y) != plain.get(x, y) {
                    extra += 1;
                    assert!(labeled.get(x, y), "the label only adds ink");
                    assert!(x >= x0 && x < x1, "inside the artwork's width, x={x}");
                    assert!(y > y1 && y <= y1 + m.gap_px, "inside the gap band, y={y}");
                }
            }
        }
        assert!(extra > 0);
    }

    #[test]
    fn none_empty_or_unknown_text_leaves_the_film_as_it_was() {
        let (m, film) = (spec(), art_film());
        let plain = frame_with_marks(&film, &m).unwrap();
        assert_eq!(frame_with_label(&film, &m, None, 2).unwrap().bits(), plain.bits());
        assert_eq!(frame_with_label(&film, &m, Some(""), 2).unwrap().bits(), plain.bits());
        assert_eq!(frame_with_label(&film, &m, Some("~~~"), 2).unwrap().bits(), plain.bits());
    }

    #[test]
    fn long_text_shrinks_to_fit_and_lowercase_matches_capitals() {
        let (m, film) = (spec(), art_film());
        assert!(frame_with_label(&film, &m, Some("A LONG INK NAME THAT IS WIDE"), 8).is_ok());
        let a = frame_with_label(&film, &m, Some("red"), 1).unwrap();
        let b = frame_with_label(&film, &m, Some("RED"), 1).unwrap();
        assert_eq!(a.bits(), b.bits());
    }

    #[test]
    fn a_band_too_small_for_any_text_is_an_error() {
        let film = art_film();
        let m = MarkSpec { size_px: 20, line_px: 2, gap_px: 4 };
        assert!(frame_with_label(&film, &m, Some("RED"), 1).is_err());
        let mut tiny = Bitmap1::new(3, 3).unwrap();
        let art = Rect { x: 0, y: 0, width: 3, height: 3 };
        assert!(draw_label(&mut tiny, art, usize::MAX, "A", usize::MAX).is_err());
    }

    #[test]
    fn scale_follows_the_resolution() {
        assert_eq!(scale_for_dpi(300.0), 4);
        assert_eq!(scale_for_dpi(10.0), 1);
        assert_eq!(scale_for_dpi(f64::NAN), 1);
    }
}
