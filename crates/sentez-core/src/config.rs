//! Yapılandırma, model kataloğu ve altyapı (NVIDIA NIM / Sentez API) seçimi.
//! Model eşlemeleri Sentez web sitesiyle (src/lib/models.ts) birebir aynıdır.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const NIM_BASE: &str = "https://integrate.api.nvidia.com/v1";
pub const SENTEZ_BASE: &str = "https://sentez-api.vercel.app/v1";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Nvidia,
    Sentez,
}

impl Provider {
    pub fn label(self) -> &'static str {
        match self {
            Provider::Nvidia => "NVIDIA NIM",
            Provider::Sentez => "Sentez API",
        }
    }
    pub fn base(self) -> &'static str {
        match self {
            Provider::Nvidia => NIM_BASE,
            Provider::Sentez => SENTEZ_BASE,
        }
    }
    pub fn parse(s: &str) -> Option<Provider> {
        match s.trim().to_lowercase().as_str() {
            "nvidia" | "nim" => Some(Provider::Nvidia),
            "sentez" | "api" => Some(Provider::Sentez),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Low,
    Medium,
    High,
}

impl Effort {
    pub fn label(self) -> &'static str {
        match self {
            Effort::Low => "düşük",
            Effort::Medium => "orta",
            Effort::High => "yüksek",
        }
    }
    pub fn api(self) -> &'static str {
        match self {
            Effort::Low => "low",
            Effort::Medium => "medium",
            Effort::High => "high",
        }
    }
    pub fn parse(s: &str) -> Option<Effort> {
        match s.trim().to_lowercase().as_str() {
            "low" | "düşük" | "dusuk" => Some(Effort::Low),
            "medium" | "orta" => Some(Effort::Medium),
            "high" | "yüksek" | "yuksek" => Some(Effort::High),
            _ => None,
        }
    }
    pub fn next(self) -> Effort {
        match self {
            Effort::Low => Effort::Medium,
            Effort::Medium => Effort::High,
            Effort::High => Effort::High,
        }
    }
    pub fn prev(self) -> Effort {
        match self {
            Effort::High => Effort::Medium,
            Effort::Medium => Effort::Low,
            Effort::Low => Effort::Low,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PermMode {
    /// Yazma / komut işlemleri için sor.
    Ask,
    /// Dosya düzenlemelerini otomatik kabul et, komutlar için sor.
    AutoEdit,
    /// Hiçbir şey sorma.
    Yolo,
    /// Yalnızca okuma araçları (plan modu).
    Plan,
}

impl PermMode {
    pub fn label(self) -> &'static str {
        match self {
            PermMode::Ask => "sor",
            PermMode::AutoEdit => "otomatik düzenle",
            PermMode::Yolo => "hepsine izin ver",
            PermMode::Plan => "plan (salt okunur)",
        }
    }
    pub fn cycle(self) -> PermMode {
        match self {
            PermMode::Ask => PermMode::AutoEdit,
            PermMode::AutoEdit => PermMode::Plan,
            PermMode::Plan => PermMode::Yolo,
            PermMode::Yolo => PermMode::Ask,
        }
    }
    pub fn parse(s: &str) -> Option<PermMode> {
        match s.trim().to_lowercase().as_str() {
            "ask" | "sor" => Some(PermMode::Ask),
            "auto-edit" | "autoedit" | "auto" | "otomatik" => Some(PermMode::AutoEdit),
            "yolo" | "all" | "hepsi" => Some(PermMode::Yolo),
            "plan" => Some(PermMode::Plan),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub provider: Provider,
    pub nim_key: String,
    pub sentez_key: String,
    pub model: String,
    pub effort: Effort,
    pub perm_mode: PermMode,
    /// Sınırsız adım yerine tek istekte en çok kaç araç turu atılsın.
    pub max_steps: usize,
    /// Kullanıcı adı (isteğe bağlı, sistem istemine eklenir).
    pub user_name: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            provider: Provider::Nvidia,
            nim_key: String::new(),
            sentez_key: String::new(),
            model: "sentez-wave-2".into(),
            effort: Effort::Medium,
            perm_mode: PermMode::Ask,
            max_steps: 60,
            user_name: String::new(),
        }
    }
}

pub fn config_dir() -> PathBuf {
    if let Ok(p) = std::env::var("SENTEZ_CONFIG_DIR") {
        return PathBuf::from(p);
    }
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("sentez-code")
}

pub fn data_dir() -> PathBuf {
    if let Ok(p) = std::env::var("SENTEZ_DATA_DIR") {
        return PathBuf::from(p);
    }
    dirs::data_local_dir().unwrap_or_else(|| PathBuf::from(".")).join("sentez-code")
}

impl Config {
    pub fn path() -> PathBuf {
        config_dir().join("config.json")
    }

    pub fn load() -> Config {
        let mut cfg: Config = std::fs::read_to_string(Self::path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        if let Ok(p) = std::env::var("SENTEZ_PROVIDER") {
            if let Some(p) = Provider::parse(&p) {
                cfg.provider = p;
            }
        }
        if let Ok(m) = std::env::var("SENTEZ_MODEL") {
            if !m.trim().is_empty() {
                cfg.model = m.trim().to_string();
            }
        }
        cfg
    }

    pub fn save(&self) -> Result<()> {
        let p = Self::path();
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(&p, serde_json::to_string_pretty(self)?)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    /// Kullanılacak anahtar: ortam değişkeni > yapılandırma dosyası.
    pub fn api_key(&self) -> String {
        let env_names: &[&str] = match self.provider {
            Provider::Nvidia => &["NVIDIA_API_KEY", "NIM_API_KEY", "SENTEZ_NIM_KEY"],
            Provider::Sentez => &["SENTEZ_API_KEY"],
        };
        for n in env_names {
            if let Ok(v) = std::env::var(n) {
                if !v.trim().is_empty() {
                    return v.trim().to_string();
                }
            }
        }
        match self.provider {
            Provider::Nvidia => self.nim_key.trim().to_string(),
            Provider::Sentez => self.sentez_key.trim().to_string(),
        }
    }

    pub fn set_key(&mut self, key: &str) {
        match self.provider {
            Provider::Nvidia => self.nim_key = key.trim().to_string(),
            Provider::Sentez => self.sentez_key = key.trim().to_string(),
        }
    }

    pub fn base_url(&self) -> String {
        if let Ok(u) = std::env::var("SENTEZ_BASE_URL") {
            if !u.trim().is_empty() {
                return u.trim().trim_end_matches('/').to_string();
            }
        }
        self.provider.base().to_string()
    }

    /// API'ye gönderilecek gerçek model kimliği.
    pub fn real_model(&self) -> String {
        real_model_id(self.provider, &self.model)
    }
}

pub struct ModelInfo {
    pub id: &'static str,
    pub nim: &'static str,
    pub series: &'static str,
    pub desc: &'static str,
    pub thinks: bool,
}

/// Sentez model kataloğu (görsel üretim modeli kodlama için dışarıda).
pub const MODELS: &[ModelInfo] = &[
    ModelInfo {
        id: "sentez-snap-1",
        nim: "nvidia/nemotron-3.5-lightning-30b-a3b",
        series: "Snap",
        desc: "hızlı ve dengeli",
        thinks: false,
    },
    ModelInfo { id: "sentez-snap-2", nim: "nvidia/nemotron-3.5-bolt-e4b", series: "Snap", desc: "en hızlı, kompakt", thinks: false },
    ModelInfo { id: "sentez-flow-1", nim: "z-ai/glm-5.3-flash", series: "Flow", desc: "genel amaçlı, hızlı", thinks: false },
    ModelInfo { id: "sentez-flow-2", nim: "minimaxai/minimax-m3.1-flash", series: "Flow", desc: "genel amaçlı, hızlı", thinks: false },
    ModelInfo {
        id: "sentez-flow-3",
        nim: "nvidia/nemotron-3-nano-omni-30b-a3b-reasoning",
        series: "Flow",
        desc: "muhakeme eden",
        thinks: true,
    },
    ModelInfo {
        id: "sentez-wave-1",
        nim: "nvidia/nemotron-3.5-super-vl-120b-a12b",
        series: "Wave",
        desc: "çok modlu + muhakeme, 1M bağlam",
        thinks: true,
    },
    ModelInfo { id: "sentez-wave-2", nim: "qwen/qwen4-35b-a3b", series: "Wave", desc: "muhakeme + araç, 1M bağlam", thinks: true },
];

pub fn real_model_id(provider: Provider, id: &str) -> String {
    if provider == Provider::Nvidia {
        if let Some(m) = MODELS.iter().find(|m| m.id == id) {
            return m.nim.to_string();
        }
    }
    id.to_string()
}

pub fn model_thinks(id: &str) -> bool {
    MODELS.iter().find(|m| m.id == id).map(|m| m.thinks).unwrap_or(false)
}

/// "sentez-wave-1" -> "Wave 1"
pub fn pretty_name(id: &str) -> String {
    id.trim_start_matches("sentez-")
        .split('-')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut c = p.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pretty() {
        assert_eq!(pretty_name("sentez-wave-1"), "Wave 1");
        assert_eq!(pretty_name("sentez-snap-2"), "Snap 2");
    }

    #[test]
    fn nim_mapping() {
        assert_eq!(real_model_id(Provider::Nvidia, "sentez-wave-2"), "qwen/qwen4-35b-a3b");
        assert_eq!(real_model_id(Provider::Sentez, "sentez-wave-2"), "sentez-wave-2");
        assert_eq!(real_model_id(Provider::Nvidia, "foo/bar"), "foo/bar");
    }

    #[test]
    fn effort_cycle() {
        assert_eq!(Effort::Low.next(), Effort::Medium);
        assert_eq!(Effort::parse("yüksek"), Some(Effort::High));
    }
}
