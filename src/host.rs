//! Kendi eklentimizle bağlantı. Chrome bu programı eklenti için başlatır (yerel mesajlaşma); başlayan süreç
//! 127.0.0.1'de bir kapı açar ve kapıyla anahtarlarını yalnız kullanıcının okuyabildiği bir dosyaya yazar.
//! Akışı çalıştıran süreç oradan bağlanır. Chrome kapanınca süreç de biter.

use std::collections::HashMap;
use std::error::Error;
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::bridge::{LIMIT_MS, answer};
use crate::os;
use crate::store::root;

pub const NAME: &str = "dev.limit_akis.kopru";
/// Eklentinin kimliği, manifest.json içindeki `key` alanından çıkar.
pub const ORIGIN: &str = "chrome-extension://nmdfbgmnnedkcklambkbdfmbkclpgfgi/";

const FILES: [(&str, &[u8]); 5] = [
    ("manifest.json", include_bytes!("../eklenti/manifest.json")),
    ("background.js", include_bytes!("../eklenti/background.js")),
    ("popup.html", include_bytes!("../eklenti/popup.html")),
    ("popup.js", include_bytes!("../eklenti/popup.js")),
    ("simge.png", include_bytes!("../eklenti/simge.png")),
];

/// Chrome'un kabul ettiği en büyük mesaj, programdan eklentiye 1 MB'tır.
const MAX_OUT: usize = 1 << 20;
const MAX_IN: usize = 64 << 20;
const HELLO: Duration = Duration::from_secs(3);
/// Eklenti kopunca 5 saniyede bir yeniden bağlanır.
const AGAIN: Duration = Duration::from_secs(10);

/// Chrome'a yüklenecek klasör. Üst klasörde tek başına durur: dosya yöneticisinde açılınca sürüklenecek şey bellidir.
pub fn extension() -> PathBuf {
    root().join("eklenti/limit-akis-eklentisi")
}

/// Eklenti dosyalarını yazar ve bu programı Chrome'a tanıtır; `on` değilse tanıtımı kaldırır.
pub fn install(on: bool, bin: &Path) -> io::Result<()> {
    let dir = extension();
    if on {
        fs::create_dir_all(&dir)?;
        // manifest.json en son: eklenti yeni sürümü ondan anlar ve o anda öbür dosyalar hazırdır.
        for (name, body) in FILES.iter().rev() {
            let tmp = dir.with_file_name(format!(".{name}.tmp"));
            fs::write(&tmp, body)?;
            os::rename(&tmp, &dir.join(name))?;
        }
    }
    let text = json!({"name": NAME, "description": "Limit Akış", "path": bin, "type": "stdio", "allowed_origins": [ORIGIN]});
    os::native_host(NAME, on.then(|| format!("{text:#}\n")).as_deref())
}

fn dir() -> PathBuf {
    std::env::var_os("LIMIT_AKIS_KOPRU").map_or_else(|| root().join("kopru"), PathBuf::from)
}

fn secret() -> io::Result<String> {
    let mut key = [0; 32];
    os::random(&mut key)?;
    Ok(key.iter().map(|b| format!("{b:02x}")).collect())
}

/// Uzunluk dışında bilgi sızdırmadan karşılaştırır.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

// ---------- akışı çalıştıran taraf ----------

pub struct Link(BufReader<TcpStream>);

/// Bağlı profillerin kayıtları, en yeni bağlanan başta.
fn records() -> Vec<(PathBuf, Value)> {
    let mut all: Vec<(PathBuf, Value)> = fs::read_dir(dir()).into_iter().flatten().flatten()
        .filter(|f| f.path().extension().is_some_and(|e| e == "json"))
        .filter_map(|f| Some((f.path(), serde_json::from_slice(&fs::read(f.path()).ok()?).ok()?))).collect();
    all.sort_by_key(|(_, r)| std::cmp::Reverse(r["since"].as_u64()));
    all
}

