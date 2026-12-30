//! Malformed and extreme image files given to every `screen.*` command that reads one, and output
//! folders that can't be written to.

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

/// Every command that writes files, with parameters that would succeed with a good `dir`.
fn writers() -> Vec<(&'static str, Value)> {
    let source = inline(&png(8, 8, [200, 30, 30, 255]));
    let art = json!({"source": source});
    vec![
        ("screen.separate", art.clone()),
        ("screen.separate", json!({"source": source, "jobSheet": true})),
        ("screen.separate", json!({"source": source, "dcs": "single"})),
        ("screen.separate", json!({"source": source, "dcs": "multiple"})),
        ("screen.halftone", art.clone()),
        ("screen.simulate", art.clone()),
        ("screen.index", art.clone()),
        ("screen.dtf", art),
        ("screen.testPage", json!({"dpi": 200})),
        ("screen.separateVector", json!({"dpi": 100})),
    ]
}

/// A session with one red square drawn, for the command that separates the document.
fn drawn() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 40, "height": 40})).unwrap();
    s.execute("shape.rectangle", &json!({"x": 5, "y": 5, "width": 20, "height": 20})).unwrap();
    s.execute("paint.setFill", &json!({"color": "#c81e1e"})).unwrap();
    s
}

#[test]
fn a_dir_that_is_a_file_or_inside_one_is_an_error_and_leaves_the_file_alone() {
    let root = vectorcraft_testkit::temp_dir("screen-output");
    let file = root.join("job.txt");
    std::fs::write(&file, b"keep me").unwrap();
    let mut s = drawn();
    // Each call works with a folder it can write to, so what fails below is the folder.
    for (i, (command, mut params)) in writers().into_iter().enumerate() {
        let dir = root.join(format!("good-{i}"));
        params["dir"] = json!(dir.to_string_lossy());
        s.execute(command, &params).unwrap_or_else(|e| panic!("{command} {params}: {e}"));
        assert!(std::fs::read_dir(&dir).unwrap().count() > 0, "{command} {params} wrote nothing");
        std::fs::remove_dir_all(dir).unwrap();
    }
    for dir in [file.clone(), file.join("films")] {
        for (command, mut params) in writers() {
            params["dir"] = json!(dir.to_string_lossy());
            let e = match s.execute(command, &params) {
                Ok(r) => panic!("{command} {params} wrote into a file: {r}"),
                Err(e) => e.to_string(),
            };
            assert!(e.contains("job.txt"), "{command}: the error names the path: {e}");
            assert_eq!(std::fs::read(&file).unwrap(), b"keep me", "{command}");
        }
    }
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1, "nothing else was written");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_film_whose_name_is_taken_by_a_folder_is_an_error() {
    let root = vectorcraft_testkit::temp_dir("screen-output-taken");
    let mut s = Session::new();
    let source = inline(&png(8, 8, [200, 30, 30, 255]));
    // Learn a file name from a good run, then put a folder where that file goes.
    let good = root.join("good");
    let r = s.execute("screen.halftone", &json!({"source": source, "dir": good.to_string_lossy()})).unwrap();
    let name = std::path::Path::new(r["films"][0]["path"].as_str().unwrap()).file_name().unwrap().to_owned();
    let dir = root.join("taken");
    std::fs::create_dir_all(dir.join(&name)).unwrap();
    let e = s.execute("screen.halftone", &json!({"source": source, "dir": dir.to_string_lossy()})).unwrap_err().to_string();
    assert!(e.contains(&*name.to_string_lossy()), "{e}");
    assert!(dir.join(&name).is_dir(), "the folder is left as it was");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "no temporary file is left behind");
    let _ = std::fs::remove_dir_all(root);
}
