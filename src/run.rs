use std::cell::Cell;
use std::collections::VecDeque;
use std::error::Error;
use std::io;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::bridge::Bridge;
use crate::edit;
use crate::engine::{Host, Outcome, Past, run_flow, unfilled};
use crate::flow::Flow;
pub use crate::when::today_at;
use crate::{lint, os, store, when};

fn notify(text: &str) {
    if std::env::var_os("LIMIT_AKIS_QUIET").is_none() {
        os::notify(text);
    }
}

struct Live<'a> {
    flow: &'a str,
    wrote: Cell<Option<Instant>>,
}

impl Host for Live<'_> {
    fn stopped(&self) -> bool {
        store::stop_asked()
    }
    fn progress(&self, path: &str, actions: u64) {
        if self.wrote.get().is_none_or(|t| t.elapsed() > Duration::from_millis(300)) {
            self.wrote.set(Some(Instant::now()));
            let _ = store::write("status.json", &json!({"flow": self.flow, "step": path, "actions": actions}));
        }
    }
    fn approve(&self, text: &str) -> bool {
        os::approve(text)
    }
    fn notify(&self, text: &str) {
        notify(text);
    }
}

/// Oturumdan ve terminalden kopuk bir süreçte çalıştırır: onlar kapansa da akış sürer.
pub fn detach(args: &[&str]) -> io::Result<()> {
    let mut c = Command::new(std::env::current_exe()?);
    c.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut child = os::detach(&mut c)?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Akışı ne başlattı.
pub enum Why<'a> {
    Manual(&'a str),
    /// MCP'ye bağlı yapay zekâ.
    Agent(&'a str),
    Limit,
    Event(&'a str),
    /// Biten akışın başlattığı olay.
    Then(&'a str),
    Clock,
}

impl Why<'_> {
    fn wants(&self, f: &Flow) -> io::Result<bool> {
        let last = |file| Ok::<_, io::Error>(store::read(file, json!({}))?[&f.id].as_u64().unwrap_or(0));
        let rested = |last| store::now().saturating_sub(last) >= f.cooldown_min * 60_000;
        Ok(match self {
            Why::Manual(id) | Why::Agent(id) => *id == f.id,
            Why::Limit => f.enabled && rested(last("triggered.json")?),
            Why::Event(name) => !name.is_empty() && *name == f.event && rested(last("triggered.json")?),
            Why::Then(name) => !name.is_empty() && *name == f.event,
            Why::Clock => f.scheduled() && {
                let (last, now) = (last("clock.json")?, store::now());
                clock_due(f, last, now) || (f.on_reset && reset_due(&store::read("limit.json", json!([]))?, last, now))
            },
        })
    }

    fn accepted(&self, f: &Flow) -> io::Result<bool> {
        let ask = |why: &str| !f.confirm || os::approve(&format!("{why} Akış çalışsın mı?\n\n{}", f.name));
        let (file, why) = match self {
            Why::Agent(_) => return Ok(ask("Bir yapay zekâ bu akışı çalıştırmak istiyor.")),
            Why::Manual(_) => return Ok(true),
            Why::Then(_) => return Ok(ask("Önceki akış bitti.")),
            Why::Limit => ("triggered.json", "Claude Code limiti doldu."),
            Why::Event(_) => ("triggered.json", "Beklenen olay geldi."),
            Why::Clock => ("clock.json", "Akışın zamanı geldi."),
        };
        store::update(file, json!({}), |v| Ok(v[&f.id] = store::now().into()))?;
        Ok(ask(why))
    }
}

/// Yenilenme anından bir dakika sonra: sunucunun saati biraz geride olabilir.
pub fn reset_due(resets: &Value, last: u64, now: u64) -> bool {
    resets.as_array().into_iter().flatten().filter_map(Value::as_u64).any(|t| (last + 1..=now).contains(&(t + 60_000)))
}

pub fn clock_due(f: &Flow, last: u64, now: u64) -> bool {
    let (day, minute) = when::day_and_minute(now);
    if !f.days.is_empty() && !f.days.contains(&day) {
        return false;
    }
    // 22:00-06:00 gibi gece yarısını aşan aralık da olur.
    let inside = f.window().is_none_or(|(a, b)| if a <= b { (a..b).contains(&minute) } else { minute >= a || minute < b });
    let every = f.every_min > 0 && inside && now.saturating_sub(last) >= f.every_min * 60_000;
    // Bilgisayar o saatte uykudaysa uyanınca çalışır.
    let daily = f.daily_time().is_some_and(|(h, m)| (last + 1..=now).contains(&today_at(now, h, m)));
    every || daily
}

/// Zamanlı akışın bir sonraki çalışması (ms); vakti geldiyse now. Kararı yine clock_due verir, burada yalnız aday anlar denenir.
pub fn next(f: &Flow, resets: &Value, last: u64, now: u64) -> Option<u64> {
    let mut at = vec![now, last + f.every_min * 60_000];
    for day in 0..=7 {
        let day = now + day * 86_400_000;
        at.push(today_at(day, 0, 0));
        at.extend(f.daily_time().map(|(h, m)| today_at(day, h, m)));
        at.extend(f.window().map(|(from, _)| today_at(day, from / 60, from % 60)));
    }
    let clock = at.into_iter().filter(|t| *t >= now && clock_due(f, last, *t)).min();
    let reset = resets.as_array().into_iter().flatten().filter_map(Value::as_u64).map(|t| t + 60_000).filter(|t| f.on_reset && *t > last).min();
    clock.into_iter().chain(reset).min().map(|t| t.max(now))
}

/// Akış → sıradaki çalışması; 0: vakti geldi.
pub fn upcoming() -> io::Result<Value> {
    let (last, resets, now) = (store::read("clock.json", json!({}))?, store::read("limit.json", json!([]))?, store::now());
    Ok(store::flows()?.iter().filter(|f| f.scheduled())
        .filter_map(|f| Some((f.id.clone(), json!(next(f, &resets, last[&f.id].as_u64().unwrap_or(0), now).map(|t| if t > now { t } else { 0 })?))))
        .collect::<Map<_, _>>().into())
}

pub fn execute(why: Why) -> Result<(), Box<dyn Error>> {
    // Kilitten önce bak: saat her dakika sorar, boş yere kilit tutmasın.
    let mut any = false;
    for f in store::flows()? {
        any |= why.wants(&f)?;
    }
    if !any {
        return Ok(());
    }
    let Some(_lock) = store::lock()? else { return Ok(()) };
    store::clear_stop();
    // Uzun döngülerde bilgisayar boşta uykuya geçmesin.
    os::keep_awake();
    let (mut ran, mut events) = (vec![], VecDeque::new());
    batch(&why, &mut ran, &mut events)?;
    while let Some(name) = events.pop_front() {
        batch(&Why::Then(&name), &mut ran, &mut events)?;
    }
    Ok(())
}

/// Birbirini başlatan akışlar sonsuza dek dönmesin: zincirde her akış bir kez çalışır.
fn batch(why: &Why, ran: &mut Vec<String>, events: &mut VecDeque<String>) -> Result<(), Box<dyn Error>> {
    for f in store::flows()? {
        if store::stop_asked() {
            break;
        }
        if ran.contains(&f.id) || !why.wants(&f)? {
            continue;
        }
        ran.push(f.id.clone());
        store::write("status.json", &json!({"flow": f.id, "step": "onay", "actions": 0}))?;
        // Zaten çalışamayacak akış için kullanıcıya sorulmaz.
        if !unfilled(&f) && !why.accepted(&f)? {
            if let Why::Agent(_) = why {
                record(&f, &Outcome { step: "0".into(), code: "declined", ..Outcome::default() })?;
            }
            continue;
        }
        let past = past(&f)?;
        // Saatli akış her hatada bir sekme biriktirmesin.
        let o = run_flow(&Bridge { profile: f.profile.clone() }, &Live { flow: &f.id, wrote: Cell::new(None) }, &f, past, !matches!(why, Why::Clock));
        keep(&f, &o)?;
        if !o.out.is_empty() {
            store::update("results.json", json!({}), |v| Ok(v[&f.id] = o.out.clone().into()))?;
        }
        record(&f, &o)?;
        if o.ok && !f.then.is_empty() {
            events.push_back(f.then.clone());
        }
        if !o.ok && !f.on_fail.is_empty() && !matches!(o.code, "cancelled" | "declined") {
            events.push_back(f.on_fail.clone());
        }
        if f.csv && !o.out.is_empty() && write_csv(&f).is_err() {
            notify(&format!("{}: CSV dosyası yazılamadı", f.name));
        }
        // Kendi bildirimini gönderen akış, haber yokken "tamamlandı" demesin.
        if o.ok && lint::has(&serde_json::to_value(&f.steps)?, &["notify"]) {
            continue;
        }
        notify(&if o.ok { format!("{}: tamamlandı", f.name) } else { format!("{}: {}. adımda durdu ({})", f.name, o.step, o.code) });
    }
    Ok(())
}

fn past(f: &Flow) -> io::Result<Past> {
    let mut past = Past { memory: store::read("memory.json", json!({}))?[&f.id].take(), ..Past::default() };
    for (name, all) in store::read("seen.json", json!({}))?[&f.id].as_object().into_iter().flatten() {
        past.seen.extend(all.as_array().into_iter().flatten().filter_map(Value::as_str).map(|t| (name.clone(), t.to_string())));
    }
    let mut names = vec![];
    lint::walk(&serde_json::to_value(&f.steps)?, "", &mut |s, _, _| if s["type"] == "forSaved" { names.extend(s["flow"].as_str().filter(|n| !n.is_empty()).map(str::to_string)) });
    if !names.is_empty() {
        let results = store::read("results.json", json!({}))?;
        past.tables = store::flows()?.into_iter().filter(|o| names.contains(&o.name)).map(|o| (o.name, results[&o.id].clone())).collect::<Map<_, _>>().into();
    }
    Ok(past)
}

/// Bir akışın aynı adla hatırladığı en çok kayıt.
const SEEN: usize = 20_000;
const HISTORY_ROWS: usize = 5_000;

fn keep(f: &Flow, o: &Outcome) -> io::Result<()> {
    let steps = serde_json::to_string(&f.steps)?;
    if (steps.contains("\"kind\":\"changed\"") || steps.contains("onceki.")) && !o.memory.is_empty() {
        store::update("memory.json", json!({}), |v| {
            for (k, x) in &o.memory {
                v[&f.id][k] = x.clone();
            }
            Ok(())
        })?;
    }
    if !o.done.is_empty() {
        store::update("seen.json", json!({}), |v| {
            for (name, text) in &o.done {
                let all = &mut v[&f.id][name];
                if !all.is_array() {
                    *all = json!([]);
                }
                if let Some(all) = all.as_array_mut() {
                    all.push(text.clone().into());
                    all.drain(..all.len().saturating_sub(SEEN));
                }
            }
            Ok(())
        })?;
    }
    if f.keep_history && !o.out.is_empty() {
        store::update("history.json", json!({}), |v| Ok(append(&mut v[&f.id], &o.out, store::now())))?;
    }
    Ok(())
}

/// Satır sayısı ya da sütunlar değişse de eski ve yeni satırlar hizalı kalır.
pub fn append(old: &mut Value, new: &Map<String, Value>, at: u64) {
    if !old.is_object() {
        *old = json!({"zaman": []});
    }
    let Some(all) = old.as_object_mut() else { return };
    let len = |v: &Value| v.as_array().map_or(0, Vec::len);
    let (had, more) = (len(&all["zaman"]), new.values().map(len).max().unwrap_or(0));
    for name in new.keys() {
        // Zaman sütunu bizim; aynı adlı kayıt ayrı durur.
        all.entry(if name == "zaman" { "zaman (site)" } else { name }).or_insert_with(|| json!([]));
    }
    for (name, col) in all.iter_mut() {
        let Some(col) = col.as_array_mut() else { continue };
        col.resize(had, "".into());
        if name == "zaman" {
            col.resize(had + more, at.into());
        } else {
            col.extend(new.get(if name == "zaman (site)" { "zaman" } else { name }).and_then(Value::as_array).into_iter().flatten().cloned());
            col.resize(had + more, "".into());
        }
        col.drain(..col.len().saturating_sub(HISTORY_ROWS));
    }
}

/// Paneldeki "CSV indir" ile aynı biçim; dosya her çalışmada yenilenir.
pub fn csv(table: &Value) -> String {
    let cell = |t: &str| {
        // Tabloda formül olarak çalışmasın.
        let guard = if t.starts_with(['=', '+', '-', '@', '\t']) { "'" } else { "" };
        format!("\"{guard}{}\"", t.replace('"', "\"\""))
    };
    let columns: Vec<_> = table.as_object().into_iter().flatten().collect();
    let rows = columns.iter().filter_map(|(_, c)| c.as_array()).map(Vec::len).max().unwrap_or(0);
    let mut out = String::from("\u{feff}") + &columns.iter().map(|(k, _)| cell(k)).collect::<Vec<_>>().join(";");
    for i in 0..rows {
        let row = columns.iter().map(|(_, c)| match &c[i] {
            Value::Number(n) => cell(&n.as_u64().and_then(|t| Some(format!("{} {}", when::value("bugun", t)?, when::value("saat", t)?))).unwrap_or_default()),
            v => cell(v.as_str().unwrap_or_default()),
        });
        out += "\r\n";
        out += &row.collect::<Vec<_>>().join(";");
    }
    out
}

fn write_csv(f: &Flow) -> io::Result<()> {
    let table = store::read(if f.keep_history { "history.json" } else { "results.json" }, json!({}))?[&f.id].take();
    let mut name: String = f.name.chars().map(|c| if c.is_control() || matches!(c, '/' | ':') { '-' } else { c }).take(80).collect();
    if name.trim_start_matches('.').is_empty() || store::flows()?.iter().any(|o| o.id != f.id && o.name.to_lowercase() == f.name.to_lowercase()) {
        name += &format!(" {}", edit::hash(&f.id).get(..6).unwrap_or_default());
    }
    store::table(&os::file_name(name.trim_start_matches('.')), &csv(&table))
}

/// Kayda adım değeri ya da sayfa metni yazılmaz.
fn record(f: &Flow, o: &Outcome) -> io::Result<()> {
    let run = json!({"flow": f.id, "at": store::now(), "ok": o.ok, "step": o.step, "code": o.code, "actions": o.actions, "skipped": o.skipped, "capped": o.capped,
        "seen": o.seen, "errors": o.errors, "trace": o.trace, "stats": o.stats, "steps": edit::shape(&f.steps)});
    store::update("runs.json", json!([]), |v| {
        if let Value::Array(a) = v {
            a.insert(0, run);
            a.truncate(100);
        }
        Ok(())
    })
}

/// StopFailure girdisi: geçici sunucu yoğunluğu da rate_limit sayılır, onu ele.
pub fn is_usage_limit(input: &Value) -> bool {
    let said = format!("{} {}", input["last_assistant_message"], input["error_details"]).to_lowercase();
    input["error"] == "rate_limit" && !said.contains("not your usage limit") && !said.contains("temporarily limiting")
}

/// Hook: girdiyi yalnız sınıflandırır; sakladığı tek şey limitin yenilenme anıdır.
pub fn trigger() -> Result<(), Box<dyn Error>> {
    let input: Value = serde_json::from_reader(io::stdin().lock())?;
    if !is_usage_limit(&input) {
        return Ok(());
    }
    let flows = store::flows()?;
    if flows.iter().any(|f| f.on_reset) {
        let said = |k: &str| when::reset(input[k].as_str().unwrap_or_default(), store::now());
        match said("last_assistant_message").or_else(|| said("error_details")) {
            // Her hesabın limiti ayrı yenilenir; aynı limit birkaç kez bildirilebilir.
            Some(at) => store::update("limit.json", json!([]), |v| {
                let now = store::now();
                let mut all: Vec<u64> = v.as_array().into_iter().flatten().filter_map(Value::as_u64).filter(|t| t + 7 * 86_400_000 > now && t.abs_diff(at) > 60_000).collect();
                all.push(at);
                *v = all.into();
                Ok(())
            })?,
            None => notify("Limitin ne zaman yenileneceği okunamadı; “limit yenilenince” akışları bu kez çalışmayacak."),
        }
    }
    if flows.iter().any(|f| f.enabled) {
        detach(&["calistir", "--limit"])?;
    }
    Ok(())
}
