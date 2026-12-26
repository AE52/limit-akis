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
    /// Bu adla kaydedilen metin, akışın önceki çalışmasındakinden farklı.
    Changed,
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
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Step {
    Click {
        #[serde(flatten)]
        target: Target,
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
    },
    Key { key: String },
    Goto { url: String },
    WaitText { text: String },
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
    /// Bu kadar dakikada bir; 0: kapalı.
    #[serde(default)]
    pub every_min: u64,
    /// Her gün bu saatte, "09:30"; boş: kapalı.
    #[serde(default)]
    pub daily_at: String,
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
    pub steps: Vec<Step>,
}

impl Flow {
    pub fn daily_time(&self) -> Option<(i32, i32)> {
        let (h, m) = self.daily_at.split_once(':')?;
        let (h, m) = (h.parse().ok()?, m.parse().ok()?);
        ((0..24).contains(&h) && (0..60).contains(&m)).then_some((h, m))
    }
    pub fn scheduled(&self) -> bool {
        self.every_min > 0 || self.daily_time().is_some()
    }
}

fn three() -> u64 { 3 }
fn hundred() -> u32 { 100 }
fn sixty() -> u64 { 60 }
fn yes() -> bool { true }
