//! Görüntü parçasının sayfada aranması, çizilmiş sahte sayfalarla.

use limit_akis::engine::{Engine, Host, base64};
use limit_akis::find::{Found, Gray, decode, find, unbase64};
use limit_akis::{bridge::Browser, flow::Step};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::time::Duration;

/// Yazıya benzeyen düğmeler: her biri kendi tohumundan ince çizgiler. k: ekran çözünürlüğü.
fn page(w: usize, h: usize, k: usize, buttons: &[(usize, usize, u32)]) -> Gray {
    let mut g = Gray { w: w * k, h: h * k, px: vec![246.0; w * k * h * k] };
    for &(bx, by, seed) in buttons {
        for y in 0..34 * k {
            for x in 0..120 * k {
                let (cx, cy) = (x / k, y / k);
                let edge = cx == 0 || cy == 0 || cx == 119 || cy == 33;
                let ink = (14..106).contains(&cx) && (10..24).contains(&cy) && (seed.wrapping_mul(2_654_435_761).rotate_left((cx as u32 / 3 * 7 + cy as u32 / 3 * 13) % 31) ^ (cx as u32 / 3 * 40_503)) % 5 < 2;
                g.px[(by * k + y) * w * k + bx * k + x] = if edge { 120.0 } else if ink { 40.0 } else { 225.0 };
            }
        }
    }
    g
}
fn cut(g: &Gray, x: usize, y: usize, w: usize, h: usize) -> Gray {
    Gray { w, h, px: (y..y + h).flat_map(|r| g.px[r * g.w + x..r * g.w + x + w].to_vec()).collect() }
}
fn png(g: &Gray) -> String {
    let mut out = vec![];
    let mut e = png::Encoder::new(&mut out, g.w as u32, g.h as u32);
    e.set_color(png::ColorType::Grayscale);
    e.write_header().unwrap().write_image_data(&g.px.iter().map(|p| *p as u8).collect::<Vec<_>>()).unwrap();
    base64(&out)
}
const THREE: [(usize, usize, u32); 3] = [(100, 80, 7), (400, 300, 19), (700, 500, 31)];

#[test]
fn finds_the_marked_button_among_others() {
    let g = page(1200, 700, 1, &THREE);
    let Some(Found::Hit(h)) = find(&g, &cut(&g, 396, 296, 128, 42)) else { panic!() };
    assert!((h.x - 396.0).abs() < 1.5 && (h.y - 296.0).abs() < 1.5, "{h:?}");
}

#[test]
fn a_screenshot_from_a_sharper_or_duller_screen_still_fits() {
    let (one, two) = (page(1200, 700, 1, &THREE), page(1200, 700, 2, &THREE));
    let Some(Found::Hit(h)) = find(&one, &cut(&two, 792, 592, 256, 84)) else { panic!("2x → 1x") };
    assert!((h.x - 396.0).abs() < 3.0 && (h.y - 296.0).abs() < 3.0, "{h:?}");
    let Some(Found::Hit(h)) = find(&two, &cut(&one, 396, 296, 128, 42)) else { panic!("1x → 2x") };
    assert!((h.x - 792.0).abs() < 5.0 && (h.y - 592.0).abs() < 5.0, "{h:?}");
}

#[test]
fn never_guesses() {
    let g = page(1200, 700, 1, &THREE);
    let other = page(1200, 700, 1, &[(400, 300, 77)]);
    assert!(matches!(find(&g, &cut(&other, 396, 296, 128, 42)), Some(Found::None(_))), "benzeyen başka düğme");
    let twins = page(1200, 700, 1, &[(100, 80, 7), (100, 300, 7)]);
    assert_eq!(find(&twins, &cut(&twins, 96, 76, 128, 42)), Some(Found::Many));
    assert_eq!(find(&g, &cut(&g, 10, 10, 60, 30)), None, "düz zemin");
}

