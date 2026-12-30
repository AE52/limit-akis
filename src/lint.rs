//! Akışın kurgusunu düz anlatır ve sık yapılan döngü hatalarını çalıştırmadan bulur.

use serde_json::{Value, json};

fn list(v: &Value) -> &[Value] { v.as_array().map_or(&[], Vec::as_slice) }
fn kind(s: &Value) -> &str { s["type"].as_str().unwrap_or_default() }
pub fn is_loop(k: &str) -> bool { matches!(k, "repeat" | "forEach" | "forList" | "forSaved" | "while" | "retry") }

fn target(s: &Value) -> String {
    let at = match (s["selector"].as_str(), s["text"].as_str()) {
        (Some(""), _) => "öğenin kendisi".into(),
        (Some(c), _) => format!("`{c}`"),
        _ if s["image"].is_string() => "görüntüde işaretlenen yer".into(),
        (_, Some(t)) => format!("\"{t}\" yazan öğe"),
        _ => "sabit koordinat".into(),
    };
    if s["item"] == true { format!("o turdaki öğede {at}") } else { at }
}

fn condition(c: &Value) -> String {
    let v = c["value"].as_str().unwrap_or_default();
    let at = if c["item"] == true { "o turdaki öğede " } else { "" };
    match c["kind"].as_str().unwrap_or_default() {
        "exists" => format!("{at}`{v}` varsa"),
        "missing" => format!("{at}`{v}` yoksa"),
        "text" => format!("{at}\"{v}\" görünüyorsa"),
        "button" => format!("{at}\"{v}\" yazan etkin düğme varsa"),
        "noButton" => format!("{at}\"{v}\" yazan etkin düğme yoksa"),
        "changed" => format!("\"{v}\" önceki çalışmadakinden farklıysa"),
        "new" => format!("\"{v}\" daha önce işlenmemiş yeni bir kayıtsa"),
        "has" => format!("{v} içinde \"{}\" geçiyorsa", c["than"].as_str().unwrap_or_default()),
        "hasNot" => format!("{v} içinde \"{}\" geçmiyorsa", c["than"].as_str().unwrap_or_default()),
        "below" => format!("{v} < {}", c["than"].as_str().unwrap_or_default()),
        "above" => format!("{v} > {}", c["than"].as_str().unwrap_or_default()),
        _ => format!("{at}\"{v}\" görünmüyorsa"),
    }
}

/// Her satır: çalışma raporundakiyle aynı yol ve adımın düz anlatımı.
pub fn outline(steps: &Value) -> String {
    let mut out = String::new();
    walk(steps, "", &mut |s, path, depth| {
        let t = |k: &str| s[k].as_str().unwrap_or_default().to_string();
        let mut say = match kind(s) {
            "click" => format!("tıkla: {}{}{}", target(s), if s["here"] == true { " (yeni sekme yerine bu sekmede)" } else { "" }, match s["dialog"].as_str() { Some("ok") => ", çıkan kutuda Tamam", Some("cancel") => ", çıkan kutuda İptal", _ => "" }),
            "select" => format!("menüden seç: {} ← {}", target(s), t("value")),
            "upload" => format!("dosya yükle: {} ← {}", target(s), t("value")),
            "calc" => format!("hesapla: \"{}\" = {}{}", t("name"), t("formula"), if s["keep"] == true { ", sütuna ekle" } else { "" }),
            "type" => format!("yaz: {} ← {}{}", target(s), t("value"), if s["submit"] == true { ", Enter" } else { "" }),
            "save" => format!("{}: {}{} → {} \"{}\"", if s["temp"] == true { "hatırla" } else { "kaydet" }, target(s), [("", "attr"), ("sonrası: ", "after"), ("öncesi: ", "before")].iter().filter(|(_, k)| !t(k).is_empty()).map(|(n, k)| format!(" ({n}{})", t(k))).collect::<String>(), if s["temp"] == true { "değişken" } else { "sütun" }, t("name")),
            "goto" => format!("git: {}", t("url")),
            "waitText" => format!("\"{}\" görünene kadar bekle", t("text")),
            "waitImage" => "işaretlenen görüntü görünene kadar bekle".into(),
            "sleep" => format!("{} sn bekle", s["seconds"]),
            "key" => format!("tuş: {}", t("key")),
            "scroll" => format!("kaydır: {}", t("to")),
            "back" => "önceki sayfaya dön".into(),
            "reload" => "sayfayı yenile".into(),
            "approve" => format!("kullanıcıya sor: {}", t("text")),
            "notify" => format!("bildirim göster: {}", t("text")),
            "repeat" => format!("DÖNGÜ {} kez:", s["times"]),
            "forEach" => format!("DÖNGÜ her {} için (en çok {}):", target(s), s["max"]),
            "forList" => format!("DÖNGÜ listedeki her satır için ({}):", t("items")),
            "forSaved" => format!("DÖNGÜ kaydedilen \"{}\" sütununun her satırı için{}:", t("name"), if t("flow").is_empty() { String::new() } else { format!(" (\"{}\" akışının son çalışması)", t("flow")) }),
            "while" => format!("DÖNGÜ {} sürdükçe (en çok {}):", condition(&s["cond"]), s["max"]),
            "retry" => format!("başarana kadar en çok {} kez dene, arada {} sn:", s["times"], s["delay"]),
            "if" => format!("EĞER {}:", condition(&s["cond"])),
            "break" => "döngüden çık".into(),
            "continue" => "sonraki tura geç".into(),
            k => k.into(),
        };
        if s["off"] == true {
            say.insert_str(0, "(KAPALI, atlanır) ");
        }
        if s["skipErrors"] == true {
            say += " (hatalı tur atlanır)";
        }
        out += &format!("{}{path} {say}\n", "  ".repeat(depth));
    });
    out
}

