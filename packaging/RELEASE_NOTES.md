## Open Codex for Windows (x64)

A fast, lightweight, native desktop client for the official [OpenAI Codex CLI](https://github.com/openai/codex), built with **Rust** and **GPUI `0.3.0`**. No Electron, no bundled Chromium.

### Performance (Idle, Windows 12-core)

| Mode | Idle CPU | Working Set (RAM) | Private Memory |
| --- | --- | --- | --- |
| **Live (frontend only)** | `0.399%` | `86.7 MB` | `78.4 MB` |
| **Live (total tree with `codex`, `conhost`)** | `0.399%` | `166.9 MB` | `116.2 MB` |
| **Preview (`--preview`)** | `0.686%` | `99.7 MB` | `88.9 MB` |

### Installation & First Run

1. **Download** either:
   - **`OpenCodex-Setup-*-windows-x64.exe`** — standard installer (installs to `%LocalAppData%\Programs\OpenCodex`, no admin required, includes Start Menu shortcut and uninstaller).
   - **`OpenCodex-*-windows-x64-portable.zip`** — extract anywhere and run `OpenCodex.exe`.
2. **Windows SmartScreen:** Because this release is not yet code-signed, Windows may show *"Windows protected your PC"* on first launch. Click **More info → Run anyway**.
3. **Prerequisites & Sign-in** (if you haven't set up Codex CLI yet):
   ```powershell
   npm install -g @openai/codex@0.172.0
   codex login
   ```
4. **Launch `OpenCodex.exe`.** It connects automatically to your local `codex app-server` using your existing sign-in and config.
   - To inspect the UI without connecting to Codex, run `OpenCodex.exe --preview`.

Verify downloads using `SHA256SUMS.txt` attached below.
