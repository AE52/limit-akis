//! Akış ekleme, değiştirme ve silme: panel ile MCP aynı yoldan geçer.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io;

use serde_json::{Value, json};

use crate::flow::Flow;
use crate::{install, store};

pub enum Fault {
    Disk,
    Clock,
}

impl From<io::Error> for Fault {
    fn from(_: io::Error) -> Self { Fault::Disk }
}

fn change(edit: impl FnOnce(&mut Vec<Flow>)) -> Result<(), Fault> {
    let mut clock = false;
    store::update("flows.json", json!([]), |v| {
        let mut flows: Vec<Flow> = serde_json::from_value(v.take())?;
        edit(&mut flows);
        clock = flows.iter().any(Flow::scheduled);
        *v = serde_json::to_value(flows)?;
        Ok(())
    })?;
    install::clock(clock).map_err(|_| Fault::Clock)
}

pub fn put(f: Flow) -> Result<(), Fault> {
    let same_time = store::flows()?.iter().any(|o| o.id == f.id && (o.every_min, &o.daily_at, o.on_reset) == (f.every_min, &f.daily_at, f.on_reset));
    if f.scheduled() && !same_time {
        // Yeni kurulan zaman şimdiden sayılır: saati geçmiş akış hemen başlamasın.
        store::update("clock.json", json!({}), |v| Ok(v[&f.id] = store::now().into()))?;
    }
    change(|flows| match flows.iter_mut().find(|o| o.id == f.id) {
        Some(o) => *o = f,
        None => flows.push(f),
    })
}

pub fn remove(id: &str) -> Result<(), Fault> {
    change(|flows| flows.retain(|f| f.id != id))?;
    // Siteden alınanlar akışla birlikte gider.
    for file in ["results.json", "history.json", "memory.json", "seen.json"] {
        store::update(file, json!({}), |v| {
            if let Some(o) = v.as_object_mut() {
                o.remove(id);
            }
            Ok(())
        })?;
    }
    Ok(())
}

/// "Yeni kayıt" koşulu her şeyi yeniden yeni sayar.
pub fn forget(id: &str) -> io::Result<()> {
    store::update("seen.json", json!({}), |v| {
        if let Some(o) = v.as_object_mut() {
            o.remove(id);
        }
        Ok(())
    })
}

pub fn hash(v: &impl serde::Serialize) -> String {
    let mut h = DefaultHasher::new();
    serde_json::to_string(v).unwrap_or_default().hash(&mut h);
    format!("{:016x}", h.finish())
}

/// Adımların özeti; şemada yalnız yeri değişen kutu aynı adım sayılır.
pub fn shape(steps: &[crate::flow::Step]) -> String {
    fn still(steps: &mut Value) {
        for s in steps.as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
            s.remove("at");
            for k in ["steps", "otherwise"] {
                if let Some(inner) = s.get_mut(k) {
                    still(inner);
                }
            }
        }
    }
    let mut v = serde_json::to_value(steps).unwrap_or_default();
    still(&mut v);
    hash(&v)
}

/// Yazılan değerleri, listeleri ve görüntüleri sırayla gezer; [[gizli:N]] numaraları bu sıradır (panel.html ile aynı).
fn secrets(steps: &mut Value, f: &mut impl FnMut(&mut String)) {
    for s in steps.as_array_mut().into_iter().flatten() {
        for k in ["value", "items", "image"] {
            if let Some(Value::String(t)) = s.get_mut(k) && !t.is_empty() && !only_vars(t) {
                f(t);
            }
        }
        for k in ["steps", "otherwise"] {
            if let Some(inner) = s.get_mut(k) {
                secrets(inner, f);
            }
        }
    }
}

fn only_vars(t: &str) -> bool {
    let mut rest = t;
    while let Some((name, tail)) = rest.strip_prefix("{{").and_then(|r| r.split_once("}}")) {
        if name.contains('}') {
            return false;
        }
        rest = tail;
    }
    rest.is_empty()
}

/// Kayıttan kalan etiketler sayfa metnidir, dışarı verilmez.
fn bare(steps: &mut Value) {
    for s in steps.as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
        for k in ["label", "shot", "area", "at"] {
            s.remove(k);
        }
        if s.contains_key("selector") || s.contains_key("text") {
            s.remove("x");
            s.remove("y");
        }
        for k in ["steps", "otherwise"] {
            if let Some(inner) = s.get_mut(k) {
                bare(inner);
            }
        }
    }
}

/// Yapay zekânın görebileceği hali.
pub fn masked(f: &Flow) -> Value {
    let mut v = serde_json::to_value(f).unwrap_or_default();
    let mut n = 0;
    secrets(&mut v["steps"], &mut |t| { n += 1; *t = format!("[[gizli:{n}]]") });
    bare(&mut v["steps"]);
    if let Some(o) = v.as_object_mut() {
        o.remove("profile");
        o.remove("loose");
    }
    v
}

/// Yer tutucuları eski akıştaki değerlerle doldurur; karşılığı olmayan kalırsa false.
pub fn unmask(steps: &mut Value, old: Option<&Flow>) -> bool {
    let mut kept = vec![];
    if let Some(f) = old {
        secrets(&mut serde_json::to_value(&f.steps).unwrap_or_default(), &mut |t| kept.push(t.clone()));
    }
    // Yerine konan değer yeniden taranmaz.
    secrets(steps, &mut |t| {
        let mut out = String::new();
        let mut rest = t.as_str();
        while let Some((before, after)) = rest.split_once("[[gizli:") {
            out.push_str(before);
            let found = after.split_once("]]").and_then(|(n, tail)| Some((kept.get(n.parse::<usize>().ok()?.checked_sub(1)?)?, tail)));
            let Some((v, tail)) = found else { out.push_str("[[gizli:"); rest = after; continue };
            out.push_str(v);
            rest = tail;
        }
        *t = out + rest;
    });
    !steps.to_string().contains("[[gizli:")
}

/// "1[2].3" ya da "2.değilse.1" yolundaki adım.
pub fn at<'a>(steps: &'a Value, path: &str) -> Option<&'a Value> {
    let (mut list, mut found) = (steps, None::<&Value>);
    for part in path.split('.') {
        if part == "değilse" {
            list = &found.take()?["otherwise"];
            continue;
        }
        let i: usize = part.split('[').next()?.parse().ok()?;
        let s = list.get(i.checked_sub(1)?)?;
        found = Some(s);
        list = if s["steps"].is_array() { &s["steps"] } else { &Value::Null };
    }
    found
}
