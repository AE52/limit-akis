# Değişiklikler

Önemli değişiklikler bu dosyada tutulur. Biçim [Keep a Changelog](https://keepachangelog.com/tr-TR/1.1.0/) düzenindedir. Kayıtlı ilk sürüm 0.2.0'dır.

## [0.13.0] - 2026-12-29

*English: build flows as a diagram by connecting boxes, and add your own screenshots as steps: mark where to press and the flow finds that place on the page.*

### Eklendi

- **Şema:** akış artık kutular ve bağlantılarla da kurulur. Tetikleyiciler (limit dolunca, limit yenilenince, saat, aralık, olay) soldadır; kutunun sağındaki noktayı başka kutuya sürükleyerek uç uca eklersin. Döngünün "her tur", koşulun "ise" ve "değilse" çıkışları ayrıdır. **Liste** görünümü duruyor; ikisi aynı akışı gösterir.
- **Kendi ekran görüntülerinden adım:** görüntüleri şemaya sürükle, yapıştır ya da seç; her biri sırayla bir adım olur. İçinde basılacak yeri işaretlersin, akış çalışırken aynı görünen yeri sayfada arar ve gerekirse kaydırır. Emin olmadığı ya da birden çok yerde gördüğü şeye tıklamaz, durur. Yapay zekâ kullanılmaz, görüntüler bilgisayarından çıkmaz.
- **Görünene kadar bekle** adımı.

## [0.12.0] - 2026-12-27

*English: undo and redo for steps, turn a step off without deleting it, see the step where a run stopped, and see when a scheduled flow runs next.*

### Eklendi

- **Geri al / Yinele:** silinen, taşınan ya da değiştirilen adımlar geri alınır (⌘Z, Windows ve Linux'ta Ctrl+Z). Yapay zekânın akışta yaptığı değişiklik de geri alınabilir.
- **Adımı kapat:** adım silinmeden atlanır; döngü kapatılınca içindekiler de atlanır.
- Akış durunca **durduğu adım** listede nedeniyle işaretlenir; "Adımı göster" oraya götürür. Çalışırken o anki adım da işaretlidir.
- Zamanlı akışta **sıradaki çalışma** görünür: "Sıradaki: yarın 09:00".

### Düzeltildi

- Arka arkaya yapılan iki değişiklikten ikincisi, bilgisayar yavaşken panelde eski haline dönebiliyordu.

## [0.11.0] - 2026-12-27

*English: flows can upload files, and the ready-made sets are now fully in English when the panel is in English.*

### Eklendi

- **Dosya yükle** adımı ve hazır akışı. Dosyalar yalnız `~/.limit-akis/yuklenecekler` klasöründen alınır (panelde "Yüklenecek dosyalar"); dışarıdan gelen bir akış başka dosyana ulaşamaz. `*.pdf` en yeni PDF'i seçer. Dosya başına sınır 25 MB.
- Hazır setler İngilizce panelde artık İngilizce: adlar, açıklamalar, alanlar ve arama.

### Düzeltildi

- Bilgisayar çok yoğunken "en alta kaydır", aşağı indikçe yükleyen listede bir adımı kaçırabiliyordu.

## [0.10.0] - 2026-12-27

*English: click steps can answer the site's "Are you sure?" dialog, flows can be moved from Rustca to the built-in extension in one click, and the extension's switch, Cancel and self-update are now tested.*

### Eklendi

- Tıkla adımında "site “Emin misiniz?” derse": Tamam de, İptal de ya da akışı durdur. Eskiden kutu açılınca akış takılıyordu.
- Rustca profiliyle kayıtlı akışları tek düğmeyle Limit Akış eklentisine geçirme (aynı hesap iki eklentide de bağlıysa).
- Eklentinin kapatma düğmesi, Chrome çubuğundaki İptal ve kendini yenileme artık otomatik testte.

### Bilmen gereken

- Chrome'da Geliştirici modu açık kalmalı; kapalıyken Chrome, yenilenen eklentiyi devre dışı bırakır. Panel ve README artık bunu söylüyor.

### Düzeltildi

- Eklentiyle bağlantıdaki tek bir anlık aksama, Chrome yeniden açılana kadar "bağlı değil" hatasına yol açabiliyordu. Artık bağlantı kaydı korunur ve kopan bağlantı 10 saniye yeniden denenir.

### Değişti

- Cevabı seçilmemiş bir "Emin misiniz?" kutusu çıkarsa İptal denir ve akış o adımda durur. Eskiden kutuya kendin basıyorsan adımda cevabı seç.

## [0.9.0] - 2026-12-27

*English: the program now brings its own Chrome extension, so Rustca is no longer needed and flows run on Windows too.*

### Eklendi

- Programla gelen Chrome eklentisi. **Rustca Chrome Köprüsü artık gerekmez**; bağlıysa yine kullanılabilir. Eklenti yalnız kendi açtığı sekmelere dokunur.
- Windows'ta akışlar çalışır. Otomatik testler Windows, Linux ve macOS'ta bütün hazır setleri gerçek tarayıcıyla dener.
- Panelde "Chrome'a bağla": eklentinin nasıl yükleneceğini gösterir, bağlanınca kendiliğinden fark eder.

### Düzeltildi

- Arkada kalan sekmede "en alta kaydır" bazen sayfaya ulaşmıyordu; artık sayfanın kaydırma olayı beklenir.

### Bilmen gereken

- Eklentiyi bir kez elle yüklemen gerekir (`chrome://extensions`, Geliştirici modu).
- Rustca profiliyle kayıtlı akışlar Rustca ile çalışmayı sürdürür. Yeni eklentiye geçmek için akışta Chrome profilini yeniden seç.

## [0.8.0] - 2026-12-26

*English: Linux builds (untested on real machines), a Windows preview that cannot run flows yet because Rustca has no Chrome bridge there, a redesigned panel in Turkish and English, a website, an English README and ready-made downloads.*

### Eklendi

- Linux derlemesi (x86_64, arm64). Yenidir; gerçek bilgisayarda henüz denenmedi.
- Windows derlemesi (x86_64), ön hazırlık olarak: Rustca Chrome köprüsünü Windows'ta henüz açmadığı için **akış çalıştıramaz**.
- Panelde Türkçe / İngilizce dil seçimi.
- Hazır indirmeler: her sistem için tek programlık arşiv. Kurmak için Rust gerekmez.
- Tanıtım sitesi: <https://ae52.github.io/limit-akis/>
- İngilizce README.

### Değişti

- Panel yenilendi: özetli ayarlar, tek satırlık adımlar, sürükleyerek sıralama, adım ve setlerde arama.

## [0.7.0] - 2026-12-26

*English: "Limit resets" trigger, CSV files, backup and restore, start-on-error chains, text conditions and 5 more ready-made flows.*

### Eklendi

- "Limit yenilenince" tetikleyicisi: limit mesajındaki saati okur, bir dakika sonra başlar.
- Kaydedilenleri her çalışmada CSV dosyasına yazma.
- Akışları tek dosyaya yedekleme ve geri yükleme.
- "Hata olursa başlat": hatayla duran akış başka bir akışı başlatır.
- "İçinde geçiyor / geçmiyor" koşulları, önceki çalışmanın değeri (`{{onceki.ad}}`) ve yazının yalnız bir parçasını kaydetme.
- 5 yeni hazır akış (toplam 63).

### Değişti

- Silinen limit hook'u, açık Claude Code oturumunda bir dakika içinde geri eklenir.

### Düzeltildi

- Sayfa zaten en alttayken "en alta kaydır" adımının uzayan listeyi yüklememesi.

## [0.6.0] - 2026-12-26

*English: drop-down selection, link collection, calculations, a "record is new" condition, date variables, day and hour ranges, and 10 more ready-made flows.*

### Eklendi

- Açılır menüden seçme, takvim ve saat alanlarına yazma.
- Bağlantı ve resim adresi kaydetme; kaydedilen her değer için döngü.
- Hesapla adımı.
- "Kayıt yeniyse" koşulu: önceki çalışmalarda işlenenleri atlar.
- `{{bugun}}` ve `{{saat}}` değişkenleri.
- Saatli akışlar için gün seçimi, aralıklı akışlar için çalışma saatleri.
- Yeni sekmede açılacak sayfayı aynı sekmede açma.
- 10 yeni hazır akış (toplam 58).

## [0.5.1] - 2026-12-26

*English: the limit hook is restored when a Claude Code session starts, if another program removed it.*

### Düzeltildi

- Başka bir programın sildiği limit hook'u, Claude Code oturumu açılırken geri eklenir. `kaldir` sonrasında eklenmez.

## [0.5.0] - 2026-12-26

*English: 48 ready-made flows, notifications, change and number conditions, history and flow chains.*

### Eklendi

- 48 hazır akışlık setler; alanlar ekran görüntüsünde tıklanarak doldurulur.
- Bildirim göster adımı.
- Değer değişince, sayı sınırın altında / üstünde ve düğme basılabilir koşulları.
- Kayıtları tarihiyle biriktirme.
- "Bitince başlat" ile akış zinciri.

### Düzeltildi

- Hedefe ulaşmayan tıklama yinelenir; sayfa değişmeden eski sayfadan okunmaz.

## [0.4.0] - 2026-12-26

*English: MCP server for local AI tools, design checks before running, and run reports that hide typed values and page text.*

### Eklendi

- Yerel yapay zekâ araçları için MCP sunucusu. Yazılan değerler, kaydedilen metinler ve sayfadaki yazılar gizlidir.
- Çalıştırmadan önce kurgu uyarıları.
- Hatanın nedenini, tur sayılarını ve metinsiz sayfa iskeletini veren çalışma raporu.

### Değişti

- Akış kayıtları tek tek ve kilitli yazılır.

## [0.3.0] - 2026-12-26

*English: time and event triggers, and flows written by any chat AI.*

### Eklendi

- Belirli aralıkla, her gün belirli saatte ve olayla (`limit-akis olay AD`) çalıştırma.
- Web yapay zekâları için prompt, panelden içe aktarma ve yerini gösteren hata listesi.
- Öğeyi görünen yazısıyla hedefleme.
- Değerleri gizleyerek dışa aktarma.

## [0.2.0] - 2026-12-26

*English: first version: records steps on a screenshot and runs them, with loops, in Chrome when the Claude Code limit runs out.*

### Eklendi

- Claude Code limiti dolunca kendi Chrome'unda adım çalıştırma.
- Panelde ekran görüntüsü üzerinden kayıt.
- Tekrar, her öğe, liste, koşul ve yeniden deneme döngüleri.
