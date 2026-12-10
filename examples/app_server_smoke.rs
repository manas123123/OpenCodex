//! Read-only integration probe for the installed Codex App Server.
//! Run only with OPENCODEX_SMOKE_HOME pointing to an empty disposable directory.

use std::{
    env, fs,
    io::{self, BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdout, Command, Stdio},
};

use serde_json::{Value, json};

const MAX_LINE_BYTES: usize = 1024 * 1024;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let home = env::var_os("OPENCODEX_SMOKE_HOME")
        .ok_or("set OPENCODEX_SMOKE_HOME to an empty disposable directory")?;
    let home = Path::new(&home);
    if !home.is_absolute() {
        return Err("OPENCODEX_SMOKE_HOME must be an absolute path".into());
    }
    fs::create_dir_all(home)?;
    if fs::read_dir(home)?.next().is_some() {
        return Err("OPENCODEX_SMOKE_HOME must be empty".into());
    }

    let codex = env::var_os("OPENCODEX_CODEX_BIN").unwrap_or_else(|| "codex".into());
    let version = Command::new(&codex).arg("--version").output()?;
    if !version.status.success() {
        return Err("could not determine Codex executable version".into());
    }
    let version = String::from_utf8(version.stdout)?;
    if version.trim() != "codex-cli 0.172.0" {
        return Err(format!("unverified App Server version: {}", version.trim()).into());
    }

    let child = Command::new(&codex)
        .arg("app-server")
        .arg("--stdio")
        .env("CODEX_HOME", home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()?;
    let mut server = Server::new(child)?;

    let initialize = server.request(
        1,
        "initialize",
        json!({"clientInfo": {"name": "opencodex-smoke", "version": env!("CARGO_PKG_VERSION")}}),
    )?;
    let details = initialize
        .get("result")
        .and_then(Value::as_object)
        .ok_or("initialize returned no result object")?;
    for field in ["codexHome", "platformFamily", "platformOs", "userAgent"] {
        if !details.get(field).is_some_and(Value::is_string) {
            return Err(format!("initialize is missing {field}").into());
        }
    }
    server.notify("initialized")?;

    let list = server.request(2, "thread/list", json!({"limit": 1}))?;
    let result = list
        .get("result")
        .and_then(Value::as_object)
        .ok_or("thread/list returned no result object")?;
    let count = result
        .get("data")
        .and_then(Value::as_array)
        .ok_or("thread/list is missing data array")?
        .len();
    if count > 1 {
        return Err("thread/list exceeded requested limit".into());
    }
    println!(
        "{}: initialize and thread/list succeeded; {} disposable-home threads returned",
        version.trim(),
        count
    );
    Ok(())
}

struct Server {
    child: Child,
    stdout: BufReader<ChildStdout>,
}

impl Server {
    fn new(mut child: Child) -> io::Result<Self> {
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("missing stdout"))?;
        Ok(Self {
            child,
            stdout: BufReader::new(stdout),
        })
    }

    fn write(&mut self, value: &Value) -> io::Result<()> {
        let stdin = self
            .child
            .stdin
            .as_mut()
            .ok_or_else(|| io::Error::other("missing stdin"))?;
        serde_json::to_writer(&mut *stdin, value)?;
        stdin.write_all(b"\n")?;
        stdin.flush()
    }

    fn request(
        &mut self,
        id: u64,
        method: &str,
        params: Value,
    ) -> Result<Value, Box<dyn std::error::Error>> {
        self.write(&json!({"id": id, "method": method, "params": params}))?;
        loop {
            let mut line = Vec::new();
            loop {
                let chunk = self.stdout.fill_buf()?;
                if chunk.is_empty() {
                    return Err("App Server closed stdout before replying".into());
                }
                let used = chunk
                    .iter()
                    .position(|byte| *byte == b'\n')
                    .map_or(chunk.len(), |i| i + 1);
                if line.len() + used > MAX_LINE_BYTES {
                    return Err("App Server response exceeded probe limit".into());
                }
                line.extend_from_slice(&chunk[..used]);
                self.stdout.consume(used);
                if line.last() == Some(&b'\n') {
                    break;
                }
            }
            let message: Value = serde_json::from_slice(&line)?;
            if message.get("id").and_then(Value::as_u64) != Some(id) {
                if message.get("method").is_some() {
                    continue;
                }
                return Err("App Server returned an unexpected response id".into());
            }
            if message.get("error").is_some() {
                return Err(format!("App Server rejected {method}").into());
            }
            return Ok(message);
        }
    }

    fn notify(&mut self, method: &str) -> io::Result<()> {
        self.write(&json!({"method": method}))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.child.stdin.take();
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}
