use std::cell::Cell;
use std::error::Error;
use std::io;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::bridge::Bridge;
use crate::engine::{Host, run_flow};
use crate::flow::Flow;
use crate::store;

fn osa(script: &str, arg: &str) -> String {
    let out = Command::new("/usr/bin/osascript").args(["-e", script, arg]).stderr(Stdio::null()).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

fn notify(text: &str) {
    if std::env::var_os("LIMIT_AKIS_QUIET").is_none() {
        osa("on run a\ndisplay notification (item 1 of a) with title \"Limit Akış\"\nend run", text);
    }
}

fn approve(text: &str) -> bool {
    osa("on run a\nset r to display dialog (item 1 of a) with title \"Limit Akış\" buttons {\"Vazgeç\", \"Devam\"} default button \"Devam\" giving up after 600\nif gave up of r then return \"\"\nreturn button returned of r\nend run", text) == "Devam"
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
        approve(text)
    }
}

/// Oturumdan ve terminalden kopuk bir süreçte çalıştırır: onlar kapansa da akış sürer.
pub fn detach(args: &[&str]) -> io::Result<()> {
    let mut c = Command::new(std::env::current_exe()?);
    c.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // SAFETY: setsid, fork ile exec arasında çağrılabilir (async-signal-safe).
    unsafe {
        c.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let mut child = c.spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// id verilirse yalnız o akış; yoksa limit tetiği: etkin akışların hepsi, bekleme süresi ve onayla.
pub fn execute(id: Option<&str>) -> Result<(), Box<dyn Error>> {
    let Some(_lock) = store::lock()? else { return Ok(()) };
    store::clear_stop();
    // Uzun döngülerde Mac boşta uykuya geçmesin; bu süreç bitince caffeinate de biter.
    let _ = Command::new("/usr/bin/caffeinate").args(["-i", "-w", &std::process::id().to_string()]).stdout(Stdio::null()).spawn();
    for f in store::flows()? {
        if id.map_or(!f.enabled, |id| id != f.id) || (id.is_none() && !due(&f)?) {
            continue;
        }
        if store::stop_asked() {
            break;
        }
        let o = run_flow(&Bridge { profile: f.profile.clone() }, &Live { flow: &f.id, wrote: Cell::new(None) }, &f);
        if !o.out.is_empty() {
            store::update("results.json", json!({}), |v| v[&f.id] = o.out.clone().into())?;
        }
        // Kayda adım değeri ya da sayfa metni yazılmaz.
        let run = json!({"flow": f.id, "at": store::now(), "ok": o.ok, "step": o.step, "code": o.code, "actions": o.actions, "skipped": o.skipped, "capped": o.capped});
        store::update("runs.json", json!([]), |v| {
            if let Value::Array(a) = v {
                a.insert(0, run);
                a.truncate(100);
            }
        })?;
        notify(&if o.ok { format!("{}: tamamlandı", f.name) } else { format!("{}: {}. adımda durdu ({})", f.name, o.step, o.code) });
    }
    Ok(())
}

fn due(f: &Flow) -> io::Result<bool> {
    let last = store::read("triggered.json", json!({}))?[&f.id].as_u64().unwrap_or(0);
    if store::now().saturating_sub(last) < f.cooldown_min * 60_000 {
        return Ok(false);
    }
    store::update("triggered.json", json!({}), |v| v[&f.id] = store::now().into())?;
    Ok(!f.confirm || approve(&format!("Claude Code limiti doldu. Akış çalışsın mı?\n\n{}", f.name)))
}

/// StopFailure girdisi: geçici sunucu yoğunluğu da rate_limit sayılır, onu ele.
pub fn is_usage_limit(input: &Value) -> bool {
    let said = format!("{} {}", input["last_assistant_message"], input["error_details"]).to_lowercase();
    input["error"] == "rate_limit" && !said.contains("not your usage limit") && !said.contains("temporarily limiting")
}

/// Hook: girdiyi yalnız sınıflandırır, saklamaz.
pub fn trigger() -> Result<(), Box<dyn Error>> {
    let input: Value = serde_json::from_reader(io::stdin().lock())?;
    if is_usage_limit(&input) && store::flows()?.iter().any(|f| f.enabled) {
        detach(&["calistir"])?;
    }
    Ok(())
}
