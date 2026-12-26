//! `limit-akis mcp`: yerel yapay zekâ araçları için stdio üzerinden MCP sunucusu.
//! Araçlar adımları ve hataları tam verir; yazılan değerler, kaydedilen metinler ve sayfa içeriği hiç verilmez.

use std::io::{self, BufRead, Write};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::edit::{self, Fault};
use crate::flow::Flow;
use crate::{import, lint, report, run, sets, store};

const INSTRUCTIONS: &str = "Limit Akış, kullanıcının kendi Chrome'unda tanımlı adımları ve döngüleri çalıştırır. Önce list_sets'te uyan hazır akış var mı bak; yoksa format_guide'ı okuyup yaz. Düzen: save_flow → run_flow → hata varsa run_report'taki yola, koda ve seen bilgisine göre get_flow ile alıp düzelt, save_flow (id ile), yeniden dene. Önce goal ve outline'dan akışın ne yapmaya çalıştığını anla. Başarılı görünen çalışmada da findings, warnings, tur sayıları ve savedColumns'a bak: 0 tur, sınıra takılan döngü ve farklı satır sayıları sessiz hatadır. Tek seferde bir nedeni düzelt ve kullanıcıya neyi neden değiştirdiğini söyle. Yazılan değerler [[gizli:N]] olarak görünür: yerinde bırak, sorma, tahmin etme. Kaydedilen metinleri göremezsin; yalnız sütun adları ve satır sayıları gelir. run_flow gerçek sitede gerçek işlem yapar; kullanıcı istemeden çalıştırma ve onay vermediyse üsteleme.";

fn tools() -> Value {
    let id = json!({"type": "string", "description": "Akışın id'si (list_flows)"});
    let tool = |name: &str, about: &str, props: Value, required: &[&str], read: bool| json!({
        "name": name, "description": about,
        "inputSchema": {"type": "object", "properties": props, "required": required, "additionalProperties": false},
        "annotations": {"readOnlyHint": read, "destructiveHint": name == "run_flow", "openWorldHint": name == "run_flow"},
    });
    json!([
        tool("format_guide", "Akış JSON biçiminin tamamı: adımlar, döngüler, koşullar, değişkenler, örnek. Akış yazmadan önce bir kez oku.", json!({}), &[], true),
        tool("list_flows", "Akışlar: id, ad, tetikleyiciler, son çalışmanın durumu ve şu an çalışan akış.", json!({}), &[], true),
        tool("get_flow", "Bir akışın kurgusu: amacı, bütün adımları (flow), yollarıyla düz anlatımı (outline) ve bilinen döngü hatalarına karşı uyarılar (warnings). Yazılan değerler [[gizli:N]] olarak gizlidir.", json!({"id": id}), &["id"], true),
        tool("list_sets", "Denenmiş hazır akışlar, konularına göre: ne yaptığı ve doldurulacak alanları (fields). Yeni akış yazmadan önce uyan var mı bak.", json!({}), &[], true),
        tool("use_set", "Hazır akışı alanlarını doldurup yeni akış olarak ekler. kind=value/area alanları kullanıcının özel değerleridir: kullanıcı vermediyse boş bırak, panelde kendisi doldurur. Görmediğin seçiciyi uydurma. Kaydedilen akış her çalışmadan önce kullanıcıya sorar.",
            json!({"set": {"type": "string", "description": "list_sets'teki akış id'si"}, "values": {"type": "object", "description": "alan key'i → değer (metin)", "additionalProperties": {"type": "string"}}}), &["set"], false),
        tool("save_flow", "Yeni akış ekler; id verilirse o akışı günceller (verilmeyen üst alanlar aynı kalır, steps verilirse tamamı değişir). Geçersizse hiçbir şey kaydedilmez ve her hatanın yeri döner. Kaydedilen akış, kullanıcı panelde kapatana kadar her çalışmadan önce kullanıcıya sorar.",
            json!({"id": id, "flow": {"type": "object", "description": "format_guide'daki biçimde akış"}}), &["flow"], false),
        tool("run_flow", "Akışı kullanıcının Chrome'unda gerçekten çalıştırır; gerekirse bilgisayarında kullanıcıdan onay istenir. 45 saniyede biterse raporu, bitmezse 'running' döner; sonra run_report ile bak.", json!({"id": id}), &["id"], false),
        tool("run_report", "Bir çalışmanın tam raporu: sonuç, duran adımın yolu ve tanımı, hatanın anlamı, sayfada kaç eşleşme olduğu, metinsiz sayfa iskeleti, döngülerin tur sayıları, adımların hata ve süre istatistiği (stepStats), bunlardan çıkan bulgular (findings), son 40 adım, atlanan hatalar, kaydedilen sütunların satır sayıları.",
            json!({"id": id, "back": {"type": "integer", "minimum": 0, "description": "0: son çalışma, 1: bir önceki…"}}), &["id"], true),
        tool("stop", "Çalışan akışı durdurur.", json!({}), &[], false),
    ])
}

