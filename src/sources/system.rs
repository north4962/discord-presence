//! PC の状態(CPU・メモリ・稼働時間など)。

use super::{Fields, Source};
use sysinfo::System;

pub struct SystemSource {
    sys: System,
}

impl SystemSource {
    pub fn new() -> Self {
        let mut sys = System::new();
        sys.refresh_cpu_usage();
        Self { sys }
    }
}

impl Source for SystemSource {
    fn name(&self) -> &'static str {
        "system"
    }

    fn poll(&mut self) -> Option<Fields> {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        let mut f = Fields::new();
        f.insert("cpu".into(), format!("{:.0}", self.sys.global_cpu_usage()));
        let total = self.sys.total_memory();
        if total > 0 {
            let used = self.sys.used_memory();
            f.insert("mem".into(), format!("{:.0}", used as f64 / total as f64 * 100.0));
            f.insert("mem_used_gb".into(), format!("{:.1}", used as f64 / 1e9));
            f.insert("mem_total_gb".into(), format!("{:.1}", total as f64 / 1e9));
        }
        let up = System::uptime();
        f.insert("uptime".into(), format!("{}時間{}分", up / 3600, up / 60 % 60));
        if let Some(os) = System::long_os_version() {
            f.insert("os".into(), os);
        }
        if let Some(h) = System::host_name() {
            f.insert("host".into(), h);
        }
        Some(f)
    }
}
