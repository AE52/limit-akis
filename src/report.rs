//! Bir çalışmanın yapay zekâya anlatımı: ne yapıldı, nerede ve neden durdu. Yazılan değer ve sayfa metni yok.

use std::io;

use serde_json::{Value, json};

use crate::flow::Flow;
use crate::{edit, lint, store};

/// Hatanın anlamı ve düzeltme yolu.
pub fn explain(code: &str) -> &'static str {
    match code {
        "element_not_found" => "Hedef öğe 20 saniye içinde görünür halde bulunamadı. seen.matches 0 ise seçici ya da yazı yanlış veya başka sayfadayız (seen.host); matches var ama visible 0 ise öğe gizli: önce menüyü açan ya da kaydıran adım gerekir. seen.item false ise forEach öğesi artık sayfada yok: turun sonunda back eksik olabilir. seen.page hata anındaki sayfanın metinsiz iskeletidir: doğru seçiciyi oradan bul. seen.frames > 0 ise öğe bir iframe içinde olabilir; bunlar seçiciyle bulunamaz.",
        "image_not_found" => "Kullanıcının işaretlediği görüntü parçası sayfada bulunamadı. seen.score en iyi benzerliktir (0-1): 0,7-0,9 ise site görünüşü değişmiş, daha düşükse başka sayfadayız ya da önünde bir şey var. Görüntüyü sen göremezsin; kullanıcı şemada yeniden işaretlemeli ya da adıma text eklenmeli.",
        "image_many" => "İşaretlenen parça sayfada birden çok yerde aynı görünüyor. Kullanıcı ayırt eden bir yazıyı da içine alacak kadar geniş işaretlemeli.",
        "bad_image" => "Adımdaki görüntü parçası okunamadı ya da düz renk. Kullanıcı yeniden işaretlemeli.",
        "timeout" => "waitText'in beklediği metin 45 saniyede görünmedi ya da sayfa yüklenmedi. Metnin sayfadakiyle aynı olduğunu ve önceki adımın gerçekten işlediğini kontrol et.",
        "step_failed" => "Tarayıcı adımı uygulayamadı: geçersiz CSS seçici, bilinmeyen tuş ya da sayfa hatası.",
        "tab_closed" => "Akışın sekmesi çalışırken kapandı.",
        "cancelled" => "Kullanıcı durdurdu. Akışta hata yok.",
        "declined" => "Kullanıcı onay vermedi ya da 10 dakika yanıtlamadı. Akışta hata yok; kendiliğinden yeniden deneme.",
        "step_limit" => "100.000 işlem sınırı aşıldı: bir döngü bitmiyor. max değerini ve bitiş koşulunu kontrol et.",
        "not_a_number" => "below/above koşulunun ya da calc formülünün kullandığı metinde sayı yok (ya da sıfıra bölündü): save yanlış öğeyi almış ya da öğe boş olabilir.",
        "option_not_found" => "Açılır menüde bu yazıda etkin bir seçenek yok ya da hedef gerçek bir select değil. Sitenin kendi çizdiği menülerde select yerine iki click kullan: önce menü, sonra seçenek.",
        "no_attribute" => "Öğede save.attr ile istenen özellik yok: href için bağlantının, src için resmin kendisini ya da onu içeren öğeyi hedefle.",
        "no_match" => "save.after ya da save.before yazısı öğenin metninde geçmiyor. Büyük-küçük harf aynı olmalı; daha geniş bir öğe hedeflemek de çözebilir.",
        "no_data" => "forSaved'in istediği sütun yok: adı farklı, kaynak akış hiç kayıt yapmamış ya da o adda akış yok.",
        "bad_formula" => "calc formülü okunamadı: yalnız sayı, {{ad}}, + - * / ve parantez olur.",
        "bad_date" => "Takvim ya da saat alanına uymayan değer. Tarih gg.aa.yyyy ya da yyyy-aa-gg, saat SS:DD olmalı.",
        "dialog" => "Tıklayınca site tarayıcı kutusuyla soru sordu (ör. Silinsin mi?) ve adımda cevabı yoktu; İptal denildi, işlem yapılmadı. İşlem isteniyorsa click adımına \"dialog\":\"ok\" ekle; silme gibi geri alınamayan işte önce kullanıcıya sor.",
        "no_file" => "Yüklenecekler klasöründe (~/.limit-akis/yuklenecekler) bu ada uyan dosya yok. Kullanıcı dosyayı oraya koymalı; akış başka klasöre ulaşamaz.",
        "no_file_field" => "Hedefin yakınında tek bir dosya alanı (input type=file) bulunamadı. Hedefi 'Dosya seç' düğmesinin kendisi ya da input[type=file] seçicisi yap; alanı düğmeye basınca kendisi oluşturan siteler desteklenmez.",
        "file_too_large" => "Dosya 25 MB'tan büyük.",
        "no_item" => "item:true bir forEach döngüsünün dışında kullanılmış.",
        "unknown_var" => "{{…}} içindeki ad o noktada tanımlı değil: save adımı daha önce çalışmamış ya da adı farklı.",
        "needs_value" => "Akışta DOLDUR: ya da [[gizli:N]] kalmış. Kullanıcı bu değerleri panelde doldurmalı; değeri sen isteme.",
        "blocked_site" => "Kullanıcı bu siteyi eklentide engellemiş.",
        "chrome_not_connected" | "chrome_disconnected" | "stopped" => "Chrome kapalı ya da Limit Akış eklentisi yüklü/açık değil, ya da akışın Chrome profili artık bağlı değil. Kullanıcı panelden bağlamalı ya da profili yeniden seçmeli; akışta hata yok.",
        _ => "Bilinmeyen hata.",
    }
}

