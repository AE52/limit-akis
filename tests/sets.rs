//! Her hazır akış gerçek Chrome'da bir kez çalışır: "dene-" olanlar gerçek alıştırma sitelerinde, ötekiler sahte sitede.
//! cargo test --test sets -- --ignored --nocapture   (ONLY=id: yalnız adı bununla başlayanlar)

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::{scope, spawn};
use std::time::Instant;

use limit_akis::bridge::Bridge;
use limit_akis::engine::{Host, Outcome, Past, run_flow};
use limit_akis::sets;
use serde_json::{Value, json};
use tiny_http::{Header, Response, Server};

type Log = Arc<Mutex<Vec<String>>>;

#[derive(Default)]
struct User { said: Mutex<Vec<String>>, asked: AtomicUsize }
impl Host for User {
    fn stopped(&self) -> bool { false }
    fn progress(&self, _: &str, _: u64) {}
    fn approve(&self, _: &str) -> bool { self.asked.fetch_add(1, Ordering::Relaxed); true }
    fn file(&self, name: &str) -> Result<(String, Vec<u8>), &'static str> { assert_eq!(name, "*.txt"); Ok(("rapor ş.txt".into(), "ş".repeat(700_000).into_bytes())) }
    fn notify(&self, t: &str) { self.said.lock().unwrap().push(t.into()) }
}

fn decode(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        match b[i] {
            b'%' => { out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap()); i += 2 }
            b'+' => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8(out).unwrap()
}

