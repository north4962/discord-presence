mod activity;
mod config;
mod ipc;
mod sources;

use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const USAGE: &str = "\
discord-presence: 設定ファイルに従って Discord の「プレイ中」欄(Rich Presence)を更新します

使い方:
  discord-presence [--config <パス>] [--dry-run] [--once]

  --config <パス>  設定ファイル(省略時: ./config.toml → exe の隣 → %APPDATA%\\discord-presence\\config.toml)
  --dry-run        Discord に送らず、送る内容を表示するだけ
  --once           1 回だけ実行して終了
  --fields         各ソースから取れた値(テンプレートで使えるキー)を表示して終了
";

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn main() {
    let mut config_path = None;
    let (mut dry_run, mut once, mut show_fields) = (false, false, false);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--config" | "-c" => config_path = args.next().map(PathBuf::from),
            "--dry-run" => dry_run = true,
            "--once" => once = true,
            "--fields" => show_fields = true,
            "-h" | "--help" => {
                print!("{USAGE}");
                return;
            }
            other => {
                eprintln!("不明な引数: {other}\n\n{USAGE}");
                std::process::exit(2);
            }
        }
    }

    let path = config::find_config(config_path);
    let cfg = match config::Config::load(&path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}\nconfig.example.toml を config.toml としてコピーして編集してください。");
            std::process::exit(1);
        }
    };
    println!("設定: {}", path.display());

    let mut srcs = sources::build_sources(&cfg.sources);
    if show_fields {
        // CPU 使用率は 2 回目の計測から正しい値になるので少し待つ
        sources::collect(&mut srcs);
        std::thread::sleep(Duration::from_secs(1));
        for (k, v) in sources::collect(&mut srcs) {
            println!("{{{k}}} = {v}");
        }
        return;
    }

    let mut builder = activity::Builder::new(now());
    let mut ipc = ipc::DiscordIpc::new(cfg.client_id.clone());
    let mut last_sent: Option<Option<serde_json::Value>> = None;
    let interval = Duration::from_secs(cfg.interval_secs);

    loop {
        let fields = sources::collect(&mut srcs);
        let act = builder.build(&cfg.display, &fields, now());

        if dry_run {
            match &act {
                Some(a) => println!("{}", serde_json::to_string_pretty(a).unwrap()),
                None => println!("(表示なし)"),
            }
        } else {
            if !ipc.is_connected() {
                match ipc.connect() {
                    Ok(()) => {
                        println!("Discord に接続しました");
                        last_sent = None;
                    }
                    Err(e) => eprintln!("Discord に接続できません(起動していますか?): {e}"),
                }
            }
            // 変化があったときだけ送る(Discord 側の更新回数制限対策)
            if ipc.is_connected() && last_sent.as_ref() != Some(&act) {
                match ipc.set_activity(act.as_ref()) {
                    Ok(_) => {
                        match &act {
                            Some(a) => println!(
                                "更新: {} / {}",
                                a["details"].as_str().unwrap_or("-"),
                                a["state"].as_str().unwrap_or("-")
                            ),
                            None => println!("更新: (表示なし)"),
                        }
                        last_sent = Some(act);
                    }
                    Err(e) => eprintln!("更新に失敗しました: {e}"),
                }
            }
        }

        if once {
            break;
        }
        std::thread::sleep(interval);
    }
    ipc.close();
}