fn with_step(e: &Value, steps: &Value) -> Value {
    let path = e["step"].as_str().unwrap_or_default();
    json!({"path": path, "code": e["code"], "meaning": explain(e["code"].as_str().unwrap_or_default()), "step": edit::at(steps, path), "seen": e["seen"]})
}

/// Kaydedilen sütunların yalnız adı ve doluluğu.
fn columns(id: &str) -> io::Result<Value> {
    let all = store::read("results.json", json!({}))?;
    Ok(all[id].as_object().into_iter().flatten().map(|(k, v)| {
        let cells = v.as_array().map_or(std::slice::from_ref(v), Vec::as_slice);
        json!({"name": k, "rows": cells.len(), "empty": cells.iter().filter(|c| *c == "").count()})
    }).collect())
}

/// Akışın kurgusu: gizlenmiş adımlar, düz anlatım ve kurgu uyarıları.
pub fn plan(f: &Flow) -> Value {
    let flow = edit::masked(f);
    json!({"outline": lint::outline(&flow["steps"]), "warnings": lint::warnings(&flow["steps"]), "flow": flow})
}

pub fn runs_of(id: &str) -> io::Result<Vec<Value>> {
    Ok(store::read("runs.json", json!([]))?.as_array().into_iter().flatten().filter(|r| r["flow"] == id).cloned().collect())
}

/// Akış → son çalışmasının durduğu adım. Adımlar o çalışmadan sonra değiştiyse yer artık doğru olmayabilir, verilmez.
pub fn stopped() -> io::Result<Value> {
    let runs = store::read("runs.json", json!([]))?;
    Ok(store::flows()?.iter().filter_map(|f| {
        let r = runs.as_array()?.iter().find(|r| r["flow"] == f.id)?;
        let failed = r["ok"] == false && !matches!(r["code"].as_str(), Some("cancelled" | "declined")) && r["steps"] == edit::shape(&f.steps);
        failed.then(|| (f.id.clone(), r["step"].clone()))
    }).collect::<serde_json::Map<_, _>>().into())
}

pub fn of(f: &Flow, nth: usize) -> io::Result<Value> {
    let Some(r) = runs_of(&f.id)?.into_iter().nth(nth) else { return Ok(json!({"flow": f.name, "status": "Bu akış hiç çalışmadı."})) };
    let steps = edit::masked(f)["steps"].take();
    let path_type = |t: &Value| json!({"path": t["step"], "type": edit::at(&steps, t["step"].as_str().unwrap_or_default()).map(|s| &s["type"]), "ms": t["ms"], "error": t["code"]});
    let mut out = json!({
        "flow": f.name,
        "goal": f.goal,
        "id": f.id,
        "minutesAgo": store::now().saturating_sub(r["at"].as_u64().unwrap_or_default()) / 60_000,
        "ok": r["ok"],
        "actions": r["actions"],
        "skippedTurns": r["skipped"],
        "loopHitMax": r["capped"],
        "pathFormat": "1[2].3: 1. adımdaki döngünün 2. turunda 3. adım. Adımlar 1'den sayılır.",
        "lastSteps": r["trace"].as_array().into_iter().flatten().map(path_type).collect::<Vec<_>>(),
    });
    if r["ok"] != true {
        out["error"] = with_step(&r, &steps);
    }
    if let Some(e) = r["errors"].as_array().filter(|e| !e.is_empty()) {
        out["recoveredErrors"] = e.iter().map(|e| with_step(e, &steps)).collect();
    }
    let columns = if nth == 0 { columns(&f.id)? } else { json!([]) };
    let same = r["steps"] == edit::shape(&f.steps);
    if same {
        out["findings"] = lint::findings(&steps, &r["stats"], &columns).into();
    }
    out["stepStats"] = r["stats"].clone();
    out["savedColumns"] = columns;
    if r["steps"].is_string() && !same {
        out["note"] = json!("Akışın adımları bu çalışmadan sonra değişti; yollar eski haline göredir.");
    }
    Ok(out)
}
