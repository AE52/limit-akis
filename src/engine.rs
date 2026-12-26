//! Adımları ve iç içe döngüleri yürütür. Dışarı verdiği hatalarda yalnız adım yolu ve kod vardır.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::bridge::{Browser, code_of};
use crate::flow::{Cond, Flow, Step, Target};

const PAGE: &str = include_str!("page.js");
const MARKED: &str = "[data-limit-akis]";
/// Yanlış kurulmuş bir döngü sonsuza dek sürmesin.
const MAX_ACTIONS: u64 = 100_000;

pub trait Host {
    fn stopped(&self) -> bool;
    /// Yürütülen adımın yolu ("3[4].2": 3. adımdaki döngünün 4. turu, 2. adım) ve toplam işlem sayısı.
    fn progress(&self, path: &str, actions: u64);
    fn approve(&self, text: &str) -> bool;
}

#[derive(Debug, PartialEq)]
pub enum End {
    Break,
    Continue,
    Fail(&'static str),
}

type Done = Result<(), End>;

#[derive(Debug, Default)]
pub struct Outcome {
    pub ok: bool,
    pub step: String,
    pub code: &'static str,
    pub actions: u64,
    /// Hatası atlanan tur sayısı.
    pub skipped: u64,
    /// Bir döngü, işi bitmeden üst sınırına ulaştı.
    pub capped: bool,
    pub out: Map<String, Value>,
    /// Bulunamayan hedef için sayfada görülen: eşleşme sayıları ve site adı.
    pub seen: Value,
    /// Atlanan ya da yeniden denenen hataların ilk 20'si.
    pub errors: Vec<Value>,
    /// Döngü turlarından arındırılmış yola göre: runs, fails, ms; döngülerde turns ve hitMax.
    pub stats: Map<String, Value>,
    /// Son 40 adım: yol, süre, hata kodu.
    pub trace: VecDeque<Value>,
}

pub struct Engine<'a> {
    pub browser: &'a dyn Browser,
    pub host: &'a dyn Host,
    pub tab: i64,
    pub chain: Vec<(String, usize)>,
    pub vars: HashMap<String, String>,
    pub patience: Duration,
    pub outcome: Outcome,
    seen: RefCell<Value>,
}

impl<'a> Engine<'a> {
    pub fn new(browser: &'a dyn Browser, host: &'a dyn Host, tab: i64) -> Self {
        Self { browser, host, tab, chain: vec![], vars: HashMap::new(), patience: Duration::from_secs(20), outcome: Outcome::default(), seen: RefCell::default() }
    }

    fn call(&self, method: &str, mut params: Value) -> Result<Value, End> {
        params["tab"] = self.tab.into();
        self.browser.call(method, params).map_err(|e| End::Fail(code_of(&e)))
    }

    fn js(&self, call: &str, args: Value) -> Result<Value, End> {
        let args: Vec<String> = args.as_array().into_iter().flatten().map(Value::to_string).collect();
        let r = self.call("eval", json!({"js": format!("{PAGE}.{call}({})", args.join(","))}))?;
        r["value"].as_str().and_then(|s| serde_json::from_str(s).ok()).ok_or(End::Fail("step_failed"))
    }

    fn rest(&self, time: Duration) -> Done {
        let until = Instant::now() + time;
        loop {
            if self.host.stopped() {
                return Err(End::Fail("cancelled"));
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(());
            }
            sleep(left.min(Duration::from_millis(200)));
        }
    }

    /// Koşul doğru olana kadar bakar; sayfa o anda değişiyorsa hatayı "henüz değil" sayar.
    fn poll(&self, limit: Duration, mut check: impl FnMut() -> Result<bool, End>) -> Result<bool, End> {
        let until = Instant::now() + limit;
        loop {
            match check() {
                Ok(true) => return Ok(true),
                Err(End::Fail(c)) if fatal(c) => return Err(End::Fail(c)),
                _ if Instant::now() >= until => return Ok(false),
                _ => self.rest(Duration::from_millis(250))?,
            }
        }
    }

    fn loaded(&self) -> Done {
        self.call("wait", json!({"timeout": 20})).map(drop)
    }

    fn chain_for(&self, item: bool) -> Result<&[(String, usize)], End> {
        match (item, self.chain.is_empty()) {
            (true, true) => Err(End::Fail("no_item")),
            (true, false) => Ok(&self.chain),
            _ => Ok(&[]),
        }
    }

