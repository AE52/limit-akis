//! Rustca Chrome Köprüsü'nün yerel soketi: istek başına bir JSON satırı gider, bir JSON satırı gelir.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};

pub trait Browser {
    fn call(&self, method: &str, params: Value) -> Result<Value, String>;
}

pub struct Bridge {
    /// Chrome profili; boşsa en son bağlanan.
    pub profile: String,
}

const LIMIT_MS: u64 = 60_000;

impl Browser for Bridge {
    fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        let lost = |_| "chrome_not_connected".to_string();
        let mut s = UnixStream::connect(socket()).map_err(lost)?;
        s.set_read_timeout(Some(Duration::from_millis(LIMIT_MS + 5_000))).map_err(lost)?;
        let req = json!({"role": "call", "method": method, "params": params, "profile": self.profile, "timeoutMs": LIMIT_MS});
        s.write_all(format!("{req}\n").as_bytes()).map_err(lost)?;
        let mut line = String::new();
        BufReader::new(s).read_line(&mut line).map_err(|_| "timeout".to_string())?;
        let mut answer: Value = serde_json::from_str(&line).map_err(|_| "chrome_not_connected".to_string())?;
        match answer["error"].as_str() {
            Some(e) if !e.is_empty() => Err(e.into()),
            _ => Ok(answer["result"].take()),
        }
    }
}

fn socket() -> PathBuf {
    std::env::var_os("LIMIT_AKIS_SOCKET").map_or_else(|| crate::store::home().join(".rustca/chrome-bridge.sock"), PathBuf::from)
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