/// Chrome'un çizdiği on düğme; "benzerleri" sayfasında aynı yerlerde Kaydet yerine Kapat, 5 saat yerine 8 saat gibi yazılar var.
#[test]
fn real_buttons_are_told_apart_by_a_single_letter() {
    let load = |n: &str| decode(&std::fs::read(format!("{}/tests/goruntu/{n}.png", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
    let (one, two, close, like) = (load("dugmeler"), load("dugmeler-2x"), load("dugmeler-yakin"), load("benzerleri"));
    for i in 0..10 {
        let part = |g: &Gray, k: f64| { let s = |v: usize| (v as f64 * k) as usize; cut(g, s(36), s(36 + i * 60), s(168), s(48)) };
        for (page, dpr, part) in [(&one, 1.0, part(&two, 2.0)), (&two, 2.0, part(&one, 1.0)), (&two, 2.0, part(&close, 2.5))] {
            let r = find(page, &part);
            assert!(matches!(r, Some(Found::Hit(h)) if (h.y / dpr - (36 + i * 60) as f64).abs() < 3.0 && (h.x / dpr - 36.0).abs() < 3.0), "{i}. düğme: {r:?}");
        }
        for part in [part(&one, 1.0), part(&two, 2.0)] {
            let r = find(&like, &part);
            assert!(matches!(r, Some(Found::None(_))), "{i}. düğme yokken: {r:?}");
        }
    }
}

#[test]
fn png_and_base64_round_trip() {
    let g = page(300, 200, 1, &[(20, 20, 3)]);
    let back = decode(&unbase64(&png(&g)).unwrap()).unwrap();
    assert_eq!((back.w, back.h), (300, 200));
    assert!(back.px.iter().zip(&g.px).all(|(a, b)| (a - b).abs() < 1.0));
    assert!(decode(b"png degil").is_none() && unbase64("??").is_none());
}

/// Parça ancak `after` kez kaydırınca görünür.
struct Screen { shots: [String; 2], after: usize, rolls: Cell<usize>, clicks: RefCell<Vec<Value>> }
impl Browser for Screen {
    fn call(&self, method: &str, p: Value) -> Result<Value, String> {
        Ok(match method {
            "screenshot" => json!({"png": self.shots[usize::from(self.rolls.get() >= self.after)]}),
            "click" => { self.clicks.borrow_mut().push(p); json!({}) }
            "eval" => {
                let js = p["js"].as_str().unwrap().rsplit_once("})()\n.").unwrap().1;
                if js.starts_with("roll") { self.rolls.set(self.rolls.get() + 1); }
                json!({"value": if js.starts_with("diag") { "{\"matches\":0}" } else if js.starts_with("width") { "600" } else if js.starts_with("at(") { "true" } else { "false" }})
            }
            _ => json!({}),
        })
    }
}
struct Quiet;
impl Host for Quiet {
    fn stopped(&self) -> bool { false }
    fn progress(&self, _: &str, _: u64) {}
    fn approve(&self, _: &str) -> bool { false }
    fn notify(&self, _: &str) {}
}

#[test]
fn step_scrolls_to_the_picture_and_clicks_its_spot() {
    let (empty, full) = (page(1200, 700, 1, &[(100, 80, 7)]), page(1200, 700, 1, &THREE));
    let s = Screen { shots: [png(&empty), png(&full)], after: 1, rolls: Cell::new(0), clicks: RefCell::default() };
    let part = png(&cut(&full, 396, 296, 128, 42));
    let run = |s: &Screen, steps: Value, ms| {
        let steps: Vec<Step> = serde_json::from_value(steps).unwrap();
        let mut e = Engine::new(s, &Quiet, 1);
        e.patience = Duration::from_millis(ms);
        let r = e.steps(&steps, "");
        (r, e.outcome)
    };
    let (r, _) = run(&s, json!([{"type": "waitImage", "image": part}, {"type": "click", "image": part, "spot": [0.25, 0.5]}]), 20_000);
    assert_eq!(r, Ok(()));
    // 1200 piksellik görüntü 600 CSS pikseli: (396 + 32) / 2, (296 + 21) / 2.
    let at = s.clicks.borrow()[0].clone();
    assert!((at["x"].as_f64().unwrap() - 214.0).abs() <= 2.0 && (at["y"].as_f64().unwrap() - 158.0).abs() <= 2.0, "{at}");
    // Bulunamayan parça hiçbir yere tıklamaz; raporda yalnız benzerlik vardır.
    let s = Screen { after: usize::MAX, ..s };
    s.clicks.borrow_mut().clear();
    let (_, o) = run(&s, json!([{"type": "click", "image": part}]), 300);
    assert_eq!((o.code, s.clicks.borrow().len()), ("image_not_found", 0));
    assert!(o.seen["score"].is_number(), "{}", o.seen);
}
