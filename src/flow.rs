use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Target {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selector: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
    /// Seçici yoksa: öğenin görünen yazısı, alanlarda etiketi.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Kullanıcının kendi ekran görüntüsünden kestiği parça (PNG, base64): hedef sayfada görünüşüyle aranır.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// Parçanın içinde tıklanacak nokta, 0-1 arası; yoksa ortası.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spot: Option<[f64; 2]>,
    /// Parçanın kesildiği görüntü (data/goruntuler) ve oradaki yeri; yalnız yeniden işaretlemek için.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shot: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<[f64; 4]>,
    pub label: String,
    /// Seçici, içinde bulunulan "her öğe için" döngüsünün o turdaki öğesine göredir.
    pub item: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum CondKind {
    Exists,
    Missing,
    Text,
    NoText,
    /// Görünen yazısı bu olan, tıklanabilir ve etkin öğe.
    Button,
    NoButton,
    /// value içinde than yazısı geçiyor / geçmiyor.
    Has,
    HasNot,
    /// Bu adla kaydedilen metin, akışın önceki çalışmasındakinden farklı.
    Changed,
    /// Bu adla kaydedilen metin daha önce hiç işlenmedi. İçindeki adımlar bitince işlenmiş sayılır.
    New,
    /// value içindeki sayı, than'den küçük / büyük.
    Below,
    Above,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Cond {
    pub kind: CondKind,
    /// Seçici, aranan metin, kayıt adı ya da sayı.
    pub value: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub than: String,
    #[serde(default)]
    pub item: bool,
    /// Koşulun gerçekleşmesi için tanınan süre (sn).
    #[serde(default = "three")]
    pub wait: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Step {
    /// Kapalı adım, içindekilerle birlikte atlanır; ayarları durur.
    #[serde(default, skip_serializing_if = "is_false")]
    pub off: bool,
    /// Şemadaki yeri; çalışmayı etkilemez.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f64; 2]>,
    #[serde(flatten)]
    pub act: Act,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Act {
    Click {
        #[serde(flatten)]
        target: Target,
        /// Yeni sekmede açılacak sayfa bu sekmede açılır.
        #[serde(default, skip_serializing_if = "is_false")]
        here: bool,
        /// Sitenin açtığı "Emin misiniz?" kutusunun cevabı: ok, cancel. Boş: kutu çıkarsa adım durur.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        dialog: String,
    },
    Type {
        #[serde(flatten)]
        target: Target,
        value: String,
        #[serde(default)]
        clear: bool,
        #[serde(default)]
        submit: bool,
    },
    Save {
        #[serde(flatten)]
        target: Target,
        name: String,
        /// Yazısı yerine bu özelliği: href, src, value… Boş: yazısı.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        attr: String,
        /// Yalnız {{ad}} olarak hatırlanır, kaydedilenlere satır eklemez.
        #[serde(default, skip_serializing_if = "is_false")]
        temp: bool,
        /// Yalnız bu yazıdan sonrası / öncesi.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        after: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        before: String,
    },
    /// Açılır menüden (select) görünen yazısıyla seçer.
    Select {
        #[serde(flatten)]
        target: Target,
        value: String,
    },
    /// Yüklenecekler klasöründeki dosyayı sayfadaki dosya alanına koyar. Hedef boşsa sayfadaki tek alan.
    Upload {
        #[serde(flatten)]
        target: Target,
        /// Dosya adı; * her şeyin yerine geçer ve en yeni uyan dosya seçilir.
        value: String,
    },
    Calc {
        name: String,
        formula: String,
        /// Sonuç, kaydedilenlere de satır olarak eklenir.
        #[serde(default)]
        keep: bool,
    },
    Key { key: String },
    Goto { url: String },
    WaitText { text: String },
    /// Görüntü parçası sayfada görünene kadar.
    WaitImage {
        #[serde(flatten)]
        target: Target,
    },
    Sleep { seconds: f64 },
    Scroll { to: String },
    Back,
    Reload,
    Approve { text: String },
    Notify { text: String },

    Repeat {
        times: u32,
        #[serde(default)]
        skip_errors: bool,
        steps: Vec<Step>,
    },
    ForEach {
        selector: String,
        #[serde(default)]
        item: bool,
        #[serde(default = "hundred")]
        max: u32,
        #[serde(default)]
        skip_errors: bool,
        steps: Vec<Step>,
    },
    ForList {
        items: String,
        #[serde(default)]
        skip_errors: bool,
        steps: Vec<Step>,
    },
    /// Kaydedilmiş bir sütunun her satırı; flow boşsa bu çalışmada, doluysa o akışın son çalışmasında kaydedilen.
    ForSaved {
        name: String,
        #[serde(default)]
        flow: String,
        #[serde(default)]
        skip_errors: bool,
        steps: Vec<Step>,
    },
    While {
        cond: Cond,
        #[serde(default = "hundred")]
        max: u32,
        #[serde(default)]
        skip_errors: bool,
        steps: Vec<Step>,
    },
    Retry {
        times: u32,
        #[serde(default)]
        delay: f64,
        steps: Vec<Step>,
    },
    If {
        cond: Cond,
        steps: Vec<Step>,
        #[serde(default)]
        otherwise: Vec<Step>,
    },
    Break,
    Continue,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Flow {
    pub id: String,
    pub name: String,
    /// Akışın amacı; yapay zekânın kurguyu anlaması için.
    #[serde(default)]
    pub goal: String,
    pub url: String,
    #[serde(default)]
    pub profile: String,
    /// Claude Code limiti dolunca çalışır.
    #[serde(default)]
    pub enabled: bool,
    /// Dolan limit yenilenince çalışır.
    #[serde(default)]
    pub on_reset: bool,
    /// Bu kadar dakikada bir; 0: kapalı.
    #[serde(default)]
    pub every_min: u64,
    /// Her gün bu saatte, "09:30"; boş: kapalı.
    #[serde(default)]
    pub daily_at: String,
    /// Saatli çalışma yalnız bu günlerde, 1: pazartesi … 7: pazar; boş: her gün.
    #[serde(default)]
    pub days: Vec<u8>,
    /// Aralıklı çalışma yalnız bu saatlerde, "09:00-18:00"; boş: bütün gün.
    #[serde(default)]
    pub hours: String,
    /// `limit-akis olay AD` ile çalışır; boş: kapalı.
    #[serde(default)]
    pub event: String,
    #[serde(default = "yes")]
    pub confirm: bool,
    #[serde(default = "sixty")]
    pub cooldown_min: u64,
    #[serde(default)]
    pub keep_tab: bool,
    /// Her çalışmanın kayıtları, tarihiyle öncekilerin altına eklenir.
    #[serde(default)]
    pub keep_history: bool,
    /// Başarıyla bitince bu olay adını bekleyen akışlar çalışır; boş: kapalı.
    #[serde(default)]
    pub then: String,
    /// Hatayla durunca bu olay adını bekleyen akışlar çalışır; boş: kapalı.
    #[serde(default)]
    pub on_fail: String,
    /// Kaydedilenler her çalışmada bir CSV dosyasına da yazılır.
    #[serde(default)]
    pub csv: bool,
    pub steps: Vec<Step>,
    /// Şemada duran ama hiçbir yere bağlanmamış adımlar; çalışmaz.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub loose: Vec<Vec<Step>>,
}

impl Flow {
    pub fn daily_time(&self) -> Option<(i32, i32)> {
        clock(&self.daily_at)
    }
    /// Çalışma saatlerinin başı ve sonu, günün dakikası olarak.
    pub fn window(&self) -> Option<(i32, i32)> {
        let (from, to) = self.hours.split_once('-')?;
        let ((a, b), (c, d)) = (clock(from.trim())?, clock(to.trim())?);
        Some((a * 60 + b, c * 60 + d))
    }
    pub fn scheduled(&self) -> bool {
        self.on_reset || self.every_min > 0 || self.daily_time().is_some()
    }
}

fn clock(t: &str) -> Option<(i32, i32)> {
    let (h, m) = t.split_once(':')?;
    let (h, m) = (h.parse().ok()?, m.parse().ok()?);
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some((h, m))
}

fn is_false(b: &bool) -> bool { !b }
fn three() -> u64 { 3 }
fn hundred() -> u32 { 100 }
fn sixty() -> u64 { 60 }
fn yes() -> bool { true }