/// Karşıdaki gerçekten bizim süreç mi? Çökmüş bir süreçten kalan kapıyı başka bir program almış olabilir:
/// karşı taraf kendi anahtarını göstermeden ona akış verisi gönderilmez.
fn dial(r: &Value) -> Option<Link> {
    let s = TcpStream::connect((Ipv4Addr::LOCALHOST, u16::try_from(r["port"].as_u64()?).ok()?)).ok()?;
    s.set_nodelay(true).ok()?;
    s.set_read_timeout(Some(HELLO)).ok()?;
    let mut s = BufReader::new(s);
    s.get_mut().write_all(format!("{}\n", r["key"].as_str()?).as_bytes()).ok()?;
    let mut line = String::new();
    s.by_ref().take(200).read_line(&mut line).ok()?;
    same(line.trim_end(), r["proof"].as_str()?).then_some(Link(s))
}

/// Profil boşsa en son bağlanan Chrome. Bu süreç daha önce bağlandıysa kopukluk geçicidir (eklenti yeniden
/// başlıyor, bilgisayar yoğun): bir süre yeniden dener. İstek daha gönderilmediği için iş iki kez yapılmaz.
pub fn connect(profile: &str) -> Option<Link> {
    static LINKED: Mutex<Vec<String>> = Mutex::new(vec![]);
    let linked = || LINKED.lock().unwrap_or_else(|e| e.into_inner());
    let known = linked().iter().any(|p| p == profile);
    let end = Instant::now() + if known { AGAIN } else { Duration::ZERO };
    loop {
        // Ulaşılamayan kayıt silinmez: tek bir aksama bağlantıyı bitirmesin.
        if let Some(link) = records().into_iter().filter(|(_, r)| profile.is_empty() || r["id"] == profile).find_map(|(_, r)| dial(&r)) {
            if !known { linked().push(profile.into()) }
            return Some(link);
        }
        if Instant::now() >= end {
            return None;
        }
        sleep(Duration::from_millis(250));
    }
}

pub fn profiles() -> Vec<Value> {
    records().into_iter().filter(|(_, r)| dial(r).is_some())
        .map(|(_, r)| json!({"install": r["id"], "name": "Chrome", "email": r["email"], "connected": true})).collect()
}

impl Link {
    pub fn call(mut self, method: &str, params: Value) -> Result<Value, String> {
        const LOST: &str = "chrome_disconnected";
        self.0.get_ref().set_read_timeout(Some(Duration::from_millis(LIMIT_MS + 5_000))).map_err(|_| LOST)?;
        self.0.get_mut().write_all(format!("{}\n", json!({"method": method, "params": params})).as_bytes()).map_err(|_| LOST)?;
        let mut line = String::new();
        self.0.read_line(&mut line).map_err(|_| LOST)?;
        answer(&line, LOST)
    }
}

// ---------- Chrome'un başlattığı taraf ----------

