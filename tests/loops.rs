//! Döngü anlamları, sahte bir tarayıcıyla.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use limit_akis::bridge::{Browser, code_of};
use limit_akis::calc::{calc, show};
use limit_akis::engine::{End, Engine, Host, Outcome, Past, number};
use limit_akis::flow::{Flow, Step};
use limit_akis::import::{PROMPT, parse};
use limit_akis::run::{append, clock_due, csv, is_usage_limit, next, reset_due, today_at};
use limit_akis::{engine::run_flow, install::with_hook};
use limit_akis::{edit, lint, mcp, sets, when};
use serde_json::{Value, json};

/// "li": `items` tane öğe; "#next": `pages` kez var; "bad" seçicisi hiç yok.
#[derive(Default)]
struct Fake {
    items: usize,
    pages: Cell<usize>,
    fail_clicks: Cell<usize>,
    lost: Cell<bool>,
    js_clicks: Cell<usize>,
    asks: Cell<bool>,
    typed: RefCell<Vec<String>>,
    urls: RefCell<Vec<String>>,
    marks: RefCell<Vec<String>>,
}

impl Browser for Fake {
    fn call(&self, method: &str, p: Value) -> Result<Value, String> {
        let some = |v: Value| Ok(json!({"value": v.to_string()}));
        match method {
            "eval" => {
                let js = p["js"].as_str().unwrap();
                let call = js.rsplit_once("})()\n.").unwrap().1;
                let (name, args) = call.split_once('(').unwrap();
                let args: Value = serde_json::from_str(&format!("[{}]", args.strip_suffix(')').unwrap())).unwrap();
                match name {
                    "count" => some(json!(self.items)),
                    "mark" => {
                        self.marks.borrow_mut().push(args.to_string());
                        some(json!(args[1] != "bad"))
                    }
                    "arm" | "stamp" | "fresh" => some(json!(true)),
                    "asked" => some(json!(self.asks.get())),
                    "hasFile" => some(json!(self.items > 0)),
                    "filePart" => some(json!(true)),
                    "attach" => { self.typed.borrow_mut().push(args[1].as_str().unwrap().into()); some(json!(true)) }
                    "disarm" => some(json!(true)),
                    "dated" | "nudge" => some(json!(false)),
                    "attr" => some(json!(format!("https://x/{}", self.marks.borrow().len()))),
                    "choose" => some(json!(args[0] == "Ankara")),
                    "leaving" => some(json!(false)),
                    "missed" => some(json!(self.lost.get())),
                    "diag" => some(json!({"matches": 0})),
                    "cond" => some(json!(self.pages.get() > 0)),
                    _ => unreachable!(),
                }
            }
            "click" => {
                if p["js"] == true { self.js_clicks.set(self.js_clicks.get() + 1); }
                self.pages.set(self.pages.get().saturating_sub(1));
                if self.fail_clicks.get() > 0 {
                    self.fail_clicks.set(self.fail_clicks.get() - 1);
                    return Err("GIZLI".into());
                }
                Ok(json!({}))
            }
            "type" => Ok({ self.typed.borrow_mut().push(p["text"].as_str().unwrap().into()); json!({}) }),
            "navigate" => Ok({ self.urls.borrow_mut().push(p["url"].as_str().unwrap().into()); json!({}) }),
            "text" => Ok(json!({"text": format!(" metin{} ", self.marks.borrow().len())})),
            _ => Ok(json!({})),
        }
    }
}

struct Quiet(bool);
impl Host for Quiet {
    fn stopped(&self) -> bool { self.0 }
    fn progress(&self, _: &str, _: u64) {}
    fn approve(&self, _: &str) -> bool { false }
    fn notify(&self, _: &str) {}
}

fn go(f: &Fake, steps: Value) -> (Result<(), End>, Outcome) {
    let steps: Vec<Step> = serde_json::from_value(steps).unwrap();
    let mut e = Engine::new(f, &Quiet(false), 1);
    e.patience = Duration::ZERO;
    let r = e.steps(&steps, "");
    (r, e.outcome)
}

fn typ(v: &str) -> Value { json!({"type": "type", "selector": "#q", "value": v}) }

#[test]
fn list_inside_repeat_with_columns() {
    let f = Fake::default();
    let (r, _) = go(&f, json!([{"type": "repeat", "times": 2, "steps": [
        {"type": "forList", "items": "a;1\n\nb;2", "steps": [typ("{{oge.1}}-{{oge.2}}-{{sira}}")]}, typ("tur {{sira}}")]}]));
    assert_eq!(r, Ok(()));
    assert_eq!(*f.typed.borrow(), ["a-1-1", "b-2-2", "tur 1", "a-1-1", "b-2-2", "tur 2"]);
}

