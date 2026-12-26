# Limit Akış

Claude Code limiti, saat ya da olayla, kendi Chrome eklentisi (`eklenti/`, bağlantı `src/host.rs`) üzerinden, Rustca Chrome Köprüsü yedek, yapay zekâ olmadan, tanımlı site adımlarını çalıştırır. Rust; kullanım README.md'de.

- **Kullanıcının verisine bakma:** `~/.limit-akis/data` içini okuma, yazdırma; gerçek akışların ya da gerçek veriyle açılmış panelin görüntüsünü/metnini alma. Kullanıcı bunu açıkça istedi. Görüntü yalnız `tests/chrome.rs`'in geçici verisi ve sahte sitesiyle alınır.
- Çalışma kaydına ve hatalara adım değeri ya da sayfa metni yazma; yalnız yol, kod, sayı ve metinsiz sayfa iskeleti (`outline(true)`).
- Depo herkese açık: ekran görüntüsünde Chrome profil adı/e-postası, kodda kişisel yol olmasın.
- Kayıtlı akışlar okunabilir kalmalı: `Step` alanlarını yeniden adlandırma, yeni alana varsayılan ver.
- Kod değişince `cargo run --release -- kur` ile kurulu sürümü yenile.
- Eklenti yalnız kendi açtığı sekmelere dokunur ve site izni istemez; böyle kalsın. Sürümü `Cargo.toml` ile aynı olmalı (`tests/os.rs` denetler): yüklü eklenti yenilenmeyi oradan anlar. Tarayıcılı testler `CHROME=… tests/chromium.sh` ile geçici profilde çalışır.
- `PROMPT.md` web yapay zekâlarına verilen biçim tanımıdır: `Step` ya da `Flow` değişince onu ve `src/import.rs`'i de güncelle (testler örnekleri denetler).
- MCP ve raporlar (`src/mcp.rs`, `src/report.rs`) yazılan değeri, kaydedilen metni ve sayfadaki yazıyı asla döndürmez; `tests/chrome.rs` bunu denetler.
- Hazır setler `src/sets.json` içindedir. Yeni set eklenince `tests/sets.rs`'e örneğini de ekle; test, denenmeyen seti kabul etmez.
