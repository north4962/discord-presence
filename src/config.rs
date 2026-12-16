use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Discord Developer Portal で作ったアプリケーションの ID
    pub client_id: String,
    /// 情報を取り直す間隔(秒)。Discord 側の制限があるので 5 秒未満にはしない。
    #[serde(default = "default_interval")]
    pub interval_secs: u64,
    #[serde(default)]
    pub sources: SourcesConfig,
    #[serde(default)]
    pub display: DisplayConfig,
}

fn default_interval() -> u64 {
    15
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourcesConfig {
    #[serde(default)]
    pub window: WindowConfig,
    #[serde(default)]
    pub media: MediaConfig,
    #[serde(default)]
    pub system: SystemConfig,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowConfig {
    #[serde(default = "yes")]
    pub enabled: bool,
    /// これらのプロセス名(例: "explorer.exe")が前面のときは何も出さない
    #[serde(default)]
    pub ignore: Vec<String>,
    /// プロセス名 → 表示名 の対応(例: "Code.exe" = "VS Code")
    #[serde(default)]
    pub aliases: HashMap<String, String>,
    /// ウィンドウタイトルの末尾から取り除く文字列(例: " - Visual Studio Code")
    #[serde(default)]
    pub strip_title_suffixes: Vec<String>,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self { enabled: true, ignore: vec![], aliases: HashMap::new(), strip_title_suffixes: vec![] }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MediaConfig {
    #[serde(default = "yes")]
    pub enabled: bool,
    /// 一時停止中の曲も表示するか
    #[serde(default)]
    pub show_paused: bool,
}

impl Default for MediaConfig {
    fn default() -> Self {
        Self { enabled: true, show_paused: false }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemConfig {
    #[serde(default = "yes")]
    pub enabled: bool,
}

impl Default for SystemConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

fn yes() -> bool {
    true
}

/// 各欄は「テンプレートの候補リスト」。上から順に試し、
/// `{source.key}` がすべて埋まった最初の候補が使われる。どれも埋まらなければその欄は空。
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisplayConfig {
    #[serde(default)]
    pub details: Vec<String>,
    #[serde(default)]
    pub state: Vec<String>,
    #[serde(default)]
    pub large_image: Vec<String>,
    #[serde(default)]
    pub large_text: Vec<String>,
    #[serde(default)]
    pub small_image: Vec<String>,
    #[serde(default)]
    pub small_text: Vec<String>,
    /// 経過時間の表示: "none" / "since_start"(ツール起動から) / "since_change"(details が変わってから)
    #[serde(default)]
    pub timestamp: TimestampMode,
    /// 最大 2 個。ラベルと URL のどちらにもテンプレートを使える。
    #[serde(default)]
    pub buttons: Vec<ButtonConfig>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimestampMode {
    None,
    SinceStart,
    #[default]
    SinceChange,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ButtonConfig {
    pub label: String,
    pub url: String,
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("設定ファイル {} を読めません: {e}", path.display()))?;
        Self::parse(&text).map_err(|e| format!("設定ファイル {} の書式エラー: {e}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
        if c.interval_secs < 5 {
            c.interval_secs = 5;
        }
        Ok(c)
    }
}

/// `--config` 指定がなければ、カレント → 実行ファイルの隣 → %APPDATA%\discord-presence の順に探す。
pub fn find_config(explicit: Option<PathBuf>) -> PathBuf {
    if let Some(p) = explicit {
        return p;
    }
    let mut candidates = vec![PathBuf::from("config.toml")];
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        candidates.push(dir.join("config.toml"));
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        candidates.push(PathBuf::from(appdata).join("discord-presence").join("config.toml"));
    }
    candidates.iter().find(|p| p.exists()).cloned().unwrap_or_else(|| candidates[0].clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_config_parses() {
        let c = Config::parse(include_str!("../config.example.toml")).unwrap();
        assert!(!c.display.details.is_empty());
        assert!(c.interval_secs >= 5);
    }

    #[test]
    fn minimal_config_uses_defaults() {
        let c = Config::parse("client_id = \"1\"\ninterval_secs = 1").unwrap();
        assert_eq!(c.interval_secs, 5);
        assert!(c.sources.window.enabled);
        assert_eq!(c.display.timestamp, TimestampMode::SinceChange);
    }
}
