# Limit Akış

Kendi Chrome'unda önceden tanımladığın adımları ve döngüleri çalıştırır: Claude Code limitin dolunca, belirli saatte, belirli aralıkla ya da başka bir program haber verince. Adımları ekran görüntüsü üzerinde işaretleyerek tanımlarsın ya da istediğin yapay zekâya yazdırırsın. Çalışırken yapay zekâ kullanılmaz; veriler yalnız senin Mac'inde kalır.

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
| `limit-akis prompt` | Yapay zekâya verilecek promptu yazar (`\| pbcopy` ile kopyala) |
| `limit-akis mcp` | Yerel yapay zekâ araçları için MCP sunucusu (stdio) |
| `limit-akis olay AD` | Olay adı `AD` olan akışları başlatır |
| `limit-akis dur` | Çalışan akışı durdurur |
| `limit-akis kur` / `kaldir` | Hook'u ekler / kaldırır |

## Akış tanımlama

![Kayıt](docs/kayit.png)

1. Yeni akış oluştur, Chrome profilini ve adresi seç, **Aç ve ekran görüntüsü al**'a bas.
2. Görüntüde bir yere tıkla, ne yapılacağını seç. Adım Chrome'da da uygulanır ve yeni görüntü gelir. Gönderme ya da ödeme gibi bir adımı eklerken "Eklerken Chrome'da da uygula"yı kapat.
3. **Buraya ekle** ile yeni adımların hangi döngünün içine gireceğini seç.
4. **Şimdi dene** ile çalıştır, sonra **Ne zaman?** satırından tetikleyiciyi seç.

### Ne zaman çalışır

| Tetikleyici | |
| :- | :- |
| Claude Code limiti dolunca | `StopFailure` hook'u ile |
| Her N dakikada bir / her gün saatinde | Böyle bir akış varken dakikada bir bakan LaunchAgent (`dev.limit-akis.saat`) kurulur, kalmayınca silinir. Mac o saatte uykudaysa uyanınca çalışır |
| Olay adı | Herhangi bir betik, Kısayol ya da araç `~/.limit-akis/bin/limit-akis olay AD` der |

### Yapay zekâya yazdırma

![Yapay zekâ](docs/yapay-zeka.png)

Paneldeki **Yapay zekâya yazdır** bölümünde işi anlat, promptu kopyala, ChatGPT, Gemini, Claude gibi bir sohbete yapıştır ve gelen cevabı panele geri koy. Promptun tamamı: [PROMPT.md](PROMPT.md).

- Hatalı JSON eklenmez; hataların yeri listelenir ve **Hataları kopyala** ile sohbete geri verilir.
- "Seçili akışı da ekle" yazdığın değerleri ve listeleri `[[gizli:1]]` diye gizler, cevap gelince yerine koyar. Adresler ve aranan metinler gizlenmez.
- "Açık sayfanın yapısını da ekle" (kayıt sırasında) seçicileri, düğme adlarını ve listelerin ilk öğesini ekler. Rakamlar ve e-postalar silinir ama sayfadaki adlar kalabilir; göndermeden önce bak.
- İçe aktarılan akış, tetikleyicisi olsa bile önce sana sorar.

### MCP

`kur`, sunucuyu Claude Code'a kendisi ekler. Başka bir yerel araçta (Claude Desktop, Cursor…):

```json
{"mcpServers": {"limit-akis": {"command": "/Users/ADIN/.limit-akis/bin/limit-akis", "args": ["mcp"]}}}
```

Sunucu yalnız bu Mac'teki programlarla çalışır; tarayıcıdaki sohbetler bağlanamaz, onlar için promptu ve **Kurguyu ve raporu yapay zekâ için kopyala** düğmesini kullan.

Araçlar: `format_guide`, `list_flows`, `get_flow`, `save_flow`, `run_flow`, `run_report`, `stop`. Akış silme yalnız paneldedir.

| Yapay zekâ görür | Görmez |
| :- | :- |
| Akışın amacı, bütün adımları, seçiciler, adresler, aranan yazılar | Yazdığın değerler ve listeler (`[[gizli:1]]`) |
| Hatanın yolu, nedeni, kaç öğenin eşleştiği | Siteden kaydedilen metinler (yalnız sütun adı ve satır sayısı) |
| Hata anındaki sayfanın iskeleti: etiketler, seçiciler, site adı | O sayfadaki hiçbir yazı, ekran görüntüsü |
| Döngülerin tur sayıları, adım süreleri, bulgular | Chrome profilin |

Kurgu uyarıları çalıştırmadan verilir: eksik "geri dön", koşulu hiç değişmeyen döngü, son sayfayı yeniden işleyen sayfalama, onaysız ya da iki kez yapılabilecek gönderme, kayan sütunlar, kırılgan seçiciler. Yapay zekânın değiştirdiği akış, sen panelde kapatana kadar her çalışmadan önce Mac'te sana sorar.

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
- Ekran görüntüleri diske yazılmaz. Çalışma kaydında adım yolları, hata kodları, sayılar ve hata anındaki sayfanın metinsiz iskeleti bulunur.
- Panel yalnız `127.0.0.1`'i dinler ve her açılışta yeni bir anahtar ister.
- Otomatik tetikler varsayılan olarak önce sorar. Limit ve olay aynı akışı en fazla saatte bir çalıştırır (değiştirilebilir).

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