type Answer = Result<Value, Value>;

fn disk(_: io::Error) -> Value { json!("Kayıt dosyası okunamadı ya da yazılamadı.") }

fn find(a: &Value) -> Result<Flow, Value> {
    store::flows().map_err(disk)?.into_iter().find(|f| a["id"] == f.id.as_str()).ok_or_else(|| json!("Bu id ile akış yok; list_flows ile bak."))
}

fn running() -> Result<Value, Value> {
    if store::running() { store::read("status.json", json!({})).map_err(disk) } else { Ok(Value::Null) }
}

pub fn call(name: &str, a: &Value) -> Answer {
    match name {
        "format_guide" => Ok(import::PROMPT.split("# Yapılacak iş").next().unwrap_or_default().into()),
        "list_flows" => {
            let mut out = vec![];
            for f in store::flows().map_err(disk)? {
                let last = report::runs_of(&f.id).map_err(disk)?.into_iter().next();
                out.push(json!({"id": f.id, "name": f.name, "steps": f.steps.len(), "asksFirst": f.confirm,
                    "triggers": {"claudeLimit": f.enabled, "claudeLimitReset": f.on_reset, "everyMin": f.every_min, "dailyAt": f.daily_at, "days": f.days, "hours": f.hours, "event": f.event},
                    "lastRun": last.map(|r| json!({"ok": r["ok"], "step": r["step"], "code": r["code"], "minutesAgo": store::now().saturating_sub(r["at"].as_u64().unwrap_or_default()) / 60_000}))}));
            }
            Ok(json!({"flows": out, "running": running()?}))
        }
        "get_flow" => Ok(report::plan(&find(a)?)),
        "list_sets" => Ok(sets::catalog()),
        "use_set" => {
            let f = sets::fill(a["set"].as_str().unwrap_or_default(), &a["values"], true).map_err(|e| json!({"saved": false, "errors": e}))?;
            put(Flow { id: new_id(), confirm: true, ..f })
        }
        "save_flow" => {
            let old = if a["id"].is_string() { Some(find(a)?) } else { None };
            let Some(given) = a["flow"].as_object() else { return Err(json!("flow bir JSON nesnesi olmalı.")) };
            let mut v = old.as_ref().map_or_else(|| json!({}), |f| serde_json::to_value(f).unwrap_or_default());
            for (k, x) in given {
                v[k] = x.clone();
            }
            // Hata metinleri değer taşımaz; yine de denetim değerler yerine konmadan yapılır.
            let mut f = import::parse(&v.to_string()).map_err(|e| json!({"saved": false, "errors": e}))?;
            if given.contains_key("steps") {
                let mut steps = serde_json::to_value(&f.steps).unwrap_or_default();
                if !edit::unmask(&mut steps, old.as_ref()) {
                    return Err(json!({"saved": false, "errors": ["[[gizli:N]] yalnız bu akışta zaten olan değerler için ve value/items içinde kullanılır. Yeni değer için \"DOLDUR: açıklama\" yaz."]}));
                }
                f.steps = serde_json::from_value(steps).map_err(|e| json!(e.to_string()))?;
            }
            (f.id, f.profile) = old.map_or_else(|| (new_id(), String::new()), |o| (o.id, o.profile));
            put(f)
        }
        "run_flow" => {
            let f = find(a)?;
            if store::running() {
                return Err(json!({"error": "Başka bir akış çalışıyor.", "running": running()?}));
            }
            let start = store::now();
            run::detach(&["calistir", "--ajan", &f.id]).map_err(disk)?;
            let end = Instant::now() + Duration::from_secs(45);
            while Instant::now() < end {
                sleep(Duration::from_millis(300));
                if report::runs_of(&f.id).map_err(disk)?.first().is_some_and(|r| r["at"].as_u64() >= Some(start)) {
                    return report::of(&f, 0).map_err(disk);
                }
            }
            Ok(json!({"status": "running", "now": running()?, "note": "Sürüyor ya da kullanıcının onayını bekliyor (step \"onay\"). Birazdan run_report ile bak."}))
        }
        "run_report" => {
            let f = find(a)?;
            let mut r = report::of(&f, a["back"].as_u64().unwrap_or(0) as usize).map_err(disk)?;
            let now = running()?;
            if now["flow"] == f.id.as_str() {
                r["runningNow"] = now;
            }
            Ok(r)
        }
        "stop" => {
            let on = store::running();
            if on {
                store::ask_stop().map_err(disk)?;
            }
            Ok(json!(if on { "Durdurma istendi." } else { "Çalışan akış yok." }))
        }
        _ => Err(json!("Böyle bir araç yok.")),
    }
}