pub fn walk<'a>(steps: &'a Value, prefix: &str, f: &mut impl FnMut(&'a Value, &str, usize)) {
    go(steps, prefix, 0, f);
}

fn go<'a>(steps: &'a Value, prefix: &str, depth: usize, f: &mut impl FnMut(&'a Value, &str, usize)) {
    for (i, s) in list(steps).iter().enumerate() {
        let path = format!("{prefix}{}", i + 1);
        f(s, &path, depth);
        go(&s["steps"], &format!("{path}."), depth + 1, f);
        go(&s["otherwise"], &format!("{path}.değilse."), depth + 1, f);
    }
}

pub fn has(steps: &Value, kinds: &[&str]) -> bool {
    list(steps).iter().any(|s| s["off"] != true && (kinds.contains(&kind(s)) || has(&s["steps"], kinds) || has(&s["otherwise"], kinds)))
}

fn risky(s: &Value) -> bool {
    const WORDS: [&str; 14] = ["gönder", "sil", "öde", "satın al", "yayınla", "yayımla", "sipariş ver", "onayla", "delete", "send", "pay", "buy", "publish", "submit"];
    let text = s["text"].as_str().unwrap_or_default().replace('İ', "i").to_lowercase();
    kind(s) == "click" && WORDS.iter().any(|w| text == *w || text.starts_with(&format!("{w} ")) || text.ends_with(&format!(" {w}")))
}

/// Kurgu uyarıları; akışın kaydedilmesini engellemez.
pub fn warnings(steps: &Value) -> Vec<Value> {
    let mut out = vec![];
    check(steps, "", false, false, &mut out);
    out
}

