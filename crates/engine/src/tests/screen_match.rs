//! The `screen.*` queries that take no artwork (`matchInks`, `inkLibrary`, `advice`): list and
//! number limits, malformed colours, and the exact edges of the mesh advice.

use serde_json::{Value, json};

use crate::*;

fn run(id: &str, p: Value) -> std::result::Result<Value, String> {
    Session::new().execute(id, &p).map_err(|e| e.to_string())
}

fn codes(mesh: f64, lpi: f64, angle: f64) -> Vec<String> {
    let r = run("screen.advice", json!({"mesh": mesh, "lpi": lpi, "angle": angle})).unwrap();
    r["advice"].as_array().unwrap().iter().map(|a| a["code"].as_str().unwrap().to_string()).collect()
}

#[test]
fn match_inks_takes_up_to_64_colours_and_500_shop_inks() {
    let colors = |n: usize| vec!["#d21f26"; n];
    let library = |n: usize| vec![json!({"color": "#000000"}); n];

    let none = run("screen.matchInks", json!({"colors": []})).unwrap();
    assert_eq!(none["matches"], json!([]));
    let full = run("screen.matchInks", json!({"colors": colors(64), "library": library(500)})).unwrap();
    assert_eq!(full["matches"].as_array().unwrap().len(), 64);

    assert!(run("screen.matchInks", json!({"colors": colors(65)})).is_err());
    assert!(run("screen.matchInks", json!({"colors": colors(1), "library": library(501)})).is_err());
    assert!(run("screen.matchInks", json!({"colors": colors(1), "library": {"color": "#000000"}})).is_err());
}

#[test]
fn a_shop_ink_without_a_name_gets_one_and_a_long_name_is_cut() {
    let one = |ink: Value| {
        let r = run("screen.matchInks", json!({"colors": ["#123456"], "library": [ink], "maxDeltaE": 0})).unwrap();
        r["matches"][0]["name"].as_str().unwrap().to_string()
    };
    assert_eq!(one(json!({"color": "#123456"})), "Shop ink 1");
    assert_eq!(one(json!({"color": "#123456", "name": "   "})), "Shop ink 1");
    assert_eq!(one(json!({"color": "#123456", "name": 7})), "Shop ink 1");
    // Cut by characters, not bytes.
    assert_eq!(one(json!({"color": "#123456", "name": "紅".repeat(1000)})), "紅".repeat(60));
}

#[test]
fn malformed_colours_and_limits_are_errors() {
    for bad in ["", "#", "#ff", "#fffff", "#fffffff", "#gggggg", "#ééé", "#紅紅", "red", "#12 456"] {
        assert!(run("screen.matchInks", json!({"colors": [bad]})).is_err(), "{bad:?}");
        assert!(run("screen.matchInks", json!({"colors": ["#fff"], "library": [{"color": bad}]})).is_err(), "library {bad:?}");
    }
    for bad in [json!(5), json!(true), json!([255, 0, 0]), json!({"r": 255})] {
        assert!(run("screen.matchInks", json!({"colors": [bad]})).is_err(), "{bad}");
    }
    for bad in [json!(-0.001), json!(150.001), json!("10"), json!(1e300)] {
        assert!(run("screen.matchInks", json!({"colors": ["#fff"], "maxDeltaE": bad})).is_err(), "{bad}");
    }
    for ok in [0.0, 150.0] {
        assert!(run("screen.matchInks", json!({"colors": ["#fff"], "maxDeltaE": ok})).is_ok(), "{ok}");
    }
}

#[test]
fn advice_needs_mesh_and_lpi_inside_their_ranges() {
    for ok in [json!({"mesh": 1, "lpi": 1}), json!({"mesh": 1000, "lpi": 500, "angle": 3600}), json!({"mesh": 110, "lpi": 30, "angle": -3600})] {
        assert!(run("screen.advice", ok.clone()).is_ok(), "{ok}");
    }
    for bad in [
        json!({}),
        json!({"mesh": 110}),
        json!({"mesh": null, "lpi": 45}),
        json!({"mesh": "230", "lpi": 45}),
        json!({"mesh": 0.999, "lpi": 45}),
        json!({"mesh": 1000.001, "lpi": 45}),
        json!({"mesh": 230, "lpi": 0.999}),
        json!({"mesh": 230, "lpi": 500.001}),
        json!({"mesh": 230, "lpi": 45, "angle": 3600.001}),
        json!({"mesh": 230, "lpi": 45, "angle": "22.5"}),
    ] {
        assert!(run("screen.advice", bad.clone()).is_err(), "{bad}");
    }
}

#[test]
fn advice_changes_just_past_each_edge() {
    // Mesh 240: a quarter is 60 lpi, a third is 80 lpi.
    assert!(codes(240.0, 60.0, 22.5).is_empty());
    assert_eq!(codes(240.0, 60.001, 22.5), ["lpiAboveRecommended"]);
    assert_eq!(codes(240.0, 80.0, 22.5), ["lpiAboveRecommended"]);
    assert_eq!(codes(240.0, 80.001, 22.5), ["lpiTooHigh"]);
    // Within 2 degrees of the threads (0 or 90, either way round) lines up with them.
    for clear in [2.0, 88.0, 92.0, -2.0] {
        assert!(codes(240.0, 45.0, clear).is_empty(), "{clear}");
    }
    for aligned in [0.0, 1.999, 88.001, 90.0, 180.0, -1.0, -90.0] {
        assert_eq!(codes(240.0, 45.0, aligned), ["angleAlignsWithThreads"], "{aligned}");
    }
}

#[test]
fn the_ink_library_names_every_ink_once() {
    let lib = run("screen.inkLibrary", json!({})).unwrap();
    let names: Vec<&str> = lib["inks"].as_array().unwrap().iter().map(|i| i["name"].as_str().unwrap()).collect();
    let mut unique = names.clone();
    unique.sort_unstable();
    unique.dedup();
    assert!(!names.is_empty() && unique.len() == names.len() && !unique.contains(&""), "{names:?}");
}
