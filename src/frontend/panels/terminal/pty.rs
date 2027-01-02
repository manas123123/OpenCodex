//! Native PTY session owner (Windows ConPTY via `portable-pty`) and keystroke encoding.
//!
//! Strictly isolated from Codex's sandboxed command runner (`crate::codex::Client::run_command`)
//! and never instantiated in `--preview` mode.

use std::{
    io::{Read, Write},
    path::Path,
    thread,
};

use async_channel::Receiver;
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};

pub(crate) enum PtyEvent {
    Output(Vec<u8>),
    Exited,
}

pub(crate) struct PtySession {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
    pub rx: Receiver<PtyEvent>,
}

impl PtySession {
    /// Spawns a persistent interactive shell attached to a native PTY (ConPTY on Windows).
    pub(crate) fn spawn(
        cwd: Option<&Path>,
        rows: u16,
        cols: u16,
        preferred_shell: Option<&str>,
    ) -> Result<Self, String> {
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: rows.max(4),
                cols: cols.max(16),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("Failed to allocate PTY: {e}"))?;

        let shell = match preferred_shell.map(str::trim).filter(|s| !s.is_empty()) {
            Some(chosen) => chosen.to_owned(),
            None => resolve_default_shell(),
        };
        let mut cmd = CommandBuilder::new(&shell);
        let lower = shell.to_ascii_lowercase();
        if lower.ends_with("pwsh.exe") || lower.ends_with("powershell.exe") {
            cmd.arg("-NoLogo");
        }
        if let Some(dir) = cwd.filter(|p| p.is_dir()) {
            cmd.cwd(dir);
        }
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");

        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| format!("Failed to spawn shell `{shell}`: {e}"))?;
        drop(pair.slave);

        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| format!("Failed to clone PTY reader: {e}"))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|e| format!("Failed to acquire PTY writer: {e}"))?;

        let (tx, rx) = async_channel::bounded(128);
        thread::Builder::new()
            .name("opencodex-pty-reader".into())
            .spawn(move || {
                let mut buf = [0u8; 4096];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) => {
                            let _ = tx.send_blocking(PtyEvent::Exited);
                            break;
                        }
                        Ok(n) => {
                            if tx
                                .send_blocking(PtyEvent::Output(buf[..n].to_vec()))
                                .is_err()
                            {
                                break;
                            }
                        }
                        Err(_) => {
                            let _ = tx.send_blocking(PtyEvent::Exited);
                            break;
                        }
                    }
                }
            })
            .map_err(|e| format!("Failed to start PTY reader thread: {e}"))?;

        Ok(Self {
            master: pair.master,
            writer,
            child,
            rx,
        })
    }

    pub(crate) fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.writer
            .write_all(bytes)
            .and_then(|()| self.writer.flush())
            .map_err(|e| format!("PTY write failed: {e}"))
    }

    pub(crate) fn resize(&self, rows: u16, cols: u16) {
        let _ = self.master.resize(PtySize {
            rows: rows.max(4),
            cols: cols.max(16),
            pixel_width: 0,
            pixel_height: 0,
        });
    }
}

impl Drop for PtySession {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

/// Discovers selectable shell executables for the Settings selector (cached once per process).
pub(crate) fn available_shells() -> &'static [(&'static str, &'static str)] {
    static SHELLS: std::sync::OnceLock<Vec<(&'static str, &'static str)>> =
        std::sync::OnceLock::new();
    SHELLS.get_or_init(|| {
        let mut out = vec![("", "Auto")];
        #[cfg(windows)]
        {
            if find_on_path("pwsh.exe") {
                out.push(("pwsh.exe", "PowerShell 7"));
            }
            if find_on_path("powershell.exe") {
                out.push(("powershell.exe", "Windows PowerShell"));
            }
            out.push(("cmd.exe", "CMD"));
        }
        #[cfg(not(windows))]
        {
            out.push(("/bin/sh", "sh"));
        }
        out
    })
}

fn resolve_default_shell() -> String {
    #[cfg(windows)]
    {
        if find_on_path("pwsh.exe") {
            return "pwsh.exe".into();
        }
        if find_on_path("powershell.exe") {
            return "powershell.exe".into();
        }
        std::env::var("COMSPEC").unwrap_or_else(|_| "cmd.exe".into())
    }
    #[cfg(not(windows))]
    {
        std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into())
    }
}

