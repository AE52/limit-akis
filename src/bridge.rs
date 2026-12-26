//! Chrome'a giden yol. Önce kendi eklentimiz (src/host.rs), o bağlı değilse Rustca Chrome Köprüsü.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};

use crate::{host, os};

pub trait Browser {
    fn call(&self, method: &str, params: Value) -> Result<Value, String>;
}

pub struct Bridge {
    /// Chrome profili; boşsa en son bağlanan.
    pub profile: String,
}

pub const LIMIT_MS: u64 = 60_000;

impl Browser for Bridge {
    fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        if method == "profiles" {
            return self.profiles();
        }
        match host::connect(&self.profile) {
            Some(link) => link.call(method, params),
            None => self.rustca(method, params),
        }
    }
}

impl Bridge {
    /// İki eklentinin profilleri birlikte; aynı profil ikisinde de varsa ayrı satırlardır.
    fn profiles(&self) -> Result<Value, String> {
        let mut all = host::profiles();
        let other = self.rustca("profiles", json!({}));
        if let (Err(e), true) = (&other, all.is_empty()) {
            return Err(e.clone());
        }
        for mut p in other.ok().and_then(|mut r| r["profiles"].as_array_mut().map(std::mem::take)).unwrap_or_default() {
            p["name"] = format!("{} · Rustca", p["name"].as_str().unwrap_or("Chrome")).into();
            all.push(p);
        }
        Ok(json!({"profiles": all}))
    }

    /// Yerel soket: istek başına bir JSON satırı gider, bir JSON satırı gelir.
    fn rustca(&self, method: &str, params: Value) -> Result<Value, String> {
        let lost = |_| "chrome_not_connected".to_string();
        let mut s = os::bridge(&socket(), Duration::from_millis(LIMIT_MS + 5_000)).map_err(lost)?;
        let req = json!({"role": "call", "method": method, "params": params, "profile": self.profile, "timeoutMs": LIMIT_MS});
        s.write_all(format!("{req}\n").as_bytes()).map_err(lost)?;
        let mut line = String::new();
        BufReader::new(s).read_line(&mut line).map_err(|_| "timeout".to_string())?;
        answer(&line, "chrome_not_connected")
    }
}

/// `{"result"}` ya da `{"error"}` satırı; okunamazsa `lost`.
pub fn answer(line: &str, lost: &str) -> Result<Value, String> {
    let mut answer: Value = serde_json::from_str(line).map_err(|_| lost.to_string())?;
    match answer["error"].as_str() {
        Some(e) if !e.is_empty() => Err(e.into()),
        _ => Ok(answer["result"].take()),
    }
}

fn socket() -> PathBuf {
    std::env::var_os("LIMIT_AKIS_SOCKET").map_or_else(|| os::home().join(".rustca/chrome-bridge.sock"), PathBuf::from)
}

/// Hatanın yalnız kodu: mesajın kendisi sayfa ya da akış verisi taşıyabilir.
pub fn code_of(message: &str) -> &'static str {
    const KNOWN: [&str; 6] = ["chrome_not_connected", "chrome_disconnected", "blocked_site", "stopped", "timeout", "element_not_found"];
    if let Some(k) = KNOWN.into_iter().find(|k| message.starts_with(k)) {
        k
    } else if message.starts_with("tab ") && message.ends_with("is closed") {
        "tab_closed"
    } else if message.contains("element matches") || message.contains("no field") {
        "element_not_found"
    } else {
        "step_failed"
    }
}