    /// Hedefi bulup işaretler; köprüye verilecek yer bilgisini döndürür.
    fn locate(&self, t: &Target, field: bool) -> Result<Value, End> {
        // Yaz adımı bir alan arar, ötekiler herhangi bir öğe.
        let text = if t.selector.is_none() { t.text.as_deref() } else { None };
        if t.selector.is_none() && text.is_none() {
            return match (t.x, t.y) {
                (Some(x), Some(y)) => Ok(json!({"x": x, "y": y})),
                _ => Err(End::Fail("element_not_found")),
            };
        };
        let args = json!([self.chain_for(t.item)?, t.selector, text, field]);
        let mut hidden = false;
        let found = self.poll(self.patience, || {
            let r = self.js("mark", args.clone())?;
            hidden = r == "hidden";
            Ok(hidden || r == true)
        })?;
        if !found {
            *self.seen.borrow_mut() = self.js("diag", args).unwrap_or_default();
            return Err(End::Fail("element_not_found"));
        }
        if hidden {
            // Chrome, arka planda açılıp hiç çizilmemiş sayfaya fare ve klavye olayı iletmez.
            // Görüntü almak sekmeyi kendi penceresinde öne getirip çizdirir; görüntü kullanılmaz.
            self.call("screenshot", json!({"format": "jpeg", "quality": 30, "width": 100}))?;
        }
        Ok(json!({"selector": MARKED, "js": hidden}))
    }

    fn holds(&self, c: &Cond) -> Result<bool, End> {
        self.loaded()?;
        let value = self.fill(&c.value, false)?;
        let args = json!([self.chain_for(c.item)?, c.kind, value]);
        self.poll(Duration::from_secs(c.wait), || Ok(self.js("cond", args.clone())? == true))
    }

    /// {{oge}}, {{oge.2}}, {{sira}} ve kaydedilmiş {{ad}} değerlerini yerine koyar.
    fn fill(&self, template: &str, in_url: bool) -> Result<String, End> {
        let encode = in_url && !template.trim_start().starts_with("{{");
        let (mut out, mut rest) = (String::new(), template);
        while let Some((before, after)) = rest.split_once("{{") {
            let Some((name, tail)) = after.split_once("}}") else { break };
            let value = self.vars.get(name.trim()).ok_or(End::Fail("unknown_var"))?;
            out.push_str(before);
            if encode { out.push_str(&percent(value)) } else { out.push_str(value) }
            rest = tail;
        }
        Ok(out + rest)
    }

    pub fn list_vars(&mut self, line: &str) {
        self.vars.retain(|k, _| !k.starts_with("oge"));
        self.vars.insert("oge".into(), line.into());
        for (i, col) in line.split(['\t', ';']).enumerate() {
            self.vars.insert(format!("oge.{}", i + 1), col.trim().into());
        }
    }

    pub fn steps(&mut self, steps: &[Step], prefix: &str) -> Done {
        for (i, s) in steps.iter().enumerate() {
            let path = format!("{prefix}{}", i + 1);
            self.outcome.actions += 1;
            self.host.progress(&path, self.outcome.actions);
            let began = Instant::now();
            let r = if self.host.stopped() {
                Err(End::Fail("cancelled"))
            } else if self.outcome.actions > MAX_ACTIONS {
                Err(End::Fail("step_limit"))
            } else {
                self.step(s, &path)
            };
            let code = if let Err(End::Fail(c)) = r { Some(c) } else { None };
            let ms = began.elapsed().as_millis() as u64;
            self.count(&path, "runs", 1);
            self.count(&path, "ms", ms);
            if code.is_some() {
                self.count(&path, "fails", 1);
            }
            if self.outcome.trace.len() == 40 {
                self.outcome.trace.pop_front();
            }
            self.outcome.trace.push_back(json!({"step": path, "ms": ms, "code": code}));
            if let Some(c) = code && self.outcome.step.is_empty() {
                (self.outcome.step, self.outcome.code) = (path, c); // en içteki adım
                self.outcome.seen = self.seen.take();
            }
            r?;
        }
        Ok(())
    }