#[cfg(windows)]
fn find_on_path(exe: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(exe).is_file()))
        .unwrap_or(false)
}

/// Returns VT query responses (e.g. DSR `\x1b[6n` cursor position report required
/// by Windows ConPTY / PowerShell PSReadLine before printing its prompt).
pub(crate) fn terminal_query_replies(
    bytes: &[u8],
    cursor_row_0: u16,
    cursor_col_0: u16,
) -> Vec<Vec<u8>> {
    let mut replies = Vec::new();
    let mut i = 0;
    while i + 2 < bytes.len() {
        if bytes[i] == 0x1B && bytes[i + 1] == b'[' {
            if i + 3 < bytes.len() && bytes[i + 2] == b'6' && bytes[i + 3] == b'n' {
                let r = cursor_row_0.saturating_add(1);
                let c = cursor_col_0.saturating_add(1);
                replies.push(format!("\x1b[{r};{c}R").into_bytes());
                i += 4;
                continue;
            }
            if bytes[i + 2] == b'c' {
                replies.push(b"\x1b[?62;c".to_vec());
                i += 3;
                continue;
            }
            if i + 3 < bytes.len() && bytes[i + 2] == b'0' && bytes[i + 3] == b'c' {
                replies.push(b"\x1b[?62;c".to_vec());
                i += 4;
                continue;
            }
        }
        i += 1;
    }
    replies
}

