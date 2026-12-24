//! Malformed and extreme image files given to every `screen.*` command that reads one.

use serde_json::{Value, json};

use crate::*;

/// The commands that take their artwork as `source`.
const COMMANDS: [&str; 6] = ["screen.palette", "screen.separate", "screen.halftone", "screen.simulate", "screen.index", "screen.dtf"];

fn png(w: u32, h: u32, rgba: [u8; 4]) -> Vec<u8> {
    let mut out = Vec::new();
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba(rgba));
    image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
    out
}

fn inline(bytes: &[u8]) -> Value {
    json!({"dataBase64": vectorcraft_format::base64_encode(bytes)})
}

/// The error each command gives for `source`; panics if one accepts it.
fn errors(source: &Value) -> Vec<(&'static str, String)> {
    let mut s = Session::new();
    COMMANDS
        .iter()
        .map(|&c| match s.execute(c, &json!({"source": source})) {
            Ok(_) => panic!("{c} accepted {source}"),
            Err(e) => (c, e.to_string()),
        })
        .collect()
}

#[test]
fn bytes_that_are_not_a_whole_image_are_an_error_everywhere() {
    let good = png(64, 64, [200, 30, 30, 255]);
    let mut corrupt = good.clone();
    // Damage the compressed pixels, leaving a readable header.
    let idat = corrupt.windows(4).position(|w| w == b"IDAT").unwrap();
    corrupt[idat + 4..idat + 12].fill(0xff);
    let cases: [&[u8]; 5] = [b"", b"not an image at all", &good[..8], &good[..good.len() / 2], &corrupt];
    for bytes in cases {
        for (command, e) in errors(&inline(bytes)) {
            assert!(e.contains("image"), "{command}, {} bytes: {e}", bytes.len());
        }
    }
}

#[test]
fn a_path_that_is_not_a_readable_image_file_is_an_error_everywhere() {
    let dir = vectorcraft_testkit::temp_dir("screen-input");
    let empty = dir.join("empty.png");
    std::fs::write(&empty, b"").unwrap();
    let text = dir.join("notes.png");
    std::fs::write(&text, b"hello").unwrap();
    for path in [dir.clone(), empty, text, dir.join("missing.png"), std::path::PathBuf::new()] {
        errors(&json!({"path": path.to_string_lossy()}));
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_image_one_pixel_past_the_longest_side_is_refused_and_the_longest_side_reads() {
    for (w, h) in [(20_001, 1), (1, 20_001)] {
        errors(&inline(&png(w, h, [0, 0, 0, 255])));
    }
    let mut s = Session::new();
    for (w, h) in [(20_000, 1), (1, 20_000)] {
        let r = s.execute("screen.palette", &json!({"source": inline(&png(w, h, [0, 0, 0, 255]))})).unwrap();
        assert_eq!((r["width"].as_u64(), r["height"].as_u64()), (Some(w.into()), Some(h.into())));
    }
}

#[test]
fn a_one_pixel_image_goes_through_every_command() {
    let mut s = Session::new();
    let source = inline(&png(1, 1, [200, 30, 30, 255]));
    for c in COMMANDS {
        s.execute(c, &json!({"source": source})).unwrap_or_else(|e| panic!("{c}: {e}"));
    }
}

#[test]
fn dpi_is_accepted_at_its_limits_and_refused_past_them() {
    let mut s = Session::new();
    let source = inline(&png(4, 4, [200, 30, 30, 255]));
    for dpi in [25.0, 2400.0] {
        s.execute("screen.palette", &json!({"source": source, "dpi": dpi})).unwrap();
    }
    for c in COMMANDS {
        for dpi in [json!(24.9), json!(2400.1), json!(-300), json!("300"), json!(true)] {
            let e = s.execute(c, &json!({"source": source, "dpi": dpi})).unwrap_err().to_string();
            assert!(e.contains("dpi"), "{c} {dpi}: {e}");
        }
    }
}
