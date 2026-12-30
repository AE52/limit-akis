# Limit Akış

**Türkçe** | [English](README.en.md)

Kendi Chrome'unda önceden tanımladığın adımları ve döngüleri çalıştırır: Claude Code limitin dolunca, belirli saatte, belirli aralıkla ya da başka bir program haber verince. Adımları ekran görüntüsü üzerinde işaretleyerek tanımlarsın ya da istediğin yapay zekâya yazdırırsın. Çalışırken yapay zekâ kullanılmaz; akışların ve kaydettiklerin yalnız senin bilgisayarında kalır.

Chrome eklentisi programın içinden çıkar; bir kez yüklemen yeterlidir ([nasıl](#chromea-bağla)). Eklenti yalnız kendi açtığı sekmelere dokunur ve hiçbir sunucuya bağlanmaz.

[Site](https://ae52.github.io/limit-akis/) · [İndir](https://github.com/AE52/limit-akis/releases/latest) · [Değişiklikler](CHANGELOG.md)

![Çalışan akış](docs/calisirken.png)

## Gerekenler

- Google Chrome 120+
- Limit tetikleyicileri için Claude Code. Saat ve olayla çalışan akışlar onsuz da çalışır.
- Aşağıdaki tablodaki sistemlerden biri

## İndir

Hazır dosyalar: **[son sürüm](https://github.com/AE52/limit-akis/releases/latest)**. Arşivin içinde tek bir program vardır. Arşivi aç, o klasörde terminalden `kur` komutunu çalıştır; komut programı kalıcı yerine kopyalar ve paneli açacak komutu yazar.

| | macOS | Linux | Windows |
| :- | :- | :- | :- |
| İşlemci | arm64 (Apple Silicon), x86_64 (Intel) | x86_64, arm64 | x86_64 |
| Durum | Geliştirildiği ve denendiği sistem | Bütün hazır setler otomatik testte gerçek tarayıcıyla çalışır; günlük kullanımda henüz denenmedi | Linux ile aynı |
| Kurulum | `./limit-akis kur` | `./limit-akis kur` | `.\limit-akis.exe kur` |
| Paneli açma | `~/.limit-akis/bin/limit-akis panel` | `kur` komutunun yazdığı yol | `kur` komutunun yazdığı yol |
| Saatli akışları başlatan | LaunchAgent (`dev.limit-akis.saat`) | systemd kullanıcı zamanlayıcısı, yoksa crontab | Görev Zamanlayıcı |
| Bildirim ve onay | Yerleşik | `notify-send` ve `zenity` ya da `kdialog` gerekir; yoksa onay verilmemiş sayılır | Yerleşik |
| Orca hesap profilleri | Hook onlara da eklenir | Denenmedi | Denenmedi |

Hazır dosyalar Apple tarafından onaylı değildir. macOS "açılamadı" derse arşivi açtığın klasörde `xattr -d com.apple.quarantine ./limit-akis` çalıştır ve yeniden dene. Dosyayı `SHA256SUMS` ile karşılaştırabilirsin.

Kaynaktan derlemek için Rust 1.89+ gerekir:

```sh
cargo run --release -- kur
```

## Chrome'a bağla

`kur` komutundan sonra bir kez:

1. Chrome'da `chrome://extensions` sayfasını aç ve sağ üstten **Geliştirici modu**'nu aç. Açık bırak: kapalıyken Chrome, yenilenen eklentiyi devre dışı bırakır.
2. Panelde **Chrome eklentisi** → **Eklenti klasörünü göster**'e bas. Açılan `limit-akis-eklentisi` klasörünü o sayfanın üzerine sürükle.

Panel bağlantıyı kendiliğinden fark eder. Birden çok Chrome profilin varsa eklentiyi her birine yükle; her akışta hangisinin kullanılacağını seçersin. Yeni sürümde `kur` eklentiyi de yeniler, yeniden yüklemen gerekmez. Eklentiyi simgesinden kapatabilirsin.

Chrome, çalışan sekmede "hata ayıklamaya başladı" çubuğu gösterir; **İptal**'e basarsan o akış durur. Eklentinin e-posta izni yalnız paneldeki profil listesinde hangi hesabın olduğunu göstermek içindir.

![Chrome'a bağla](docs/bagla.png)

Bilgisayarında Rustca Chrome Köprüsü varsa o da kullanılabilir; gerekli değildir.

## Kurulum ne yapar

`kur`, programı `.limit-akis/bin` klasörüne kopyalar ve Claude Code ayarlarına bir `StopFailure` (`rate_limit`) hook'u ekler: `~/.claude`, `CLAUDE_CONFIG_DIR` ve varsa Orca hesap profilleri. Değişen her ayarın yanında `.limit-akis-yedek` yedeği durur. Eklenti dosyalarını yazar ve programı Chrome'a tanıtır (`NativeMessagingHosts`; Windows'ta kullanıcının kayıt defteri). `kaldir` hook'ları ve bu tanıtımı siler; eklentiyi Chrome'dan sen kaldırırsın. Başka bir program hook'u silerse, açık Claude Code oturumu bir dakika içinde kendi ayarına geri ekler (`~/.limit-akis/onarim.log`); `kaldir` sonrasında eklenmez.

| Komut | |
| :- | :- |
| `limit-akis panel` | Paneli açar |
| `limit-akis prompt` | Yapay zekâya verilecek promptu yazar |
| `limit-akis mcp` | Yerel yapay zekâ araçları için MCP sunucusu (stdio) |
| `limit-akis olay AD` | Olay adı `AD` olan akışları başlatır |
| `limit-akis dur` | Çalışan akışı durdurur |
| `limit-akis kur` / `kaldir` | Hook'u ekler / kaldırır |

## Hazır setler

![Hazır setler](docs/setler.png)

Panelde **Hazır setler**'e bas, birini seç, **Sayfayı aç** deyip satırları ve düğmeleri ekran görüntüsünde tıklayarak göster, **Akışlarıma ekle**. 64 akış var:

| Set | Akışlar |
| :- | :- |
| **Hemen dene** (8) | Kitap fiyatları, sayfa sayfa · Kitapların içine gir · Kaydırdıkça uzayan liste · Geç gelen sayfayı bekle · Listeden arama yap · Form doldur, sonucu denetle · Fiyat koşulu · Önce bağlantıları topla, sonra gez |
| **Veri topla** (15) | Tek sayfadaki liste · Sayfa sayfa liste · Her satırın ayrıntısı · Bütün sayfaların ayrıntıları · Kaydırdıkça uzayan liste · "Daha fazla" düğmeli liste · Adres listesini gez · Numaralı sayfalar · Arama sonuçları · Günlük kayıt defteri · Bağlantı adresleri · Önce bağlantılar, sonra ayrıntılar · Yalnız yeni kayıtlar · Sütunun toplamı · Yazının bir parçası |
| **Form ve kayıt** (8) | Tek form · Dosya yükle · Listeden form doldur · Her satırda sorarak form · Kayıtları bul ve değiştir · Kayıt var mı denetle · Menüden seçip listele · Son günleri süz |
| **Toplu işlem** (7) | İşlenince kaybolanlar · Her satırdaki düğme · Yalnız koşula uyanlar · Bütün sayfalardaki düğmeler · Seç ve uygula · Adres listesinde düğme · Yalnız yeni gelenler |
| **İzle ve haber ver** (14) | Yazı çıkınca · Yazı kaybolunca · Düğme açılınca · Değer değişince · Fiyat düşünce · Sayı aşınca · Çok ürünlü fiyat takibi · Yeni kayıt gelince · Site ayakta mı · Bitene kadar bekle · Listeye eklenenler · Mesai saatlerinde izle · Eskisi ve yenisi · Listede duruma göre haber |
| **Yapay zekâ ve limit** (6) | Limit dolunca mesaj yaz · Limit dolunca düğmeye bas · Limit dolunca durum yaz · Soru sırası · Uzun cevap bitince haber ver · Limit yenilenince mesaj yaz |
| **Günlük işler** (6) | Günlük tıklama · Rapor indir · Günün özetini bildir · Kişilere tek tek mesaj · Bitince sonraki akışı başlat · Her gün CSV dosyasına |

"Hemen dene" setindekiler alıştırma için açılmış gerçek sitelerde çalışır ve hiçbir şey sormaz. "İzle" setindekiler yalnız okur; bu yüzden her bakışta onay istemeden çalışır ve yalnız haber varsa bildirim gösterir.

Setler [src/sets.json](src/sets.json) içindedir; `<<ad>>` yerine doldurulan alan gelir.

## Akış tanımlama

![Kayıt](docs/kayit.png)

1. Yeni akış oluştur, Chrome profilini ve adresi seç, **Aç ve ekran görüntüsü al**'a bas.
2. Görüntüde bir yere tıkla, ne yapılacağını seç. Adım Chrome'da da uygulanır ve yeni görüntü gelir. Gönderme ya da ödeme gibi bir adımı eklerken "Eklerken Chrome'da da uygula"yı kapat.
3. **Buraya ekle** ile yeni adımların hangi döngünün içine gireceğini seç.
4. **Şimdi dene** ile çalıştır, sonra **Ne zaman çalışsın?** bölümünden tetikleyiciyi seç.

### Şemayla

Akış **Şema** görünümünde kutular ve bağlantılarla kurulur; **Liste** aynı adımları alt alta gösterir.

1. **+ Tetikleyici** ile ne zaman başlayacağını seç, ör. **Limit dolunca**.
2. Ekran görüntülerini şemaya sürükle ya da yapıştır. Her birinde basılacak yeri işaretle; sırayla uç uca eklenirler.
3. Kutunun sağındaki noktayı başka kutuya sürükleyerek bağla, boşluğa bırakarak yeni adım ekle. Bağlı olmayan kutular çalışmaz.

Akış çalışırken işaretlediğin parçayı sayfanın görüntüsünde arar (yapay zekâ yok) ve gerekirse kaydırır. Yeterince benzemeyen ya da birden çok yerde görünen şeye tıklamaz, durur. Sitenin görünüşü değişirse yeniden işaretlemek gerekir; adıma üstündeki yazıyı da eklersen görüntü tutmadığında onunla dener. Görüntüler `~/.limit-akis/data` içinde kalır.

### Ne zaman çalışır

| Tetikleyici | |
| :- | :- |
| Claude Code limiti dolunca | `StopFailure` hook'u ile |
| Limit yenilenince | Hook, limit mesajındaki yenilenme saatini saklar; akış o saatten bir dakika sonra başlar. Saat okunamazsa bildirim gelir. Gece çalışacaksa "Önce bana sor"u kapat |
| Her N dakikada bir / her gün saatinde | Böyle bir akış varken dakikada bir bakan bir sistem zamanlayıcısı kurulur, kalmayınca silinir. Bilgisayar günlük saatte uykudaysa aynı gün uyanınca çalışır |
| Günler, çalışma saatleri | Saatli akışı yalnız seçtiğin günlerde, aralıklı akışı yalnız `09:00-18:00` gibi bir aralıkta çalıştırır |
| Olay adı | Herhangi bir betik ya da araç `limit-akis olay AD` komutunu çalıştırır |

**Bitince başlat**: akış başarıyla bitince, "Olay adı" kutusunda bu ad olan akışları başlatır. Birbirini başlatan akışlarda her biri zincirde bir kez çalışır.

**Hata olursa başlat**: akış hatayla durunca aynı şekilde başka bir akışı başlatır; sen durdurduysan ya da onay vermediysen başlatmaz.

**Adımları düzenlerken:** her değişiklik **Geri al** ile (⌘Z, Windows ve Linux'ta Ctrl+Z) geri alınır. Güç simgesi adımı silmeden kapatır. Akış durursa durduğu adım listede nedeniyle işaretlenir.

**Dosya yükle** adımı dosyayı yalnız `~/.limit-akis/yuklenecekler` klasöründen alır; paneldeki **Yüklenecek dosyalar** o klasörü açar. `*.pdf` en yeni PDF'i seçer. Yükleme alanını düğmeye basınca oluşturan siteler desteklenmez.

**CSV dosyasına da yaz**: kaydedilenler her çalışmada `~/.limit-akis/tablolar` içindeki dosyaya yazılır; paneldeki **CSV klasörünü aç** ile bulunur.

**Akışları yedekle** bütün akışları tek dosyaya indirir, **Yedekten yükle** geri koyar. Dosyada yazdığın değerler de vardır.

**Kayıtları biriktir**: her çalışmanın sonuçları tarihiyle öncekilerin altına eklenir (en çok 5.000 satır).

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
{"mcpServers": {"limit-akis": {"command": "/EV/KLASÖRÜN/.limit-akis/bin/limit-akis", "args": ["mcp"]}}}
```

Sunucu yalnız bu bilgisayardaki programlarla çalışır; tarayıcıdaki sohbetler bağlanamaz, onlar için promptu ve **Kurguyu ve raporu yapay zekâ için kopyala** düğmesini kullan.

Araçlar: `list_sets`, `use_set`, `format_guide`, `list_flows`, `get_flow`, `save_flow`, `run_flow`, `run_report`, `stop`. Akış silme yalnız paneldedir.

| Yapay zekâ görür | Görmez |
| :- | :- |
| Akışın amacı, bütün adımları, seçiciler, adresler, aranan yazılar | Yazdığın değerler ve listeler (`[[gizli:1]]`) |
| Hatanın yolu, nedeni, kaç öğenin eşleştiği | Siteden kaydedilen metinler (yalnız sütun adı ve satır sayısı) |
| Hata anındaki sayfanın iskeleti: etiketler, seçiciler, site adı | O sayfadaki hiçbir yazı, ekran görüntüsü |
| Döngülerin tur sayıları, adım süreleri, bulgular | Chrome profilin |

Kurgu uyarıları çalıştırmadan verilir: eksik "geri dön", koşulu hiç değişmeyen döngü, son sayfayı yeniden işleyen sayfalama, onaysız ya da iki kez yapılabilecek gönderme, kırılgan seçiciler. Yapay zekânın değiştirdiği akış, sen panelde kapatana kadar her çalışmadan önce bilgisayarında sana sorar.

### Döngüler

Hepsi iç içe kullanılabilir.

| Döngü | Ne zaman |
| :- | :- |
| Belirli sayıda tekrarla | "3 sayfa gez" |
| Sayfadaki her öğe için | Tablodaki her satır, listedeki her ürün. Ayrıntıya girip geri dönülebilir; kaydırdıkça uzayan listelerde de sürer |
| Listedeki her satır için | Verdiğin değerlerin her biri; `;` ile sütunlara ayrılır |
| Kaydedilen her değer için | Önce bağlantıları topla, sonra tek tek gez. Başka bir akışın son kaydettiklerini de gezebilir |
| Koşul sürdükçe | "Sonraki düğmesi varken", "Yükleniyor yazısı görünürken" |
| Başarana kadar yeniden dene | Bazen geç gelen ya da hata veren adımlar |

Yanında **koşul** (… ise / değilse), **döngüden çık** ve **sonraki tura geç** adımları vardır. "Hatalı turu atla" açıksa bir turdaki hata akışı durdurmaz; o turun alınamayan hücreleri boş kalır.

Koşullar: öğe var/yok, metin görünüyor/görünmüyor, yazılı düğme basılabilir/basılamaz, kaydedilen değer geçen çalışmadan farklı, değerin içinde bir yazı geçiyor/geçmiyor, sayı bir sınırın altında/üstünde. **Kayıt yeniyse** koşulu, önceki çalışmalarda işlenmiş kayıtları atlar; işlemi yarıda kalan kayıt sonra yeniden denenir. Baştan başlamak için **Görülen kayıtları unut**. **Bildirim göster** adımı akışı durdurmadan haber verir.

İşlendikçe listeden kaybolan öğelerde (ör. "arşivle") "her öğe için" yerine "bu öğe varken döngü" kullan.

Metinlerde ve adreslerde: `{{oge}}` listedeki satır, `{{oge.2}}` ikinci sütunu, `{{sira}}` tur numarası, `{{ad}}` "Kaydet" ile kaydedilmiş değer, `{{bugun}}`, `{{bugun-7}}`, `{{bugun|yyyy-aa-gg}}` tarih, `{{saat}}` saat, `{{onceki.ad}}` önceki çalışmadaki değer. **Hesapla** adımı bunlarla toplama, çarpma yapar: `{{toplam}} + {{fiyat}}`.

**Kaydet** yazının yanında bağlantı ve resim adresini de alır; "şundan sonrası / öncesi" ile yazının yalnız bir parçasını. **Menüden seç** açılır menülerde, **Yaz** takvim alanlarında da çalışır.

![Sonuçlar](docs/sonuc.png)

Hata yeri `1[2].3` gibi yazılır: 1. adımdaki döngünün 2. turunda 3. adım.

## Gizlilik ve güvenlik

- Akışı silmek, siteden kaydedilenleri ve geçmişini de siler; `tablolar` içindeki CSV dosyası kalır.
- Akışlar ve kaydedilen metinler `~/.limit-akis/data` içindedir (yalnız senin kullanıcın okuyabilir, **şifreli değildir**). Akışa şifre yazma; siteye Chrome'da önceden giriş yap.
- Ekran görüntüleri diske yazılmaz. Çalışma kaydında adım yolları, hata kodları, sayılar ve hata anındaki sayfanın metinsiz iskeleti bulunur.
- Panel yalnız `127.0.0.1`'i dinler ve her açılışta yeni bir anahtar ister.
- Otomatik tetikler varsayılan olarak önce sorar. Limit ve olay aynı akışı en fazla saatte bir çalıştırır (değiştirilebilir).

## Sınırlar

- Bilgisayar ve Chrome açık, eklenti etkin olmalı. CAPTCHA ve 2FA geçilmez.
- iframe ve shadow DOM içindeki öğeler koordinatla tıklanır; pencere boyutu değişirse kayabilir.
- Chrome bir siteyi otomatik çeviriyorsa düğmelerin yazısı da değişir. O sitede çeviriyi kapat ya da yazı yerine seçici kullan.
- Yeni sekmede açılan sayfa için tıklama adımında "Yeni sekme yerine burada aç"ı seç. Ayrı pencereye bağlı giriş ekranları böyle çalışmayabilir.
- Sitenin kendi çizdiği açılır menülerde "Menüden seç" yerine iki tıklama kullan.
- Aynı anda tek akış çalışır.

## Geliştirme

```sh
cargo test                                             # döngüler ve setler, sahte tarayıcıyla
cargo test --test sets -- --ignored --nocapture        # her hazır akış gerçek Chrome'da
SHOTS=docs cargo test --test chrome -- --ignored       # gerçek Chrome'da, sahte siteyle
```
