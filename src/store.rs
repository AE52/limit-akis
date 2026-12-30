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

/// Akışların siteye yükleyebildiği dosyalar yalnız buradadır: dışarıdan gelen bir akış başka dosyaya ulaşamaz.
pub fn uploads() -> io::Result<PathBuf> {
    data()?;
    let dir = root().join("yuklenecekler");
    os::private_dir(&dir)?;
    Ok(dir)
}

/// Şemaya atılan ekran görüntüleri: yalnız yeniden işaretlemek için durur, hiçbir yere gönderilmez.
fn images() -> io::Result<PathBuf> {
    let dir = data()?.join("goruntuler");
    os::private_dir(&dir)?;
    Ok(dir)
}

fn image(id: &str) -> io::Result<PathBuf> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(images()?.join(id))
}

pub fn put_image(id: &str, data: &str) -> io::Result<()> {
    os::private_file().truncate(true).open(image(id)?)?.write_all(data.as_bytes())
}

pub fn get_image(id: &str) -> io::Result<String> {
    fs::read_to_string(image(id)?)
}

/// Hiçbir akışta kalmayan görüntüleri siler; geri alma için bir gün bekler.
pub fn prune_images() -> io::Result<()> {
    let used = serde_json::to_string(&flows()?)?;
    for f in fs::read_dir(images()?)?.flatten() {
        let old = f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() > 86_400));
        if old && f.file_name().to_str().is_some_and(|n| !used.contains(n)) {
            let _ = fs::remove_file(f.path());
        }
    }
    Ok(())
}

pub const MAX_UPLOAD: u64 = 25 << 20;

pub fn upload(name: &str) -> Result<(String, Vec<u8>), &'static str> {
    upload_from(&uploads().map_err(|_| "no_file")?, name)
}

pub fn upload_from(dir: &std::path::Path, name: &str) -> Result<(String, Vec<u8>), &'static str> {
    if name.contains(['/', '\\']) {
        return Err("no_file");
    }
    // Bağlantı (symlink) klasörün dışını gösterebilir: yalnız dosyanın kendisi.
    let files = fs::read_dir(dir).into_iter().flatten().flatten()
        .filter(|f| f.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.file_name().into_string().ok()?, f)))
        .filter(|(_, n, _)| !n.starts_with('.'));
    let (_, found, file) = files.filter(|(_, n, _)| fits(name.trim(), n)).max_by_key(|(at, ..)| *at).ok_or("no_file")?;
    if file.metadata().is_ok_and(|m| m.len() > MAX_UPLOAD) {
        return Err("file_too_large");
    }
    Ok((found, fs::read(file.path()).map_err(|_| "no_file")?))
}

/// Büyük-küçük harfe bakmaz; * herhangi bir yazıdır.
fn fits(want: &str, name: &str) -> bool {
    let (want, name) = (want.to_lowercase(), name.to_lowercase());
    let Some((start, rest)) = want.split_once('*') else { return want == name };
    let Some(mut left) = name.strip_prefix(start) else { return false };
    let mut parts: Vec<&str> = rest.split('*').collect();
    let end = parts.pop().unwrap_or_default();
    for p in parts {
        let Some((_, after)) = left.split_once(p) else { return false };
        left = after;
    }
    left.ends_with(end)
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
