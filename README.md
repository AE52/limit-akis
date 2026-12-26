# Limit Akış

Claude Code kullanım limitin dolunca, kendi Chrome'unda önceden tanımladığın adımları çalıştırır. Adımları bir URL ve ekran görüntüsü üzerinde işaretleyerek tanımlarsın. Çalışırken yapay zekâ kullanılmaz; veriler yalnız senin Mac'inde kalır.

![Çalışan akış](docs/calisirken.png)

## Gerekenler

- macOS, Chrome ve Rust 1.89+
- Yüklü ve açık **Rustca Chrome Köprüsü** eklentisi. Program Chrome'u onun yerel soketi (`~/.rustca/chrome-bridge.sock`) üzerinden kullanır; eklenti bu depoda değildir.

## Kurulum

```sh
cargo run --release -- kur
~/.limit-akis/bin/limit-akis panel
```

`kur`, programı `~/.limit-akis/bin` içine kopyalar ve Claude Code ayarlarına bir `StopFailure` (`rate_limit`) hook'u ekler: `~/.claude`, `CLAUDE_CONFIG_DIR` ve Orca hesap profilleri. Değişen her ayarın yanında `.limit-akis-yedek` yedeği durur. `kaldir` hook'ları siler.

| Komut | |
| :- | :- |
| `limit-akis panel` | Paneli açar |
| `limit-akis dur` | Çalışan akışı durdurur |
| `limit-akis kur` / `kaldir` | Hook'u ekler / kaldırır |

## Akış tanımlama

![Kayıt](docs/kayit.png)

1. Yeni akış oluştur, Chrome profilini ve adresi seç, **Aç ve ekran görüntüsü al**'a bas.
2. Görüntüde bir yere tıkla, ne yapılacağını seç. Adım Chrome'da da uygulanır ve yeni görüntü gelir. Gönderme ya da ödeme gibi bir adımı eklerken "Eklerken Chrome'da da uygula"yı kapat.
3. **Buraya ekle** ile yeni adımların hangi döngünün içine gireceğini seç.
4. **Şimdi dene** ile çalıştır, sonra **Limit bitince çalışsın**'ı işaretle.

### Döngüler

Hepsi iç içe kullanılabilir.

| Döngü | Ne zaman |
| :- | :- |
| Belirli sayıda tekrarla | "3 sayfa gez" |
| Sayfadaki her öğe için | Tablodaki her satır, listedeki her ürün. Ayrıntıya girip geri dönülebilir; kaydırdıkça uzayan listelerde de sürer |
| Listedeki her satır için | Verdiğin değerlerin her biri; `;` ile sütunlara ayrılır |
| Koşul sürdükçe | "Sonraki düğmesi varken", "Yükleniyor yazısı görünürken" |
| Başarana kadar yeniden dene | Bazen geç gelen ya da hata veren adımlar |

Yanında **koşul** (… ise / değilse), **döngüden çık** ve **sonraki tura geç** adımları vardır. "Hatalı turu atla" açıksa bir turdaki hata akışı durdurmaz.

İşlendikçe listeden kaybolan öğelerde (ör. "arşivle") "her öğe için" yerine "bu öğe varken döngü" kullan.

Metinlerde ve adreslerde: `{{oge}}` listedeki satır, `{{oge.2}}` ikinci sütunu, `{{sira}}` tur numarası, `{{ad}}` "Metnini kaydet" ile kaydedilmiş değer.

![Sonuçlar](docs/sonuc.png)

Hata yeri `1[2].3` gibi yazılır: 1. adımdaki döngünün 2. turunda 3. adım.

## Gizlilik ve güvenlik

- Akışlar ve kaydedilen metinler `~/.limit-akis/data` içindedir (yalnız senin kullanıcın okuyabilir, **şifreli değildir**). Akışa şifre yazma; siteye Chrome'da önceden giriş yap.
- Ekran görüntüleri diske yazılmaz. Çalışma kaydında yalnız adım yolu ve hata kodu bulunur.
- Panel yalnız `127.0.0.1`'i dinler ve her açılışta yeni bir anahtar ister.
- Limit tetiği varsayılan olarak önce sorar ve aynı akışı en fazla saatte bir çalıştırır.

## Sınırlar

- Mac ve Chrome açık, eklenti etkin olmalı. CAPTCHA ve 2FA geçilmez.
- iframe ve shadow DOM içindeki öğeler koordinatla tıklanır; pencere boyutu değişirse kayabilir.
- Yeni sekmede açılan sayfalara geçilmez; "Adrese git" kullan.
- Aynı anda tek akış çalışır.

## Geliştirme

```sh
cargo test                                             # döngüler, sahte tarayıcıyla
SHOTS=docs cargo test --test chrome -- --ignored       # gerçek Chrome'da, sahte siteyle
```
