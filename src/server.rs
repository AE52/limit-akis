use std::error::Error;
use std::io::Read;
use std::sync::Arc;

use serde_json::{Value, json};
use tiny_http::{Header, Method, Request, Response, Server};

use crate::bridge::{Bridge, Browser, code_of};
use crate::engine::{End, Engine, Host};
use crate::flow::{Act, Flow, Step};
use crate::{edit, import, install, os, report, run, sets, store};

const PANEL: &str = include_str!("panel.html");
const BOARD_CSS: &str = include_str!("board.css");
const BOARD_JS: &str = include_str!("board.js");
const MAX_BODY: u64 = 24 << 20;

pub struct Panel {
    server: Server,
    host: String,
    token: String,
}

/// Kayıt sırasında adımlar tek tek uygulanır.
struct Recording;
impl Host for Recording {
    fn stopped(&self) -> bool { false }
    fn progress(&self, _: &str, _: u64) {}
    fn approve(&self, _: &str) -> bool { true }
    fn notify(&self, _: &str) {}
}

impl Panel {
    pub fn bind() -> Result<Arc<Self>, Box<dyn Error + Send + Sync>> {
        let mut key = [0u8; 24];
        os::random(&mut key)?;
        let server = Server::http("127.0.0.1:0")?;
        let host = server.server_addr().to_string();
        Ok(Arc::new(Self { server, host, token: key.iter().map(|b| format!("{b:02x}")).collect() }))
    }

    /// Anahtar # sonrasında: sunucuya ve kayıtlara gitmez.
    pub fn url(&self) -> String {
        format!("http://{}/#{}", self.host, self.token)
    }

    pub fn serve(self: &Arc<Self>) {
        let _ = store::prune_images();
        let workers: Vec<_> = (0..4).map(|_| {
            let me = self.clone();
            std::thread::spawn(move || while let Ok(r) = me.server.recv() { me.answer(r) })
        }).collect();
        for w in workers {
            let _ = w.join();
        }
    }

    fn answer(&self, mut req: Request) {
        let header = |name: &'static str| req.headers().iter().find(|h| h.field.equiv(name)).map(|h| h.value.as_str().to_string()).unwrap_or_default();
        // Host denetimi DNS rebinding'e, anahtar başka sitelerden gelen isteklere karşı.
        let (host_ok, token_ok) = (header("Host") == self.host, header("X-Token") == self.token);
        let (code, kind, body) = match (req.method(), req.url()) {
            _ if !host_ok => (403, "text/plain", String::new()),
            (Method::Get, "/") => (200, "text/html; charset=utf-8", PANEL.replacen("/*board.css*/", BOARD_CSS, 1).replacen("/*board.js*/", BOARD_JS, 1)),
            (Method::Post, url) if token_ok && url.starts_with("/api/") => {
                let name = url[5..].to_string();
                let mut body = String::new();
                let answer = match req.as_reader().take(MAX_BODY).read_to_string(&mut body).ok().and_then(|_| serde_json::from_str(&body).ok()) {
                    Some(b) => api(&name, b).unwrap_or_else(|code| json!({"error": code})),
                    None => json!({"error": "bad_request"}),
                };
                (200, "application/json", answer.to_string())
            }
            _ => (403, "text/plain", String::new()),
        };
        let mut r = Response::from_string(body).with_status_code(code);
        for (k, v) in [("Content-Type", kind), ("Cache-Control", "no-store"), ("Referrer-Policy", "no-referrer"), ("X-Frame-Options", "DENY")] {
            r.add_header(Header::from_bytes(k, v).expect("geçerli başlık"));
        }
        let _ = req.respond(r);
    }
}

