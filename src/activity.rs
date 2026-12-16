//! 設定のテンプレートとソースの値から、Discord に送るアクティビティ JSON を組み立てる。

use crate::config::{DisplayConfig, TimestampMode};
use crate::sources::Fields;
use serde_json::{json, Map, Value};

/// `{source.key}` をすべて埋められたら文字列を返す。1 つでも欠けたら `None`。
/// `{{` と `}}` はそれぞれ `{` `}` の文字になる。
pub fn render(template: &str, fields: &Fields) -> Option<String> {
    let mut out = String::new();
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                out.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                out.push('}');
            }
            '{' => {
                let mut key = String::new();
                loop {
                    match chars.next() {
                        Some('}') => break,
                        Some(ch) => key.push(ch),
                        None => return None,
                    }
                }
                out.push_str(fields.get(key.trim())?);
            }
            _ => out.push(c),
        }
    }
    Some(out)
}

/// 候補を上から試し、最初に埋まったものを返す。
pub fn first(templates: &[String], fields: &Fields) -> Option<String> {
    templates.iter().find_map(|t| render(t, fields)).filter(|s| !s.trim().is_empty())
}

/// Discord の文字数制限(128 文字)に収め、2 文字未満なら補う。
fn fit(s: String) -> String {
    let mut s = if s.chars().count() > 128 { s.chars().take(127).collect::<String>() + "…" } else { s };
    while s.chars().count() < 2 {
        s.push(' ');
    }
    s
}

pub struct Builder {
    started_at: u64,
    last_details: Option<String>,
    changed_at: u64,
}

impl Builder {
    pub fn new(now: u64) -> Self {
        Self { started_at: now, last_details: None, changed_at: now }
    }

    /// 表示するものが何もなければ `None`(Discord 上の表示を消す)。
    pub fn build(&mut self, d: &DisplayConfig, fields: &Fields, now: u64) -> Option<Value> {
        let details = first(&d.details, fields);
        let state = first(&d.state, fields);
        if details.is_none() && state.is_none() {
            self.last_details = None;
            return None;
        }
        if details != self.last_details {
            self.last_details = details.clone();
            self.changed_at = now;
        }

        let mut act = Map::new();
        if let Some(s) = details {
            act.insert("details".into(), fit(s).into());
        }
        if let Some(s) = state {
            act.insert("state".into(), fit(s).into());
        }

        let mut assets = Map::new();
        for (key, list) in [
            ("large_image", &d.large_image),
            ("large_text", &d.large_text),
            ("small_image", &d.small_image),
            ("small_text", &d.small_text),
        ] {
            if let Some(v) = first(list, fields) {
                assets.insert(key.into(), fit(v).into());
            }
        }
        if !assets.is_empty() {
            act.insert("assets".into(), Value::Object(assets));
        }

        let start = match d.timestamp {
            TimestampMode::None => None,
            TimestampMode::SinceStart => Some(self.started_at),
            TimestampMode::SinceChange => Some(self.changed_at),
        };
        if let Some(start) = start {
            act.insert("timestamps".into(), json!({ "start": start }));
        }

        let buttons: Vec<Value> = d
            .buttons
            .iter()
            .take(2)
            .filter_map(|b| {
                let label = render(&b.label, fields)?;
                let url = render(&b.url, fields)?;
                url.starts_with("http").then(|| json!({ "label": label.chars().take(32).collect::<String>(), "url": url }))
            })
            .collect();
        if !buttons.is_empty() {
            act.insert("buttons".into(), buttons.into());
        }

        Some(Value::Object(act))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    fn fields(pairs: &[(&str, &str)]) -> Fields {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn render_basic_and_missing() {
        let f = fields(&[("media.title", "曲"), ("media.artist", "歌手")]);
        assert_eq!(render("{media.title} - {media.artist}", &f).as_deref(), Some("曲 - 歌手"));
        assert_eq!(render("{window.app}", &f), None);
        assert_eq!(render("{{literal}}", &f).as_deref(), Some("{literal}"));
    }

    #[test]
    fn fallback_order_from_example_config() {
        let c = Config::parse(include_str!("../config.example.toml")).unwrap();
        let mut b = Builder::new(100);

        // 曲が流れていれば曲が優先
        let f = fields(&[
            ("media.title", "Song"),
            ("media.artist", "Artist"),
            ("window.app", "VS Code"),
            ("window.title", "main.rs"),
            ("system.cpu", "12"),
            ("system.mem", "40"),
        ]);
        let a = b.build(&c.display, &f, 100).unwrap();
        assert!(a["details"].as_str().unwrap().contains("Song"));

        // 曲がなければ作業中アプリ
        let f = fields(&[("window.app", "VS Code"), ("window.title", "main.rs"), ("system.cpu", "12"), ("system.mem", "40")]);
        let a = b.build(&c.display, &f, 200).unwrap();
        assert!(a["details"].as_str().unwrap().contains("VS Code"));
        assert_eq!(a["timestamps"]["start"], 200);

        // どれも埋まらなければ最後の固定文言
        let a = b.build(&c.display, &Fields::new(), 300).unwrap();
        assert_eq!(a["details"], "PC を使用中");
        assert!(a.get("state").is_none());

        // 候補がすべて埋まらない設定なら表示を消す
        let c = Config::parse("client_id = \"1\"\n[display]\ndetails = [\"{media.title}\"]").unwrap();
        assert!(b.build(&c.display, &Fields::new(), 400).is_none());
    }

    #[test]
    fn long_text_is_truncated() {
        let s = fit("あ".repeat(300));
        assert_eq!(s.chars().count(), 128);
        assert_eq!(fit("a".into()), "a ");
    }
}
