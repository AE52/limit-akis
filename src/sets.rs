//! Hazır akış setleri (sets.json). Metinlerdeki <<ad>> yerine kullanıcının doldurduğu alan gelir.

use std::sync::LazyLock;

use serde_json::{Value, json};

use crate::flow::Flow;
use crate::import;

static SETS: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(include_str!("sets.json")).expect("sets.json geçerli"));

/// Setlerde geçen Türkçe yazıların İngilizcesi; panel kullanır.
pub fn english() -> Value {
    serde_json::from_str(include_str!("sets.en.json")).expect("sets.en.json geçerli")
}

fn items() -> impl Iterator<Item = &'static Value> {
    SETS.as_array().into_iter().flatten().flat_map(|s| s["items"].as_array().into_iter().flatten())
}

/// Adımlar dışında her şey.
pub fn catalog() -> Value {
    let mut all = SETS.clone();
    for i in all.as_array_mut().into_iter().flatten().flat_map(|s| s["items"].as_array_mut().into_iter().flatten()) {
        i["triggers"] = json!({"claudeLimit": i["flow"]["enabled"] == true, "claudeLimitReset": i["flow"]["onReset"] == true, "everyMin": !i["flow"]["everyMin"].is_null(), "dailyAt": !i["flow"]["dailyAt"].is_null()});
        i.as_object_mut().map(|o| o.remove("flow"));
    }
    all
}

/// later: boş bırakılan özel değerler hata olmaz, panelde doldurulmak üzere işaretlenir.
pub fn fill(id: &str, values: &Value, later: bool) -> Result<Flow, Vec<String>> {
    let set = items().find(|i| i["id"] == id).ok_or_else(|| vec!["Bu id ile hazır akış yok.".to_string()])?;
    let fields = set["fields"].as_array().map_or(&[][..], Vec::as_slice);
    let (mut given, mut errors) = (vec![], vec![]);
    for k in values.as_object().into_iter().flatten().map(|(k, _)| k) {
        if !fields.iter().any(|f| f["key"] == k.as_str()) {
            errors.push(format!("{k}: bu hazır akışta böyle bir alan yok"));
        }
    }
    for f in fields {
        let s = |k: &str| f[k].as_str().unwrap_or_default();
        let (key, kind, label) = (s("key"), s("kind"), s("label"));
        let v = match &values[key] {
            Value::String(t) => t.trim().to_string(),
            Value::Number(n) => n.to_string(),
            _ => String::new(),
        };
        let v = if v.is_empty() { s("default").to_string() } else { v };
        if v.is_empty() {
            if f["optional"] == true {
                given.push((format!("<<{key}>>"), None));
            } else if later && matches!(kind, "value" | "area") {
                given.push((format!("<<{key}>>"), Some(format!("DOLDUR: {label}"))));
            } else {
                errors.push(format!("{key}: \"{label}\" boş"));
            }
            continue;
        }
        let bad = match kind {
            "url" if !v.starts_with("http://") && !v.starts_with("https://") => "http:// ya da https:// ile başlamalı",
            "number" if v.parse::<u32>().is_err() || v == "0" => "1 ya da daha büyük bir tam sayı olmalı",
            _ => "",
        };
        if !bad.is_empty() {
            errors.push(format!("{key}: \"{label}\" {bad}"));
        }
        given.push((format!("<<{key}>>"), Some(v)));
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut flow = set["flow"].clone();
    put(&mut flow, &given);
    let f = import::parse(&flow.to_string())?;
    // Yalnız okuyan izleyiciler, her bakışta sormadan çalışabilir.
    Ok(Flow { confirm: flow["confirm"] != false, ..f })
}

fn put(v: &mut Value, given: &[(String, Option<String>)]) {
    match v {
        Value::String(s) => {
            // Konan değerin içi yeniden taranmaz.
            if let Some((_, Some(x))) = given.iter().find(|(k, _)| k == s) {
                *v = Value::String(x.clone());
                return;
            }
            let (mut out, mut rest) = (String::new(), s.as_str());
            while let Some(at) = rest.find("<<") {
                out.push_str(&rest[..at]);
                rest = &rest[at..];
                match given.iter().find(|(k, _)| rest.starts_with(k.as_str())) {
                    Some((k, x)) => {
                        out.push_str(x.as_deref().unwrap_or_default());
                        rest = &rest[k.len()..];
                    }
                    None => {
                        out.push_str("<<");
                        rest = &rest[2..];
                    }
                }
            }
            *s = out + rest;
        }
        Value::Array(a) => {
            // Boş bırakılan isteğe bağlı alanı kullanan adım düşer.
            a.retain(|s| !s.as_object().into_iter().flatten().any(|(_, x)| x.as_str().is_some_and(|x| given.iter().any(|(k, g)| g.is_none() && x.contains(k.as_str())))));
            a.iter_mut().for_each(|x| put(x, given));
        }
        Value::Object(o) => {
            for (k, x) in o.iter_mut() {
                put(x, given);
                if matches!(k.as_str(), "times" | "max" | "seconds" | "everyMin") && let Some(n) = x.as_str().and_then(|s| s.parse::<u32>().ok()) {
                    *x = n.into();
                }
            }
        }
        _ => {}
    }
}