fn api(name: &str, mut b: Value) -> Result<Value, &'static str> {
    let disk = |_| "storage";
    let fault = |e| match e { edit::Fault::Disk => "storage", edit::Fault::Clock => "clock" };
    let chrome = |e: String| code_of(&e);
    let bridge = Bridge { profile: b["profile"].as_str().unwrap_or_default().into() };
    let tab = b["tab"].as_i64().unwrap_or(-1);
    Ok(match name {
        "state" => json!({
            "flows": store::flows().map_err(disk)?,
            "runs": store::read("runs.json", json!([])).map_err(disk)?,
            "results": store::read("results.json", json!({})).map_err(disk)?,
            "history": store::read("history.json", json!({})).map_err(disk)?,
            "next": run::upcoming().map_err(disk)?,
            "stopped": report::stopped().map_err(disk)?,
            "running": if store::running() { store::read("status.json", json!({})).map_err(disk)? } else { Value::Null },
        }),
        "profiles" => {
            let r = bridge.call("profiles", json!({})).map_err(chrome)?;
            r["profiles"].as_array().into_iter().flatten().filter(|p| p["connected"] == true)
                .map(|p| json!({"id": p["install"], "name": p["name"], "email": p["email"]})).collect()
        }
        // Eklenti klasörünü hazırlar; open: dosya yöneticisinde de gösterir.
        "extension" => {
            let dir = install::extension().map_err(|_| "storage")?;
            if b["open"] == true { os::open(dir.parent().ok_or("storage")?).map_err(disk)?; }
            json!({"path": dir})
        }
        "put" => {
            let f: Flow = serde_json::from_value(b["flow"].take()).map_err(|_| "bad_request")?;
            edit::put(f).map_err(fault)?;
            json!({})
        }
        "remove" => {
            edit::remove(b["id"].as_str().ok_or("bad_request")?).map_err(fault)?;
            json!({})
        }
        "folder" => {
            os::open(&store::tables().map_err(disk)?).map_err(disk)?;
            json!({})
        }
        "uploads" => {
            os::open(&store::uploads().map_err(disk)?).map_err(disk)?;
            json!({})
        }
        // Şemaya atılan ekran görüntüsü (data: adresi olarak).
        "imageput" => {
            let data = b["data"].as_str().filter(|d| d.starts_with("data:image/")).ok_or("bad_request")?;
            let id = edit::hash(&data);
            store::put_image(&id, data).map_err(disk)?;
            json!({"id": id})
        }
        "imageget" => json!({"data": store::get_image(b["id"].as_str().unwrap_or_default()).map_err(|_| "no_image")?}),
        "forget" => {
            edit::forget(b["id"].as_str().ok_or("bad_request")?).map_err(disk)?;
            json!({})
        }
        // Bağlı MCP'si olmayan yapay zekâya elle verilecek hata raporu.
        "report" => {
            let f = store::flows().map_err(disk)?.into_iter().find(|f| b["id"] == f.id.as_str()).ok_or("bad_request")?;
            json!({"plan": report::plan(&f), "report": report::of(&f, 0).map_err(disk)?})
        }
        "run" => {
            if store::running() {
                return Err("busy");
            }
            run::detach(&["calistir", b["id"].as_str().ok_or("bad_request")?]).map_err(disk)?;
            json!({})
        }
        "prompt" => json!({"text": import::PROMPT}),
        "import" => match import::parse(b["text"].as_str().unwrap_or_default()) {
            Ok(f) => json!({"flow": f}),
            Err(e) => json!({"errors": e}),
        },
        "sets" => json!({"sets": sets::catalog(), "en": sets::english()}),
        "useset" => match sets::fill(b["id"].as_str().unwrap_or_default(), &b["values"], false) {
            Ok(f) => json!({"flow": f}),
            Err(e) => json!({"errors": e}),
        },
        "outline" => {
            let r = bridge.call("eval", json!({"tab": tab, "js": format!("{}.outline()", include_str!("page.js"))})).map_err(chrome)?;
            json!({"text": r["value"].as_str().and_then(|s| serde_json::from_str::<String>(s).ok()).ok_or("step_failed")?})
        }
        "stop" => {
            if store::running() {
                store::ask_stop().map_err(disk)?;
            }
            json!({})
        }
        "open" => json!({"tab": bridge.call("open", json!({"url": b["url"]})).map_err(chrome)?["tab"]}),
        // Görüntü yalnız bellekten panele gider, diske yazılmaz.
        "shot" => {
            let r = bridge.call("screenshot", json!({"tab": tab, "format": "jpeg", "quality": 80})).map_err(chrome)?;
            json!({"jpeg": r["jpeg"], "w": r["viewW"], "h": r["viewH"]})
        }
        "pick" => {
            let js = format!("{}.pick({},{},{})", include_str!("page.js"), b["x"], b["y"], b["chain"]);
            let r = bridge.call("eval", json!({"tab": tab, "js": js})).map_err(chrome)?;
            r["value"].as_str().and_then(|s| serde_json::from_str(s).ok()).ok_or("step_failed")?
        }
        // Döngünün içindeki adım, döngünün ilk turundaymış gibi uygulanır.
        "step" => {
            let read = |v: Value| serde_json::from_value::<Vec<Step>>(v).map_err(|_| "bad_request");
            let (parents, step) = (read(b["parents"].take())?, read(json!([b["step"].take()]))?);
            let mut e = Engine::new(&bridge, &Recording, tab);
            e.vars.insert("sira".into(), "1".into());
            for p in &parents {
                match &p.act {
                    Act::ForEach { selector, item, .. } => {
                        if !item {
                            e.chain.clear();
                        }
                        e.chain.push((selector.clone(), 0));
                    }
                    Act::ForList { items, .. } => e.list_vars(items.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default()),
                    _ => {}
                }
            }
            if let Err(End::Fail(code)) = e.steps(&step, "") {
                return Err(code);
            }
            json!({})
        }
        "scroll" => bridge.call("scroll", json!({"tab": tab, "dy": b["dy"]})).map_err(chrome)?,
        "close" => bridge.call("close", json!({"tab": tab})).map_err(chrome)?,
        _ => return Err("bad_request"),
    })
}