fn read(from: &mut impl Read) -> io::Result<Value> {
    let mut n = [0; 4];
    from.read_exact(&mut n)?;
    let n = u32::from_ne_bytes(n) as usize;
    if n > MAX_IN {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut body = vec![0; n];
    from.read_exact(&mut body)?;
    Ok(serde_json::from_slice(&body)?)
}

fn write(v: &Value) -> io::Result<()> {
    let body = v.to_string();
    if body.len() > MAX_OUT {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut out = io::stdout().lock();
    out.write_all(&(body.len() as u32).to_ne_bytes())?;
    out.write_all(body.as_bytes())?;
    out.flush()
}

type Waiting = Arc<Mutex<HashMap<u64, Sender<Value>>>>;

pub fn serve() -> Result<(), Box<dyn Error>> {
    let mut from = io::stdin().lock();
    let hello = read(&mut from)?;
    let id = hello["id"].as_str().filter(|s| !s.is_empty() && s.len() < 80 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')).ok_or("kimlik yok")?;
    let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let (key, proof) = (secret()?, secret()?);
    let since = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64;
    let record = json!({"id": id, "email": hello["email"], "port": door.local_addr()?.port(), "key": key, "proof": proof, "since": since}).to_string();
    os::private_dir(&root())?;
    os::private_dir(&dir())?;
    let file = dir().join(format!("{id}.json"));
    let tmp = dir().join(format!("{id}.{}.tmp", std::process::id()));
    let post = {
        let (file, record) = (file.clone(), record.clone());
        move || -> io::Result<()> {
            os::private_file().truncate(true).open(&tmp)?.write_all(record.as_bytes())?;
            os::rename(&tmp, &file)
        }
    };
    post()?;
    write(&json!({"type": "ready"}))?;

    // Kaydı eski bir sürüm ya da temizlik programı silerse geri yazar.
    let (seen, open) = (file.clone(), Arc::new(Mutex::new(true)));
    let still = open.clone();
    std::thread::spawn(move || loop {
        sleep(Duration::from_secs(2));
        let on = still.lock().unwrap_or_else(|e| e.into_inner());
        if !*on { break }
        if !seen.exists() { let _ = post(); }
    });

    let waiting = Waiting::default();
    let answers = waiting.clone();
    std::thread::spawn(move || {
        let next = AtomicU64::new(1);
        let next = &next;
        std::thread::scope(|s| for c in door.incoming().flatten() {
            let (waiting, key, proof, n) = (&waiting, &key, &proof, next.fetch_add(1, Ordering::Relaxed));
            s.spawn(move || { let _ = caller(c, key, proof, n, waiting); });
        });
    });
    // Chrome kapanınca ya da eklenti kapatılınca girdi biter.
    while let Ok(mut m) = read(&mut from) {
        let to = m["id"].as_u64().and_then(|n| answers.lock().unwrap_or_else(|e| e.into_inner()).remove(&n));
        if let Some(to) = to {
            let _ = to.send(if m["error"].is_string() { json!({"error": m["error"]}) } else { json!({"result": m["result"].take()}) });
        }
    }
    *open.lock().unwrap_or_else(|e| e.into_inner()) = false;
    // Yerimize yeni bir süreç geçtiyse kayıt onundur.
    if fs::read_to_string(&file).is_ok_and(|now| now == record) {
        let _ = fs::remove_file(&file);
    }
    Ok(())
}

fn caller(c: TcpStream, key: &str, proof: &str, n: u64, waiting: &Waiting) -> io::Result<()> {
    c.set_nodelay(true)?;
    c.set_read_timeout(Some(HELLO))?;
    let mut c = BufReader::new(c);
    let mut line = String::new();
    c.by_ref().take(200).read_line(&mut line)?;
    if !same(line.trim_end(), key) {
        return Ok(());
    }
    c.get_mut().write_all(format!("{proof}\n").as_bytes())?;
    line.clear();
    c.by_ref().take(MAX_IN as u64).read_line(&mut line)?;
    // Yalnız "bağlı mı?" diye bakan da olur.
    let Ok(mut ask) = serde_json::from_str::<Value>(&line) else { return Ok(()) };
    let (to, from) = channel();
    waiting.lock().unwrap_or_else(|e| e.into_inner()).insert(n, to);
    let reply = match write(&json!({"type": "call", "id": n, "method": ask["method"].take(), "params": ask["params"].take()})) {
        Ok(()) => from.recv_timeout(Duration::from_millis(LIMIT_MS)).unwrap_or_else(|_| json!({"error": "timeout"})),
        Err(e) if e.kind() == io::ErrorKind::InvalidInput => json!({"error": "too large"}),
        Err(_) => json!({"error": "chrome_disconnected"}),
    };
    waiting.lock().unwrap_or_else(|e| e.into_inner()).remove(&n);
    c.get_mut().write_all(format!("{reply}\n").as_bytes())
}
