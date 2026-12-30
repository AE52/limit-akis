//! Adımları ve iç içe döngüleri yürütür. Dışarı verdiği hatalarda yalnız adım yolu ve kod vardır.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::bridge::{Browser, code_of};
use crate::calc::{calc, show};
use crate::find::{self, Found, Gray};
use crate::flow::{Act, Cond, CondKind, Flow, Step, Target};
use crate::{store, when};

const PAGE: &str = include_str!("page.js");
/// Chrome'a giden mesaj en çok 1 MB; base64 üçte bir büyütür.
const FILE_PART: usize = 600 * 1024 / 3 * 3;
const MARKED: &str = "[data-limit-akis]";
/// Yanlış kurulmuş bir döngü sonsuza dek sürmesin.
const MAX_ACTIONS: u64 = 100_000;

pub trait Host {
    fn stopped(&self) -> bool;
    /// Yürütülen adımın yolu ("3[4].2": 3. adımdaki döngünün 4. turu, 2. adım) ve toplam işlem sayısı.
    fn progress(&self, path: &str, actions: u64);
    fn approve(&self, text: &str) -> bool;
    fn notify(&self, text: &str);
    /// Yüklenecekler klasöründen dosyanın adı ve içeriği.
    fn file(&self, name: &str) -> Result<(String, Vec<u8>), &'static str> { store::upload(name) }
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
    /// Kaydedilen metinler, öğesine göre; sonraki çalışmanın "değişti mi" koşulu için.
    pub memory: Map<String, Value>,
    /// Bu çalışmada işlenen yeni kayıtlar: ad ve metin.
    pub done: Vec<(String, String)>,
    /// Son 40 adım: yol, süre, hata kodu.
    pub trace: VecDeque<Value>,
}

/// Akışın önceki çalışmalardan bildikleri.
#[derive(Default)]
pub struct Past {
    /// Önceki çalışmanın memory'si.
    pub memory: Value,
    /// Daha önce işlenmiş kayıtlar: ad ve metin.
    pub seen: HashSet<(String, String)>,
    /// Öteki akışların son kaydettikleri, akış adına göre.
    pub tables: Value,
}

impl From<Value> for Past {
    fn from(memory: Value) -> Self { Self { memory, ..Self::default() } }
}

pub struct Engine<'a> {
    pub browser: &'a dyn Browser,
    pub host: &'a dyn Host,
    pub tab: i64,
    pub chain: Vec<(String, usize)>,
    pub vars: HashMap<String, String>,
    pub patience: Duration,
    pub outcome: Outcome,
    pub past: Past,
    seen: RefCell<Value>,
}