    /// Döngünün bir turu; false: döngü bitti.
    fn turn(&mut self, steps: &[Step], path: &str, n: usize, skip_errors: bool) -> Result<bool, End> {
        self.count(path, "turns", 1);
        let outer = self.vars.insert("sira".into(), n.to_string());
        let r = self.steps(steps, &format!("{path}[{n}]."));
        match outer {
            Some(v) => self.vars.insert("sira".into(), v),
            None => self.vars.remove("sira"),
        };
        match r {
            Ok(()) | Err(End::Continue) => Ok(true),
            Err(End::Break) => Ok(false),
            Err(End::Fail(c)) if skip_errors && !fatal(c) => {
                self.outcome.skipped += 1;
                self.recovered();
                Ok(true)
            }
            Err(e) => Err(e),
        }
    }

    fn count(&mut self, path: &str, key: &str, by: u64) {
        // "1[2].3" → "1.3"
        let plain: String = path.split('.').map(|p| p.split('[').next().unwrap_or_default()).collect::<Vec<_>>().join(".");
        let n = &mut self.outcome.stats.entry(plain).or_insert_with(|| json!({}))[key];
        *n = (n.as_u64().unwrap_or(0) + by).into();
    }

    fn cap(&mut self, path: &str) {
        self.outcome.capped = true;
        self.count(path, "hitMax", 1);
    }

    fn recovered(&mut self) {
        let o = &mut self.outcome;
        // Sayfa iskeleti yalnız ilk hatada: rapor şişmesin.
        if let Some(seen) = o.seen.as_object_mut() && !o.errors.is_empty() {
            seen.remove("page");
        }
        let e = json!({"step": std::mem::take(&mut o.step), "code": std::mem::take(&mut o.code), "seen": o.seen.take()});
        if o.errors.len() < 20 {
            o.errors.push(e);
        }
    }

    fn for_each(&mut self, selector: &str, max: usize, skip: bool, steps: &[Step], path: &str) -> Done {
        let outer = self.chain.clone();
        for i in 0.. {
            // Öğeler her turda yeniden sayılır: geri dönülen ya da kaydırdıkça uzayan sayfalarda da sürer.
            self.loaded()?;
            let args = json!([outer, selector]);
            let limit = if i == 0 { self.patience.min(Duration::from_secs(5)) } else { Duration::from_secs(2) };
            if !self.poll(limit, || Ok(self.js("count", args.clone())?.as_u64() > Some(i as u64)))? {
                break;
            }
            if i == max {
                self.cap(path);
                break;
            }
            self.chain.push((selector.into(), i));
            let r = self.turn(steps, path, i + 1, skip);
            self.chain.clone_from(&outer);
            if !r? {
                break;
            }
        }
        Ok(())
    }

