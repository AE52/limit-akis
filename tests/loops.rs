//! Döngü anlamları, sahte bir tarayıcıyla.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use limit_akis::bridge::{Browser, code_of};
use limit_akis::engine::{End, Engine, Host, Outcome};
use limit_akis::flow::{Flow, Step};
use limit_akis::import::{PROMPT, parse};
use limit_akis::run::{clock_due, is_usage_limit, today_at};
use limit_akis::{engine::run_flow, install::with_hook};
use serde_json::{Value, json};

/// "li": `items` tane öğe; "#next": `pages` kez var; "bad" seçicisi hiç yok.
#[derive(Default)]
struct Fake {
    items: usize,
    pages: Cell<usize>,
    fail_clicks: Cell<usize>,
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
                    "cond" => some(json!(self.pages.get() > 0)),
                    _ => unreachable!(),
                }
            }
            "click" => {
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
    assert_eq!(kinds.len(), 19, "{e}");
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
    let o = run_flow(&fake, &Quiet(false), &f);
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