/// /log?… isteklerini yazar. /sayac/… her açılışta başka içerik verir.
fn site() -> (String, Log) {
    let s = Server::http("127.0.0.1:0").unwrap();
    let (base, log) = (format!("http://{}", s.server_addr()), Log::default());
    let out = log.clone();
    spawn(move || {
        let mut hits: HashMap<String, u32> = HashMap::new();
        for r in s.incoming_requests() {
            let url = decode(r.url());
            let (path, query) = url.split_once('?').unwrap_or((&url, ""));
            let q: HashMap<_, _> = query.split('&').filter_map(|p| p.split_once('=')).collect();
            let get = |k: &str| q.get(k).copied().unwrap_or_default();
            let hit = { let h = hits.entry(path.into()).or_default(); *h += 1; *h };
            let row = |n: u32| format!("<tr><td>Ürün {n}</td><td>{n}0 TL</td><td><a href=/urun/{n}>Aç</a></td></tr>");
            let send = "<script>const log=t=>fetch('/log?'+encodeURIComponent(t))</script>";
            let body = match path {
                p if p.starts_with("/yavas") => {
                    std::thread::sleep(std::time::Duration::from_millis(1500));
                    if p == "/yavas" { "<h1>Liste</h1><ul style='width:70px;line-height:80px'><li><a href=/yavas/1>birinci uzun</a></li><li><a href=/yavas/2>ikinci uzun</a></li></ul>".into() } else { format!("<h1>Sayfa {}</h1>", &p[7..]) }
                }
                "/log" => { out.lock().unwrap().push(query.into()); String::new() }
                "/liste" => {
                    let p: u32 = get("p").parse().unwrap_or(1);
                    if p > 3 { "<p>Boş</p>".into() } else {
                        let next = if p < 3 { format!("<a href='/liste?p={}'>Sonraki</a>", p + 1) } else { "<a class=disabled>Sonraki</a>".into() };
                        format!("<table><tbody>{}{}</tbody></table>{next}", row(p * 2 - 1), row(p * 2))
                    }
                }
                p if p.starts_with("/urun/") => format!("{send}<h1>Ürün {n}</h1><p id=fiyat>{n}0 TL</p><p id=stok>var</p><button onclick=\"log('beğen {n}')\">Beğen</button>", n = &p[6..]),
                "/kaydir" => format!("<table><tbody>{}</tbody></table><div style=height:3000px></div><script>let n=2;addEventListener('scroll',()=>{{if(n<6)setTimeout(()=>{{n++;document.querySelector('tbody').insertAdjacentHTML('beforeend',`<tr><td>Ürün ${{n}}</td></tr>`)}},300);scrollTo(0,0)}})</script>", row(1) + &row(2)),
                "/takilan" => format!("<div style=height:3000px></div><table><tbody>{}</tbody></table><script>let n=1,e=0;addEventListener('scroll',()=>{{if(innerHeight+scrollY<document.documentElement.scrollHeight-2||!e++)return;n++;document.querySelector('tbody').insertAdjacentHTML('beforeend',`<tr><td>Ürün ${{n}}</td></tr>`)}})</script>", row(1)),
                "/daha" => format!("<table><tbody>{}</tbody></table><button onclick=\"n++;document.querySelector('tbody').insertAdjacentHTML('beforeend',`<tr><td>Ürün ${{n}}</td></tr>`);if(n>4)this.remove()\">Daha fazla</button><script>let n=2</script>", row(1) + &row(2)),
                "/ara" => {
                    let k = get("q");
                    let found = if k.is_empty() { String::new() } else if k == "yok" { "<p>Sonuç bulunamadı</p>".into() } else { format!("<table><tbody><tr><td><a id=ilk href='/kayit?k={k}'>{k} 1</a></td></tr><tr><td>{k} 2</td></tr></tbody></table>") };
                    format!("<form><input name=q placeholder=Ara></form>{found}")
                }
                "/form" => format!("{send}<div id=k><label>Ad <input id=a></label><label>E-posta <input id=b></label><button onclick=\"log([a.value,b.value].join(','));k.innerHTML='Teşekkürler'\">Gönder</button></div>"),
                "/kayit" => format!("{send}<h1>{k}</h1><label>Durum <input id=d value=eski></label><button onclick=\"log('{k}='+d.value);s.textContent='Kaydedildi'\">Kaydet</button><p id=s></p><textarea id=m placeholder=Mesaj></textarea><button onclick=\"log('{k}:'+m.value)\">Gönder</button>", k = get("k")),
                "/arsiv" => format!("{send}{}<dialog id=d><button onclick=\"log('arşiv');d.close();document.querySelector('.s').remove()\">Evet</button></dialog>", "<p class=s>Kayıt <button onclick=d.showModal()>Arşivle</button></p>".repeat(3)),
                "/satir" => format!("{send}<table><tbody>{}</tbody></table><button onclick=\"log('seçili '+document.querySelectorAll(':checked').length)\">Uygula</button>", (1..=4).map(|n| format!("<tr><td>İş {n} {}</td><td><button onclick=\"log('iş {n}')\">İşle</button></td><td><input type=checkbox></td></tr>", if n % 2 == 0 { "bekliyor" } else { "bitti" })).collect::<String>()),
                p if p.starts_with("/sayac/") => format!("<h1>Ürün</h1><p id=fiyat>{} TL</p><p>{}</p><button {}>Sepete ekle</button>", if hit == 1 { "1.250,00" } else { "990,50" }, if hit < 3 { "Bekleyin" } else { "Tamamlandı" }, if hit == 1 { "disabled" } else { "" }),
                "/sohbet" => format!("<textarea id=kutu></textarea><div id=c></div><button id=x hidden>Durdur</button><script>const go=t=>{{x.hidden=false;const p=document.createElement('p');p.className='cevap';p.textContent='yazıyor';c.append(p);setTimeout(()=>{{p.textContent='Cevap: '+t;x.hidden=true}},5000)}};kutu.onkeydown=e=>{{if(e.key==='Enter'){{e.preventDefault();go(kutu.value);kutu.value=''}}}};if('{}')go('hazır')</script>", get("basla")),
                "/yeni" => format!("<table><tbody>{}</tbody></table>", (1..=hit + 1).map(row).collect::<String>()),
                "/yeniis" => format!("{send}<table><tbody>{}</tbody></table>", (1..=hit + 1).map(|n| format!("<tr><td>İş {n}</td><td><button onclick=\"log('iş {n}')\">İşle</button></td></tr>")).collect::<String>()),
                "/sec" => format!("<label>Yıl <select id=yil onchange=\"location='/sec?y='+this.value\"><option value=''>Seç</option><option value=1>2025 yılı</option><option value=2>2026 yılı</option></select></label><table><tbody>{}</tbody></table>", if get("y") == "2" { row(1) + &row(2) } else { String::new() }),
                "/suz" => format!("{send}<input id=i type=date><input id=s><button onclick=\"log((new Date(s.value.split('.').reverse().join('-'))-new Date(i.value))/864e5+' gün');document.querySelector('tbody').innerHTML='{}'\">Listele</button><table><tbody></tbody></table>", row(1).replace('<', "&lt;").replace('>', "&gt;")),
                "/sekme" => "<a href=/urun/1 target=_blank>Bağlantı</a><button onclick=\"setTimeout(()=>window.open('/urun/2'),300)\">Betik</button><form action=/urun/3 target=_blank><button>Form</button></form><img src=/r.png width=20 height=20>".into(),
                "/yukle" => format!("{send}<input type=file><div><button onclick=f.click()>Dosya seç</button><input type=file id=f hidden onchange=\"n.textContent=this.files[0].name\"></div><p id=n></p><button onclick=\"f.files[0].text().then(t=>log([f.files[0].name,f.files[0].type,t.length,new Set(t).size].join(',')))\">Gönder</button>"),
                "/kutu" => "<button onclick=\"s.textContent=confirm('Emin misiniz?')?'Silindi':'Vazgeçildi'\">Sil</button><button onclick=\"s.textContent=prompt('Ad?','Ali')\">Ad</button><button onclick=\"alert('Tamam');s.textContent='Uyarıldı'\">Uyar</button><p id=s>-</p>".into(),
                "/menu" => "<a href=/raporlar>Raporlar</a>".into(),
                "/raporlar" => "<a href=/aylik>Aylık</a>".into(),
                "/aylik" | "/is" => format!("{send}<button onclick=\"log('basıldı');setTimeout(()=>s.textContent='Tamamlandı',500)\">İndir</button><p id=s></p>"),
                _ => String::new(),
            };
            let html = format!("<!doctype html><meta charset=utf-8><title>Deneme</title><style>.disabled{{opacity:.4}}</style>{body}");
            let _ = r.respond(Response::from_string(html).with_header(Header::from_bytes("Content-Type", "text/html; charset=utf-8").unwrap()));
        }
    });
    (base, log)
}