impl<'a> Engine<'a> {
    pub fn new(browser: &'a dyn Browser, host: &'a dyn Host, tab: i64) -> Self {
        Self { browser, host, tab, chain: vec![], vars: HashMap::new(), patience: Duration::from_secs(20), outcome: Outcome::default(), past: Past::default(), seen: RefCell::default() }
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

    /// Başlayan sayfa değişimi bitene kadar bekler. İndirme de değişim gibi başlar ama sayfa kalır: 10 sn yeter.
    fn arrived(&self) -> Done {
        self.poll(Duration::from_secs(10), || Ok(self.js("leaving", json!([]))? == false))?;
        self.loaded()
    }

    /// Cevabı verilmemiş bir "Emin misiniz?" kutusu "hayır" sayılır ve adım hatayla durur: iş yapılmış sanılmasın.
    fn settled(&self) -> Done {
        // Sayfa o anda değişiyorsa sorulamaz.
        if self.js("asked", json!([])).is_ok_and(|a| a == true) {
            return Err(End::Fail("dialog"));
        }
        self.arrived()
    }

    fn leave(&self, method: &str) -> Done {
        self.js("stamp", json!([]))?;
        self.call(method, json!({}))?;
        self.poll(Duration::from_secs(10), || Ok(self.js("fresh", json!([method == "reload"]))? == true))?;
        self.loaded()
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
        if t.selector.is_none() && let Some(image) = &t.image {
            return self.look(image, t, field);
        }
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

    /// Görüntü parçasını sayfanın o anki görüntüsünde arar; yeri CSS pikseliyle.
    fn glimpse(&self, part: &Gray) -> Result<Result<[f64; 4], f32>, End> {
        let r = self.call("screenshot", json!({"format": "png"}))?;
        let page = r["png"].as_str().and_then(find::unbase64).and_then(|b| find::decode(&b)).ok_or(End::Fail("step_failed"))?;
        // Görüntü kaydırma çubuğunu da içerir; genişliği sayfanın kendisi söyler.
        let k = self.js("width", json!([]))?.as_f64().filter(|w| *w > 0.0).ok_or(End::Fail("step_failed"))? / page.w as f64;
        match find::find(&page, part).ok_or(End::Fail("bad_image"))? {
            Found::Hit(h) => Ok(Ok([h.x * k, h.y * k, h.w * k, h.h * k])),
            Found::Many => Err(End::Fail("image_many")),
            Found::None(score) => Ok(Err(score)),
        }
    }

    /// Kullanıcının işaretlediği yeri görünüşünden bulur. Ekranda yoksa sayfayı baştan sona gezer; yine yoksa yazısıyla dener.
    fn look(&self, image: &str, t: &Target, field: bool) -> Result<Value, End> {
        let part = find::unbase64(image).and_then(|b| find::decode(&b)).ok_or(End::Fail("bad_image"))?;
        let began = Instant::now();
        let (mut last, mut best, mut many) = (None::<[f64; 4]>, 0f32, false);
        let still = self.poll(self.patience, || {
            many = false;
            let at = match self.glimpse(&part) {
                Ok(Ok(at)) => at,
                Ok(Err(score)) => {
                    (last, best) = (None, best.max(score));
                    // Önce sayfanın yüklenmesine zaman tanınır.
                    if began.elapsed() > self.patience.min(Duration::from_secs(4)) {
                        self.js("roll", json!([]))?;
                    }
                    return Ok(false);
                }
                Err(e) => {
                    many = e == End::Fail("image_many");
                    last = None;
                    return Err(e);
                }
            };
            // Yüklenirken kayan sayfada eski yere tıklanmasın: iki bakışta da aynı yerde olmalı.
            let same = last.is_some_and(|l| (l[0] - at[0]).abs() < 3.0 && (l[1] - at[1]).abs() < 3.0);
            last = Some(at);
            Ok(same)
        })?;
        let Some([x, y, w, h]) = last.filter(|_| still) else {
            if let Some(text) = t.text.as_deref().filter(|t| !t.is_empty()) {
                return self.locate(&Target { text: Some(text.into()), ..Target::default() }, field);
            }
            let mut seen = self.js("diag", json!([[], null, null, false])).unwrap_or_default();
            if seen.is_object() {
                seen["score"] = json!((f64::from(best) * 100.0).round() / 100.0);
            }
            *self.seen.borrow_mut() = seen;
            return Err(End::Fail(if many { "image_many" } else { "image_not_found" }));
        };
        let [fx, fy] = t.spot.unwrap_or([0.5, 0.5]);
        let (x, y) = ((x + w * fx.clamp(0.0, 1.0)).round(), (y + h * fy.clamp(0.0, 1.0)).round());
        self.js("at", json!([x, y, field]))?;
        Ok(json!({"x": x, "y": y, "js": false}))
    }

    fn holds(&self, c: &Cond) -> Result<bool, End> {
        match c.kind {
            CondKind::Changed => {
                let now = self.vars.get(&c.value).ok_or(End::Fail("unknown_var"))?;
                // İlk çalışmada karşılaştıracak bir şey yok: değişmemiş sayılır.
                return Ok(self.past.memory[self.memory_key(&c.value)].as_str().is_some_and(|old| old != now));
            }
            CondKind::New => {
                let now = self.vars.get(&c.value).ok_or(End::Fail("unknown_var"))?;
                return Ok(!now.is_empty() && !self.past.seen.contains(&(c.value.clone(), now.clone())));
            }
            CondKind::Has | CondKind::HasNot => {
                let found = low(&self.fill(&c.value, false)?).contains(&low(&self.fill(&c.than, false)?));
                return Ok(found == (c.kind == CondKind::Has));
            }
            CondKind::Below | CondKind::Above => {
                let n = |t: &str| self.fill(t, false).and_then(|t| number(&t).ok_or(End::Fail("not_a_number")));
                let (a, b) = (n(&c.value)?, n(&c.than)?);
                return Ok(if c.kind == CondKind::Below { a < b } else { a > b });
            }
            _ => {}
        }
        self.loaded()?;
        let value = self.fill(&c.value, false)?;
        let args = json!([self.chain_for(c.item)?, c.kind, value]);
        self.poll(Duration::from_secs(c.wait), || Ok(self.js("cond", args.clone())? == true))
    }

    /// Listede satırın kendisi, sayfadaki öğelerde sırası: atlanan bir tur ötekileri kaydırmaz.
    fn memory_key(&self, name: &str) -> String {
        let at: Vec<_> = self.chain.iter().map(|(_, i)| i.to_string()).collect();
        format!("{name}|{}|{}", self.vars.get("oge").map_or("", String::as_str), at.join("."))
    }

    fn value(&self, name: &str) -> Option<String> {
        self.vars.get(name).cloned().or_else(|| {
            // Önceki çalışmada yoksa boş: ilk çalışma hata vermesin.
            let old = name.strip_prefix("onceki.").filter(|n| self.vars.contains_key(*n))?;
            Some(self.past.memory[self.memory_key(old)].as_str().unwrap_or_default().into())
        }).or_else(|| when::value(name, store::now()))
    }

    /// {{oge}}, {{oge.2}}, {{sira}}, {{bugun}}, {{saat}} ve kaydedilmiş {{ad}} değerlerini yerine koyar.
    fn fill(&self, template: &str, in_url: bool) -> Result<String, End> {
        let encode = in_url && !template.trim_start().starts_with("{{");
        let (mut out, mut rest) = (String::new(), template);
        while let Some((before, after)) = rest.split_once("{{") {
            let Some((name, tail)) = after.split_once("}}") else { break };
            let name = name.trim();
            let value = self.value(name).ok_or(End::Fail("unknown_var"))?;
            out.push_str(before);
            if encode { out.push_str(&percent(&value)) } else { out.push_str(&value) }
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

    fn keep(&mut self, name: &str, text: String, row: bool) {
        self.outcome.memory.insert(self.memory_key(name), text.clone().into());
        if row {
            let column = self.outcome.out.entry(name).or_insert_with(|| json!([]));
            column.as_array_mut().unwrap().push(text.clone().into());
        }
        self.vars.insert(name.into(), text);
    }

    /// Satırların her biri: {{oge}} istenen sütun, {{oge.AD}} aynı satırdaki öteki sütunlar.
    fn saved_rows(&self, name: &str, flow: &str) -> Result<Vec<Vec<(String, String)>>, End> {
        let table = if flow.is_empty() { Some(&self.outcome.out) } else { self.past.tables[flow].as_object() };
        let table = table.ok_or(End::Fail("no_data"))?;
        let cell = |v: &Value, i: usize| v.get(i).and_then(Value::as_str).unwrap_or_default().to_string();
        let column = table.get(name).ok_or(End::Fail("no_data"))?;
        let row = |i| table.iter().map(|(k, v)| (format!("oge.{k}"), cell(v, i))).chain([("oge".to_string(), cell(column, i))]).collect();
        Ok((0..column.as_array().map_or(0, Vec::len)).filter(|&i| !cell(column, i).trim().is_empty()).map(row).collect())
    }

    /// Dıştaki listenin öğesi geri gelir; içeride kaydedilen değerler kalır.
    fn restore_item(&mut self, outer: HashMap<String, String>) {
        self.vars.retain(|k, _| !k.starts_with("oge"));
        self.vars.extend(outer.into_iter().filter(|(k, _)| k.starts_with("oge")));
    }

    pub fn steps(&mut self, steps: &[Step], prefix: &str) -> Done {
        for (i, s) in steps.iter().enumerate() {
            if s.off {
                continue;
            }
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
        let before: Vec<_> = if skip_errors { saves(steps).into_iter().map(|c| (c, self.rows(c))).collect() } else { vec![] };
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
                self.level(&before);
                Ok(true)
            }
            Err(e) => Err(e),
        }
    }

    fn rows(&self, column: &str) -> usize {
        self.outcome.out.get(column).and_then(Value::as_array).map_or(0, Vec::len)
    }

    /// Yarıda kalan turun eksik hücrelerini boş doldurur: sonraki satırlar kaymaz.
    fn level(&mut self, before: &[(&str, usize)]) {
        let grew = before.iter().map(|(c, n)| self.rows(c) - n).max().unwrap_or(0).max(1);
        for (c, n) in before {
            let column = self.outcome.out.entry(*c).or_insert_with(|| json!([]));
            column.as_array_mut().unwrap().resize(n + grew, "".into());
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
        match &s.act {
            Act::Click { target, here, dialog } => {
                let at = self.locate(target, false)?;
                let real = at["js"] == false;
                self.js("arm", json!([here, dialog]))?;
                self.call("click", at)?;
                self.rest(Duration::from_millis(500))?;
                // Sayfa o anda değişiyorsa sorulamaz: tıklama ulaşmış demektir.
                if real && self.js("missed", json!([])).is_ok_and(|m| m == true) {
                    self.call("click", json!({"selector": MARKED, "js": true}))?;
                    self.rest(Duration::from_millis(500))?;
                }
                self.settled()
            }
            Act::Type { target, value, clear, submit } => {
                let text = self.fill(value, false)?;
                let at = self.locate(target, true)?;
                // Takvim ve saat alanları tuşla yazılınca tarayıcının diline göre davranır.
                let dated = self.js("dated", json!([text]))?;
                if dated == "bad" {
                    return Err(End::Fail("bad_date"));
                }
                if at["js"] == true || dated == true {
                    self.js("focus", json!([]))?;
                } else {
                    self.call("click", at)?;
                }
                if *submit {
                    self.js("arm", json!([]))?;
                }
                if dated != true {
                    self.call("type", json!({"text": text, "clear": clear, "submit": submit}))?;
                } else if *submit {
                    self.call("key", json!({"key": "enter"}))?;
                }
                if *submit {
                    self.rest(Duration::from_millis(500))?;
                    self.settled()?;
                }
                Ok(())
            }
            Act::Save { target, name, attr, temp, after, before } => {
                if target.selector.is_none() && target.text.is_none() && target.image.is_none() {
                    return Err(End::Fail("element_not_found"));
                }
                self.locate(target, false)?;
                let text = if attr.is_empty() {
                    self.call("text", json!({"selector": MARKED, "links": false, "fields": false}))?["text"].take()
                } else {
                    self.js("attr", json!([attr]))?
                };
                let text = text.as_str().ok_or(End::Fail("no_attribute"))?;
                let text = between(text, after, before).ok_or(End::Fail("no_match"))?.trim().to_string();
                self.keep(name, text, !temp);
                Ok(())
            }
            Act::Select { target, value } => {
                let value = self.fill(value, false)?;
                self.locate(target, true)?;
                self.js("arm", json!([]))?;
                // Seçenekler sonradan yüklenebilir.
                if !self.poll(self.patience, || Ok(self.js("choose", json!([value]))? == true))? {
                    return Err(End::Fail("option_not_found"));
                }
                self.rest(Duration::from_millis(500))?;
                self.settled()
            }
            Act::Upload { target, value } => {
                let (name, body) = self.host.file(&self.fill(value, false)?).map_err(End::Fail)?;
                let aimed = target.selector.is_some() || target.text.is_some();
                if aimed { self.locate(target, false)?; }
                if !self.poll(self.patience, || Ok(self.js("hasFile", json!([aimed]))? == true))? {
                    return Err(End::Fail("no_file_field"));
                }
                self.js("arm", json!([]))?;
                self.js("filePart", json!([Value::Null]))?;
                for part in body.chunks(FILE_PART) {
                    if self.js("filePart", json!([base64(part)]))? != true {
                        return Err(End::Fail("step_failed"));
                    }
                }
                if self.js("attach", json!([aimed, name, mime(&name)]))? != true {
                    return Err(End::Fail("no_file_field"));
                }
                self.rest(Duration::from_millis(500))?;
                self.settled()
            }
            Act::Calc { name, formula, keep } => {
                // Toplanan değer ilk turda henüz yoktur: 0 sayılır.
                let n = calc(formula, |v| match self.value(v) {
                    Some(t) => number(&t).ok_or("not_a_number"),
                    None if v == name => Ok(0.0),
                    None => Err("unknown_var"),
                });
                let n = n.map_err(End::Fail)?;
                if !n.is_finite() {
                    return Err(End::Fail("not_a_number"));
                }
                self.keep(name, show(n), *keep);
                Ok(())
            }
            Act::Key { key } => self.call("key", json!({"key": key})).map(drop),
            Act::Goto { url } => self.call("navigate", json!({"url": self.fill(url, true)?})).map(drop),
            Act::WaitText { text } => {
                let args = json!([[], "text", self.fill(text, false)?]);
                let found = self.poll(self.patience.max(Duration::from_secs(45)), || Ok(self.js("cond", args.clone())? == true))?;
                if !found {
                    *self.seen.borrow_mut() = self.js("diag", json!([[], null, null, false])).unwrap_or_default();
                    return Err(End::Fail("timeout"));
                }
                Ok(())
            }
            Act::WaitImage { target } => self.locate(target, false).map(drop),
            Act::Sleep { seconds } => self.rest(secs(*seconds)),
            Act::Scroll { to } => {
                let params = if to == "bottom" || to == "top" { json!({"to": to}) } else { json!({}) };
                if to == "bottom" && self.js("nudge", json!([]))? == true {
                    self.rest(Duration::from_millis(150))?;
                }
                self.call("scroll", params)?;
                self.rest(Duration::from_millis(500))
            }
            Act::Back => self.leave("back"),
            Act::Reload => self.leave("reload"),
            Act::Approve { text } => if self.host.approve(&self.fill(text, false)?) { Ok(()) } else { Err(End::Fail("declined")) },
            Act::Notify { text } => {
                self.host.notify(&self.fill(text, false)?);
                Ok(())
            }

            Act::Repeat { times, skip_errors, steps } => {
                for n in 1..=*times as usize {
                    if !self.turn(steps, path, n, *skip_errors)? {
                        break;
                    }
                }
                Ok(())
            }
            Act::ForEach { selector, item, max, skip_errors, steps } => {
                self.chain_for(*item)?;
                let outer = if *item { None } else { Some(std::mem::take(&mut self.chain)) };
                let r = self.for_each(selector, *max as usize, *skip_errors, steps, path);
                if let Some(outer) = outer {
                    self.chain = outer;
                }
                r
            }
            Act::ForList { items, skip_errors, steps } => {
                let outer = self.vars.clone();
                let mut r = Ok(true);
                for (i, line) in items.lines().filter(|l| !l.trim().is_empty()).enumerate() {
                    self.list_vars(line.trim());
                    r = self.turn(steps, path, i + 1, *skip_errors);
                    if !matches!(r, Ok(true)) {
                        break;
                    }
                }
                self.restore_item(outer);
                r.map(drop)
            }
            Act::ForSaved { name, flow, skip_errors, steps } => {
                let outer = self.vars.clone();
                let mut r = Ok(true);
                for (i, row) in self.saved_rows(name, flow)?.into_iter().enumerate() {
                    self.vars.retain(|k, _| !k.starts_with("oge"));
                    self.vars.extend(row);
                    r = self.turn(steps, path, i + 1, *skip_errors);
                    if !matches!(r, Ok(true)) {
                        break;
                    }
                }
                self.restore_item(outer);
                r.map(drop)
            }
            Act::While { cond, max, skip_errors, steps } => {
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
            Act::Retry { times, delay, steps } => {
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
            Act::If { cond, steps, otherwise } => {
                if cond.kind == CondKind::New {
                    let item = (cond.value.clone(), self.vars.get(&cond.value).cloned().unwrap_or_default());
                    if self.holds(cond)? {
                        let r = self.steps(steps, &format!("{path}."));
                        // Yarıda kalan kayıt sonraki çalışmada yeniden denenir.
                        if !matches!(r, Err(End::Fail(_))) {
                            self.past.seen.insert(item.clone());
                            self.outcome.done.push(item);
                        }
                        return r;
                    }
                    return self.steps(otherwise, &format!("{path}.değilse."));
                }
                if self.holds(cond)? { self.steps(steps, &format!("{path}.")) } else { self.steps(otherwise, &format!("{path}.değilse.")) }
            }
            Act::Break => Err(End::Break),
            Act::Continue => Err(End::Continue),
        }
    }
}

/// Adımların kaydettiği sütunlar.
fn saves(steps: &[Step]) -> Vec<&str> {
    let mut all = vec![];
    for s in steps.iter().filter(|s| !s.off) {
        match &s.act {
            Act::Save { name, temp: false, .. } | Act::Calc { name, keep: true, .. } => all.push(name.as_str()),
            Act::Repeat { steps, .. } | Act::ForEach { steps, .. } | Act::ForList { steps, .. } | Act::ForSaved { steps, .. } | Act::While { steps, .. } | Act::Retry { steps, .. } => all.extend(saves(steps)),
            Act::If { steps, otherwise, .. } => {
                all.extend(saves(steps));
                all.extend(saves(otherwise));
            }
            _ => {}
        }
    }
    all.sort_unstable();
    all.dedup();
    all
}

/// Yeniden denemenin ya da turu atlamanın çözmeyeceği hatalar.
pub fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    bytes.chunks(3).flat_map(|c| {
        let n = c.iter().fold(0u32, |n, &b| n << 8 | b as u32) << (8 * (3 - c.len()));
        (0..4).map(move |i| if i > c.len() { '=' } else { ABC[(n >> (18 - 6 * i)) as usize & 63] as char })
    }).collect()
}

/// Siteler çoğu kez dosyanın türüne bakar.
fn mime(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or_default().to_lowercase().as_str() {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "txt" => "text/plain",
        "csv" => "text/csv",
        "html" => "text/html",
        "json" => "application/json",
        "xml" => "text/xml",
        "zip" => "application/zip",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "mp3" => "audio/mpeg",
        "mp4" => "video/mp4",
        _ => "",
    }
}

fn fatal(code: &str) -> bool {
    matches!(code, "cancelled" | "declined" | "step_limit" | "tab_closed" | "stopped" | "chrome_not_connected" | "chrome_disconnected" | "blocked_site" | "no_item" | "unknown_var" | "no_data" | "bad_formula" | "bad_image")
}

fn between<'a>(text: &'a str, after: &str, before: &str) -> Option<&'a str> {
    let rest = if after.is_empty() { text } else { text.split_once(after)?.1 };
    if before.is_empty() { Some(rest) } else { Some(rest.split_once(before)?.0) }
}

fn low(t: &str) -> String {
    t.replace('I', "ı").replace('İ', "i").to_lowercase()
}

fn secs(s: f64) -> Duration {
    Duration::from_secs_f64(if s.is_finite() { s.clamp(0.0, 86_400.0) } else { 0.0 })
}

/// Metindeki ilk sayı: "1.234,50 TL", "£51.77", "1 299 ₺".
pub fn number(text: &str) -> Option<f64> {
    let c: Vec<char> = text.chars().collect();
    let start = c.iter().position(char::is_ascii_digit)?;
    let digits = |i: usize| c[i..].iter().take_while(|c| c.is_ascii_digit()).count();
    let (mut s, mut i) = (String::new(), start);
    while i < c.len() {
        match c[i] {
            d if d.is_ascii_digit() => s.push(d),
            p @ ('.' | ',') if i + 1 < c.len() && digits(i + 1) > 0 => s.push(p),
            // Boşluk yalnız binlik ayırıcıysa sayıyı sürdürür.
            ' ' | '\u{a0}' | '\u{202f}' if i + 1 < c.len() && digits(i + 1) == 3 => {}
            _ => break,
        }
        i += 1;
    }
    let last = s.rfind(['.', ',']);
    let decimal = last.filter(|&p| {
        let (mark, seps) = (&s[p..=p], s.matches(['.', ',']).count());
        let mixed = s.contains('.') && s.contains(',');
        if mixed { s.matches(mark).count() == 1 } else { seps == 1 && (s.len() - p != 4 || s.starts_with('0')) }
    });
    let clean: String = s.char_indices().filter_map(|(i, c)| if Some(i) == decimal { Some('.') } else { c.is_ascii_digit().then_some(c) }).collect();
    let n: f64 = clean.parse().ok()?;
    Some(if start > 0 && matches!(c[start - 1], '-' | '−') && (start == 1 || c[start - 2].is_whitespace()) { -n } else { n })
}

fn percent(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

pub fn unfilled(flow: &Flow) -> bool {
    // Kapalı adımın boş yeri akışı durdurmaz.
    fn open(steps: &[Value]) -> Vec<Value> {
        steps.iter().filter(|s| s["off"] != true).cloned().map(|mut s| {
            for k in ["steps", "otherwise"] {
                if let Some(l) = s[k].as_array() { s[k] = open(l).into(); }
            }
            s
        }).collect()
    }
    let steps = serde_json::to_value(&flow.steps).unwrap_or_default();
    let text = Value::from(open(steps.as_array().map_or(&[], Vec::as_slice))).to_string();
    text.contains("DOLDUR:") || text.contains("[[gizli:")
}

/// leave_open: hata olursa sekme, kullanıcı baksın diye açık kalır.
pub fn run_flow(browser: &dyn Browser, host: &dyn Host, flow: &Flow, past: impl Into<Past>, leave_open: bool) -> Outcome {
    // İçe aktarılan akışta doldurulmamış yer varsa hiç başlama.
    if unfilled(flow) {
        return Outcome { step: "0".into(), code: "needs_value", ..Outcome::default() };
    }
    let tab = match browser.call("open", json!({"url": flow.url})) {
        Ok(r) => r["tab"].as_i64().unwrap_or_default(),
        Err(e) => return Outcome { step: "0".into(), code: code_of(&e), ..Outcome::default() },
    };
    let mut e = Engine::new(browser, host, tab);
    e.past = past.into();
    // Döngü dışındaki "çık", akışı bitirir.
    match e.steps(&flow.steps, "") {
        Err(End::Fail(c)) => e.outcome.code = c,
        _ => e.outcome.ok = true,
    }
    // Kendi sekmemiz. Açık kalırsa sayfanın soruları yine kullanıcıya sorulur.
    let open = flow.keep_tab || (leave_open && !e.outcome.ok);
    if open { let _ = e.js("disarm", json!([])); }
    let _ = browser.call(if open { "release" } else { "close" }, json!({"tab": tab}));
    e.outcome
}
