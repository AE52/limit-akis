//! Dışarıda (ör. bir web yapay zekâsınca) yazılmış akışı denetler. Hatalar yazana geri verilebilecek açıklıktadır.

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};

use crate::flow::{Flow, Step};
use crate::{calc, store, when};

pub const PROMPT: &str = include_str!("../PROMPT.md");
const KEYS: [&str; 19] = ["name", "goal", "url", "steps", "enabled", "onReset", "everyMin", "dailyAt", "days", "hours", "event", "cooldownMin", "keepTab", "keepHistory", "then", "onFail", "csv", "confirm", "loose"];

#[derive(Default)]
struct Check {
    errors: Vec<String>,
    saved: BTreeSet<String>,
}

#[derive(Clone, Copy, Default)]
struct Inside {
    each: bool,
    list: bool,
    turn: bool,
}

/// Metindeki JSON nesnesini alır: çevresindeki açıklama ve ``` işaretleri sorun olmaz.
pub fn parse(text: &str) -> Result<Flow, Vec<String>> {
    let body = match (text.find('{'), text.rfind('}')) {
        (Some(a), Some(b)) if a < b => &text[a..=b],
        _ => return Err(vec!["Metinde JSON nesnesi yok.".into()]),
    };
    let v: Value = serde_json::from_str(body).map_err(|e| vec![format!("JSON okunamadı: {e}")])?;
    let mut c = Check::default();
    let empty = Map::new();
    for k in v.as_object().unwrap_or(&empty).keys() {
        if !KEYS.contains(&k.as_str()) && k != "id" && k != "profile" {
            c.errors.push(format!("{k}: böyle bir akış alanı yok"));
        }
    }
    c.url(&v["url"], "url");
    match v["steps"].as_array() {
        Some(s) if !s.is_empty() => c.steps(s, "steps", Inside::default()),
        _ => c.errors.push("steps: en az bir adım olmalı".into()),
    }
    let mut full = v.clone();
    full["id"] = json!("");
    if full["name"].as_str().is_none_or(str::is_empty) {
        c.errors.push("name: eksik".into());
    }
    let flow = if c.errors.is_empty() { serde_json::from_value::<Flow>(full).map_err(|e| c.errors.push(e.to_string())).ok() } else { None };
    if let Some(f) = &flow && !f.daily_at.is_empty() && f.daily_time().is_none() {
        c.errors.push("dailyAt: \"SS:DD\" biçiminde olmalı, ör. \"09:30\"".into());
    }
    if let Some(f) = &flow {
        if !f.hours.is_empty() && f.window().is_none() {
            c.errors.push("hours: \"SS:DD-SS:DD\" biçiminde olmalı, ör. \"09:00-18:00\"".into());
        }
        if f.days.iter().any(|d| !(1..=7).contains(d)) {
            c.errors.push("days: 1 (pazartesi) ile 7 (pazar) arasında sayılar olmalı".into());
        }
    }
    match flow {
        // Başkasının yazdığı akış, tetikleyicisi olsa da sormadan başlamaz.
        Some(f) if c.errors.is_empty() => Ok(Flow { confirm: true, profile: String::new(), ..f }),
        _ => { c.errors.truncate(30); Err(c.errors) }
    }
}

impl Check {
    fn url(&mut self, v: &Value, at: &str) {
        let u = v.as_str().unwrap_or_default();
        if !(u.starts_with("https://") || u.starts_with("http://") || (at != "url" && u.starts_with("{{"))) {
            self.errors.push(format!("{at}: http:// ya da https:// ile başlamalı"));
        }
    }

    fn steps(&mut self, steps: &[Value], at: &str, inside: Inside) {
        for (i, s) in steps.iter().enumerate() {
            // Kapalı adım da doğru yazılmış olmalı ama kaydettiği ad sonrakilere sayılmaz.
            let saved = (s["off"] == true).then(|| self.saved.clone());
            self.step(s, &format!("{at}[{i}]"), inside);
            self.saved = saved.unwrap_or_else(|| std::mem::take(&mut self.saved));
        }
    }

