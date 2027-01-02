#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Regression test: every film from every separation job keeps the artwork's dimensions, and
//! framing each film with the same registration mark spec gives every film the same margin and
//! identical marks outside the artwork area, without changing the artwork.

use sc_core::fm::{FmOptions, Hybrid, Kernel};
use sc_core::halftone::{DotShape, HalftoneOptions};
use sc_core::job::{Film, HighlightWhite, IndexJob, Ink, Role, SimulatedJob, SpotJob, UnderbaseOptions};
use sc_core::marks::{MarkSpec, Rect, corner_centers, frame_with_marks};
use sc_core::{Bitmap1, Rgba8};

const ART_W: usize = 48;
const ART_H: usize = 36;

fn ink(name: &str, rgb: [u8; 3]) -> Ink {
    Ink { name: name.into(), rgb, mesh: 156.0 }
}

fn white_underbase() -> UnderbaseOptions {
    UnderbaseOptions { ink: ink("White", [255, 255, 255]), choke_px: 1.0 }
}

/// Synthetic artwork: yellow, navy and red blocks, with a transparent corner so the underbase and
/// the artwork footprint are distinct.
fn art() -> Rgba8 {
    let mut data = Vec::with_capacity(ART_W * ART_H * 4);
    for y in 0..ART_H {
        for x in 0..ART_W {
            let px = if x >= 32 && y >= 30 {
                [0, 0, 0, 0]
            } else if x < 16 {
                [250, 220, 20, 255]
            } else if x < 32 {
                [10, 20, 90, 255]
            } else {
                [200, 30, 30, 255]
            };
            data.extend_from_slice(&px);
        }
    }
    Rgba8::new(ART_W, ART_H, data).unwrap()
}

fn spot_job() -> SpotJob {
    SpotJob {
        inks: vec![ink("Navy", [10, 20, 90]), ink("Yellow", [250, 220, 20]), ink("Red", [200, 30, 30])],
        underbase: Some(white_underbase()),
        trap_px: 1.0,
    }
}

fn simulated_job() -> SimulatedJob {
    SimulatedJob {
        inks: vec![ink("Navy", [10, 20, 90]), ink("Red", [200, 30, 30]), ink("Yellow", [250, 220, 20])],
        base: [255, 255, 255],
        underbase: Some(white_underbase()),
        angles: vec![22.5, 67.5, 45.0],
        halftone: HalftoneOptions { dpi: 600.0, lpi: 50.0, angle_deg: 0.0, shape: DotShape::Round, min_dot: 0.0, max_dot: 1.0, dot_gain: 0.0 },
        fm: None,
        hybrid: None,
        gains: Vec::new(),
        ink_limit: 1.0,
        curve: None,
        highlight: Some(HighlightWhite { ink: ink("Highlight White", [255, 255, 255]), from: 0.5 }),
    }
}

fn index_job() -> IndexJob {
    IndexJob {
        inks: vec![ink("Navy", [10, 20, 90]), ink("Yellow", [250, 220, 20]), ink("Red", [200, 30, 30])],
        base: [255, 255, 255],
        underbase: Some(white_underbase()),
        cell_px: 2,
        dither: 1.0,
        kernel: Kernel::FloydSteinberg,
        ordered: false,
    }
}

#[test]
fn every_separation_keeps_plate_dimensions_and_registration_marks_aligned() {
    let img = art();
    let spec = MarkSpec::for_dpi(100.0).unwrap();
    let (w, h) = (img.width(), img.height());
    let margin = spec.gap_px + spec.size_px + 1;
    let (framed_w, framed_h) = (w + 2 * margin, h + 2 * margin);

    let fm = FmOptions { cell_px: 4, min_dot: 0.0, max_dot: 1.0, dot_gain: 0.0, kernel: Kernel::FloydSteinberg };
    let hybrid = Hybrid { below: 0.15, above: 0.85 };
    let runs: Vec<(&str, Vec<Film>)> = vec![
        ("spot", spot_job().run(&img).unwrap()),
        ("simulated AM", simulated_job().run(&img).unwrap()),
        ("simulated FM", SimulatedJob { fm: Some(fm), ..simulated_job() }.run(&img).unwrap()),
        ("simulated hybrid", SimulatedJob { fm: Some(fm), hybrid: Some(hybrid), ..simulated_job() }.run(&img).unwrap()),
        ("index", index_job().run(&img).unwrap()),
    ];

    // Every run must exercise its underbase, and the colour jobs their highlight screen too.
    assert_eq!(runs[0].1.len(), 4, "spot: underbase plus three inks");
    assert_eq!(runs[0].1[0].role, Role::Underbase, "spot");
    for (label, films) in &runs[1..4] {
        assert_eq!(films.len(), 5, "{label}: underbase, three inks and highlight white");
        assert_eq!(films[0].role, Role::Underbase, "{label}");
        assert_eq!(films.last().unwrap().name, "Highlight White", "{label}");
    }
    assert_eq!(runs[4].1.len(), 4, "index: underbase plus three inks");
    assert_eq!(runs[4].1[0].role, Role::Underbase, "index");

    let mut all: Vec<(String, Bitmap1)> = Vec::new();
    for (label, films) in &runs {
        for f in films {
            assert_eq!((f.bitmap.width(), f.bitmap.height()), (w, h), "{label} {}: unframed film must keep the artwork size", f.name);
            let framed = frame_with_marks(&f.bitmap, &spec).unwrap();
            assert_eq!((framed.width(), framed.height()), (framed_w, framed_h), "{label} {}: every film must grow by the same margin", f.name);
            // Every artwork pixel is carried over unchanged at the same offset: the marks stay in
            // the margin and never touch the art.
            for y in 0..h {
                for x in 0..w {
                    assert_eq!(framed.get(x + margin, y + margin), f.bitmap.get(x, y), "{label} {}: art pixel ({x},{y}) moved or changed", f.name);
                }
            }
            all.push((format!("{label}/{}", f.name), framed));
        }
    }

    let art_rect = Rect { x: margin, y: margin, width: w, height: h };
    let centers = corner_centers(framed_w, framed_h, art_rect, &spec).unwrap();
    let (first_name, first) = all.first().unwrap();
    for &(cx, cy) in &centers {
        assert!(first.get(cx, cy), "{first_name}: no registration mark at ({cx},{cy})");
    }

    for (name, film) in &all[1..] {
        assert_eq!((film.width(), film.height()), (first.width(), first.height()), "{name} vs {first_name}: film sizes differ");
        for &(cx, cy) in &centers {
            assert!(film.get(cx, cy), "{name}: no registration mark at ({cx},{cy})");
        }
        // Outside the artwork rectangle only the four registration marks are drawn, so every film
        // must carry exactly the same pixels there, separation after separation.
        for y in 0..framed_h {
            for x in 0..framed_w {
                let in_art = x >= margin && x < margin + w && y >= margin && y < margin + h;
                if !in_art {
                    assert_eq!(film.get(x, y), first.get(x, y), "{name} vs {first_name}: registration margin differs at ({x},{y})");
                }
            }
        }
    }
}
