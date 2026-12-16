//! 表示ソース。各ソースは `{名前.キー}` で参照できる値の集まりを返すだけ。
//!
//! 新しいソースを足すには:
//! 1. このフォルダに `Source` を実装したファイルを作る
//! 2. `build_sources` に 1 行追加する(必要なら config.rs に設定項目も追加)
//! 3. 設定ファイルのテンプレートで `{新しい名前.キー}` を使う

use crate::config::SourcesConfig;
use std::collections::BTreeMap;

pub mod media;
pub mod system;
pub mod window;

/// ソースが返す値。キーは `title` のような短い名前(テンプレートでは `{window.title}`)。
pub type Fields = BTreeMap<String, String>;

pub trait Source {
    /// テンプレートで使う名前(`window`, `media` など)
    fn name(&self) -> &'static str;
    /// 現在の値を取る。表示するものがなければ `None`。
    fn poll(&mut self) -> Option<Fields>;
}

pub fn build_sources(cfg: &SourcesConfig) -> Vec<Box<dyn Source>> {
    let mut v: Vec<Box<dyn Source>> = Vec::new();
    if cfg.window.enabled {
        v.push(Box::new(window::WindowSource::new(&cfg.window)));
    }
    if cfg.media.enabled {
        v.push(Box::new(media::MediaSource::new(&cfg.media)));
    }
    if cfg.system.enabled {
        v.push(Box::new(system::SystemSource::new()));
    }
    v
}

/// 全ソースを集めて `"window.title" -> "..."` の形にまとめる。
pub fn collect(sources: &mut [Box<dyn Source>]) -> Fields {
    let mut all = Fields::new();
    for s in sources.iter_mut() {
        if let Some(fields) = s.poll() {
            for (k, v) in fields {
                if !v.trim().is_empty() {
                    all.insert(format!("{}.{}", s.name(), k), v);
                }
            }
        }
    }
    all
}
