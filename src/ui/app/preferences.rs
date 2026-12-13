use std::{io::Write, path::PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(super) enum Theme {
    #[default]
    Dark,
    Light,
    System,
}

impl Theme {
    pub fn dark(self, window: &gpui::Window) -> bool {
        match self {
            Self::Dark => true,
            Self::Light => false,
            Self::System => matches!(
                window.appearance(),
                gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark
            ),
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Shortcut {
    New,
    Search,
    Sidebar,
    Terminal,
    Settings,
}

impl Shortcut {
    pub const ALL: [Self; 5] = [
        Self::New,
        Self::Search,
        Self::Sidebar,
        Self::Terminal,
        Self::Settings,
    ];
    pub const KEYS: [char; 9] = ['n', 'k', 'b', 'j', ',', 'l', 'm', 'p', 'y'];

    pub fn label(self) -> &'static str {
        match self {
            Self::New => "New thread",
            Self::Search => "Search recent threads",
            Self::Sidebar => "Toggle navigation",
            Self::Terminal => "Toggle terminal",
            Self::Settings => "Settings",
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(default)]
pub(super) struct Preferences {
    pub theme: Theme,
    pub navigation: bool,
    pub usage: bool,
    pub enter_sends: bool,
    pub compact: bool,
    pub reduced_motion: bool,
    pub shortcuts: bool,
    pub chat_size: u8,
    pub bindings: [char; 5],
    pub left_width: u16,
    pub right_width: u16,
    pub panel_height: u16,
    pub projects: Vec<PathBuf>,
    pub project: Option<PathBuf>,
    pub pinned: Vec<String>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            navigation: true,
            usage: true,
            enter_sends: true,
            compact: false,
            reduced_motion: false,
            shortcuts: true,
            chat_size: 14,
            bindings: ['n', 'k', 'b', 'j', ','],
            left_width: 248,
            right_width: 268,
            panel_height: 318,
            projects: Vec::new(),
            project: None,
            pinned: Vec::new(),
        }
    }
}

impl Preferences {
    pub fn load() -> Self {
        let Some(data) = path().and_then(|path| std::fs::read(path).ok()) else {
            return Self::default();
        };
        let mut value: Self = serde_json::from_slice(&data).unwrap_or_default();
        value.chat_size = value.chat_size.clamp(14, 18);
        value.left_width = value.left_width.clamp(204, 332);
        value.right_width = value.right_width.clamp(228, 336);
        value.panel_height = value.panel_height.clamp(206, 480);
        if value
            .bindings
            .iter()
            .enumerate()
            .any(|(i, key)| !Shortcut::KEYS.contains(key) || value.bindings[..i].contains(key))
        {
            value.bindings = Self::default().bindings;
        }
        value.projects.truncate(32);
        value.pinned.truncate(100);
        value
    }

    pub fn key_for(&self, action: Shortcut) -> char {
        self.bindings[action as usize]
    }

    pub fn shortcut(&self, key: &str) -> Option<Shortcut> {
        (key.len() == 1)
            .then(|| char::from(key.as_bytes()[0]))
            .and_then(|key| {
                self.bindings
                    .iter()
                    .position(|binding| *binding == key)
                    .map(|index| Shortcut::ALL[index])
            })
    }

    pub fn shortcut_hint(&self, action: Shortcut) -> String {
        format!("Ctrl+{}", self.key_for(action).to_ascii_uppercase())
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = path() else { return Ok(()) };
        let dir = path
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or_else(|| std::path::Path::new("."));
        std::fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(file.as_file_mut(), self)?;
        file.flush()?;
        file.persist(path)?;
        Ok(())
    }
}

fn path() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("CODEX_HOME") {
        return Some(PathBuf::from(home).join("opencodex-ui.json"));
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .or_else(|| {
            std::env::var_os("HOME")
                .map(|home| PathBuf::from(home).join(".config").into_os_string())
        })?;
    Some(
        PathBuf::from(base)
            .join("OpenCodex")
            .join("preferences.json"),
    )
}
