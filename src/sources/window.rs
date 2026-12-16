//! 前面にあるウィンドウ(作業中のアプリ・ファイル)。Windows のみ。

use super::{Fields, Source};
use crate::config::WindowConfig;
use std::collections::HashMap;

#[cfg_attr(not(windows), allow(dead_code))]
pub struct WindowSource {
    ignore: Vec<String>,
    aliases: HashMap<String, String>,
    strip_suffixes: Vec<String>,
    #[cfg(windows)]
    sys: sysinfo::System,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl WindowSource {
    pub fn new(cfg: &WindowConfig) -> Self {
        Self {
            ignore: cfg.ignore.iter().map(|s| s.to_lowercase()).collect(),
            // 大文字小文字を区別しないように小文字で持つ
            aliases: cfg.aliases.iter().map(|(k, v)| (k.to_lowercase(), v.clone())).collect(),
            strip_suffixes: cfg.strip_title_suffixes.clone(),
            #[cfg(windows)]
            sys: sysinfo::System::new(),
        }
    }

    /// プロセス名とタイトルからフィールドを作る(OS に依存しない部分)。
    fn build(&self, process: &str, title: &str) -> Option<Fields> {
        let key = process.to_lowercase();
        if self.ignore.contains(&key) {
            return None;
        }
        let app = self.aliases.get(&key).cloned().unwrap_or_else(|| {
            process.strip_suffix(".exe").or(process.strip_suffix(".EXE")).unwrap_or(process).to_string()
        });
        let mut title = title.trim().to_string();
        for s in &self.strip_suffixes {
            if let Some(t) = title.strip_suffix(s.as_str()) {
                title = t.trim_end().to_string();
            }
        }
        let mut f = Fields::new();
        f.insert("app".into(), app);
        f.insert("process".into(), process.to_string());
        f.insert("title".into(), title);
        Some(f)
    }
}

impl Source for WindowSource {
    fn name(&self) -> &'static str {
        "window"
    }

    #[cfg(windows)]
    fn poll(&mut self) -> Option<Fields> {
        let (pid, title) = win::foreground()?;
        let pid = sysinfo::Pid::from_u32(pid);
        self.sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
        let process = self.sys.process(pid)?.name().to_string_lossy().into_owned();
        self.build(&process, &title)
    }

    #[cfg(not(windows))]
    fn poll(&mut self) -> Option<Fields> {
        None
    }
}

#[cfg(windows)]
mod win {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
    };

    pub fn foreground() -> Option<(u32, String)> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_invalid() {
                return None;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 {
                return None;
            }
            let len = GetWindowTextLengthW(hwnd);
            let mut buf = vec![0u16; len as usize + 1];
            let n = GetWindowTextW(hwnd, &mut buf);
            Some((pid, String::from_utf16_lossy(&buf[..n as usize])))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src() -> WindowSource {
        let cfg: WindowConfig = toml::from_str(
            r#"
            ignore = ["explorer.exe"]
            strip_title_suffixes = [" - Visual Studio Code"]
            [aliases]
            "Code.exe" = "VS Code"
            "#,
        )
        .unwrap();
        WindowSource::new(&cfg)
    }

    #[test]
    fn alias_and_suffix() {
        let f = src().build("Code.exe", "main.rs - discord-presence - Visual Studio Code").unwrap();
        assert_eq!(f["app"], "VS Code");
        assert_eq!(f["title"], "main.rs - discord-presence");
    }

    #[test]
    fn ignored_and_default_name() {
        let s = src();
        assert!(s.build("Explorer.EXE", "x").is_none());
        assert_eq!(s.build("blender.exe", "t").unwrap()["app"], "blender");
    }
}
