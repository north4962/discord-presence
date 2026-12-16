//! Discord のローカル IPC(discord-ipc パイプ)クライアント。
//!
//! フレーム形式: `opcode: u32 LE` + `length: u32 LE` + JSON 本体。
//! - Windows: 名前付きパイプ `\\.\pipe\discord-ipc-0` ～ `-9`
//! - それ以外: `$XDG_RUNTIME_DIR` などにある Unix ソケット `discord-ipc-N`
//!
//! Phoenix(Rust 版クライアント)も同じパイプ名と `SET_ACTIVITY` に対応していることを
//! バイナリ内の文字列で確認済み。

use serde_json::{json, Value};
use std::io::{self, Read, Write};

pub const OP_HANDSHAKE: u32 = 0;
pub const OP_FRAME: u32 = 1;
pub const OP_CLOSE: u32 = 2;
pub const OP_PING: u32 = 3;
pub const OP_PONG: u32 = 4;

/// 1 フレームを書き込む。
pub fn write_frame<W: Write>(w: &mut W, op: u32, payload: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(payload)?;
    let mut buf = Vec::with_capacity(8 + body.len());
    buf.extend_from_slice(&op.to_le_bytes());
    buf.extend_from_slice(&(body.len() as u32).to_le_bytes());
    buf.extend_from_slice(&body);
    w.write_all(&buf)?;
    w.flush()
}

/// 1 フレームを読み込む。
pub fn read_frame<R: Read>(r: &mut R) -> io::Result<(u32, Value)> {
    let mut header = [0u8; 8];
    r.read_exact(&mut header)?;
    let op = u32::from_le_bytes(header[0..4].try_into().unwrap());
    let len = u32::from_le_bytes(header[4..8].try_into().unwrap()) as usize;
    if len > 1 << 20 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "frame too large"));
    }
    let mut body = vec![0u8; len];
    r.read_exact(&mut body)?;
    let value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    Ok((op, value))
}

trait Stream: Read + Write + Send {}
impl<T: Read + Write + Send> Stream for T {}

pub struct DiscordIpc {
    client_id: String,
    stream: Option<Box<dyn Stream>>,
    nonce: u64,
}

impl DiscordIpc {
    pub fn new(client_id: impl Into<String>) -> Self {
        Self { client_id: client_id.into(), stream: None, nonce: 0 }
    }

    pub fn is_connected(&self) -> bool {
        self.stream.is_some()
    }

    /// パイプ 0〜9 を順に試して接続し、ハンドシェイクする。
    pub fn connect(&mut self) -> io::Result<()> {
        let mut last_err = io::Error::new(io::ErrorKind::NotFound, "discord-ipc pipe not found");
        for i in 0..10 {
            match open_pipe(i) {
                Ok(mut s) => match self.handshake(&mut s) {
                    Ok(()) => {
                        self.stream = Some(s);
                        return Ok(());
                    }
                    Err(e) => last_err = e,
                },
                Err(e) => last_err = e,
            }
        }
        Err(last_err)
    }

    fn handshake(&self, s: &mut Box<dyn Stream>) -> io::Result<()> {
        write_frame(s, OP_HANDSHAKE, &json!({ "v": 1, "client_id": self.client_id }))?;
        let (op, v) = read_frame(s)?;
        if op == OP_FRAME && v.get("evt").and_then(Value::as_str) == Some("READY") {
            Ok(())
        } else {
            Err(io::Error::new(io::ErrorKind::ConnectionRefused, format!("handshake failed: {v}")))
        }
    }

    /// アクティビティを設定する。`None` なら表示を消す。
    pub fn set_activity(&mut self, activity: Option<&Value>) -> io::Result<Value> {
        self.nonce += 1;
        let payload = json!({
            "cmd": "SET_ACTIVITY",
            "args": { "pid": std::process::id(), "activity": activity },
            "nonce": self.nonce.to_string(),
        });
        self.request(&payload)
    }

    fn request(&mut self, payload: &Value) -> io::Result<Value> {
        let result = (|| {
            let s = self
                .stream
                .as_mut()
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotConnected, "not connected"))?;
            write_frame(s, OP_FRAME, payload)?;
            loop {
                let (op, v) = read_frame(s)?;
                match op {
                    OP_PING => write_frame(s, OP_PONG, &v)?,
                    OP_CLOSE => {
                        return Err(io::Error::new(io::ErrorKind::ConnectionAborted, format!("closed: {v}")))
                    }
                    _ => {
                        if v.get("evt").and_then(Value::as_str) == Some("ERROR") {
                            return Err(io::Error::other(format!("discord error: {v}")));
                        }
                        return Ok(v);
                    }
                }
            }
        })();
        if let Err(e) = &result {
            // 書き込み/読み込み失敗時は切断扱いにして、次の周期で再接続する
            if e.kind() != io::ErrorKind::Other {
                self.stream = None;
            }
        }
        result
    }

    pub fn close(&mut self) {
        if let Some(mut s) = self.stream.take() {
            let _ = write_frame(&mut s, OP_CLOSE, &json!({}));
        }
    }
}

#[cfg(windows)]
fn open_pipe(i: u8) -> io::Result<Box<dyn Stream>> {
    let f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(format!(r"\\.\pipe\discord-ipc-{i}"))?;
    Ok(Box::new(f))
}

#[cfg(unix)]
fn open_pipe(i: u8) -> io::Result<Box<dyn Stream>> {
    let mut dirs = Vec::new();
    for var in ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"] {
        if let Ok(d) = std::env::var(var) {
            dirs.push(d);
        }
    }
    dirs.push("/tmp".into());
    let mut last = io::Error::new(io::ErrorKind::NotFound, "socket not found");
    for d in dirs {
        match std::os::unix::net::UnixStream::connect(format!("{d}/discord-ipc-{i}")) {
            Ok(s) => return Ok(Box::new(s)),
            Err(e) => last = e,
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_roundtrip() {
        let mut buf = Vec::new();
        let v = json!({ "cmd": "SET_ACTIVITY", "x": "日本語" });
        write_frame(&mut buf, OP_FRAME, &v).unwrap();
        assert_eq!(&buf[0..4], &1u32.to_le_bytes());
        let (op, back) = read_frame(&mut buf.as_slice()).unwrap();
        assert_eq!(op, OP_FRAME);
        assert_eq!(back, v);
    }

    #[cfg(unix)]
    #[test]
    fn handshake_and_set_activity_against_fake_server() {
        use std::os::unix::net::UnixListener;
        let dir = std::env::temp_dir().join(format!("dp-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("discord-ipc-0");
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap();
        let server = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let (op, hs) = read_frame(&mut s).unwrap();
            assert_eq!(op, OP_HANDSHAKE);
            assert_eq!(hs["client_id"], "123");
            write_frame(&mut s, OP_FRAME, &json!({ "cmd": "DISPATCH", "evt": "READY" })).unwrap();
            let (_, req) = read_frame(&mut s).unwrap();
            assert_eq!(req["cmd"], "SET_ACTIVITY");
            write_frame(&mut s, OP_FRAME, &json!({ "cmd": "SET_ACTIVITY", "data": req["args"]["activity"] })).unwrap();
        });
        std::env::set_var("XDG_RUNTIME_DIR", &dir);
        let mut ipc = DiscordIpc::new("123");
        ipc.connect().unwrap();
        let res = ipc.set_activity(Some(&json!({ "details": "テスト" }))).unwrap();
        assert_eq!(res["data"]["details"], "テスト");
        server.join().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