/// Beklenen: kaydedilenler, siteye giden işlemler, bildirimler, sorulan onay sayısı.
struct Case { id: &'static str, values: Value, runs: usize, out: Value, log: &'static [&'static str], said: &'static [&'static str], asked: usize }

fn cases() -> Vec<Case> {
    let mut all = vec![];
    let mut add = |id, values, runs, out, log, said, asked| all.push(Case { id, values, runs, out, log, said, asked });
    let list = |url: &str, more: Value| { let mut v = json!({"url": format!("@{url}"), "liste": "tbody tr"}); v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone()); v };
    let rows = |n: u32| json!((1..=n).map(|n| format!("Ürün {n}")).collect::<Vec<_>>());
    let tl = |n: u32| json!((1..=n).map(|n| format!("{n}0 TL")).collect::<Vec<_>>());
    let (none, td, td2) = (json!({}), ":scope > td:nth-of-type(1)", ":scope > td:nth-of-type(2)");
    let btn = ":scope > td:nth-of-type(2) > button";

    add("topla-liste", list("/liste", json!({"a": td, "b": td2})), 1, json!({"sütun 1": rows(2), "sütun 2": tl(2)}), &[], &[], 0);
    add("topla-sayfali", list("/liste", json!({"a": td, "b": td2})), 1, json!({"sütun 1": rows(6), "sütun 2": tl(6)}), &[], &[], 0);
    let open = json!({"a": td, "ac": "a", "d1": "h1", "d2": "#fiyat"});
    let open = |url| { let mut v = list(url, open.clone()); v.as_object_mut().unwrap().remove("a"); v };
    add("topla-ayrinti", open("/liste"), 1, json!({"bilgi 1": rows(2), "bilgi 2": tl(2)}), &[], &[], 0);
    add("topla-ayrinti-sayfali", open("/liste"), 1, json!({"bilgi 1": rows(6), "bilgi 2": tl(6)}), &[], &[], 0);
    add("topla-kaydir", list("/kaydir", json!({"a": td, "kez": "6"})), 1, json!({"sütun 1": rows(6)}), &[], &[], 0);
    add("topla-daha", list("/daha", json!({"a": td})), 1, json!({"sütun 1": rows(5)}), &[], &[], 0);
    add("topla-adresler", json!({"url": "@/urun/1", "adresler": "@/urun/1\n@/urun/2", "d1": "h1", "d2": "#fiyat"}), 1, json!({"bilgi 1": rows(2), "bilgi 2": tl(2)}), &[], &[], 0);
    add("topla-numarali", list("/liste", json!({"kalip": "@/liste?p={{sira}}", "a": td})), 1, json!({"sütun 1": rows(6)}), &[], &[], 0);
    add("topla-arama", list("/ara", json!({"kelimeler": "çam\nmeşe", "a": td})), 1, json!({"sütun 1": ["çam 1", "çam 2", "meşe 1", "meşe 2"]}), &[], &[], 0);
    add("topla-gunluk", json!({"url": "@/urun/3", "d1": "#fiyat"}), 1, json!({"bilgi 1": ["30 TL"]}), &[], &[], 0);

    add("form-dosya", json!({"url": "@/yukle", "dosya": "*.txt"}), 1, none.clone(), &["rapor ş.txt,text/plain,700000,1"], &[], 1);
    add("form-tek", json!({"url": "@/form", "f1": "Ad", "v1": "Ayşe", "f2": "E-posta", "v2": "a@b"}), 1, none.clone(), &["Ayşe,a@b"], &[], 1);
    let form = json!({"url": "@/form", "satirlar": "Ayşe;a@b\nIşık;i@b", "f1": "Ad", "f2": "E-posta"});
    add("form-liste", form.clone(), 1, none.clone(), &["Ayşe,a@b", "Işık,i@b"], &[], 1);
    add("form-onayli", form, 1, none.clone(), &["Ayşe,a@b", "Işık,i@b"], &[], 2);
    add("form-guncelle", json!({"url": "@/ara", "satirlar": "k1;açık\nk2;kapalı", "ilk": "#ilk", "alan": "Durum"}), 1, none.clone(), &["k1=açık", "k2=kapalı"], &[], 1);
    add("form-varmi", json!({"url": "@/ara", "satirlar": "var\nyok"}), 1, none.clone(), &[], &["Bulunamadı: yok"], 0);

    add("toplu-kaybolan", json!({"url": "@/arsiv", "evet": "Evet"}), 1, none.clone(), &["arşiv"; 3], &[], 1);
    add("toplu-her", list("/satir", json!({"dugme": btn})), 1, none.clone(), &["iş 1", "iş 2", "iş 3", "iş 4"], &[], 1);
    add("toplu-kosullu", list("/satir", json!({"dugme": btn, "kosul": "bekliyor"})), 1, none.clone(), &["iş 2", "iş 4"], &[], 1);
    add("toplu-sayfali", list("/satir", json!({"dugme": btn})), 1, none.clone(), &["iş 1", "iş 2", "iş 3", "iş 4"], &[], 1);
    add("toplu-sec", list("/satir", json!({"kutu": ":scope > td:nth-of-type(3) > input", "kosul": "bekliyor"})), 1, none.clone(), &["seçili 2"], &[], 1);
    add("toplu-adresler", json!({"url": "@/urun/1", "adresler": "@/urun/1\n@/form\n@/urun/2", "dugme": "Beğen"}), 1, none.clone(), &["beğen 1", "beğen 2"], &[], 1);

    let price = json!({"url": "@/sayac/a", "deger": "#fiyat", "sinir": "1.000"});
    let change = json!({"url": "@/sayac/a", "deger": "#fiyat"});
    add("izle-cikinca", json!({"url": "@/sayac/a", "yazi": "990,50"}), 2, none.clone(), &[], &["Göründü: 990,50"], 0);
    add("izle-kaybolunca", json!({"url": "@/sayac/a", "yazi": "1.250", "var": "h1"}), 2, none.clone(), &[], &["Artık görünmüyor: 1.250"], 0);
    add("izle-dugme", json!({"url": "@/sayac/a"}), 2, none.clone(), &[], &["Düğme açıldı: Sepete ekle"], 0);
    add("izle-degisince", change.clone(), 3, json!({"değer": ["990,50 TL"]}), &[], &["Değişti: 990,50 TL"], 0);
    add("izle-altina", price.clone(), 2, json!({"fiyat": ["990,50 TL"]}), &[], &["1.000 altına indi: 990,50 TL"], 0);
    add("izle-ustune", price, 2, json!({"sayı": ["990,50 TL"]}), &[], &["1.000 üstüne çıktı: 1.250,00 TL"], 0);
    add("izle-urunler", json!({"url": "@/form", "adresler": "Çay;@/sayac/a\nSabit;@/urun/2", "deger": "#fiyat"}), 2, json!({"başlık": ["Ürün", "Ürün 2"], "fiyat": ["990,50 TL", "20 TL"]}), &[], &["Çay fiyatı değişti: 990,50 TL"], 0);
    add("izle-yeni", json!({"url": "@/sayac/a", "ilk": "#fiyat"}), 2, json!({"ilk": ["990,50 TL"]}), &[], &["Yeni kayıt: 990,50 TL"], 0);
    add("izle-site", json!({"url": "@/form", "adresler": "@/urun/1;Ürün 1\n@/bozuk;Hoş geldiniz"}), 1, none.clone(), &[], &["Sorun var: @/bozuk"], 0);
    add("izle-bekle", json!({"url": "@/sayac/a", "sn": "1"}), 1, none.clone(), &[], &["Göründü: Tamamlandı"], 0);

    add("limit-mesaj", json!({"url": "@/sohbet", "kutu": "#kutu", "mesaj": "Merhaba"}), 1, none.clone(), &[], &[], 0);
    add("limit-dugme", json!({"url": "@/is", "dugme": "İndir", "tamam": "Tamamlandı"}), 1, none.clone(), &["basıldı"], &[], 0);
    add("limit-durum", json!({"url": "@/kayit?k=ben", "durum": "Molada"}), 1, none.clone(), &["ben=Molada"], &[], 0);
    add("limit-sira", json!({"url": "@/sohbet", "kutu": "#kutu", "sorular": "bir\niki", "cevap": ".cevap:last-child"}), 1, json!({"cevap": ["Cevap: bir", "Cevap: iki"]}), &[], &[], 0);
    add("limit-bitince", json!({"url": "@/sohbet?basla=1"}), 1, none.clone(), &[], &["Cevap bitti."], 0);

    add("gunluk-tikla", json!({"url": "@/is", "dugme": "İndir"}), 1, none.clone(), &["basıldı"], &[], 0);
    add("gunluk-indir", json!({"url": "@/menu", "menu": "Raporlar", "rapor": "Aylık"}), 1, none.clone(), &["basıldı"], &[], 0);
    add("gunluk-ozet", json!({"url": "@/urun/4", "d1": "h1", "d2": "#fiyat"}), 1, json!({"bilgi 1": ["Ürün 4"], "bilgi 2": ["40 TL"]}), &[], &["Ürün 4 · 40 TL"], 0);
    add("gunluk-mesaj", json!({"url": "@/ara", "kisiler": "Ali;Selam\nEce;Merhaba", "ilk": "#ilk"}), 1, none.clone(), &["Ali:Selam", "Ece:Merhaba"], &[], 2);
    add("gunluk-zincir", json!({"url": "@/is", "dugme": "İndir"}), 1, none, &["basıldı"], &[], 0);
    add("topla-baglanti", list("/liste", json!({"a": "a"})), 1, json!({"yazı": ["Aç", "Aç"], "adres": ["@/urun/1", "@/urun/2"]}), &[], &[], 0);
    add("topla-iki-asama", list("/liste", json!({"a": "a", "d1": "h1", "d2": "#fiyat"})), 1, json!({"adres": ["@/urun/1", "@/urun/2"], "bilgi 1": rows(2), "bilgi 2": tl(2)}), &[], &[], 0);
    add("topla-yeniler", list("/yeni", json!({"a": td, "b": td2})), 2, json!({"kayıt": ["Ürün 3"], "bilgi": ["30 TL"]}), &[], &[], 0);
    add("topla-toplam", list("/liste", json!({"a": td2})), 1, json!({"sayı": tl(2)}), &[], &["Toplam: 30"], 0);
    add("form-menu", list("/sec", json!({"menu": "#yil", "secenek": "2026 yılı", "a": td})), 1, json!({"sütun 1": rows(2)}), &[], &[], 0);
    add("form-tarih", list("/suz", json!({"ilk": "#i", "son": "#s", "gun": "7", "dugme": "Listele", "a": td})), 1, json!({"sütun 1": rows(1)}), &["7 gün"], &[], 0);
    add("toplu-yeniler", list("/yeniis", json!({"a": td, "dugme": btn})), 2, json!({}), &["iş 1", "iş 2", "iş 3"], &[], 2);
    add("izle-liste", list("/yeni", json!({"a": td})), 3, json!({}), &[], &["2 yeni kayıt var.", "1 yeni kayıt var.", "1 yeni kayıt var."], 0);
    add("izle-mesai", json!({"url": "@/urun/1", "yazi": "10 TL"}), 1, json!({}), &[], &["Göründü: 10 TL"], 0);
    add("limit-yenilenince", json!({"url": "@/sohbet", "kutu": "#kutu", "mesaj": "Devam"}), 1, json!({}), &[], &[], 0);
    add("izle-fark", json!({"url": "@/sayac/a", "deger": "#fiyat"}), 3, json!({"değer": ["990,50 TL"]}), &[], &["1.250,00 TL → 990,50 TL"], 0);
    add("izle-durum", list("/satir", json!({"a": td, "durum": td, "yazi": "BEKLİYOR"})), 2, json!({}), &[], &["İş 2 bekliyor: İş 2 bekliyor", "İş 4 bekliyor: İş 4 bekliyor"], 0);
    add("topla-parca", json!({"url": "@/urun/7", "d1": "h1", "sonra": "Ürün"}), 1, json!({"parça": ["7"]}), &[], &[], 0);
    add("gunluk-dosya", list("/liste", json!({"a": td, "b": td2})), 1, json!({"sütun 1": rows(2), "sütun 2": tl(2)}), &[], &[], 0);
    for id in ["dene-iki-asama", "dene-sayfali", "dene-ayrinti", "dene-sonsuz", "dene-gec", "dene-arama", "dene-form", "dene-alarm"] {
        add(id, json!({}), 1, Value::Null, &[], &[], 0);
    }
    all
}

fn real(id: &str, o: &Outcome, said: &[String]) -> bool {
    let n = |c: &str| o.out.get(c).and_then(Value::as_array).map_or(0, |a| a.iter().filter(|x| *x != "").count());
    match id {
        "dene-sayfali" => (n("kitap"), n("fiyat")) == (60, 60),
        "dene-iki-asama" => (n("adres"), n("kitap"), n("fiyat")) == (5, 5, 5) && said.len() == 1,
        "dene-ayrinti" => (n("kitap"), n("stok")) == (11, 11),
        "dene-sonsuz" => n("yazar") > 10,
        "dene-gec" => n("yazar") == 10,
        "dene-arama" => o.out["takım"] == json!(["Boston Bruins", "Chicago Blackhawks", "Detroit Red Wings"]) && n("galibiyet") == 3,
        "dene-form" => said == ["Giriş oldu, form çalışıyor."],
        "dene-alarm" => said.len() == 1 && said[0].contains("51.77"),
        _ => false,
    }
}

fn check(c: &Case) -> Result<(), String> {
    let (base, log) = site();
    let values: Value = serde_json::from_str(&c.values.to_string().replace('@', "\u{1}").replace("\u{1}/", &format!("{base}/")).replace('\u{1}', "@")).unwrap();
    let f = sets::fill(c.id, &values, false).map_err(|e| e.join("; "))?;
    let f = limit_akis::flow::Flow { keep_tab: false, ..f };
    let (user, mut memory, mut o, mut seen) = (User::default(), Value::Null, Outcome::default(), HashSet::new());
    for _ in 0..c.runs {
        o = run_flow(&Bridge { profile: String::new() }, &user, &f, Past { memory: memory.take(), seen: seen.clone(), ..Past::default() }, false);
        if !o.ok { return Err(format!("{}. adımda {} {}", o.step, o.code, o.seen)); }
        memory = o.memory.clone().into();
        seen.extend(o.done.clone());
    }
    let mut said = user.said.into_inner().unwrap();
    // Bildirimdeki saat değişir.
    if c.id == "izle-mesai" { said.iter_mut().for_each(|s| s.replace_range(10..18, "")); }
    if c.out.is_null() {
        return if real(c.id, &o, &said) { Ok(()) } else { Err(format!("{:?} {said:?}", o.out)) };
    }
    let got = (Value::from(o.out), log.lock().unwrap().clone(), said, user.asked.into_inner(), o.capped);
    let want = (serde_json::from_str(&c.out.to_string().replace("@/", &format!("{base}/"))).unwrap(), c.log.iter().map(|s| s.to_string()).collect::<Vec<_>>(), c.said.iter().map(|s| s.replace("@/", &format!("{base}/"))).collect::<Vec<_>>(), c.asked, false);
    if got == want { Ok(()) } else { Err(format!("\n  gelen    {got:?}\n  beklenen {want:?}")) }
}

#[test]
#[ignore = "tests/chromium.sh ile ya da bağlı bir Chrome ile; internet ister"]
fn every_set_works_in_chrome() {
    let all = cases();
    for s in sets::catalog().as_array().unwrap().iter().flat_map(|s| s["items"].as_array().unwrap()) {
        assert!(all.iter().any(|c| s["id"] == c.id), "denenmeyen hazır akış: {}", s["id"]);
    }
    let only = std::env::var("ONLY").unwrap_or_default();
    let all: Vec<_> = all.into_iter().filter(|c| c.id.starts_with(&only)).collect();
    let (next, bad) = (AtomicUsize::new(0), Mutex::new(vec![]));
    scope(|s| for _ in 0..4 {
        s.spawn(|| while let Some(c) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
            let t = Instant::now();
            let r = check(c);
            println!("{} {} {:.1} sn", if r.is_ok() { "✓" } else { "✗" }, c.id, t.elapsed().as_secs_f32());
            if let Err(e) = r { bad.lock().unwrap().push(format!("{}: {e}", c.id)); }
        });
    });
    let bad = bad.into_inner().unwrap();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Geç gelen sayfada eski sayfadan okunmaz, geri dönüş beklenir. Bağlantılar iki satırdır: ortaları boşluğa denk gelir.
#[test]
#[ignore = "tests/chromium.sh ile ya da bağlı bir Chrome ile"]
fn slow_pages_are_never_read_too_early() {
    let (base, _) = site();
    let f = serde_json::from_value(json!({"id": "y", "name": "y", "url": format!("{base}/yavas"), "steps": [{"type": "forEach", "selector": "li", "steps": [
        {"type": "click", "selector": "a", "item": true}, {"type": "save", "selector": "h1", "name": "b"}, {"type": "back"}]}, {"type": "reload"}, {"type": "save", "selector": "h1", "name": "son"}]})).unwrap();
    let o = run_flow(&Bridge { profile: String::new() }, &User::default(), &f, Value::Null, false);
    assert_eq!((o.ok, Value::from(o.out)), (true, json!({"b": ["Sayfa 1", "Sayfa 2"], "son": ["Liste"]})), "{} {}", o.step, o.code);
}

/// Yeni sekmede açılacak bağlantı, betik ve form aynı sekmede açılır, geri dönülür; resim ve alan değeri okunur.
#[test]
#[ignore = "tests/chromium.sh ile ya da bağlı bir Chrome ile"]
fn new_tabs_open_in_place() {
    let (base, _) = site();
    let open = |t: &str| json!([{"type": "click", "text": t, "here": true}, {"type": "save", "selector": "h1", "name": "b"}, {"type": "back"}]);
    let mut steps: Vec<Value> = ["Bağlantı", "Betik", "Form"].iter().flat_map(|t| open(t).as_array().unwrap().clone()).collect();
    steps.push(json!({"type": "save", "selector": "img", "attr": "src", "name": "resim"}));
    steps.push(json!({"type": "goto", "url": format!("{base}/kayit?k=a")}));
    steps.push(json!({"type": "save", "selector": "#d", "attr": "value", "name": "alan"}));
    let f = serde_json::from_value(json!({"id": "s", "name": "s", "url": format!("{base}/sekme"), "steps": steps})).unwrap();
    let o = run_flow(&Bridge { profile: String::new() }, &User::default(), &f, Value::Null, false);
    assert_eq!((o.ok, Value::from(o.out)), (true, json!({"b": ["Ürün 1", "Ürün 2", "Ürün 3"], "resim": [format!("{base}/r.png")], "alan": ["eski"]})), "{} {}", o.step, o.code);
}

/// Sayfa ilk kaydırma olayını kaçırsa da liste uzar: en alttayken yeniden inmek yeni bir olay üretmeli.
#[test]
#[ignore = "tests/chromium.sh ile ya da bağlı bir Chrome ile"]
fn a_missed_scroll_does_not_stall_the_list() {
    let (base, _) = site();
    let f = serde_json::from_value(json!({"id": "t", "name": "t", "url": format!("{base}/takilan"), "steps": [{"type": "repeat", "times": 4, "steps": [{"type": "scroll", "to": "bottom"}, {"type": "sleep", "seconds": 0.3}]},
        {"type": "forEach", "selector": "tr", "steps": [{"type": "save", "selector": "td", "item": true, "name": "a"}]}]})).unwrap();
    let o = run_flow(&Bridge { profile: String::new() }, &User::default(), &f, Value::Null, false);
    // Geciken gerçek olay, bizim bildirdiğimizin ardından gelirse bir satır fazla olabilir.
    assert!(o.ok && o.out["a"].as_array().is_some_and(|a| a.len() >= 4), "{} {} {}", o.step, o.code, o.out["a"]);
}

/// "Emin misiniz?" kutusu sayfayı dondurmaz; cevabı adımdan gelir, yoksa iş yapılmadan durulur.
#[test]
#[ignore = "tests/chromium.sh ile ya da bağlı bir Chrome ile"]
fn dialogs_are_answered_by_the_step() {
    let (base, _) = site();
    let run = |steps: Value| run_flow(&Bridge { profile: String::new() }, &User::default(), &serde_json::from_value(json!({"id": "k", "name": "k", "url": format!("{base}/kutu"), "steps": steps})).unwrap(), Value::Null, false);
    let save = json!({"type": "save", "selector": "#s", "name": "a"});
    let press = |t: &str, d: &str| json!({"type": "click", "text": t, "dialog": d});
    let o = run(json!([press("Sil", "ok"), save, press("Sil", "cancel"), save, press("Ad", "ok"), save, press("Uyar", ""), save]));
    assert_eq!((o.ok, &o.out["a"]), (true, &json!(["Silindi", "Vazgeçildi", "Ali", "Uyarıldı"])), "{} {}", o.step, o.code);
    let o = run(json!([press("Sil", "")]));
    assert_eq!((o.ok, o.code), (false, "dialog"));
}
