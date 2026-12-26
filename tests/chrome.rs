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
    fn press(&self, js: &str) { self.js(&format!("({js}).click(),1")); self.idle() }
    /// Ekran görüntüsünde, sitedeki öğenin ortasına tıklar.
    fn mark(&self, x: u32, y: u32) {
        self.js(&format!("(()=>{{const i=$('img'),r=i.getBoundingClientRect();i.dispatchEvent(new MouseEvent('click',{{bubbles:true,clientX:r.left+{x}/view.w*r.width,clientY:r.top+{y}/view.h*r.height}}));return 1}})()"));
        self.until("!$('act').hidden");
        self.idle();
    }
    fn add(&self, kind: &str) { self.js(&format!("$('xt').value='{kind}',1")); self.press("$('xa')") }
    fn shot(&self, name: &str) {
        let Some(dir) = std::env::var_os("SHOTS").map(PathBuf::from) else { return };
        // Profil adı ve e-postası görüntüye girmesin.
        self.js("[...$('profile').options].forEach(o=>o.text='Chrome profili'),1");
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
#[ignore = "açık Chrome ve Rustca Chrome Köprüsü ister"]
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
    let plist = PathBuf::from(std::env::var("HOME").unwrap()).join("Library/LaunchAgents/dev.limit-akis.saat-test.plist");
    let end = Instant::now() + Duration::from_secs(5);
    while !plist.exists() { assert!(Instant::now() < end, "zamanlayıcı kurulmadı"); sleep(Duration::from_millis(100)) }
    sleep(Duration::from_secs(1));
    assert_eq!(runs(&dir), 2, "yeni kurulan zaman hemen başlatmamalı");
    // Dakikayı beklemek yerine son çalışmayı geriye al ve launchd'yi dürt.
    std::fs::write(dir.join("data/clock.json"), "{}").unwrap();
    let uid = Command::new("/usr/bin/id").arg("-u").output().unwrap();
    let job = format!("gui/{}/dev.limit-akis.saat-test", String::from_utf8_lossy(&uid.stdout).trim());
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
#[ignore = "açık Chrome ve Rustca Chrome Köprüsü ister"]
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
    // Köprü, kaydırılmış sayfanın görüntüsünü yanlış kırpıyor: kaydırmak yerine adımları gizle.
    p.js("$('cols').hidden=true,1");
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