#[test]
fn for_each_targets_each_item_and_nests() {
    let f = Fake { items: 2, ..Fake::default() };
    let (r, o) = go(&f, json!([{"type": "forEach", "selector": "tr", "steps": [
        {"type": "forEach", "selector": "td", "item": true, "steps": [{"type": "save", "selector": "", "item": true, "name": "h"}]}]}]));
    assert_eq!(r, Ok(()));
    let m = f.marks.borrow();
    assert_eq!((m.len(), &*m[1], &*m[2]), (4, r#"[[["tr",0],["td",1]],"",null,false]"#, r#"[[["tr",1],["td",0]],"",null,false]"#));
    assert_eq!(o.out["h"], json!(["metin1", "metin2", "metin3", "metin4"]));
    assert!(!o.capped);
}

#[test]
fn caps_are_reported() {
    let f = Fake { items: 5, ..Fake::default() };
    let (r, o) = go(&f, json!([{"type": "forEach", "selector": "li", "max": 2, "steps": [typ("x")]}]));
    assert_eq!((r, o.capped, f.typed.borrow().len()), (Ok(()), true, 2));
}

#[test]
fn while_runs_until_condition_ends() {
    // Her turda iki tıklama var: alana odaklanma ve "sonraki".
    let f = Fake { pages: Cell::new(6), ..Fake::default() };
    let (r, o) = go(&f, json!([{"type": "while", "cond": {"kind": "exists", "value": "#next", "wait": 0}, "steps": [typ("s"), {"type": "click", "selector": "#next"}]}]));
    assert_eq!((r, o.capped, f.typed.borrow().len()), (Ok(()), false, 3));
}

#[test]
fn break_and_continue_affect_the_inner_loop_only() {
    let f = Fake { pages: Cell::new(9), ..Fake::default() };
    let (r, _) = go(&f, json!([{"type": "repeat", "times": 2, "steps": [
        {"type": "repeat", "times": 5, "steps": [typ("i"), {"type": "if", "cond": {"kind": "exists", "value": "x", "wait": 0}, "steps": [{"type": "break"}]}, typ("yok")]},
        typ("d"), {"type": "continue"}, typ("yok")]}]));
    assert_eq!(r, Ok(()));
    assert_eq!(*f.typed.borrow(), ["i", "d", "i", "d"]);
}

#[test]
fn retry_then_success_and_exhaustion() {
    let steps = json!([{"type": "retry", "times": 3, "steps": [{"type": "click", "selector": "#b"}]}]);
    let f = Fake { fail_clicks: Cell::new(2), ..Fake::default() };
    let (r, o) = go(&f, steps.clone());
    assert_eq!((r, &*o.step), (Ok(()), ""));
    let f = Fake { fail_clicks: Cell::new(3), ..Fake::default() };
    let (r, o) = go(&f, steps);
    assert_eq!((r, &*o.step), (Err(End::Fail("step_failed")), "1[3].1"));
}

#[test]
fn errors_skip_the_turn_or_stop_with_path_only() {
    let body = json!([typ("a"), {"type": "click", "selector": "bad"}, typ("yok")]);
    let f = Fake::default();
    let (r, o) = go(&f, json!([{"type": "repeat", "times": 3, "skipErrors": true, "steps": body}]));
    assert_eq!((r, o.skipped, f.typed.borrow().len()), (Ok(()), 3, 3));
    let (r, o) = go(&Fake::default(), json!([{"type": "repeat", "times": 3, "steps": body}]));
    assert_eq!((r, &*o.step), (Err(End::Fail("element_not_found")), "1[1].2"));
    assert_eq!(code_of("GIZLI"), "step_failed");
}

#[test]
fn stop_and_missing_approval_are_never_skipped() {
    let steps: Vec<Step> = serde_json::from_value(json!([{"type": "repeat", "times": 3, "skipErrors": true, "steps": [{"type": "sleep", "seconds": 60}]}])).unwrap();
    let f = Fake::default();
    assert_eq!(Engine::new(&f, &Quiet(true), 1).steps(&steps, ""), Err(End::Fail("cancelled")));
    let (r, _) = go(&f, json!([{"type": "repeat", "times": 3, "skipErrors": true, "steps": [{"type": "approve", "text": "?"}]}]));
    assert_eq!(r, Err(End::Fail("declined")));
}

#[test]
fn variables_are_encoded_in_urls_and_unknown_ones_fail() {
    let f = Fake::default();
    let (r, _) = go(&f, json!([{"type": "forList", "items": "a b&ş", "steps": [{"type": "goto", "url": "https://x/?q={{oge}}"}, {"type": "goto", "url": "{{oge}}"}]}, typ("{{oge}}")]));
    assert_eq!(r, Err(End::Fail("unknown_var")));
    assert_eq!(*f.urls.borrow(), ["https://x/?q=a%20b%26%C5%9F", "a b&ş"]);
}

#[test]
fn flows_of_the_first_version_still_load() {
    let f: Flow = serde_json::from_value(json!({"id": "a", "name": "n", "url": "u", "profile": "", "enabled": true, "confirm": false, "cooldownMin": 5, "keepTab": false, "steps": [
        {"type": "click", "selector": "#a", "x": 1, "y": 2.5, "label": "l"}, {"type": "type", "x": 1, "y": 2, "value": "v", "clear": true, "submit": false},
        {"type": "save", "name": "s", "selector": "p"}, {"type": "key", "key": "enter"}, {"type": "goto", "url": "u"}, {"type": "waitText", "text": "t"}, {"type": "sleep", "seconds": 2}]})).unwrap();
    assert_eq!((f.steps.len(), f.cooldown_min), (7, 5));
}

#[test]
fn only_the_usage_limit_triggers() {
    let said = |m: &str| is_usage_limit(&json!({"error": "rate_limit", "last_assistant_message": m}));
    assert!(said("You've hit your 5-hour limit · resets 7pm"));
    assert!(!said("Server is temporarily limiting requests (not your usage limit)"));
    assert!(!is_usage_limit(&json!({"error": "server_error"})));
}

#[test]
fn hook_is_added_once_and_removed_cleanly() {
    let s = json!({"model": "x", "hooks": {"StopFailure": [{"hooks": [{"command": "y"}]}], "Stop": [1]}});
    let once = with_hook(&s, Some("c # limit-akis-hook"));
    assert_eq!(with_hook(&once, Some("c # limit-akis-hook")), once);
    assert_eq!(once["hooks"]["StopFailure"].as_array().unwrap().len(), 2);
    assert_eq!(with_hook(&once, None), s);
}

#[test]
fn prompt_documents_every_step_and_its_example_is_valid() {
    let example = PROMPT.split("```json\n").nth(1).unwrap().split("```").next().unwrap();
    let f = parse(&format!("İşte akış:\n```json\n{example}```\nKolay gelsin")).unwrap();
    assert_eq!((f.daily_time(), f.confirm, f.enabled), (Some((9, 0)), true, false));
    let e = serde_json::from_value::<Step>(json!({"type": "?"})).unwrap_err().to_string();
    let kinds: Vec<_> = e.split('`').skip(3).step_by(2).collect();
    assert_eq!(kinds.len(), 25, "{e}");
    for k in kinds {
        assert!(PROMPT.contains(&format!("\"type\":\"{k}\"")), "promptta yok: {k}");
    }
    // Tablolardaki tek satırlık örnekler de geçerli olmalı.
    for ex in PROMPT.lines().filter(|l| l.starts_with('|')).flat_map(|l| l.split('`').skip(1).step_by(2)).filter(|c| c.starts_with("{\"type\"")) {
        let ex = ex.replace("[…]", "[{\"type\":\"back\"}]").replace("{…}", "{\"kind\":\"text\",\"value\":\"a\"}");
        let v: Value = serde_json::from_str(&ex).unwrap();
        let flow = json!({"name": "a", "url": "https://a", "steps": [{"type": "forList", "items": "a", "steps": [v]}]});
        assert!(parse(&flow.to_string()).is_ok(), "{ex}: {:?}", parse(&flow.to_string()).err());
    }
}

#[test]
fn import_explains_every_mistake_with_its_place() {
    let e = parse(&json!({"name": "a", "url": "javascript:1", "loop": 1, "steps": [
        {"type": "click"}, {"type": "zıpla"}, {"type": "break"}, {"type": "click", "text": "x", "item": true}, {"type": "goto", "url": "file:///etc"},
        {"type": "repeat", "times": 2, "steps": [{"type": "type", "text": "a", "value": "{{oge}} {{sira}}", "hiz": 3}]}]}).to_string()).unwrap_err();
    for (at, what) in [("url", "http"), ("loop", "alan"), ("steps[0]", "gerekli"), ("steps[1]", "zıpla"), ("steps[2]", "döngüde"), ("steps[3]", "forEach"), ("steps[4].url", "http"), ("steps[5].steps[0].hiz", "alan"), ("steps[5].steps[0]", "{{oge}}")] {
        assert!(e.iter().any(|l| l.starts_with(&format!("{at}:")) && l.contains(what)), "{at} yok: {e:#?}");
    }
    assert_eq!(e.len(), 9, "{e:#?}");
    assert!(parse("merhaba").is_err());
}

#[test]
fn unfilled_values_never_reach_the_page() {
    let f = parse(&json!({"name": "a", "url": "https://a", "steps": [{"type": "type", "text": "Ad", "value": "DOLDUR: adın"}]}).to_string()).unwrap();
    let fake = Fake::default();
    let o = run_flow(&fake, &Quiet(false), &f, Value::Null, true);
    assert_eq!((o.code, fake.typed.borrow().len()), ("needs_value", 0));
}

#[test]
fn clock_runs_once_per_period() {
    let flow = |every: u64, at: &str| -> Flow { serde_json::from_value(json!({"id": "a", "name": "a", "url": "u", "steps": [], "everyMin": every, "dailyAt": at})).unwrap() };
    let nine = today_at(1_798_274_495_745, 9, 0);
    let (min, day) = (60_000, 86_400_000);
    assert!(clock_due(&flow(0, "09:00"), nine - day, nine + min));
    assert!(!clock_due(&flow(0, "09:00"), nine + 1, nine + min), "bugün çalıştı");
    assert!(!clock_due(&flow(0, "09:00"), nine - day, nine - min), "saati gelmedi");
    assert!(clock_due(&flow(5, ""), nine, nine + 5 * min) && !clock_due(&flow(5, ""), nine, nine + 4 * min));
    assert!(!clock_due(&flow(0, "25:00"), 0, nine));
}

#[test]
fn masking_hides_values_and_survives_reordering() {
    let f = parse(&json!({"name": "a", "url": "https://a", "steps": [
        {"type": "type", "text": "Ad", "value": "SIR1"}, {"type": "forList", "items": "SIR2\nSIR3", "steps": [{"type": "type", "text": "Q", "value": "{{oge}}", "label": "SAYFA"}]}]}).to_string()).unwrap();
    let mut m = edit::masked(&f);
    let text = m.to_string();
    assert!(!text.contains("SIR") && !text.contains("SAYFA") && text.contains("{{oge}}"), "{text}");
    m["steps"].as_array_mut().unwrap().reverse();
    assert!(edit::unmask(&mut m["steps"], Some(&f)));
    assert_eq!((&m["steps"][0]["items"], &m["steps"][1]["value"]), (&json!("SIR2\nSIR3"), &json!("SIR1")));
    assert!(!edit::unmask(&mut json!([{"type": "type", "value": "[[gizli:9]]"}]), Some(&f)));
}

#[test]
fn paths_lead_to_the_step() {
    let s = json!([{"type": "repeat", "steps": [{"type": "back"}, {"type": "if", "steps": [{"type": "break"}], "otherwise": [{"type": "reload"}]}]}]);
    let kind = |p: &str| edit::at(&s, p).map(|s| s["type"].as_str().unwrap().to_string());
    assert_eq!((kind("1[3].1").as_deref(), kind("1[3].2.1").as_deref(), kind("1[12].2.değilse.1").as_deref(), kind("4")), (Some("back"), Some("break"), Some("reload"), None));
}

#[test]
fn recovered_errors_are_kept_for_the_report() {
    let (_, o) = go(&Fake::default(), json!([{"type": "repeat", "times": 2, "skipErrors": true, "steps": [{"type": "click", "selector": "bad"}]}]));
    assert_eq!(o.errors[1], json!({"step": "1[2].1", "code": "element_not_found", "seen": {"matches": 0}}));
    assert_eq!((o.code, o.trace.len()), ("", 3));
}

#[test]
fn mcp_speaks_the_protocol() {
    let ask = |m: &str, p: Value| mcp::answer(&json!({"jsonrpc": "2.0", "id": 1, "method": m, "params": p}));
    assert_eq!(ask("initialize", json!({"protocolVersion": "2025-03-26"})).unwrap()["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(ask("tools/list", json!({})).unwrap()["result"]["tools"].as_array().unwrap().len(), 9);
    assert_eq!(ask("yok", json!({})).unwrap()["error"]["code"], -32601);
    assert!(mcp::answer(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).is_none());
}

#[test]
fn lint_finds_the_usual_loop_mistakes_and_accepts_the_prompt_example() {
    let w = |s: Value| lint::warnings(&s).iter().map(|w| w["path"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let example = PROMPT.split("```json\n").nth(1).unwrap().split("```").next().unwrap();
    assert_eq!(w(serde_json::from_str::<Value>(example).unwrap()["steps"].clone()), [""; 0]);
    assert_eq!(w(json!([{"type": "forEach", "selector": "tr", "steps": [{"type": "click", "text": "Aç"}]}])), ["1"]);
    assert_eq!(w(json!([{"type": "repeat", "times": 9, "steps": [{"type": "if", "cond": {}, "steps": [{"type": "click", "text": "Sonraki"}], "otherwise": []}]}])), ["1"]);
    assert_eq!(w(json!([{"type": "while", "cond": {}, "steps": [{"type": "save", "selector": "p", "name": "a"}]}])), ["1"]);
    assert_eq!(w(json!([{"type": "retry", "steps": [{"type": "click", "text": "Mesajı Gönder"}]}])), ["1.1", "1.1"]);
    assert_eq!(w(json!([{"type": "approve", "text": "?"}, {"type": "click", "text": "Sil"}, {"type": "click", "text": "Silgi"}])), [""; 0]);
}

#[test]
fn stats_expose_silent_loop_failures() {
    let steps = json!([{"type": "forEach", "selector": "li", "max": 2, "steps": [{"type": "key", "key": "tab"}]}]);
    let run = |items| { let (_, o) = go(&Fake { items, ..Fake::default() }, steps.clone()); Value::from(o.stats) };
    let s = run(5);
    assert_eq!((&s["1"]["turns"], &s["1"]["hitMax"], &s["1.1"]["runs"]), (&json!(2), &json!(1), &json!(2)));
    let said = |s: &Value, c: Value| lint::findings(&steps, s, &c).iter().map(|f| f["finding"].as_str().unwrap().to_string()).collect::<String>();
    assert!(said(&s, json!([])).contains("sınırında"));
    assert!(said(&run(0), json!([])).contains("hiç tur dönmedi"));
    assert!(said(&s, json!([{"name": "a", "rows": 3, "empty": 0}, {"name": "b", "rows": 2, "empty": 1}])).contains("kaymış"));
}

/// Alan türüne uygun örnek değerler.
fn samples(set: &Value) -> Value {
    set["fields"].as_array().unwrap().iter().map(|f| {
        let v = match f["kind"].as_str().unwrap() {
            "url" => "https://ornek.com/a", "list" => "tr", "item" => "td", "css" => "#a", "text" => "Yazı", "number" => "7", "time" => "08:30",
            "value" => "SIR", "area" => "https://a.com;1\nhttps://b.com;2", k => panic!("bilinmeyen alan türü {k}"),
        };
        (f["key"].as_str().unwrap().to_string(), json!(v))
    }).collect::<serde_json::Map<_, _>>().into()
}

fn all_sets() -> Vec<Value> {
    sets::catalog().as_array().unwrap().iter().flat_map(|s| s["items"].as_array().unwrap().clone()).collect()
}

#[test]
fn every_set_is_valid_filled_and_without_warnings() {
    let all = all_sets();
    let ids: std::collections::BTreeSet<_> = all.iter().map(|s| s["id"].as_str().unwrap()).collect();
    assert!(all.len() >= 40 && ids.len() == all.len());
    for s in &all {
        let id = s["id"].as_str().unwrap();
        let f = sets::fill(id, &samples(s), false).unwrap_or_else(|e| panic!("{id}: {e:?}"));
        let v = serde_json::to_value(&f).unwrap();
        assert!(!v.to_string().contains("<<") && !v.to_string().contains("DOLDUR"), "{id}: {v}");
        let real: Vec<_> = lint::warnings(&v["steps"]).into_iter().filter(|w| !w["warning"].as_str().unwrap().ends_with("sayfayı değiştirmiyorsa sorun yok.")).collect();
        assert!(real.is_empty(), "{id}: {real:?}");
        assert!(f.daily_at.is_empty() || f.daily_time().is_some(), "{id}");
        // Kullanılmayan alan kullanıcıya boşuna sorulur.
        for field in s["fields"].as_array().unwrap() {
            let mut other = samples(s);
            let key = field["key"].as_str().unwrap();
            other[key] = match field["kind"].as_str().unwrap() { "number" => json!("8"), "time" => json!("10:10"), "url" => json!("https://baska.com"), _ => json!("baska") };
            assert_ne!(serde_json::to_value(sets::fill(id, &other, false).unwrap()).unwrap(), v, "{id}: {key} kullanılmıyor");
        }
        // Zorunlu olmayanlar boşken de geçerli; sormadan çalışan akış yalnız okur.
        let few: serde_json::Map<_, _> = samples(s).as_object().unwrap().iter().filter(|(k, _)| s["fields"].as_array().unwrap().iter().any(|f| f["key"] == k.as_str() && f["optional"] != true)).map(|(k, v)| (k.clone(), v.clone())).collect();
        let f = sets::fill(id, &few.into(), false).unwrap_or_else(|e| panic!("{id}: {e:?}"));
        assert!(f.confirm || !lint::has(&serde_json::to_value(&f.steps).unwrap(), &["click", "type", "key"]), "{id} sormadan işlem yapıyor");
    }
}

#[test]
fn set_fields_are_checked_and_private_ones_can_wait() {
    let e = sets::fill("form-tek", &json!({"url": "ornek.com", "yok": "1"}), false).unwrap_err().join("\n");
    for part in ["yok:", "url:", "http", "f1:", "v1:"] { assert!(e.contains(part), "{e}"); }
    let f = sets::fill("form-tek", &json!({"url": "https://a", "f1": "Ad"}), true).unwrap();
    assert!(serde_json::to_string(&f.steps).unwrap().contains("DOLDUR: 1. değer"));
    // Konan değer kendi başına bir alan sanılmaz.
    let f = sets::fill("form-tek", &json!({"url": "https://a", "f1": "Ad", "v1": "<<f1>>\"}"}), false).unwrap();
    assert_eq!(serde_json::to_value(&f.steps).unwrap()[0]["value"], "<<f1>>\"}");
    assert!(sets::fill("izle-cikinca", &json!({"url": "https://a", "yazi": "x", "dk": "0"}), false).is_err());
}

#[test]
fn numbers_are_read_the_way_people_write_them() {
    for (t, n) in [("1.234,50 TL", 1234.5), ("£51.77", 51.77), ("1,234.5", 1234.5), ("1 299 ₺", 1299.0), ("₺1.299", 1299.0), ("0.125", 0.125), ("1.234.567", 1234567.0), ("Fiyat: 12,5.", 12.5), ("-3 derece", -3.0), ("2024-05", 2024.0), ("7", 7.0)] {
        assert_eq!(number(t), Some(n), "{t}");
    }
    assert_eq!(number("yok"), None);
}

struct Said(RefCell<Vec<String>>);
impl Host for Said {
    fn stopped(&self) -> bool { false }
    fn progress(&self, _: &str, _: u64) {}
    fn approve(&self, _: &str) -> bool { true }
    fn notify(&self, t: &str) { self.0.borrow_mut().push(t.into()) }
}

#[test]
fn changed_compares_the_same_row_with_the_previous_run() {
    let f: Flow = serde_json::from_value(json!({"id": "a", "name": "a", "url": "u", "steps": [{"type": "forList", "items": "a\nb", "steps": [
        {"type": "save", "selector": "p", "name": "f"}, {"type": "if", "cond": {"kind": "changed", "value": "f"}, "steps": [{"type": "notify", "text": "{{oge}}:{{f}}"}]}]}]})).unwrap();
    let h = Said(RefCell::default());
    let run = |prev| run_flow(&Fake::default(), &h, &f, prev, true);
    let o = run(Value::Null);
    assert!(o.ok && h.0.borrow().is_empty(), "ilk çalışmada değişiklik yok");
    run(o.memory.clone().into());
    assert!(h.0.borrow().is_empty());
    let mut prev = o.memory;
    prev["f|b|"] = json!("eski");
    run(prev.into());
    assert_eq!(*h.0.borrow(), ["b:metin2"]);
}

#[test]
fn below_and_above_compare_and_reject_text() {
    let run = |v: &str| { let f = Fake::default(); let (r, _) = go(&f, json!([{"type": "if", "cond": {"kind": "below", "value": v, "than": "1.000"}, "steps": [typ("az")], "otherwise": [typ("çok")]}])); (r, f.typed.take()) };
    assert_eq!(run("999,9 TL"), (Ok(()), vec!["az".to_string()]));
    assert_eq!(run("1.000 TL"), (Ok(()), vec!["çok".to_string()]));
    assert_eq!(run("yok").0, Err(End::Fail("not_a_number")));
}

#[test]
fn history_rows_stay_aligned() {
    let mut h = Value::Null;
    let add = |h: &mut Value, v: Value, at| append(h, v.as_object().unwrap(), at);
    add(&mut h, json!({"a": ["1", "2"], "b": ["x"]}), 10);
    add(&mut h, json!({"a": ["3"], "zaman": ["site"]}), 20);
    assert_eq!(h, json!({"zaman": [10, 10, 20], "a": ["1", "2", "3"], "b": ["x", "", ""], "zaman (site)": ["", "", "site"]}));
}

#[test]
fn new_conditions_are_checked_on_import() {
    let flow = |cond: Value| parse(&json!({"name": "a", "url": "https://a", "steps": [{"type": "save", "selector": "p", "name": "f"}, {"type": "if", "cond": cond, "steps": [{"type": "back"}]}]}).to_string());
    assert!(flow(json!({"kind": "changed", "value": "f"})).is_ok() && flow(json!({"kind": "changed", "value": "g"})).is_err());
    assert!(flow(json!({"kind": "below", "value": "{{f}}", "than": "5"})).is_ok() && flow(json!({"kind": "below", "value": "{{f}}"})).is_err());
}

#[test]
fn skipped_turns_leave_blank_cells_instead_of_shifting_rows() {
    let save = |s: &str, n: &str| json!({"type": "save", "selector": s, "name": n});
    let f = Fake { fail_clicks: Cell::new(1), ..Fake::default() };
    let (r, o) = go(&f, json!([{"type": "repeat", "times": 2, "skipErrors": true, "steps": [save("p", "a"), {"type": "click", "selector": "#x"}, save("p", "b")]}]));
    assert_eq!((r, &o.out["a"], &o.out["b"]), (Ok(()), &json!(["metin1", "metin3"]), &json!(["", "metin5"])));
}

#[test]
fn a_click_the_page_never_received_is_repeated_once() {
    let step = json!([{"type": "click", "selector": "#a"}]);
    for (lost, again) in [(false, 0), (true, 1)] {
        let f = Fake { lost: Cell::new(lost), ..Fake::default() };
        assert_eq!((go(&f, step.clone()).0, f.js_clicks.get()), (Ok(()), again));
    }
}

#[test]
fn a_lost_hook_returns_only_while_installed() {
    use std::{fs, process::{Command, Stdio}};
    let dir = std::env::temp_dir().join(format!("limit-akis-heal-{}", std::process::id()));
    let (root, conf) = (dir.join("kok"), dir.join("ayar"));
    fs::create_dir_all(root.join("bin")).unwrap();
    fs::create_dir_all(&conf).unwrap();
    fs::write(root.join(format!("bin/limit-akis{}", std::env::consts::EXE_SUFFIX)), "").unwrap();
    let file = conf.join("settings.json");
    let start = || {
        let s = Command::new(env!("CARGO_BIN_EXE_limit-akis")).arg("mcp").env("LIMIT_AKIS_DIR", &root).env("CLAUDE_CONFIG_DIR", &conf).stdin(Stdio::null()).status().unwrap();
        assert!(s.success());
        fs::read_to_string(&file).unwrap()
    };
    fs::write(&file, r#"{"model":"x"}"#).unwrap();
    assert_eq!(start(), r#"{"model":"x"}"#, "kurulu değilken dokunulmaz");
    fs::write(root.join("hook-acik"), "").unwrap();
    let healed = start();
    assert!(healed.contains("limit-akis-hook") && healed.contains("\"model\""));
    assert_eq!(start(), healed, "yerindeyken dokunulmaz");
    fs::write(&file, "bozuk").unwrap();
    assert_eq!(start(), "bozuk", "okunamayan ayara dokunulmaz");
    assert_eq!(fs::read_to_string(root.join("onarim.log")).unwrap().lines().count(), 1);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn saved_links_are_visited_one_by_one_and_summed() {
    let f = Fake { items: 2, ..Fake::default() };
    let (r, o) = go(&f, json!([
        {"type": "forEach", "selector": "li", "steps": [{"type": "save", "selector": "a", "item": true, "attr": "href", "name": "adres"}, {"type": "save", "selector": "b", "temp": true, "name": "ad"}]},
        {"type": "forSaved", "name": "adres", "steps": [{"type": "goto", "url": "{{oge}}"}, {"type": "calc", "name": "n", "formula": "{{n}} + {{sira}} * 1,5", "keep": true}]}]));
    assert_eq!((r, f.urls.take()), (Ok(()), vec!["https://x/1".to_string(), "https://x/3".into()]));
    assert_eq!(Value::from(o.out), json!({"adres": ["https://x/1", "https://x/3"], "n": ["1.5", "4.5"]}));
    assert_eq!(go(&f, json!([{"type": "forSaved", "name": "yok", "steps": [typ("a")]}])).0, Err(End::Fail("no_data")));
}

#[test]
fn another_flows_rows_come_with_their_columns() {
    let flow: Flow = serde_json::from_value(json!({"id": "a", "name": "a", "url": "u", "steps": [{"type": "forSaved", "name": "ad", "flow": "Kaynak", "steps": [typ("{{oge}}={{oge.tutar}}")]}]})).unwrap();
    let past = Past { tables: json!({"Kaynak": {"ad": ["x", "", "y"], "tutar": ["1", "2", "3"]}}), ..Past::default() };
    let f = Fake::default();
    assert!(run_flow(&f, &Quiet(false), &flow, past, true).ok);
    assert_eq!(*f.typed.borrow(), ["x=1", "y=3"]);
}

#[test]
fn new_records_are_done_once_and_retried_after_a_failure() {
    let flow: Flow = serde_json::from_value(json!({"id": "a", "name": "a", "url": "u", "steps": [{"type": "repeat", "times": 2, "skipErrors": true, "steps": [
        {"type": "save", "selector": "p", "temp": true, "name": "k"}, {"type": "if", "cond": {"kind": "new", "value": "k"}, "steps": [{"type": "click", "selector": "#x"}]}]}]})).unwrap();
    let run = |fails, seen: Vec<(String, String)>| run_flow(&Fake { fail_clicks: Cell::new(fails), ..Fake::default() }, &Quiet(false), &flow, Past { seen: seen.into_iter().collect(), ..Past::default() }, true);
    let k = |n: u32| ("k".to_string(), format!("metin{n}"));
    let o = run(1, vec![]);
    assert_eq!((o.skipped, o.done, o.out.len()), (1, vec![k(3)], 0), "hata veren kayıt işlenmiş sayılmaz");
    assert_eq!(run(0, vec![k(1)]).done, [k(2)]);
}

#[test]
fn formulas() {
    let var = |n: &str| match n { "a" => Ok(2.0), _ => Err("unknown_var") };
    for (t, n) in [("1 + 2 * 3", 7.0), ("(1+2)*3", 9.0), ("-{{a}} - -1", -1.0), ("10/4/{{ a }}", 1.25), ("1.000 * 1,5", 1500.0)] {
        assert_eq!(calc(t, var), Ok(n), "{t}");
    }
    for t in ["", "1 +", "1 2", "(1", "{{a", "x", &"(".repeat(9_999)] { assert_eq!(calc(t, var), Err("bad_formula"), "{t}"); }
    assert_eq!(calc("{{b}}", var), Err("unknown_var"));
    assert_eq!([show(1234.5), show(1.005), show(-0.001), show(0.1 + 0.2)], ["1234.5", "1", "0", "0.3"]);
    assert_eq!(go(&Fake::default(), json!([{"type": "calc", "name": "a", "formula": "1/0"}])).0, Err(End::Fail("not_a_number")));
}

#[test]
fn dates_and_working_hours() {
    let t = today_at(1_798_274_495_745, 14, 5); // 26.12.2026, cumartesi
    let v = |n: &str| when::value(n, t);
    assert_eq!([v("bugun"), v("bugun - 26"), v("bugun+6|yyyy-aa-gg"), v("saat"), v("bugunku"), v("bugun7")].map(Option::unwrap_or_default), ["26.12.2026", "30.11.2026", "2027-01-01", "14:05", "", ""]);
    let due = |days: Value, hours: &str, now| clock_due(&serde_json::from_value(json!({"id": "a", "name": "a", "url": "u", "steps": [], "everyMin": 1, "days": days, "hours": hours})).unwrap(), 0, now);
    assert!(due(json!([]), "", t) && due(json!([6]), "14:00-15:00", t));
    assert!(!due(json!([1, 2, 3, 4, 5]), "", t) && !due(json!([]), "09:00-14:05", t));
    assert!(due(json!([]), "22:00-06:00", today_at(t, 23, 0)) && !due(json!([]), "22:00-06:00", t));
}

#[test]
fn a_menu_without_the_option_fails_clearly() {
    let pick = |v: &str| go(&Fake::default(), json!([{"type": "select", "text": "Şehir", "value": v}])).0;
    assert_eq!((pick("Ankara"), pick("Yok")), (Ok(()), Err(End::Fail("option_not_found"))));
}

#[test]
fn import_checks_the_new_steps() {
    let bad = |s: Value| parse(&json!({"name": "a", "url": "https://a", "steps": [s]}).to_string()).is_err();
    assert!(bad(json!({"type": "forSaved", "name": "x", "steps": [{"type": "back"}]})) && !bad(json!({"type": "forSaved", "name": "x", "flow": "B", "steps": [{"type": "goto", "url": "{{oge}}"}]})));
    assert!(bad(json!({"type": "calc", "name": "n", "formula": "{{m}} + 1"})) && bad(json!({"type": "calc", "name": "n", "formula": "1 +"})) && !bad(json!({"type": "calc", "name": "n", "formula": "{{n}} + 1"})));
    assert!(bad(json!({"type": "if", "cond": {"kind": "new", "value": "k"}, "steps": [{"type": "back"}]})));
    assert!(!bad(json!({"type": "goto", "url": "https://a/?d={{bugun-1|yyyy-aa-gg}}"})) && bad(json!({"type": "goto", "url": "https://a/{{dun}}"})));
    let top = |k: &str, v: Value| { let mut f = json!({"name": "a", "url": "https://a", "steps": [{"type": "back"}]}); f[k] = v; parse(&f.to_string()).is_err() };
    assert!(top("days", json!([8])) && top("hours", json!("9-18")) && !top("days", json!([1, 7])) && !top("hours", json!("09:00-18:00")));
}

#[test]
fn reset_times_are_read_or_refused() {
    let now = today_at(1_798_274_495_745, 14, 5); // 26.12.2026, cumartesi
    let at = |days: u64, h, m| Some(today_at(now + days * 86_400_000, h, m));
    for (t, want) in [
        ("You've hit your 5-hour limit · resets 7pm", at(0, 19, 0)), ("limit · resets 7:30pm (Europe/Istanbul)", at(0, 19, 30)), ("resets 10am", at(1, 10, 0)), ("resets 12am", at(1, 0, 0)),
        ("resets at 16:20.", at(0, 16, 20)), ("resets Dec 28 at 3pm", at(2, 15, 0)), ("resets Dec 28, 3:15 pm (UTC)", at(2, 15, 15)), ("resets Jan 2, 2027, 9am", at(7, 9, 0)),
        ("resets Mon 9am", at(2, 9, 0)), ("resets in 2h 5m", Some(now + 125 * 60_000)), ("resets in 3 hours", Some(now + 180 * 60_000)),
        ("resets soon", None), ("resets 7", None), ("resets 25:00", None), ("resets 13pm", None), ("limit", None), ("", None),
    ] {
        assert_eq!(when::reset(t, now), want, "{t}");
    }
    let r = json!([now]);
    assert!(!reset_due(&r, 0, now) && reset_due(&r, 0, now + 60_000) && !reset_due(&r, now + 60_000, now + 120_000));
}

#[test]
fn the_hook_stores_only_the_reset_time() {
    use std::{fs, io::Write, process::{Command, Stdio}};
    let dir = std::env::temp_dir().join(format!("limit-akis-reset-{}", std::process::id()));
    fs::create_dir_all(dir.join("data")).unwrap();
    fs::write(dir.join("data/flows.json"), json!([{"id": "a", "name": "a", "url": "u", "onReset": true, "steps": []}]).to_string()).unwrap();
    for _ in 0..2 {
        let mut c = Command::new(env!("CARGO_BIN_EXE_limit-akis")).arg("tetik").env("LIMIT_AKIS_DIR", &dir).env("LIMIT_AKIS_QUIET", "1").stdin(Stdio::piped()).spawn().unwrap();
        c.stdin.take().unwrap().write_all(br#"{"error":"rate_limit","last_assistant_message":"GIZLI You've hit your limit \u00b7 resets in 3h"}"#).unwrap();
        assert!(c.wait().unwrap().success());
    }
    let v: Vec<u64> = serde_json::from_str(&fs::read_to_string(dir.join("data/limit.json")).unwrap()).unwrap();
    assert_eq!(v.len(), 1, "aynı limit bir kez");
    assert!(!dir.join("data/runs.json").exists());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn text_parts_old_values_and_text_conditions() {
    let save = |after: &str, before: &str| json!({"type": "save", "selector": "p", "name": "a", "after": after, "before": before});
    let out = |s: Value| { let (r, o) = go(&Fake::default(), json!([s])); (r, o.out.get("a").cloned()) };
    assert_eq!(out(save("met", "1")), (Ok(()), Some(json!(["in"]))));
    assert_eq!(out(save("yok", "")).0, Err(End::Fail("no_match")));
    let f: Flow = serde_json::from_value(json!({"id": "a", "name": "a", "url": "u", "steps": [save("", ""), {"type": "notify", "text": "[{{onceki.a}}] {{a}}"},
        {"type": "if", "cond": {"kind": "has", "value": "{{a}}", "than": "METİN"}, "steps": [{"type": "notify", "text": "var"}]}, {"type": "if", "cond": {"kind": "hasNot", "value": "{{a}}", "than": "METİN"}, "steps": [{"type": "notify", "text": "yok"}]}]})).unwrap();
    let h = Said(RefCell::default());
    let o = run_flow(&Fake::default(), &h, &f, Value::Null, true);
    run_flow(&Fake::default(), &h, &f, Value::from(o.memory), true);
    assert_eq!(*h.0.borrow(), ["[] metin1", "var", "[metin1] metin1", "var"]);
}

#[test]
fn csv_is_safe_to_open() {
    let t = csv(&json!({"zaman": [today_at(1_798_274_495_745, 9, 5)], "a;b": ["=1+1", "x\"y"]}));
    assert_eq!(t, "\u{feff}\"zaman\";\"a;b\"\r\n\"26.12.2026 09:05\";\"'=1+1\"\r\n\"\";\"x\"\"y\"");
}

#[test]
fn an_unanswered_dialog_stops_the_step() {
    let f = Fake { asks: Cell::new(true), ..Fake::default() };
    let click = json!([{"type": "click", "text": "Sil"}]);
    assert_eq!(go(&f, click).0, Err(End::Fail("dialog")));
    let with = |d: &str| parse(&json!({"name": "a", "url": "https://a", "steps": [{"type": "click", "text": "Sil", "dialog": d}]}).to_string());
    assert!(with("ok").is_ok() && with("evet").unwrap_err()[0].contains("dialog"));
}

#[test]
fn uploads_come_only_from_their_folder() {
    let dir = std::env::temp_dir().join(format!("limit-akis-yukle-{}", std::process::id()));
    let up = dir.join("yuklenecekler");
    std::fs::create_dir_all(&up).unwrap();
    std::fs::write(dir.join("gizli.pdf"), "x").unwrap();
    for f in ["Eski.pdf", ".sakli.pdf", "Rapor 1.PDF", "not.txt"] { std::fs::write(up.join(f), f).unwrap(); }
    let old = std::time::SystemTime::now() - Duration::from_secs(900);
    std::fs::File::options().write(true).open(up.join("Eski.pdf")).unwrap().set_modified(old).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.join("gizli.pdf"), up.join("yol.pdf")).unwrap();
    let get = |n: &str| limit_akis::store::upload_from(&up, n).map(|(n, _)| n);
    assert_eq!([get("*.pdf"), get("eski.pdf"), get("E*.p*f"), get("not*")], ["Rapor 1.PDF", "Eski.pdf", "Eski.pdf", "not.txt"].map(|s| Ok(s.to_string())));
    for bad in ["../gizli.pdf", "gizli.pdf", "yol.pdf", ".sakli.pdf", "*.docx", "", "/etc/hosts"] { assert_eq!(get(bad), Err("no_file"), "{bad}"); }
    std::fs::remove_dir_all(&dir).unwrap();
    let ok = |v: &str| parse(&json!({"name": "a", "url": "https://a", "steps": [{"type": "upload", "value": v}]}).to_string()).is_ok();
    assert!(ok("*.pdf") && !ok("/etc/hosts") && !ok(""));
}

#[test]
fn every_set_text_has_english() {
    let en = sets::english();
    let mut missing = vec![];
    let mut need = |v: &Value| if let Some(t) = v.as_str() && en[t].as_str().is_none_or(str::is_empty) { missing.push(t.to_string()) };
    for s in sets::catalog().as_array().unwrap() {
        need(&s["name"]);
        need(&s["about"]);
        for i in s["items"].as_array().unwrap() {
            need(&i["name"]);
            need(&i["about"]);
            for f in i["fields"].as_array().unwrap() { need(&f["label"]); need(&f["hint"]); }
        }
    }
    assert!(missing.is_empty(), "{missing:#?}");
}

#[test]
fn a_step_that_is_off_is_skipped_with_its_inside() {
    let f = Fake { items: 2, ..Fake::default() };
    let (r, ..) = go(&f, json!([{"type": "type", "text": "Ad", "value": "a"}, {"type": "click", "selector": "bad", "off": true},
        {"type": "repeat", "times": 2, "off": true, "steps": [{"type": "type", "text": "Ad", "value": "b"}]}, {"type": "type", "text": "Ad", "value": "c"}]));
    assert_eq!((r, f.typed.borrow().clone()), (Ok(()), vec!["a".to_string(), "c".into()]));
    let flow = |steps: Value| parse(&json!({"name": "a", "url": "https://a", "steps": steps}).to_string());
    // Alan kaybolmaz; açık adımda hiç yazılmaz.
    let two = flow(json!([{"type": "back", "off": true}, {"type": "back"}])).unwrap();
    assert_eq!(serde_json::to_value(&two.steps).unwrap(), json!([{"off": true, "type": "back"}, {"type": "back"}]));
    // Boş yeri kalan kapalı adım akışı durdurmaz; kaydı da sonraki adıma sayılmaz.
    let gap = |off: bool| limit_akis::engine::unfilled(&flow(json!([{"type": "repeat", "times": 1, "steps": [{"type": "back"}, {"type": "type", "text": "Ad", "value": "DOLDUR: ad", "off": off}]}])).unwrap());
    assert_eq!((gap(true), gap(false)), (false, true));
    let uses = |off: bool| flow(json!([{"type": "save", "text": "Fiyat", "name": "k", "off": off}, {"type": "notify", "text": "{{k}}"}])).is_ok();
    assert_eq!((uses(true), uses(false)), (false, true));
}

#[test]
fn the_next_run_is_what_the_clock_will_do() {
    let noon = today_at(1_798_274_495_745, 12, 0); // 26.12.2026, cumartesi
    let (min, day) = (60_000, 86_400_000);
    let at = |f: Value, last: u64| {
        let mut all = json!({"id": "a", "name": "a", "url": "u", "steps": []});
        all.as_object_mut().unwrap().extend(f.as_object().unwrap().clone());
        next(&serde_json::from_value(all).unwrap(), &json!([noon + 5 * min]), last, noon)
    };
    let nine = today_at(noon + day, 9, 0);
    assert_eq!(at(json!({"dailyAt": "09:00"}), noon - min), Some(nine));
    assert_eq!(at(json!({"dailyAt": "15:30"}), noon - min), Some(today_at(noon, 15, 30)));
    assert_eq!(at(json!({"dailyAt": "09:00", "days": [1]}), noon - min), Some(nine + day));
    assert_eq!(at(json!({"dailyAt": "09:00", "days": [6]}), noon - min), Some(nine + 6 * day), "bugünkü geçti, haftaya");
    assert_eq!(at(json!({"dailyAt": "09:00"}), noon - day), Some(noon), "kaçan çalışma hemen");
    assert_eq!(at(json!({"everyMin": 30}), noon - 10 * min), Some(noon + 20 * min));
    assert_eq!(at(json!({"everyMin": 30, "hours": "09:00-12:10"}), noon - 10 * min), Some(nine));
    assert_eq!(at(json!({"everyMin": 30, "days": [1]}), noon - 10 * min), Some(today_at(noon + 2 * day, 0, 0)));
    assert_eq!(at(json!({"onReset": true}), noon - min), Some(noon + 6 * min));
    assert_eq!(at(json!({}), 0), None);
}
