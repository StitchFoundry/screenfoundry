//! The size limits of `screen.separateVector`: each one at its edge.

use serde_json::{Value, json};
use vectorcraft_color::{Color, Paint};
use vectorcraft_doc::{Appearance, Node};
use vectorcraft_geom::{Rect, shapes};

use crate::*;

/// A 200 × 200 pt document holding `n` separate squares, in a grid that keeps them apart up to
/// 400 of them. `style` may change each one.
fn squares(n: usize, style: impl Fn(usize, &mut Node)) -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 200, "height": 200})).unwrap();
    s.edit("Squares", |d, _| {
        let layer = d.layers.first().unwrap().id;
        for i in 0..n {
            let (x, y) = ((i % 20) as f64 * 10.0, (i / 20 % 20) as f64 * 10.0);
            let path = shapes::rectangle(Rect::new(x, y, x + 8.0, y + 8.0));
            let id = d.alloc_id();
            let mut node = Node::path(id, path, Appearance::basic(Paint::solid(Color::BLACK), Paint::None, 0.0));
            style(i, &mut node);
            d.insert(Some(layer), i, node).unwrap();
        }
        Ok(())
    })
    .unwrap();
    s
}

fn error(s: &mut Session, p: Value) -> String {
    s.execute("screen.separateVector", &p).unwrap_err().to_string()
}

#[test]
fn the_skipped_list_stops_at_fifty_but_the_total_counts_everything() {
    // A brush stroke cannot be separated; the black fill of the same square still can.
    for (n, listed) in [(50, 50), (51, 50)] {
        let mut s = squares(n, |_, node| {
            let mut a = Appearance::basic(Paint::solid(Color::BLACK), Paint::solid(Color::BLACK), 1.0);
            for item in &mut a.items {
                if let vectorcraft_doc::appearance::AppearanceItem::Stroke(st) = item {
                    st.brush = Some("Any".into());
                }
            }
            node.appearance = a.into();
        });
        let r = s.execute("screen.separateVector", &json!({"dpi": 25})).unwrap();
        assert_eq!(r["skipped"].as_array().unwrap().len(), listed, "{n} objects");
        assert_eq!(r["skippedTotal"], n);
    }
}

#[test]
fn at_most_sixty_four_see_through_shapes_are_screened() {
    let half = |_: usize, node: &mut Node| node.opacity = 0.5;
    let r = squares(64, half).execute("screen.separateVector", &json!({"dpi": 25})).unwrap();
    assert_eq!(r["films"].as_array().unwrap().len(), 1);
    let mut s = squares(65, half);
    let e = error(&mut s, json!({"dpi": 25}));
    assert!(e.contains("65") && e.contains("at most 64"), "{e}");
    // The way out the message names works.
    assert!(s.execute("screen.separateVector", &json!({"dpi": 25, "tones": false})).is_ok());
}

#[test]
fn more_than_ten_thousand_shapes_are_refused() {
    let e = error(&mut squares(10_001, |_, _| {}), json!({"dpi": 25}));
    assert!(e.contains("10001") && e.contains("at most 10000"), "{e}");
}

#[test]
fn art_with_more_colours_than_inks_asks_for_an_ink_list() {
    let distinct = |i: usize, node: &mut Node| {
        node.appearance = Appearance::basic(Paint::solid(Color::rgb(i as f32 / 16.0, 0.0, 0.0)), Paint::None, 0.0).into();
    };
    let r = squares(12, distinct).execute("screen.separateVector", &json!({"dpi": 25})).unwrap();
    assert_eq!(r["inks"].as_array().unwrap().len(), 12);
    let mut s = squares(13, distinct);
    let e = error(&mut s, json!({"dpi": 25}));
    assert!(e.contains("more than 12 colours"), "{e}");
    assert!(s.execute("screen.separateVector", &json!({"dpi": 25, "inks": [{"color": "#000000"}]})).is_ok());
}

#[test]
fn trap_pairs_are_limited_in_number_and_width() {
    let mut s = squares(1, |_, _| {});
    let inks = json!([{"name": "Black", "color": "#000000"}]);
    let pairs = |n: usize, mm: f64| json!({"dpi": 25, "inks": inks, "pairs": vec![json!({"spread": "Black", "under": "Black", "mm": mm}); n]});
    for ok in [pairs(0, 0.0), pairs(64, 0.0), pairs(1, 5.0)] {
        assert!(s.execute("screen.separateVector", &ok).is_ok(), "{ok}");
    }
    assert!(error(&mut s, pairs(65, 0.0)).contains("up to 64"));
    for mm in [-0.1, 5.1] {
        assert!(error(&mut s, pairs(1, mm)).contains("mm"), "{mm}");
    }
}