fn check(steps: &Value, prefix: &str, retrying: bool, mut asked: bool, out: &mut Vec<Value>) {
    let all = list(steps);
    for (i, s) in all.iter().enumerate().filter(|(_, s)| s["off"] != true) {
        let path = format!("{prefix}{}", i + 1);
        let mut warn = |what: &str| out.push(json!({"path": path, "warning": what}));
        let (k, inner, before) = (kind(s), &s["steps"], i.checked_sub(1).map(|p| kind(&all[p])));
        let targeted = matches!(k, "click" | "type" | "save" | "select");
        if targeted && s["selector"].is_null() && s["text"].is_null() && s["image"].is_null() {
            warn("Hedef sabit koordinat: pencere boyutu ya da sayfa değişirse yanlış yere tıklar. text ya da selector kullan.");
        }
        if let Some(c) = s["selector"].as_str() && targeted && (c.matches(":nth-of-type").count() > 2 || c.matches('>').count() > 5) {
            warn("Seçici sayfadaki sıraya çok bağlı, küçük bir değişiklikte bozulur. Görünen yazı (text), id ya da data-testid daha sağlam.");
        }
        if targeted && before == Some("sleep") {
            warn("Öncesindeki sleep gereksiz olabilir: hedef zaten 20 sn'ye kadar beklenir. Belirli bir şey bekleniyorsa waitText kullan.");
        }
        // Döngüden önce bir kez sorulmuşsa yeter.
        asked |= k == "approve";
        if risky(s) && !asked {
            warn("Geri alınamayan bir işleme benziyor ama öncesinde approve yok.");
        }
        if risky(s) && retrying {
            warn("retry içinde: işlem ilk denemede gerçekleşip sonraki adım hata verirse ikinci kez yapılır. Bu adımı retry dışına al.");
        }
        if matches!(k, "break" | "continue") && i + 1 < all.len() {
            warn("Bundan sonraki adımlar hiç çalışmaz.");
        }
        if k == "forEach" && has(inner, &["click", "goto"]) && !has(inner, &["back"]) {
            warn("Döngüde sayfa değişiyorsa sonraki turda öğeler bulunamaz: turun sonuna back ekle. Tıklama sayfayı değiştirmiyorsa sorun yok.");
        }
        if k == "while" && !has(inner, &["click", "type", "select", "upload", "key", "goto", "reload", "scroll", "back", "sleep", "break", "waitText", "waitImage"]) {
            warn("Döngünün içi koşulu değiştirmiyor: en çok sınırına kadar döner.");
        }
        if k == "repeat" && let Some(last) = list(inner).last() && kind(last) == "if" && has(&last["steps"], &["click"]) && !has(&last["otherwise"], &["break"]) {
            warn("Sayfalama: \"sonraki\" yoksa döngü sürer ve son sayfa yeniden işlenir. if'in otherwise kısmına break koy.");
        }
        check(inner, &format!("{path}."), retrying || k == "retry", asked, out);
        check(&s["otherwise"], &format!("{path}.değilse."), retrying, asked, out);
    }
}

/// Son çalışmanın sayılarından çıkanlar.
pub fn findings(steps: &Value, stats: &Value, columns: &Value) -> Vec<Value> {
    let mut out = vec![];
    walk(steps, "", &mut |s, path, _| {
        let st = &stats[path];
        let n = |k: &str| st[k].as_u64().unwrap_or(0);
        let mut say = |what: String| out.push(json!({"path": path, "finding": what}));
        if n("runs") == 0 {
            return;
        }
        if is_loop(kind(s)) && kind(s) != "retry" && n("turns") == 0 && n("fails") == 0 {
            say("Döngüye girildi ama hiç tur dönmedi: seçici öğe bulmuyor ya da koşul baştan yanlış.".into());
        }
        if n("hitMax") > 0 {
            say(format!("Döngü {} kez \"en çok\" sınırında kesildi: iş yarım kalmış olabilir ya da bitiş koşulu hiç oluşmuyor.", n("hitMax")));
        }
        if n("fails") > 0 && !is_loop(kind(s)) && kind(s) != "if" {
            say(format!("{} çalışmanın {} tanesinde hata verdi.", n("runs"), n("fails")));
        }
        if list(&s["steps"]).is_empty() && kind(s) != "sleep" && kind(s) != "approve" && n("ms") / n("runs") > 5_000 {
            say(format!("Yavaş: ortalama {} ms. Hedef geç geliyor ya da seçici ancak son anda eşleşiyor.", n("ms") / n("runs")));
        }
    });
    let rows: Vec<_> = list(columns).iter().map(|c| &c["rows"]).collect();
    if rows.windows(2).any(|w| w[0] != w[1]) {
        out.push(json!({"finding": "Kaydedilen sütunların satır sayıları farklı: satırlar birbirinden kaymış olabilir."}));
    }
    for c in list(columns).iter().filter(|c| c["empty"].as_u64() > Some(0)) {
        out.push(json!({"finding": format!("{} sütununda {} boş hücre var: seçici boş bir öğeye denk geliyor ya da metin geç doluyor.", c["name"], c["empty"])}));
    }
    out
}
