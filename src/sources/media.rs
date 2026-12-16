//! 再生中の曲。Windows の「メディアコントロール」(音量を変えたときに出るパネルと同じ仕組み、
//! GlobalSystemMediaTransportControls)から取る。Spotify・ブラウザ・Apple Music など、
//! Windows にメディア情報を渡しているアプリならどれでも拾える。

use super::{Fields, Source};
use crate::config::MediaConfig;

pub struct MediaSource {
    #[allow(dead_code)]
    show_paused: bool,
}

impl MediaSource {
    pub fn new(cfg: &MediaConfig) -> Self {
        Self { show_paused: cfg.show_paused }
    }
}

impl Source for MediaSource {
    fn name(&self) -> &'static str {
        "media"
    }

    #[cfg(windows)]
    fn poll(&mut self) -> Option<Fields> {
        win::current(self.show_paused).ok().flatten()
    }

    #[cfg(not(windows))]
    fn poll(&mut self) -> Option<Fields> {
        None
    }
}

#[cfg(windows)]
mod win {
    use super::Fields;
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };

    pub fn current(show_paused: bool) -> windows::core::Result<Option<Fields>> {
        let mgr = Manager::RequestAsync()?.get()?;
        let Ok(session) = mgr.GetCurrentSession() else { return Ok(None) };
        let status = session.GetPlaybackInfo()?.PlaybackStatus()?;
        let playing = status == Status::Playing;
        if !playing && !(show_paused && status == Status::Paused) {
            return Ok(None);
        }
        let props = session.TryGetMediaPropertiesAsync()?.get()?;
        let mut f = Fields::new();
        f.insert("title".into(), props.Title()?.to_string_lossy());
        f.insert("artist".into(), props.Artist()?.to_string_lossy());
        f.insert("album".into(), props.AlbumTitle()?.to_string_lossy());
        f.insert("status".into(), if playing { "再生中" } else { "一時停止" }.into());
        // 例: "Spotify.exe" や "308046B0AF4A39CB" のような ID
        f.insert("player".into(), session.SourceAppUserModelId()?.to_string_lossy());
        Ok(Some(f))
    }
}