    fn step(&mut self, s: &Step, path: &str) -> Done {
        match s {
            Step::Click { target } => {
                let at = self.locate(target, false)?;
                self.call("click", at)?;
                self.rest(Duration::from_millis(500))?;
                self.loaded()
            }
            Step::Type { target, value, clear, submit } => {
                let text = self.fill(value, false)?;
                let at = self.locate(target, true)?;
                if at["js"] == true {
                    self.js("focus", json!([]))?;
                } else {
                    self.call("click", at)?;
                }
                self.call("type", json!({"text": text, "clear": clear, "submit": submit}))?;
                if *submit {
                    self.rest(Duration::from_millis(500))?;
                    self.loaded()?;
                }
                Ok(())
            }
            Step::Save { target, name } => {
                if target.selector.is_none() && target.text.is_none() {
                    return Err(End::Fail("element_not_found"));
                }
                self.locate(target, false)?;
                let r = self.call("text", json!({"selector": MARKED, "links": false, "fields": false}))?;
                let text = r["text"].as_str().unwrap_or_default().trim().to_string();
                self.vars.insert(name.clone(), text.clone());
                let column = self.outcome.out.entry(name.clone()).or_insert_with(|| json!([]));
                column.as_array_mut().unwrap().push(text.into());
                Ok(())
            }
            Step::Key { key } => self.call("key", json!({"key": key})).map(drop),
            Step::Goto { url } => self.call("navigate", json!({"url": self.fill(url, true)?})).map(drop),
            Step::WaitText { text } => {
                let args = json!([[], "text", self.fill(text, false)?]);
                let found = self.poll(self.patience.max(Duration::from_secs(45)), || Ok(self.js("cond", args.clone())? == true))?;
                if !found {
                    *self.seen.borrow_mut() = self.js("diag", json!([[], null, null, false])).unwrap_or_default();
                    return Err(End::Fail("timeout"));
                }
                Ok(())
            }
            Step::Sleep { seconds } => self.rest(secs(*seconds)),
            Step::Scroll { to } => {
                let params = if to == "bottom" || to == "top" { json!({"to": to}) } else { json!({}) };
                self.call("scroll", params)?;
                self.rest(Duration::from_millis(500))
            }
            Step::Back => self.call("back", json!({})).map(drop),
            Step::Reload => self.call("reload", json!({})).map(drop),
            Step::Approve { text } => if self.host.approve(&self.fill(text, false)?) { Ok(()) } else { Err(End::Fail("declined")) },

            Step::Repeat { times, skip_errors, steps } => {
                for n in 1..=*times as usize {
                    if !self.turn(steps, path, n, *skip_errors)? {
                        break;
                    }
                }
                Ok(())
            }
            Step::ForEach { selector, item, max, skip_errors, steps } => {
                self.chain_for(*item)?;
                let outer = if *item { None } else { Some(std::mem::take(&mut self.chain)) };
                let r = self.for_each(selector, *max as usize, *skip_errors, steps, path);
                if let Some(outer) = outer {
                    self.chain = outer;
                }
                r
            }
            Step::ForList { items, skip_errors, steps } => {
                let outer = self.vars.clone();
                let mut r = Ok(true);
                for (i, line) in items.lines().filter(|l| !l.trim().is_empty()).enumerate() {
                    self.list_vars(line.trim());
                    r = self.turn(steps, path, i + 1, *skip_errors);
                    if !matches!(r, Ok(true)) {
                        break;
                    }
                }
                // Dıştaki listenin öğesi geri gelir; içeride kaydedilen değerler kalır.
                self.vars.retain(|k, _| !k.starts_with("oge"));
                self.vars.extend(outer.into_iter().filter(|(k, _)| k.starts_with("oge")));
                r.map(drop)
            }
            Step::While { cond, max, skip_errors, steps } => {
                for n in 1.. {
                    if !self.holds(cond)? {
                        break;
                    }
                    if n > *max as usize {
                        self.cap(path);
                        break;
                    }
                    if !self.turn(steps, path, n, *skip_errors)? {
                        break;
                    }
                }
                Ok(())
            }
            Step::Retry { times, delay, steps } => {
                let times = (*times).max(1) as usize;
                for n in 1..=times {
                    match self.steps(steps, &format!("{path}[{n}].")) {
                        Err(End::Fail(c)) if n < times && !fatal(c) => {
                            self.recovered();
                            self.rest(secs(*delay))?;
                        }
                        r => return r,
                    }
                }
                Ok(())
            }
            Step::If { cond, steps, otherwise } => {
                if self.holds(cond)? { self.steps(steps, &format!("{path}.")) } else { self.steps(otherwise, &format!("{path}.değilse.")) }
            }
            Step::Break => Err(End::Break),
            Step::Continue => Err(End::Continue),
        }
    }
}

/// Yeniden denemenin ya da turu atlamanın çözmeyeceği hatalar.
fn fatal(code: &str) -> bool {
    matches!(code, "cancelled" | "declined" | "step_limit" | "tab_closed" | "stopped" | "chrome_not_connected" | "chrome_disconnected" | "blocked_site" | "no_item" | "unknown_var")
}

fn secs(s: f64) -> Duration {
    Duration::from_secs_f64(if s.is_finite() { s.clamp(0.0, 86_400.0) } else { 0.0 })
}

fn percent(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

pub fn run_flow(browser: &dyn Browser, host: &dyn Host, flow: &Flow) -> Outcome {
    // İçe aktarılan akışta doldurulmamış yer varsa hiç başlama.
    let text = serde_json::to_string(&flow.steps).unwrap_or_default();
    if text.contains("DOLDUR:") || text.contains("[[gizli:") {
        return Outcome { step: "0".into(), code: "needs_value", ..Outcome::default() };
    }
    let tab = match browser.call("open", json!({"url": flow.url})) {
        Ok(r) => r["tab"].as_i64().unwrap_or_default(),
        Err(e) => return Outcome { step: "0".into(), code: code_of(&e), ..Outcome::default() },
    };
    let mut e = Engine::new(browser, host, tab);
    // Döngü dışındaki "çık", akışı bitirir.
    match e.steps(&flow.steps, "") {
        Err(End::Fail(c)) => e.outcome.code = c,
        _ => e.outcome.ok = true,
    }
    // Kendi sekmemiz; hata olduysa kullanıcı baksın diye açık kalır.
    let _ = browser.call(if flow.keep_tab || !e.outcome.ok { "release" } else { "close" }, json!({"tab": tab}));
    e.outcome
}
