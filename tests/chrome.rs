//! Gerçek Chrome'da, panel üzerinden uçtan uca. Sahte bir site ve geçici veri klasörü kullanır.
//! cargo test --test chrome -- --ignored --nocapture   (SHOTS=klasör: ekran görüntülerini yazar)

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::{sleep, spawn};
use std::time::{Duration, Instant};

use limit_akis::bridge::{Bridge, Browser};
use serde_json::{Value, json};
use tiny_http::{Header, Response, Server};

const BIN: &str = env!("CARGO_BIN_EXE_limit-akis");

struct Panel { b: Bridge, tab: i64, child: Child }

impl Panel {
    fn js(&self, js: &str) -> Value {
        let r = self.b.call("eval", json!({"tab": self.tab, "js": js})).unwrap();
        serde_json::from_str(r["value"].as_str().unwrap()).unwrap_or(Value::Null)
    }
    fn until(&self, js: &str) {
        let end = Instant::now() + Duration::from_secs(40);
        while self.js(js) != true {
            assert!(Instant::now() < end, "olmadı: {js} · {}", self.js("$('msg').textContent"));
            sleep(Duration::from_millis(150));
        }
    }
    fn idle(&self) { self.until("!/…$/.test($('msg').textContent)") }
    /// Sıradaki kayıtlar diske yazılana ve mesajı görünene kadar bekler.
    fn stored(&self) {
        self.js("window.written=false,saved.catch(()=>{}).then(()=>setTimeout(()=>{written=true},50)),1");
        self.until("written");
    }
    fn press(&self, js: &str) { self.js(&format!("({js}).click(),1")); self.idle() }
    /// Ekran görüntüsünde, sitedeki öğenin ortasına tıklar.
    fn mark(&self, x: u32, y: u32) {
        self.js(&format!("(()=>{{const i=$('img'),r=i.getBoundingClientRect();i.dispatchEvent(new MouseEvent('click',{{bubbles:true,clientX:r.left+{x}/view.w*r.width,clientY:r.top+{y}/view.h*r.height}}));return 1}})()"));
        self.until("!$('act').hidden");
        self.idle();
    }
    /// "Adım ekle" listesinden, kullanıcının bastığı düğmeyle.
    fn add(&self, kind: &str) { self.js("$('pick').hidden&&$('xb').click(),1"); self.press(&format!("$('kinds').querySelector('[data-k={kind}]')")) }
    fn shot(&self, name: &str) {
        let Some(dir) = std::env::var_os("SHOTS").map(PathBuf::from) else { return };
        // Profil adı ve e-postası görüntüye girmesin.
        self.js("[...$('profile').options,...$('sprof').options].forEach(o=>o.text='Chrome profili'),1");
        let r = self.b.call("screenshot", json!({"tab": self.tab, "width": 1280})).unwrap();
        let mut p = Command::new("/usr/bin/base64").args(["-D", "-o"]).arg(dir.join(name)).stdin(Stdio::piped()).spawn().unwrap();
        p.stdin.take().unwrap().write_all(r["png"].as_str().unwrap().as_bytes()).unwrap();
        assert!(p.wait().unwrap().success());
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        let _ = self.b.call("close", json!({"tab": self.tab}));
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// İkişer ürünlü üç sayfa; her ürünün ayrıntı sayfası ve bir arama formu var.
fn site(asked: Arc<Mutex<Vec<String>>>) -> String {
    let s = Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", s.server_addr());
    spawn(move || for r in s.incoming_requests() {
        let url = r.url().to_string();
        let body = if let Some(q) = url.strip_prefix("/ara?q=") {
            asked.lock().unwrap().push(q.into());
            "<h1 id=sonuc>Bulundu</h1><a href='/?p=1'>Liste</a>".to_string()
        } else if url == "/menu" {
            "<select id=renk style='display:block;height:40px;width:300px'><option>Seç<option>Kırmızı<option>Mavi</select><a target=_blank href=/urun/9 style='display:block;height:40px;width:300px'>Dokuz</a>".to_string()
        } else if let Some(n) = url.strip_prefix("/urun/") {
            format!("<h1 id=baslik style='margin:10px 0;height:40px'>Ürün {n}</h1><p id=fiyat style='height:60px'>{n}0 TL</p>")
        } else {
            let p: u32 = url.strip_prefix("/?p=").and_then(|p| p.parse().ok()).unwrap_or(1);
            let rows: String = (1..=2).map(|i| (p - 1) * 2 + i).map(|n| format!("<tr><td>Ürün {n}</td><td><a href=/urun/{n}>Ayrıntı</a></td></tr>")).collect();
            let next = if p < 3 { format!("<a id=sonraki href='/?p={}'>Sonraki sayfa</a>", p + 1) } else { String::new() };
            format!("<form action=/ara><input name=q placeholder=Arama></form><table>{rows}</table>{next}")
        };
        let html = format!("<!doctype html><meta charset=utf-8><title>Deneme mağazası</title><style>body{{margin:0;font:20px sans-serif}}form{{height:60px}}input{{width:300px;height:40px;font:inherit}}tr{{height:50px}}td{{width:200px}}table{{border-collapse:collapse;height:100px}}td{{border:1px solid #bbb;padding:0 8px}}#sonraki{{display:block;height:40px;margin-top:20px}}</style>{body}");
        let _ = r.respond(Response::from_string(html).with_header(Header::from_bytes("Content-Type", "text/html; charset=utf-8").unwrap()));
    });
    base
}

fn command(dir: &Path) -> Command {
    let mut c = Command::new(BIN);
    c.env("LIMIT_AKIS_DIR", dir).env("LIMIT_AKIS_QUIET", "1");
    c
}

fn start(name: &str) -> (Panel, PathBuf) {
    let dir = std::env::temp_dir().join(format!("limit-akis-test-{name}-{}", std::process::id()));
    let mut child = command(&dir).args(["panel", "--url"]).stdout(Stdio::piped()).spawn().unwrap();
    let mut url = String::new();
    BufReader::new(child.stdout.take().unwrap()).read_line(&mut url).unwrap();
    let b = Bridge { profile: String::new() };
    let tab = b.call("open", json!({"url": url.trim()})).unwrap()["tab"].as_i64().unwrap();
    let p = Panel { b, tab, child };
    p.until("$('profile').options.length>0");
    // Testler Türkçe yazıları okur; kullanıcının seçtiği dil çerezi değişmez.
    p.js("tongue('tr'),setView('liste'),1");
    p.idle();
    (p, dir)
}

fn read(dir: &Path, f: &str) -> Value {
    std::fs::read(dir.join("data").join(f)).map_or(Value::Null, |b| serde_json::from_slice(&b).unwrap())
}

fn runs(dir: &Path) -> usize { read(dir, "runs.json").as_array().map_or(0, Vec::len) }

fn wait_runs(dir: &Path, n: usize) {
    let end = Instant::now() + Duration::from_secs(40);
    while runs(dir) < n {
        assert!(Instant::now() < end, "{n}. çalışma gelmedi");
        sleep(Duration::from_millis(200));
    }
    assert_eq!(read(dir, "runs.json")[0]["ok"], true, "{}", read(dir, "runs.json")[0]);
}

#[test]
#[ignore = "tests/chromium.sh ile ya da bağlı bir Chrome ile"]
fn ai_written_flow_imports_and_runs_by_event_and_clock() {
    let asked = Arc::new(Mutex::new(vec![]));
    let base = site(asked.clone());
    let (p, dir) = start("ai");
    let paste = |text: &str| p.js(&format!("$('ai').open=true,$('aij').value={},1", json!(text)));

    paste(r#"Tabii! ```json {"name":"x","url":"https://a","steps":[{"type":"click","metin":"b"}]} ```"#);
    p.press("$('ain')");
    assert!(p.js("$('aie').textContent").as_str().unwrap().contains("steps[0]"), "hata yeri görünmeli");
    p.shot("yapay-zeka.png");

    let flow = json!({"name": "AI akışı", "url": base, "steps": [
        {"type": "forList", "items": "elma;1\nçam;2", "steps": [
            {"type": "type", "text": "Arama", "value": "{{oge.1}}", "clear": true, "submit": true},
            {"type": "waitText", "text": "Bulundu"}, {"type": "click", "text": "Liste"}]},
        {"type": "while", "cond": {"kind": "exists", "value": "#sonraki", "wait": 1}, "max": 9, "steps": [{"type": "click", "text": "Sonraki sayfa"}]},
        {"type": "forEach", "selector": "tbody tr", "steps": [
            {"type": "save", "selector": "td", "item": true, "name": "ad"}, {"type": "click", "text": "Ayrıntı", "item": true},
            {"type": "save", "selector": "#fiyat", "name": "fiyat"}, {"type": "back"}]}]});
    paste(&format!("İşte akışın:\n```json\n{flow}\n```\nBaşka bir şey lazım mı?"));
    p.press("$('ain')");
    p.js("cur.profile='',save(),1");
    p.press("$('run')");
    wait_runs(&dir, 1);
    let r = read(&dir, "results.json");
    let r = r.as_object().unwrap().values().next().unwrap();
    assert_eq!((&r["ad"], &r["fiyat"]), (&json!(["Ürün 5", "Ürün 6"]), &json!(["50 TL", "60 TL"])));
    assert_eq!(*asked.lock().unwrap(), ["elma", "%C3%A7am"]);

    // Prompt: iş ve akış var, yazılan değerler yok; dönüşte değerler yerine gelir.
    p.js("$('job').value='Şunu yap',$('aif').checked=true,window.P=null,prompt_().then(t=>P=t),1");
    p.until("!!P");
    let prompt = p.js("P").as_str().unwrap().to_string();
    assert!(prompt.contains("Şunu yap") && prompt.contains("[[gizli:1]]") && !prompt.contains("elma;1"));
    let back = prompt.rsplit("```json").next().unwrap().to_string();
    paste(&back);
    p.press("$('air')");
    assert_eq!(p.js("[S.flows.length,cur.steps[0].items]"), json!([1, "elma;1\nçam;2"]));

    // Sayfa yapısı: liste ve alanlar var, sayılar gizli.
    let t = p.b.call("open", json!({"url": base})).unwrap()["tab"].clone();
    let o = p.b.call("eval", json!({"tab": t, "js": format!("{}.outline()", include_str!("../src/page.js"))})).unwrap();
    let o: String = serde_json::from_str(o["value"].as_str().unwrap()).unwrap();
    p.b.call("close", json!({"tab": t})).unwrap();
    assert!(o.contains("tbody > tr  ×2") && o.contains(r#"input[name="q"]"#) && o.contains("Ürün 0") && !o.contains("Ürün 1"), "{o}");

    // Olay adı ve saat: ikisi de sormadan çalışacak şekilde.
    p.js("$('confirm').checked=false,$('confirm').onchange(),$('event').value='yedek-bitti',$('event').onchange(),1");
    p.idle();
    sleep(Duration::from_millis(500));
    assert!(command(&dir).args(["olay", "başka"]).status().unwrap().success());
    assert!(command(&dir).args(["olay", "yedek-bitti"]).status().unwrap().success());
    wait_runs(&dir, 2);
    p.js("$('everyMin').value=1,$('everyMin').onchange(),1");
    p.idle();
    let label = format!("dev.limit-akis.saat.{}", dir.file_name().unwrap().display());
    let plist = PathBuf::from(std::env::var("HOME").unwrap()).join(format!("Library/LaunchAgents/{label}.plist"));
    let end = Instant::now() + Duration::from_secs(5);
    while !plist.exists() { assert!(Instant::now() < end, "zamanlayıcı kurulmadı"); sleep(Duration::from_millis(100)) }
    sleep(Duration::from_secs(1));
    assert_eq!(runs(&dir), 2, "yeni kurulan zaman hemen başlatmamalı");
    // Dakikayı beklemek yerine son çalışmayı geriye al ve launchd'yi dürt.
    std::fs::write(dir.join("data/clock.json"), "{}").unwrap();
    let uid = Command::new("/usr/bin/id").arg("-u").output().unwrap();
    let job = format!("gui/{}/{label}", String::from_utf8_lossy(&uid.stdout).trim());
    assert!(Command::new("/bin/launchctl").args(["kickstart", &job]).status().unwrap().success());
    wait_runs(&dir, 3);
    p.js("$('everyMin').value=0,$('everyMin').onchange(),1");
    p.idle();
    sleep(Duration::from_secs(1));
    assert!(!plist.exists(), "zaman kalmayınca zamanlayıcı silinmeli");
    drop(p);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
#[ignore = "tests/chromium.sh ile ya da bağlı bir Chrome ile"]
fn panel_records_and_runs_loops() {
    let asked = Arc::new(Mutex::new(vec![]));
    let base = site(asked.clone());
    let (p, dir) = start("panel");
    let cmd = || command(&dir);
    let data = |f: &str| read(&dir, f);

    // Sayfa sayfa gez; her satırın adını kaydet, ayrıntısına gir, fiyatını al, geri dön.
    p.press("$('new')");
    p.js(&format!("cur.profile='',$('name').value='Fiyatları topla',$('name').onchange(),$('url').value='{base}/',$('url').onchange(),1"));
    p.idle();
    p.press("$('cap')");
    p.until("!!view");
    p.add("repeat");
    p.js("(()=>{const i=document.querySelector('#root input[type=number]');i.value=3;i.onchange();return 1})()");
    p.idle();
    p.mark(60, 85);
    p.js("$('lsel').selectedIndex=[...$('lsel').options].length-1,1");
    p.shot("kayit.png");
    p.press("document.querySelector('[data-a=forEach]')");
    p.mark(60, 85);
    assert_eq!(p.js("target.item"), true, "seçici döngü öğesine göre olmalı");
    p.js("$('sname').value='ad',1");
    p.press("document.querySelector('[data-a=save]')");
    p.mark(250, 85);
    p.press("document.querySelector('[data-a=click]')");
    p.mark(30, 92);
    p.js("$('sname').value='fiyat',1");
    p.press("document.querySelector('[data-a=save]')");
    p.add("back");
    // Döngüden sonra, "sonraki sayfa" varsa tıkla.
    p.press("[...document.querySelectorAll('#root .dest')].at(-2)");
    p.mark(60, 200);
    p.press("document.querySelector('[data-a=if]')");
    p.mark(60, 200);
    p.press("document.querySelector('[data-a=click]')");
    p.shot("adimlar.png");
    p.press("$('end')");
    p.js("$('run').click(),1");
    p.until("!!S.running && S.running.actions>3");
    // Panele geçmek akışın sekmesini arka plana atar; akış yine de sürmeli.
    p.b.call("screenshot", json!({"tab": p.tab, "width": 200})).unwrap();
    p.shot("calisirken.png");
    p.idle();
    assert_eq!(data("runs.json")[0]["ok"], true, "{}", data("runs.json"));
    let r = data("results.json");
    let r = r.as_object().unwrap().values().next().unwrap();
    let expect = |f: fn(u32) -> String| json!((1..=6).map(f).collect::<Vec<_>>());
    assert_eq!((&r["ad"], &r["fiyat"]), (&expect(|n| format!("Ürün {n}")), &expect(|n| format!("{n}0 TL"))));
    p.js("$('out').scrollIntoView(),1");
    p.shot("sonuc.png");

    // Limit hook'u: liste döngüsü bir kez çalışır, ikinci tetik bekleme süresine takılır.
    let flow = json!([{"id": "l", "name": "Ara", "url": base, "enabled": true, "confirm": false, "steps": [
        {"type": "forList", "items": "elma\nçam", "steps": [
            {"type": "type", "selector": "[name=q]", "value": "{{oge}}", "clear": true, "submit": true}, {"type": "waitText", "text": "Bulundu"}, {"type": "back"}]}]},
        {"id": "u", "name": "Uzun", "url": base, "steps": [{"type": "repeat", "times": 1000, "steps": [{"type": "sleep", "seconds": 5}]}]}]);
    std::fs::write(dir.join("data/flows.json"), flow.to_string()).unwrap();
    let last = |id: &str| data("runs.json").as_array().unwrap().iter().filter(|r| r["flow"] == id).cloned().collect::<Vec<_>>();
    let wait = |id: &str| { let end = Instant::now() + Duration::from_secs(30); while last(id).is_empty() { assert!(Instant::now() < end, "{id} bitmedi"); sleep(Duration::from_millis(200)) } };
    let hook = || {
        let mut c = cmd().arg("tetik").stdin(Stdio::piped()).spawn().unwrap();
        c.stdin.take().unwrap().write_all(br#"{"error":"rate_limit","last_assistant_message":"You've hit your 5-hour limit"}"#).unwrap();
        assert!(c.wait().unwrap().success());
    };
    hook();
    wait("l");
    hook();
    sleep(Duration::from_secs(3));
    assert_eq!((last("l").len(), last("l")[0]["ok"].clone()), (1, json!(true)));
    assert_eq!(*asked.lock().unwrap(), ["elma", "%C3%A7am"]);

    // Uzun döngü dışarıdan durdurulabilir.
    let mut c = cmd().args(["calistir", "u"]).spawn().unwrap();
    sleep(Duration::from_secs(3));
    assert!(cmd().arg("dur").status().unwrap().success());
    c.wait().unwrap();
    assert_eq!(last("u")[0]["code"], "cancelled");
    // Durdurulan akışın açık bırakılan sekmesi.
    for t in p.b.call("tabs", json!({})).unwrap()["tabs"].as_array().unwrap() {
        if t["url"].as_str().is_some_and(|u| u.starts_with(&base)) {
            let _ = p.b.call("close", json!({"tab": t["tab"]}));
        }
    }
    drop(p);
    std::fs::remove_dir_all(&dir).unwrap();
}

struct Mcp { child: Child, out: BufReader<std::process::ChildStdout>, n: u32 }

impl Mcp {
    fn call(&mut self, tool: &str, args: Value) -> (bool, String) {
        self.n += 1;
        let m = json!({"jsonrpc": "2.0", "id": self.n, "method": "tools/call", "params": {"name": tool, "arguments": args}});
        writeln!(self.child.stdin.as_mut().unwrap(), "{m}").unwrap();
        let mut line = String::new();
        self.out.read_line(&mut line).unwrap();
        let r: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(r["id"], self.n);
        (r["result"]["isError"] == false, r["result"]["content"][0]["text"].as_str().unwrap().into())
    }
    fn json(&mut self, tool: &str, args: Value) -> Value {
        let (ok, text) = self.call(tool, args);
        assert!(ok, "{tool}: {text}");
        serde_json::from_str(&text).unwrap()
    }
}

/// Yapay zekânın döngüsü: yaz, çalıştır, hatayı oku, düzelt. Panel o sırada açık.
#[test]
#[ignore = "tests/chromium.sh ile ya da bağlı bir Chrome ile"]
fn mcp_agent_writes_reads_the_error_and_fixes() {
    let asked = Arc::new(Mutex::new(vec![]));
    let base = site(asked.clone());
    let (p, dir) = start("mcp");
    let mut child = command(&dir).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let out = BufReader::new(child.stdout.take().unwrap());
    let mut m = Mcp { child, out, n: 0 };
    let steps = |link: &str| json!([
        {"type": "type", "text": "Arama", "value": "DOLDUR: aranacak kelime", "submit": true}, {"type": "back"},
        {"type": "forEach", "selector": "tbody tr", "steps": [{"type": "save", "selector": "td", "item": true, "name": "ad"}, {"type": "click", "text": link, "item": true}, {"type": "back"}]}]);

    let (ok, e) = m.call("save_flow", json!({"flow": {"name": "Ajan", "url": base, "steps": [{"type": "click"}]}}));
    assert!(!ok && e.contains("steps[0]: text ya da selector gerekli"), "{e}");
    let id = m.json("save_flow", json!({"flow": {"name": "Ajan", "url": base, "steps": steps("Detay")}}))["id"].clone();
    assert_eq!(m.json("run_flow", json!({"id": id}))["error"]["code"], "needs_value");

    // Akış açık panelde kendiliğinden belirir; değeri ve onay seçimini kullanıcı orada verir.
    p.until("S.flows.length===1");
    p.press("$('list').firstChild");
    p.js("cur.steps[0].value='GIZLIDEGER',cur.confirm=false,save(),1");
    sleep(Duration::from_secs(1));
    let seen = m.json("get_flow", json!({"id": id}));
    assert_eq!(seen["flow"]["steps"][0]["value"], "[[gizli:1]]");

    // "Detay" yazan bağlantı yok: rapor yeri, adımı ve eşleşme sayısını söyler.
    let mut r = m.json("run_flow", json!({"id": id}));
    let end = Instant::now() + Duration::from_secs(40);
    while r["status"] == "running" { assert!(Instant::now() < end); sleep(Duration::from_secs(1)); r = m.json("run_report", json!({"id": id})) }
    let e = &r["error"];
    assert_eq!((&e["path"], &e["code"], &e["step"]["text"], &e["seen"]["matches"], &e["seen"]["item"]), (&json!("3[1].2"), &json!("element_not_found"), &json!("Detay"), &json!(0), &json!(true)), "{r:#}");
    p.until("!$('rep').hidden");
    p.shot("hata.png");

    let page = e["seen"]["page"].as_str().unwrap();
    assert!(page.contains("tbody > tr  ×2") && page.contains("td:nth-of-type(2) > a") && page.contains(r#"input[name="q"]"#), "{page}");
    assert!(seen["outline"].as_str().unwrap().contains("3 DÖNGÜ her `tbody tr`"), "{}", seen["outline"]);

    let mut fixed = seen["flow"]["steps"].clone();
    fixed[2]["steps"][1]["text"] = json!("Ayrıntı");
    m.json("save_flow", json!({"id": id, "flow": {"steps": fixed}}));
    p.until("cur.steps[2].steps[1].text==='Ayrıntı'");
    assert_eq!(p.js("[cur.steps[0].value,cur.confirm]"), json!(["GIZLIDEGER", true]), "değer korunur, onay geri gelir");
    p.js("cur.confirm=false,save(),1");
    sleep(Duration::from_secs(1));
    let mut r = m.json("run_flow", json!({"id": id}));
    while r["status"] == "running" { sleep(Duration::from_secs(1)); r = m.json("run_report", json!({"id": id})) }
    assert_eq!((&r["ok"], &r["findings"], &r["stepStats"]["3"]["turns"], &r["savedColumns"]), (&json!(true), &json!([]), &json!(2), &json!([{"name": "ad", "rows": 2, "empty": 0}])), "{r:#}");
    assert_eq!(*asked.lock().unwrap(), ["GIZLIDEGER", "GIZLIDEGER"]);

    // Yapay zekâya giden hiçbir yanıtta yazılan değer ya da sayfadan alınan metin yok.
    for (tool, args) in [("list_flows", json!({})), ("get_flow", json!({"id": id})), ("run_report", json!({"id": id})), ("run_report", json!({"id": id, "back": 1}))] {
        let (_, t) = m.call(tool, args);
        assert!(!t.contains("GIZLIDEGER") && !t.contains("Ürün") && !t.contains("Sonraki sayfa"), "{tool}: {t}");
    }
    drop(m.child.stdin.take());
    assert!(m.child.wait().unwrap().success(), "stdin kapanınca sunucu biter");
    for t in p.b.call("tabs", json!({})).unwrap()["tabs"].as_array().unwrap() {
        if t["url"].as_str().is_some_and(|u| u.starts_with(&base)) {
            let _ = p.b.call("close", json!({"tab": t["tab"]}));
        }
    }
    drop(p);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Hazır setten akış: alanlar ekran görüntüsüne tıklanarak doldurulur, zincirdeki ikinci akış kendiliğinden çalışır.
#[test]
#[ignore = "tests/chromium.sh ile ya da bağlı bir Chrome ile"]
fn set_is_filled_by_clicking_and_chains() {
    let base = site(Arc::new(Mutex::new(vec![])));
    let (p, dir) = start("sets");
    p.press("$('setb')");
    p.until("document.querySelectorAll('.cards button').length>=40");
    p.shot("setler.png");
    p.js("document.querySelector('[data-id=topla-sayfali]').click(),1");
    p.press("$('sadd')");
    assert!(p.js("$('se').textContent").as_str().unwrap().contains("Satırlar"), "eksik alanlar söylenmeli");
    p.js(&format!("$('sprof').value='',inp('url').value='{base}/?p=1',1"));
    p.press("$('sopen')");
    p.until("!!sview&&$('simg').complete");
    let tap = |key: &str, x: u32, y: u32| {
        p.js(&format!("focusS('{key}'),(()=>{{const i=$('simg'),r=i.getBoundingClientRect();i.dispatchEvent(new MouseEvent('click',{{bubbles:true,clientX:r.left+{x}/sview.w*r.width,clientY:r.top+{y}/sview.h*r.height}}));return 1}})()"));
        p.idle();
        p.js(&format!("inp('{key}').value")).as_str().unwrap().to_string()
    };
    let list = tap("liste", 60, 85);
    assert!(list.ends_with("> tr"), "{list}");
    assert_eq!(tap("a", 60, 85), ":scope > td:nth-of-type(1)");
    assert_eq!(tap("sonraki", 60, 200), "Sonraki sayfa");
    p.shot("set-doldur.png");
    p.press("$('sadd')");
    p.until("$('sets').hidden&&cur?.name==='Sayfa sayfa liste'");
    assert_eq!(p.js("stab"), Value::Null, "seçim sekmesi kapanmalı");

    // İkinci akış, birincinin bitişini bekler; o da birinciyi çağırır ama zincir döngüye girmez.
    p.js("cur.then='bitti',cur.event='basa',cur.keepHistory=true,cur.confirm=false,cur.profile='',S.flows.push({...structuredClone(cur),id:'iki',name:'İkinci',confirm:false,event:'bitti',then:'basa'}),save().then(()=>save(S.flows.at(-1))),1");
    sleep(Duration::from_secs(1));
    let id = p.js("cur.id").as_str().unwrap().to_string();
    assert!(command(&dir).args(["calistir", &id]).status().unwrap().success());
    let r = read(&dir, "runs.json");
    let order: Vec<_> = r.as_array().unwrap().iter().map(|r| (r["flow"].as_str().unwrap(), r["ok"].as_bool().unwrap())).collect();
    assert_eq!(order, [("iki", true), (id.as_str(), true)]);
    assert!(command(&dir).args(["calistir", "iki"]).status().is_ok());
    let h = &read(&dir, "history.json")["iki"];
    assert_eq!((h["sütun 1"].as_array().unwrap().len(), h["zaman"].as_array().unwrap().len()), (12, 12), "geçmiş birikmeli: {h}");
    p.until("!!S.history?.iki");
    p.js("api('remove',{id:'iki'}).then(()=>1),1");
    sleep(Duration::from_secs(1));
    assert!(read(&dir, "history.json")["iki"].is_null() && read(&dir, "results.json")["iki"].is_null(), "akışla birlikte verisi de silinmeli");
    drop(p);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Menü, bağlantı adresi ve aynı sekmede açma panelden kaydedilir; ikinci akış o adresleri gezer ve yalnız yenileri işler.
#[test]
#[ignore = "tests/chromium.sh ile ya da bağlı bir Chrome ile"]
fn menus_links_and_new_records_from_the_panel() {
    let base = site(Arc::new(Mutex::new(vec![])));
    let (p, dir) = start("yeni");
    p.press("$('new')");
    p.js(&format!("cur.profile='',$('name').value='Kaynak',$('name').onchange(),$('url').value='{base}/menu',$('url').onchange(),1"));
    p.idle();
    p.press("$('cap')");
    p.until("!!view");
    let press = |a: &str| p.press(&format!("document.querySelector('[data-a={a}]')"));
    p.mark(60, 20);
    assert_eq!(p.js("[document.querySelector('[data-a=select]').hidden,target.menu]"), json!([false, true]));
    p.js("$('val').value='mavi',1");
    press("select");
    p.mark(60, 20);
    p.js("$('attr').value='value',$('sname').value='renk',1");
    press("save");
    p.mark(60, 60);
    p.js("$('attr').value='href',$('sname').value='adres',1");
    press("save");
    p.mark(60, 60);
    assert_eq!(p.js("document.querySelector('[data-a=select]').hidden"), true);
    p.js("$('here').checked=true,1");
    press("click");
    p.mark(30, 20);
    assert_eq!(p.js("target.label"), "Ürün 9", "sayfa kayıt sekmesinde açılmalı");
    p.js("$('sname').value='ad',1");
    press("save");
    p.press("$('end')");
    p.press("$('run')");
    wait_runs(&dir, 1);
    let id = p.js("cur.id").as_str().unwrap().to_string();
    assert_eq!(read(&dir, "results.json")[&id], json!({"renk": ["Mavi"], "adres": [format!("{base}/urun/9")], "ad": ["Ürün 9"]}));

    // Günler ve çoğaltma: kopya kendiliğinden başlamaz.
    p.js("cur.event='x',$('days').querySelectorAll('input')[4].click(),$('hours').value='9-18',$('hours').onchange(),1");
    p.idle();
    assert_eq!(p.js("[cur.days,cur.hours]"), json!([[5], ""]), "bozuk saat aralığı kaydedilmez");
    p.press("$('dup')");
    assert_eq!(p.js("[S.flows.length,cur.name,cur.event,cur.days,cur.steps.length]"), json!([2, "Kaynak (kopya)", "", [5], 5]));

    p.js("cur.steps=[{type:'forSaved',name:'adres',flow:'Kaynak',skipErrors:false,steps:[{type:'goto',url:'{{oge}}'},{type:'save',selector:'#baslik',temp:true,name:'k'},{type:'if',cond:{kind:'new',value:'k',wait:0},steps:[{type:'save',selector:'#fiyat',name:'fiyat'}],otherwise:[]}]}],save().then(()=>{draw()}),1");
    p.until("!$('forget').hidden");
    let two = p.js("cur.id").as_str().unwrap().to_string();
    let run = || { let n = runs(&dir); assert!(command(&dir).args(["calistir", &two]).status().unwrap().success()); wait_runs(&dir, n + 1); read(&dir, "runs.json")[0]["stats"]["1.3.1"]["runs"].clone() };
    assert_eq!((run(), run()), (json!(1), Value::Null), "aynı kayıt ikinci kez işlenmez");
    // CSV her çalışmada yenilenir; hata, bekleyen akışı başlatır.
    p.js("window.confirm=()=>true,1");
    p.js("cur.csv=true,cur.onFail='bozuldu',S.flows.push({...structuredClone(cur),id:'yardim',name:'Yardım',event:'bozuldu',onFail:'',confirm:false,steps:[{type:'save',selector:'a',name:'x'}]}),save(S.flows.at(-1)).then(()=>save()),1");
    sleep(Duration::from_secs(1));
    p.press("$('forget')");
    run();
    let file = dir.join("tablolar/Kaynak (kopya).csv");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "\u{feff}\"fiyat\"\r\n\"90 TL\"");
    p.js("cur.steps[0].flow='Yok',save(),1");
    sleep(Duration::from_secs(1));
    assert!(command(&dir).args(["calistir", &two]).status().unwrap().success());
    let r = read(&dir, "runs.json");
    assert_eq!([&r[1]["code"], &r[0]["flow"], &r[0]["ok"]], [&json!("no_data"), &json!("yardim"), &json!(true)]);
    p.js("cur.steps[0].flow='Kaynak',save(),1");
    // Yedek geri yüklenince akışlar aynıdır ama önce sorar.
    p.js("window.B=JSON.stringify({flows:S.flows}),window.R=null,1");
    p.js("api('remove',{id:'yardim'}).then(()=>restore(B)).then(t=>R=t),1");
    p.until("!!R");
    assert_eq!(p.js("[S.flows.length,S.flows.every(f=>f.confirm)]"), json!([3, true]));
    p.js("restore('{}').then(t=>R=t),1");
    p.until("R.includes('değil')");
    p.js(&format!("cur=S.flows.find(f=>f.id==='{two}'),dest={{list:cur.steps,parents:[]}},draw(),1"));
    p.press("$('forget')");
    assert_eq!(run(), json!(1), "unutunca yeniden yeni sayılır");
    p.press("$('del')");
    assert!(read(&dir, "seen.json")[&two].is_null());
    drop(p);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// İngilizcesi olmayan yazı kalmasın: panelde çevrilen her metin sözlükte olmalı.
#[test]
fn every_panel_text_has_an_english_version() {
    let html = include_str!("../src/panel.html");
    let board = include_str!("../src/board.js");
    let (dict, rest) = html.split_once("const EN={").unwrap().1.split_once("\n").unwrap().1.split_once("};\n").unwrap();
    let known = |s: &str| dict.contains(&format!("\"{s}\":\""));
    let mut missing: Vec<&str> = ["T(\"", "no(\""].iter().flat_map(|call| rest.split(call).skip(1)).filter_map(|t| t.split('"').next()).filter(|s| !known(s)).collect();
    // Adımların, koşulların ve hataların adları tablolardan gelir.
    for table in ["const ERR={", "const ATTR", "const KIND={", "const COND={", "const MENU=[", "const DAY=["] {
        let Some((_, t)) = rest.split_once(table) else { continue };
        missing.extend(t.split(";\n").next().unwrap().split('"').skip(1).step_by(2).filter(|s| s.chars().any(|c| "çğıöşüÇĞİÖŞÜ".contains(c)) && !known(s) && *s != "Devam edilsin mi?"));
    }
    // Şemada her Türkçe yazı bir yerde T() ile çevrilir.
    missing.extend(board.lines().filter(|l| !l.trim_start().starts_with("//")).flat_map(|l| l.split('"').skip(1).step_by(2)).filter(|s| s.chars().any(|c| "çğıöşüÇĞİÖŞÜ".contains(c)) && !known(s) && *s != "Gönder"));
    assert!(missing.is_empty(), "{missing:?}");
}

/// Şemada: tetikleyici eklenir, ekran görüntüleri uç uca dizilir, işaretlenen yerler sayfada bulunur, bağlantılar koparılıp kurulur.
#[test]
#[ignore = "tests/chromium.sh ile ya da bağlı bir Chrome ile"]
fn board_builds_a_flow_from_screenshots() {
    let base = site(Arc::default());
    let (p, dir) = start("sema");
    // Kullanıcının atacağı görüntüler: sahte sitenin iki sayfası.
    let photo = |url: &str| {
        let tab = p.b.call("open", json!({"url": format!("{base}{url}")})).unwrap()["tab"].clone();
        let r = p.b.call("screenshot", json!({"tab": tab, "format": "png"})).unwrap();
        p.b.call("close", json!({"tab": tab})).unwrap();
        r
    };
    let (one, two) = (photo("/?p=2"), photo("/urun/3"));
    p.press("$('new')");
    p.js(&format!("setView('sema'),cur.profile='',$('name').value='Şemadan',$('name').onchange(),$('url').value='{base}/?p=2',$('url').onchange(),1"));
    p.idle();
    // Tetikleyici.
    p.js("$('btrig').click(),1");
    p.press("[...document.querySelectorAll('#bmenul button')].find(b=>b.textContent.includes('Limit dolunca'))");
    assert_eq!(p.js("cur.enabled"), true);
    // İki görüntü birden; sıraları dosya adından.
    p.js(&format!("(async()=>{{const f=async(b,n)=>new File([await (await fetch('data:image/png;base64,'+b)).blob()],n,{{type:'image/png',lastModified:1}});addShots([await f({},'2.png'),await f({},'1.png')])}})(),1", two["png"], one["png"]));
    p.until("$('shotd').open&&cur.steps.length===2");
    p.idle();
    let (w, h) = (one["viewW"].as_f64().unwrap(), one["viewH"].as_f64().unwrap());
    // Yakındaki noktalar arasında gerçek sürükleme: görüntüdeki yer CSS pikseliyle.
    let frame = |x0: f64, y0: f64, x1: f64, y1: f64| {
        p.js(&format!("(()=>{{$('shotw').scrollTop=0;const r=$('shots').getBoundingClientRect(),e=(t,x,y,o)=>o.dispatchEvent(new PointerEvent(t,{{bubbles:true,button:0,clientX:r.left+x/{w}*r.width,clientY:r.top+y/{h}*r.height}}));e('pointerdown',{x0},{y0},$('shots'));e('pointermove',{x1},{y1},window);e('pointerup',{x1},{y1},window);return 1}})()"));
        assert_eq!(p.js("!!mk.area&&!$('shotok').disabled"), true);
    };
    let link = p.b.call("open", json!({"url": format!("{base}/?p=2")})).unwrap()["tab"].clone();
    let r = p.b.call("eval", json!({"tab": link, "js": "(()=>{const r=document.querySelectorAll('tbody tr, tr')[0].getBoundingClientRect();return [r.left,r.top,r.right,r.bottom,document.querySelector('td a').getBoundingClientRect().left+8]})()"})).unwrap();
    p.b.call("close", json!({"tab": link})).unwrap();
    let r: Vec<f64> = serde_json::from_str(r["value"].as_str().unwrap()).unwrap();
    // Satırın tamamı işaretlenir (yalnız "Ayrıntı" iki satırda da aynı), basılacak nokta bağlantının üstüdür.
    frame(r[0], r[1], r[2], r[3]);
    p.js(&format!("mk.spot=[{},0.5],drawShot(),1", (r[4] - r[0]) / (r[2] - r[0])));
    p.shot("isaretle.png");
    p.press("$('shotok')");
    p.until("$('shotd').open&&!!cur.steps[0].image&&mk.s===cur.steps[1]");
    p.js("$('shotk').value='save',$('shotk').onchange(),$('shotv').value='baslik',1");
    frame(4.0, 4.0, 220.0, 56.0);
    p.press("$('shotok')");
    p.until("!$('shotd').open");
    assert_eq!(p.js("cur.steps.map(s=>s.type)"), json!(["click", "save"]));
    p.js("sel=null,drawBoard(),fit(),1");
    p.shot("sema.png");
    p.js("$('run').click(),1");
    p.until("S.runs.length>0&&!S.running");
    p.idle();
    let run = read(&dir, "runs.json")[0].clone();
    assert_eq!(run["ok"], true, "{run}");
    let saved = read(&dir, "results.json");
    assert_eq!(saved.as_object().unwrap().values().next().unwrap()["baslik"], json!(["Ürün 3"]));

    // Bağlantı kopunca kutu durur ama çalışmaz; çıkıştan kutuya sürükleyince yeniden bağlanır.
    p.press("[...document.querySelectorAll('.wb button')].filter(b=>b.textContent==='✕').at(-1)");
    p.stored();
    assert_eq!(p.js("[cur.steps.length,cur.loose.length]"), json!([1, 1]));
    assert_eq!(read(&dir, "flows.json")[0]["loose"][0][0]["type"], "save");
    let drag = |from: &str, to: &str| {
        // Küçük pencerede şema görünür alandan taşar, bildirim de kutunun üstüne gelebilir.
        let seen = p.js(&format!("(()=>{{$('toast').className='gone';$('bview').scrollIntoView({{block:'end',behavior:'instant'}});fit();const c=e=>{{const r=e.getBoundingClientRect();return[r.left+r.width/2,r.top+r.height/2]}},a={from},b={to},[x,y]=c(a),[u,v]=c(b),hit=document.elementFromPoint(u,v),e=(t,o,x,y)=>o.dispatchEvent(new PointerEvent(t,{{bubbles:true,button:0,clientX:x,clientY:y}}));e('pointerdown',a,x,y);e('pointermove',window,x+20,y);e('pointermove',window,u,v);e('pointerup',window,u,v);return[b.contains(hit),hit?.id||hit?.className||'',u,v,innerWidth,innerHeight]}})()"));
        assert_eq!(seen[0], true, "hedef kutu görünmüyor: {seen}");
        p.idle();
        p.stored();
    };
    let node = |js: &str| format!("[...document.querySelectorAll('.nd')].find(d=>d.key==={js})");
    drag(&format!("{}.querySelector('.pt.out')", node("cur.steps[0]")), &node("cur.loose[0][0]"));
    assert_eq!(p.js("[cur.steps.map(s=>s.type),cur.loose??null]"), json!([["click", "save"], null]));
    // Geriye bağlantı kurulamaz.
    drag(&format!("{}.querySelector('.pt.out')", node("cur.steps[1]")), &node("cur.steps[0]"));
    assert_eq!(p.js("cur.steps.length===2&&$('toast').className"), "err");
    // Taşınan kutu yerinde kalır; döngü çıkışına bağlanan adım döngünün içine girer.
    p.js("edit(()=>insert(blank('repeat'),{from:'start',port:'next'})),1");
    p.idle();
    drag(&format!("{}.querySelector('.pt.out')", node("cur.steps[0]")), &node("cur.steps[1]"));
    assert_eq!(p.js("[cur.steps.length,cur.steps[0].steps.map(s=>s.type)]"), json!([1, ["click", "save"]]));
    p.press("$('undo')");
    assert_eq!(p.js("cur.steps.map(s=>s.type)"), json!(["repeat", "click", "save"]));
    p.js(&format!("(()=>{{const n={},r=n.getBoundingClientRect(),e=(t,o,x,y)=>o.dispatchEvent(new PointerEvent(t,{{bubbles:true,button:0,clientX:x,clientY:y}}));e('pointerdown',n,r.left+20,r.top+20);e('pointermove',window,r.left+60,r.top+90);e('pointerup',window,r.left+60,r.top+90);return 1}})()", node("cur.steps[2]")));
    p.idle();
    p.stored();
    assert!(read(&dir, "flows.json")[0]["steps"][2]["at"].is_array());
    p.js("document.querySelector('[data-lang=en]').click(),1");
    p.until("$('badd').textContent==='+ Step'");
    p.js("document.querySelector('[data-lang=tr]').click(),1");

    // Yapay zekâya verilen hal görüntüyü taşımaz.
    let mut child = command(&dir).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let out = BufReader::new(child.stdout.take().unwrap());
    let mut m = Mcp { child, out, n: 0 };
    let id = read(&dir, "flows.json")[0]["id"].clone();
    let (_, seen) = m.call("get_flow", json!({"id": id}));
    assert!(!seen.contains("iVBOR") && seen.contains("[[gizli:") && !seen.contains("\"shot\""), "{seen}");
    let _ = m.child.kill();
    let _ = m.child.wait();
    drop(p);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Adımlar klavyeyle ve sürükleyerek taşınır, dil değişir; yazılan değer hiçbir zaman açık görünmez.
#[test]
#[ignore = "tests/chromium.sh ile ya da bağlı bir Chrome ile"]
fn steps_move_and_the_panel_speaks_english() {
    let (p, dir) = start("duzen");
    p.until("document.querySelectorAll('#etc button').length===3");
    p.shot("ilk-acilis.png");
    p.press("$('new')");
    p.js("cur.profile='',cur.url='https://a.example',cur.steps=[{type:'type',selector:'#q',label:'Arama',value:'GIZLIDEGER',clear:true,submit:false},{type:'forEach',selector:'li',item:false,max:100,skipErrors:false,steps:[{type:'save',selector:'a',item:true,name:'ad'}]},{type:'reload'}],rooted(),drawSteps(),save(),1");
    let order = "JSON.stringify(cur.steps.map(s=>[s.type,(s.steps||[]).map(s=>s.type)]))";
    let at = |js: &str| p.js(js).as_str().unwrap().to_string();

    // Yukarı taşı: odak taşınan adımda kalır.
    p.js("$('root').querySelector('[data-f=\"2:u\"]').focus(),1");
    p.press("document.activeElement");
    assert_eq!(at(order), r#"[["type",[]],["reload",[]],["forEach",["save"]]]"#);
    assert_eq!(p.js("document.activeElement.dataset.f"), "1:u");

    // Sürükle: yenileme döngünün içine girer; öğeye bağlı adım döngüden çıkamaz.
    let drag = |from: &str, to: &str| {
        p.js(&format!("(()=>{{const q=f=>$('root').querySelector(`[data-f=\"${{f}}\"]`),d=new DataTransfer(),g=q('{from}').closest('li').querySelector('.grip'),t=q('{to}'),r=t.getBoundingClientRect(),e=n=>new DragEvent(n,{{bubbles:true,cancelable:true,dataTransfer:d,clientX:r.left+5,clientY:r.top+2}});g.dispatchEvent(e('dragstart'));t.dispatchEvent(e('dragover'));t.dispatchEvent(e('drop'));return 1}})()"));
        p.idle();
    };
    drag("2:t", "2s0:t");
    let nested = r#"[["type",[]],["forEach",["save","reload"]]]"#;
    assert_eq!(at(order), r#"[["type",[]],["reload",[]],["forEach",["save"]]]"#, "döngü kendi içine giremez");
    drag("1:t", "2s+");
    assert_eq!(at(order), nested);
    drag("1s0:t", "0:t");
    assert_eq!(at(order), nested);
    assert!(at("$('msg').textContent").contains("döngünün dışına"));

    // Açılan adımda değer gizli alandadır, satırda görünmez.
    p.js("$('root').querySelector('[data-f=\"0:t\"]').click(),1");
    assert_eq!(p.js("$('root').querySelector('[data-f=\"0:value\"]').type"), "password");
    assert_eq!(p.js("$('ed').innerHTML.includes('GIZLIDEGER')"), false);
    p.js("(()=>{const i=$('root').querySelector('[data-f=\"0:submit\"]');i.click();return 1})()");
    p.idle();
    assert_eq!(p.js("cur.steps[0].submit"), true);

    // Silinen adım geri gelir, yinelenir; yazı alanındaki ⌘Z tarayıcınındır.
    // Yavaş makinedeki gibi: kayıt gecikse de sonuç aynıdır.
    p.js("window.fast=api,api=async(m,b)=>{if(m==='put')await new Promise(r=>setTimeout(r,300));return fast(m,b)},1");
    let press = |js: &str| { p.press(js); p.stored(); };
    let kinds = "JSON.stringify(cur.steps.map(s=>s.type))";
    let before = at("canon(cur.steps)");
    press("$('root').querySelector('[data-f=\"0:x\"]')");
    assert_eq!((at(kinds), p.js("$('msgu').hidden")), (r#"["forEach"]"#.into(), json!(false)));
    press("$('msgu')");
    assert_eq!(at("canon(cur.steps)"), before);
    let key = |on: &str, shift: bool| { p.js(&format!("{on}.dispatchEvent(new KeyboardEvent('keydown',{{key:'z',metaKey:true,shiftKey:{shift},bubbles:true,cancelable:true}})),1")); p.stored(); };
    key("document.body", true);
    assert_eq!(at(kinds), r#"["forEach"]"#);
    key("$('name')", false);
    assert_eq!(at(kinds), r#"["forEach"]"#);
    key("document.body", false);
    assert_eq!((at("canon(cur.steps)"), p.js("$('redo').disabled")), (before.clone(), json!(false)));
    // Kapatılan adım yerinde durur, dosyaya öyle yazılır.
    press("$('root').querySelector('[data-f=\"0:o\"]')");
    assert_eq!((p.js("$('root').querySelector('li').classList.contains('off')"), &read(&dir, "flows.json")[0]["steps"][0]["off"]), (json!(true), &json!(true)));
    p.shot("kapali.png");
    press("$('root').querySelector('[data-f=\"0:o\"]')");
    assert_eq!(at("canon(cur.steps)"), before);
    // Kayıt sürerken dosyadan okunan eski hal, yeni değişikliğin üstüne yazmaz.
    p.js("window.adopted=0,window.takeIn=adopt,adopt=n=>{if(canon(n)!==canon(S.flows))adopted++;takeIn(n)},api=async(m,b)=>{if(m==='put')await new Promise(r=>setTimeout(r,1500));return fast(m,b)},1");
    for _ in 0..2 {
        press("$('root').querySelector('[data-f=\"0:o\"]')");
    }
    assert_eq!((at("canon(cur.steps)"), p.js("adopted")), (before.clone(), json!(0)));
    // Son çalışmanın durduğu adım işaretlenir; akış değişince işaret kalkar.
    let steps: Vec<limit_akis::flow::Step> = serde_json::from_value(p.js("cur.steps")).unwrap();
    let id = at("cur.id");
    let run = json!([{"flow": id, "at": 1_798_000_000_000u64, "ok": false, "step": "2[3].1", "code": "element_not_found", "actions": 5, "steps": limit_akis::edit::hash(&steps)}]);
    std::fs::write(dir.join("data/runs.json"), run.to_string()).unwrap();
    p.until("document.querySelectorAll('#root li.bad').length===1&&!!document.querySelector('#runs .see')");
    assert_eq!(p.js("[document.querySelector('#root li.bad').at.s.type,document.querySelectorAll('#root .why').length]"), json!(["save", 1]));
    press("document.querySelector('#runs .see')");
    p.shot("durdu.png");
    press("$('root').querySelector('[data-f=\"1:o\"]')");
    p.until("!document.querySelector('#root li.bad')");
    press("$('undo')");
    p.js("cur.dailyAt='23:59',save(),1");
    p.until("$('nextS').textContent.includes('23:59')");

    p.js("api=fast,1");

    // Tetikleyicinin özeti ve İngilizcesi. Çerez, testten önceki haline döner.
    p.js("Object.assign(cur,{dailyAt:'09:00',days:[1,2,3,4,5]}),draw(),1");
    assert!(at("$('whenS').textContent").starts_with("Hafta içi her gün 09:00"));
    let old = at("document.cookie");
    p.js("document.querySelector('[data-lang=en]').click(),1");
    let kept = at("document.cookie");
    p.js(&match old.split("limit_akis_dil=").nth(1) {
        Some(v) => format!("document.cookie='limit_akis_dil={};max-age=31536000;path=/;SameSite=Strict',1", &v[..2]),
        None => "document.cookie='limit_akis_dil=;max-age=0;path=/',1".into(),
    });
    assert!(kept.contains("limit_akis_dil=en"));
    assert_eq!(p.js("[document.documentElement.lang,$('run').textContent,$('new').textContent]"), json!(["en", "Run now", "+ New flow"]));
    // Hazır setler de İngilizce: ad, arama, alan ve eksik alan uyarısı.
    p.js("window.was=cur,1");
    p.press("$('setb')");
    p.until("document.querySelectorAll('.cards button').length>=40");
    p.js("$('cq').value='price drops',$('cq').oninput(),1");
    p.until("document.querySelectorAll('#cat .cards button').length===1");
    p.shot("setler-en.png");
    p.js("document.querySelector('#cat [data-id=izle-altina]').click(),1");
    assert_eq!(p.js("[$('st').textContent,$('sf').querySelector('label').textContent]"), json!(["Price drops", "Address of the page"]));
    p.press("$('sadd')");
    assert!(p.js("$('se').textContent").as_str().unwrap().contains("“Address of the page” is empty"), "{}", p.js("$('se').textContent"));
    p.press("$('sback')");
    p.js("leaveSets(),cur=was,rooted(),draw(),1");
    assert!(at("$('whenS').textContent").starts_with("Weekdays at 09:00"));
    // Ekranda, kullanıcının kendi yazdıkları dışında Türkçe kalmaz.
    let turkish = at("(()=>{const w=document.createTreeWalker($('ed'),4),o=[];while(w.nextNode())if(/[çğışöüİ]/.test(w.currentNode.data))o.push(w.currentNode.data);return o.join('|')})()");
    assert_eq!(turkish, "");
    p.shot("ingilizce.png");
    drop(p);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Eklenti yokken panel nasıl yükleneceğini gösterir; bağlanınca kendiliğinden fark eder.
#[test]
#[ignore = "tests/chromium.sh ile: bağlı eklentinin kaydını ister"]
fn panel_guides_until_the_extension_connects() {
    let Some(real) = std::env::var_os("LIMIT_AKIS_KOPRU").map(PathBuf::from) else { return println!("atlandı: LIMIT_AKIS_KOPRU yok") };
    let dir = std::env::temp_dir().join(format!("limit-akis-test-bagla-{}", std::process::id()));
    let links = dir.join("baska-kopru");
    std::fs::create_dir_all(&links).unwrap();
    let mut child = command(&dir).args(["panel", "--url"]).env("LIMIT_AKIS_KOPRU", &links).env("LIMIT_AKIS_SOCKET", dir.join("yok")).stdout(Stdio::piped()).spawn().unwrap();
    let mut url = String::new();
    BufReader::new(child.stdout.take().unwrap()).read_line(&mut url).unwrap();
    let b = Bridge { profile: String::new() };
    let tab = b.call("open", json!({"url": url.trim()})).unwrap()["tab"].as_i64().unwrap();
    let p = Panel { b, tab, child };
    p.until("!$('link').hidden&&!!$('lp').textContent");
    p.js("tongue('tr'),1");
    p.idle();
    assert!(p.js("$('lp').textContent").as_str().unwrap().ends_with("limit-akis-eklentisi"));
    p.until("$('ls').textContent.startsWith('Bağlantı bekleniyor')");
    p.js("$('lp').textContent='~/.limit-akis/eklenti/limit-akis-eklentisi',1");
    p.shot("bagla.png");
    for f in std::fs::read_dir(real).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "json")) {
        std::fs::copy(f.path(), links.join(f.file_name())).unwrap();
    }
    p.until("$('profile').options.length>0&&$('ls').textContent.startsWith('Bağlandı')");
    // Rustca profilindeki akış, yalnız aynı hesabın tek profiline geçirilir.
    let people = json!([{"id": "la-1", "email": "a@x"}, {"id": "la-2", "email": ""}, {"id": "rk-1", "email": "a@x"}, {"id": "rk-2", "email": ""}, {"id": "rk-3", "email": "b@x"}]);
    let flows = json!([{"profile": "rk-1"}, {"profile": "rk-2"}, {"profile": "rk-3"}, {"profile": "la-1"}, {"profile": ""}, {"profile": "rk-1"}]);
    assert_eq!(p.js(&format!("moves({people},{flows}).map(m=>m[1])")), json!(["la-1", "la-1"]));
    p.press("$('lx')");
    assert_eq!(p.js("$('link').hidden"), true);
    // Eklenti başka sekmeye dokunmaz.
    assert!(p.b.call("eval", json!({"tab": 1, "js": "1"})).unwrap_err().ends_with("is closed"));
    drop(p);
    std::fs::remove_dir_all(&dir).unwrap();
}
