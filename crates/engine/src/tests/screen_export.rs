//! Where `screen.*` commands write their films: names typed by the user (inks, the underbase,
//! the DCS file) must never steer a file out of the chosen folder or onto another film.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::*;

/// Names that are paths, drive letters, device-like, all punctuation, non-Latin or very long.
const HOSTILE: [&str; 6] = ["../../escape", "/etc/passwd", "C:\\temp\\x", "..", "紅いインク", "a\0b\nc"];

fn source() -> Value {
    let img = image::RgbaImage::from_fn(8, 8, |x, _| image::Rgba(if x < 4 { [200, 30, 30, 255] } else { [20, 30, 200, 255] }));
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
    json!({"dataBase64": vectorcraft_format::base64_encode(&out)})
}

fn inks(names: &[&str]) -> Value {
    names.iter().enumerate().map(|(i, n)| json!({"name": n, "color": format!("#{:02x}1e{:02x}", 200 - i * 30, 30 + i * 30)})).collect()
}

/// Every file anywhere under `root`.
fn files_under(root: &Path) -> BTreeSet<PathBuf> {
    let mut found = BTreeSet::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                dirs.push(p);
            } else {
                found.insert(p);
            }
        }
    }
    found
}

/// Every path a result reports: films, the job sheet and the DCS files.
fn reported(r: &Value) -> Vec<PathBuf> {
    let mut all: Vec<&Value> = r["films"].as_array().unwrap().iter().map(|f| &f["path"]).collect();
    all.push(&r["jobSheet"]["path"]);
    all.push(&r["dcs"]["path"]);
    all.extend(r["dcs"]["plateFiles"].as_array().into_iter().flatten());
    all.into_iter().filter_map(Value::as_str).map(PathBuf::from).collect()
}

/// Runs `command` into `out/films` and checks that what was written is exactly what was reported,
/// each path once, all directly in that folder.
fn written_inside(tag: &str, command: &str, mut params: Value) -> Vec<String> {
    let root = vectorcraft_testkit::temp_dir(tag);
    let dir = root.join("out").join("films");
    params["source"] = source();
    params["dir"] = json!(dir.to_string_lossy());
    let r = Session::new().execute(command, &params).unwrap_or_else(|e| panic!("{command} {params}: {e}"));
    let paths = reported(&r);
    let unique: BTreeSet<PathBuf> = paths.iter().cloned().collect();
    assert_eq!(unique.len(), paths.len(), "two outputs share a file: {paths:?}");
    assert_eq!(files_under(&root), unique);
    let names = paths
        .iter()
        .map(|p| {
            assert_eq!(p.parent(), Some(dir.as_path()), "outside the chosen folder: {}", p.display());
            p.file_name().unwrap().to_str().unwrap().to_string()
        })
        .collect();
    let _ = std::fs::remove_dir_all(root);
    names
}

#[test]
fn hostile_ink_and_underbase_names_stay_inside_the_folder() {
    for command in ["screen.separate", "screen.index"] {
        let names = written_inside("screen-export-inks", command, json!({"inks": inks(&HOSTILE), "jobSheet": true}));
        for n in &names {
            assert!(n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.'), "{command}: {n}");
        }
    }
    let names = written_inside("screen-export-base", "screen.separate", json!({"inks": inks(&["a"]), "underbase": {"name": "../../base"}}));
    assert!(names.contains(&"01-underbase-base.png".to_string()), "{names:?}");
}

#[test]
fn inks_with_the_same_or_an_overlong_name_each_get_their_own_film() {
    let long = "x".repeat(10_000);
    for names in [["Red", "Red", "red"], [long.as_str(), long.as_str(), ""]] {
        let files = written_inside("screen-export-same", "screen.separate", json!({"inks": inks(&names)}));
        assert_eq!(files.len(), 3, "{files:?}");
        assert!(files.iter().all(|f| f.len() < 80), "{files:?}");
    }
}

#[test]
fn a_hostile_dcs_name_stays_inside_the_folder() {
    for mode in ["single", "multiple"] {
        for name in HOSTILE {
            let names = written_inside("screen-export-dcs", "screen.separate", json!({"inks": inks(&[name, name]), "dcs": mode, "dcsName": name}));
            assert_eq!(names.iter().filter(|n| n.ends_with(".eps")).count(), if mode == "single" { 1 } else { 3 }, "{name:?}: {names:?}");
        }
    }
}
