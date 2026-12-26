//! Akışlar ve sonuçlar depo dışında, yalnız bu kullanıcının okuyabildiği klasörde durur.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::PathBuf;
use std::thread::sleep;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::flow::Flow;
use crate::os;

pub fn root() -> PathBuf {
    std::env::var_os("LIMIT_AKIS_DIR").map_or_else(|| os::home().join(".limit-akis"), PathBuf::from)
}

fn data() -> io::Result<PathBuf> {
    let dir = root().join("data");
    os::private_dir(&dir)?;
    os::make_private(&root())?;
    Ok(dir)
}

pub fn read(name: &str, empty: Value) -> io::Result<Value> {
    match fs::read(data()?.join(name)) {
        Ok(b) => Ok(serde_json::from_slice(&b)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(empty),
        Err(e) => Err(e),
    }
}

pub fn write(name: &str, v: &Value) -> io::Result<()> {
    let dir = data()?;
    let tmp = dir.join(format!("{name}.{}.{:?}", std::process::id(), std::thread::current().id()));
    let mut f = os::private_file().truncate(true).open(&tmp)?;
    f.write_all(serde_json::to_string_pretty(v)?.as_bytes())?;
    os::rename(&tmp, &dir.join(name))
}

pub fn tables() -> io::Result<PathBuf> {
    data()?; // kök klasörü yalnız bu kullanıcıya açar
    let dir = root().join("tablolar");
    os::private_dir(&dir)?;
    Ok(dir)
}

pub fn table(name: &str, text: &str) -> io::Result<()> {
    let dir = tables()?;
    let tmp = dir.join(format!(".{}.tmp", std::process::id()));
    let mut f = os::private_file().truncate(true).open(&tmp)?;
    f.write_all(text.as_bytes())?;
    os::rename(&tmp, &dir.join(format!("{name}.csv")))
}

pub fn flows() -> io::Result<Vec<Flow>> {
    Ok(serde_json::from_value(read("flows.json", json!([]))?)?)
}

/// Oku-değiştir-yaz; panel, MCP ve çalışan akış aynı anda yazabildiği için kilitlidir.
pub fn update(name: &str, empty: Value, change: impl FnOnce(&mut Value) -> io::Result<()>) -> io::Result<()> {
    let guard = os::private_file().truncate(false).open(data()?.join("yaz"))?;
    guard.lock()?;
    let mut v = read(name, empty)?;
    change(&mut v)?;
    write(name, &v)
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

fn lock_file() -> io::Result<File> {
    os::private_file().truncate(false).open(data()?.join("kilit"))
}

/// Aynı anda tek çalışma. Kilit süreç ölünce kendiliğinden kalkar.
pub fn lock() -> io::Result<Option<File>> {
    let f = lock_file()?;
    // Panelin running() yoklaması kilidi bir an tutabilir.
    for _ in 0..20 {
        if f.try_lock().is_ok() {
            return Ok(Some(f));
        }
        sleep(Duration::from_millis(50));
    }
    Ok(None)
}

pub fn running() -> bool {
    lock_file().is_ok_and(|f| f.try_lock().is_err())
}

pub fn ask_stop() -> io::Result<()> {
    fs::write(data()?.join("dur"), "")
}

pub fn stop_asked() -> bool {
    root().join("data/dur").exists()
}

pub fn clear_stop() {
    let _ = fs::remove_file(root().join("data/dur"));
}