/// Encodes a GPUI keystroke into VT/ANSI bytes suitable for writing to a PTY.
pub(crate) fn encode_keystroke(
    key: &str,
    key_char: Option<&str>,
    ctrl: bool,
    alt: bool,
    shift: bool,
    app_cursor: bool,
) -> Option<Vec<u8>> {
    if ctrl && !alt {
        if key == "space" {
            return Some(vec![0x00]);
        }
        if key == "left" {
            return Some(b"\x1b[1;5D".to_vec());
        }
        if key == "right" {
            return Some(b"\x1b[1;5C".to_vec());
        }
        if key == "up" {
            return Some(b"\x1b[1;5A".to_vec());
        }
        if key == "down" {
            return Some(b"\x1b[1;5B".to_vec());
        }
        if key.len() == 1 {
            let ch = key.as_bytes()[0].to_ascii_lowercase();
            if ch.is_ascii_lowercase() {
                return Some(vec![ch - b'a' + 1]);
            }
            return match ch {
                b'@' | b' ' => Some(vec![0x00]),
                b'[' => Some(vec![0x1B]),
                b'\\' => Some(vec![0x1C]),
                b']' => Some(vec![0x1D]),
                b'^' => Some(vec![0x1E]),
                b'_' => Some(vec![0x1F]),
                _ => None,
            };
        }
    }

    let is_alt_gr = ctrl && alt;
    let special: Option<&[u8]> = match key {
        "enter" => Some(b"\r"),
        "backspace" => Some(b"\x7f"),
        "tab" => Some(if shift { b"\x1b[Z" } else { b"\t" }),
        "escape" => Some(b"\x1b"),
        "up" => Some(if app_cursor { b"\x1bOA" } else { b"\x1b[A" }),
        "down" => Some(if app_cursor { b"\x1bOB" } else { b"\x1b[B" }),
        "right" => Some(if app_cursor { b"\x1bOC" } else { b"\x1b[C" }),
        "left" => Some(if app_cursor { b"\x1bOD" } else { b"\x1b[D" }),
        "home" => Some(if app_cursor { b"\x1bOH" } else { b"\x1b[H" }),
        "end" => Some(if app_cursor { b"\x1bOF" } else { b"\x1b[F" }),
        "insert" => Some(b"\x1b[2~"),
        "delete" => Some(b"\x1b[3~"),
        "pageup" => Some(b"\x1b[5~"),
        "pagedown" => Some(b"\x1b[6~"),
        "f1" => Some(b"\x1bOP"),
        "f2" => Some(b"\x1bOQ"),
        "f3" => Some(b"\x1bOR"),
        "f4" => Some(b"\x1bOS"),
        "f5" => Some(b"\x1b[15~"),
        "f6" => Some(b"\x1b[17~"),
        "f7" => Some(b"\x1b[18~"),
        "f8" => Some(b"\x1b[19~"),
        "f9" => Some(b"\x1b[20~"),
        "f10" => Some(b"\x1b[21~"),
        "f11" => Some(b"\x1b[23~"),
        "f12" => Some(b"\x1b[24~"),
        "space" => Some(b" "),
        _ => None,
    };

    if let Some(seq) = special {
        let mut out = Vec::with_capacity(seq.len() + usize::from(alt && !is_alt_gr));
        if alt && !is_alt_gr {
            out.push(0x1B);
        }
        out.extend_from_slice(seq);
        return Some(out);
    }

    if let Some(text) = key_char
        && !text.is_empty()
    {
        // On Windows, AltGr reports ctrl=true && alt=true; never prepend ESC.
        let mut out = Vec::with_capacity(text.len() + usize::from(alt && !is_alt_gr));
        if alt && !is_alt_gr {
            out.push(0x1B);
        }
        out.extend_from_slice(text.as_bytes());
        return Some(out);
    }

    if key.len() == 1 {
        let mut out = Vec::with_capacity(2);
        if alt {
            out.push(0x1B);
        }
        out.extend_from_slice(key.as_bytes());
        return Some(out);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_control_sequences_and_arrows() {
        assert_eq!(
            encode_keystroke("c", None, true, false, false, false),
            Some(vec![0x03])
        );
        assert_eq!(
            encode_keystroke("d", None, true, false, false, false),
            Some(vec![0x04])
        );
        assert_eq!(
            encode_keystroke("l", None, true, false, false, false),
            Some(vec![0x0C])
        );
        assert_eq!(
            encode_keystroke("up", None, false, false, false, false),
            Some(b"\x1b[A".to_vec())
        );
        assert_eq!(
            encode_keystroke("up", None, false, false, false, true),
            Some(b"\x1bOA".to_vec())
        );
        assert_eq!(
            encode_keystroke("tab", None, false, false, true, false),
            Some(b"\x1b[Z".to_vec())
        );
        assert_eq!(
            encode_keystroke("enter", None, false, false, false, false),
            Some(b"\r".to_vec())
        );
        assert_eq!(
            encode_keystroke("a", Some("A"), false, false, true, false),
            Some(b"A".to_vec())
        );
        assert_eq!(
            encode_keystroke("x", Some("x"), false, true, false, false),
            Some(b"\x1bx".to_vec())
        );
    }

    #[test]
    fn pty_spawns_shell_and_executes_command() {
        let mut session = PtySession::spawn(None, 24, 80, None).expect("spawn PTY shell");
        let mut emu = super::super::grid::TerminalEmulator::new(24, 80);
        session
            .write_bytes(b"echo OPENCODEX_PTY_OK\r")
            .expect("write command");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut collected = String::new();
        while std::time::Instant::now() < deadline {
            match session.rx.try_recv() {
                Ok(PtyEvent::Output(bytes)) => {
                    emu.process(&bytes);
                    let (row, col) = emu.cursor_position();
                    for reply in terminal_query_replies(&bytes, row, col) {
                        let _ = session.write_bytes(&reply);
                    }
                    collected.push_str(&String::from_utf8_lossy(&bytes));
                    if collected.contains("OPENCODEX_PTY_OK")
                        || emu.visible_text().contains("OPENCODEX_PTY_OK")
                    {
                        break;
                    }
                }
                Ok(PtyEvent::Exited) => break,
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(25)),
            }
        }
        assert!(
            collected.contains("OPENCODEX_PTY_OK")
                || emu.visible_text().contains("OPENCODEX_PTY_OK"),
            "expected OPENCODEX_PTY_OK in PTY output, got: {collected:?}"
        );
    }

    #[test]
    fn encode_keystroke_handles_ctrl_space_altgr_and_function_keys() {
        assert_eq!(
            encode_keystroke("space", None, true, false, false, false),
            Some(vec![0x00])
        );
        // Windows AltGr sets both ctrl and alt; must NOT prepend ESC (0x1B).
        assert_eq!(
            encode_keystroke("q", Some("@"), true, true, false, false),
            Some(b"@".to_vec())
        );
        assert_eq!(
            encode_keystroke("left", None, true, false, false, false),
            Some(b"\x1b[1;5D".to_vec())
        );
        assert_eq!(
            encode_keystroke("f5", None, false, false, false, false),
            Some(b"\x1b[15~".to_vec())
        );
    }
}