fn put(f: Flow) -> Answer {
    let fill = serde_json::to_string(&f.steps).unwrap_or_default().contains("DOLDUR:");
    let id = f.id.clone();
    let warnings = lint::warnings(&edit::masked(&f)["steps"]);
    let mut note = "Kaydedildi. Her çalışmadan önce kullanıcıya sorulur.".to_string();
    if fill {
        note += " DOLDUR: yazan değerleri kullanıcı panelde (limit-akis panel) doldurmalı; o zamana kadar çalışmaz.";
    }
    match edit::put(f) {
        Ok(()) => {}
        Err(Fault::Clock) => note += " Ama zamanlayıcı kurulamadı: saatinde çalışmaz.",
        Err(Fault::Disk) => return Err(json!("Kayıt dosyası yazılamadı.")),
    }
    Ok(json!({"saved": true, "id": id, "note": note, "warnings": warnings}))
}

fn new_id() -> String {
    format!("ai-{:x}-{:x}", store::now(), std::process::id())
}

pub fn answer(m: &Value) -> Option<Value> {
    let id = m.get("id")?; // bildirimlere yanıt verilmez
    let ok = |r: Value| Some(json!({"jsonrpc": "2.0", "id": id, "result": r}));
    match m["method"].as_str()? {
        "initialize" => ok(json!({
            "protocolVersion": m["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "limit-akis", "version": env!("CARGO_PKG_VERSION")},
            "instructions": INSTRUCTIONS,
        })),
        "ping" => ok(json!({})),
        "tools/list" => ok(json!({"tools": tools()})),
        "tools/call" => {
            let r = call(m["params"]["name"].as_str().unwrap_or_default(), &m["params"]["arguments"]);
            let (v, failed) = match r { Ok(v) => (v, false), Err(v) => (v, true) };
            let text = v.as_str().map_or_else(|| serde_json::to_string_pretty(&v).unwrap_or_default(), str::to_string);
            ok(json!({"content": [{"type": "text", "text": text}], "isError": failed}))
        }
        _ => Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "method not found"}})),
    }
}

pub fn serve() -> io::Result<()> {
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str(&line) {
            Ok(m) => answer(&m),
            Err(_) => Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "parse error"}})),
        };
        if let Some(r) = reply {
            writeln!(out, "{r}")?;
            out.flush()?;
        }
    }
    Ok(())
}