    fn step(&mut self, v: &Value, at: &str, inside: Inside) {
        // Çocuklar ayrı denetlenir ki hatanın yeri belli olsun.
        let mut own = v.clone();
        for k in ["steps", "otherwise"] {
            if v[k].is_array() {
                own[k] = json!([]);
            }
        }
        let step: Step = match serde_json::from_value(own.clone()) {
            Ok(s) => s,
            Err(e) => return self.errors.push(format!("{at}: {e}")),
        };
        let known = serde_json::to_value(&step).unwrap_or_default();
        for (part, own, known) in [("", &own, &known), ("cond.", &own["cond"], &known["cond"])] {
            for (k, x) in own.as_object().into_iter().flatten() {
                if known.get(k).is_none() && !x.is_null() && x != false && x != "" {
                    self.errors.push(format!("{at}.{part}{k}: bu adımda böyle bir alan yok"));
                }
            }
        }
        let kind = v["type"].as_str().unwrap_or_default();
        if matches!(kind, "click" | "type" | "save" | "select") {
            let given = |k: &str| v[k].is_string() && (v[k] != "" || (k == "selector" && v["item"] == true));
            if !given("selector") && !given("text") && !given("image") && !(v["x"].is_number() && v["y"].is_number()) {
                self.errors.push(format!("{at}: text ya da selector gerekli"));
            }
        }
        if kind == "waitImage" && v["image"].as_str().is_none_or(str::is_empty) {
            self.errors.push(format!("{at}: waitImage yalnız kullanıcının panelde işaretlediği görüntüyle olur; yazı için waitText kullan"));
        }
        if kind == "upload" && v["value"].as_str().is_none_or(|s| s.trim().is_empty() || s.contains(['/', '\\'])) {
            self.errors.push(format!("{at}.value: yalnız dosya adı olmalı, klasör yolu değil; ör. rapor.pdf ya da *.pdf"));
        }
        if !matches!(v["dialog"].as_str(), None | Some("" | "ok" | "cancel")) {
            self.errors.push(format!("{at}.dialog: ok ya da cancel olmalı"));
        }
        if (v["item"] == true || v["cond"]["item"] == true) && !inside.each {
            self.errors.push(format!("{at}: item:true yalnız forEach içinde olur"));
        }
        if matches!(kind, "break" | "continue") && !inside.turn {
            self.errors.push(format!("{at}: {kind} yalnız bir döngüde olur"));
        }
        if kind == "forEach" && v["selector"] == "" || matches!(kind, "forList") && v["items"].as_str().is_none_or(|s| s.trim().is_empty()) {
            self.errors.push(format!("{at}: döneceği {} boş", if kind == "forEach" { "selector" } else { "items" }));
        }
        if kind == "goto" {
            self.url(&v["url"], &format!("{at}.url"));
        }
        if !matches!(kind, "click" | "save") {
            let texts = [&v["value"], &v["url"], &v["cond"]["value"], &v["cond"]["than"], if matches!(kind, "type" | "select" | "upload") { &Value::Null } else { &v["text"] }];
            for t in texts.into_iter().filter_map(Value::as_str) {
                self.vars(t, at, inside);
            }
        }
        match v["cond"]["kind"].as_str() {
            Some("changed") if !self.saved.contains(v["cond"]["value"].as_str().unwrap_or_default()) => self.errors.push(format!("{at}.cond: changed için value, daha önce save ile kaydedilen ad olmalı")),
            Some("new") if kind != "if" => self.errors.push(format!("{at}.cond: new yalnız if içinde olur")),
            Some("new") if !self.saved.contains(v["cond"]["value"].as_str().unwrap_or_default()) => self.errors.push(format!("{at}.cond: new için value, daha önce save ile kaydedilen ad olmalı")),
            Some("has" | "hasNot") if v["cond"]["than"].as_str().is_none_or(str::is_empty) => self.errors.push(format!("{at}.cond: than gerekli: aranan yazı")),
            Some("below" | "above") if v["cond"]["than"].as_str().is_none_or(str::is_empty) => self.errors.push(format!("{at}.cond: than gerekli, ör. \"500\"")),
            _ => {}
        }
        if kind == "calc" {
            let (own, formula) = (v["name"].as_str().unwrap_or_default(), v["formula"].as_str().unwrap_or_default());
            let mut names = vec![];
            if own.is_empty() || calc::calc(formula, |n| { names.push(n.to_string()); Ok(1.0) }).is_err() {
                self.errors.push(format!("{at}: name ve formula gerekli; formula yalnız sayı, {{{{ad}}}}, + - * / ve parantez içerir"));
            }
            for n in names.iter().filter(|n| *n != own) {
                self.vars(&format!("{{{{{n}}}}}"), at, inside);
            }
        }
        if kind == "forSaved" {
            if v["flow"].as_str().is_none_or(str::is_empty) && !self.saved.contains(v["name"].as_str().unwrap_or_default()) {
                self.errors.push(format!("{at}: name, daha önce save ile kaydedilen ad olmalı; başka akışın kaydı için flow'a o akışın adını yaz"));
            }
        } else if let Some(name) = v["name"].as_str() {
            self.saved.insert(name.into());
        }
        let inner = Inside {
            each: inside.each || kind == "forEach",
            list: inside.list || matches!(kind, "forList" | "forSaved"),
            turn: inside.turn || matches!(kind, "repeat" | "forEach" | "forList" | "forSaved" | "while"),
        };
        for k in ["steps", "otherwise"] {
            let Some(list) = v[k].as_array() else { continue };
            if list.is_empty() && k == "steps" {
                self.errors.push(format!("{at}.steps: boş"));
            }
            self.steps(list, &format!("{at}.{k}"), inner);
        }
    }

    fn vars(&mut self, text: &str, at: &str, inside: Inside) {
        for name in text.split("{{").skip(1).filter_map(|s| s.split_once("}}")).map(|(n, _)| n.trim()) {
            let ok = match name {
                "sira" => inside.turn,
                n if n == "oge" || n.starts_with("oge.") => inside.list,
                n => self.saved.contains(n.strip_prefix("onceki.").unwrap_or(n)) || when::value(n, store::now()).is_some(),
            };
            if !ok {
                self.errors.push(format!("{at}: {{{{{name}}}}} burada tanımlı değil"));
            }
        }
    }
}
