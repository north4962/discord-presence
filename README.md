# discord-presence

Discord の「〇〇をプレイ中」欄(Rich Presence)に、**作業中のアプリ・再生中の曲・PC の状態**などを表示する Rust 製ツールです。
何をどう出すかは `config.toml` で切り替えられ、表示ソースは後から追加しやすい作りになっています。

- 対象: Windows 上の Discord(新しい Rust 版クライアント「Phoenix」を含む)
- 仕組み: Discord 公式のローカル IPC(`\\.\pipe\discord-ipc-N`)に `SET_ACTIVITY` を送るだけ。クライアントの改造(Mod)は一切しないので、利用規約の範囲内です。

## 使い方

1. [Discord Developer Portal](https://discord.com/developers/applications) で **New Application** を作り、**Application ID** を控える。
   アプリ名が「〇〇をプレイ中」の〇〇になります(例: `作業中`)。
2. `config.example.toml` を `config.toml` という名前でコピーし、`client_id` に 1 の ID を入れる。
3. Discord を起動した状態で実行する。

```powershell
discord-presence.exe             # 常駐して更新し続ける(Ctrl+C で終了)
discord-presence.exe --fields    # テンプレートで使えるキーと現在値を表示
discord-presence.exe --dry-run   # Discord に送らず、送る内容だけ表示
discord-presence.exe --config C:\path\to\config.toml
```

設定ファイルは `--config` → カレントフォルダ → exe と同じフォルダ → `%APPDATA%\discord-presence\config.toml` の順に探します。

## 表示ソース

| ソース | キー | 取得方法 |
|---|---|---|
| `window` | `app` `title` `process` | 前面のウィンドウ(Win32 API) |
| `media` | `title` `artist` `album` `status` `player` | Windows のメディアコントロール(Spotify、ブラウザ、Apple Music など) |
| `system` | `cpu` `mem` `mem_used_gb` `mem_total_gb` `uptime` `os` `host` | sysinfo |

テンプレートでは `{window.app}` のように「ソース名.キー」で参照します。

## 表示ルール

`[display]` の各欄は**候補のリスト**です。上から順に試し、`{…}` がすべて埋まった最初の候補が使われます。

```toml
[display]
details = ["🎵 {media.title}", "{window.app} で作業中", "PC を使用中"]
state   = ["{media.artist}", "{window.title}", "CPU {system.cpu}%"]
```

この例では、曲が流れていれば曲、なければ前面アプリ、それもなければ固定文言が出ます。
`window.ignore` に入れたアプリ(ブラウザなど)が前面のときは `window.*` が空になるので、次の候補に進みます。
すべての候補が埋まらなければ、Discord 上の表示は消えます。

## ソースを追加するには

1. `src/sources/` に `Source` トレイト(`name()` と `poll()`)を実装したファイルを作る
2. `src/sources/mod.rs` の `build_sources` に 1 行足す(設定項目が要るなら `src/config.rs` にも)
3. `config.toml` のテンプレートで `{新しい名前.キー}` を使う

## 注意

- ウィンドウタイトルにはファイル名やページ名が出ます。見られたくないアプリは `ignore` に入れるか、テンプレートで `{window.title}` を使わないでください。
- Discord の更新回数制限(20 秒に 5 回程度)があるため、内容が変わったときだけ送り、間隔は最短 5 秒です。

## 開発

```sh
cargo test
cargo build --release   # Windows で
# Linux から Windows 向けに作る場合: mingw-w64 を入れて
cargo build --release --target x86_64-pc-windows-gnu
```
