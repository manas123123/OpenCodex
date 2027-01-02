//! Persisted Open Codex UI preferences, theme preference resolution, and layout/zoom bounds.
//!
//! Stored separately from Codex configuration/history and never written in `--preview` mode.
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/ui/sidebar.tsx` (`SIDEBAR_WIDTH = 16rem`, `min = 256`, `0.75` ratio)

use std::{
    collections::{HashMap, HashSet},
    io::Write,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::frontend::theme::ThemeMode;

pub(crate) const MAX_SIDEBAR_LABELS: usize = 32;
/// Curated muted accent dots for custom organizational sidebar groups (RGBA).
pub(crate) const SIDEBAR_LABEL_COLORS: &[u32] = &[
    0x60A5_FAFF, // blue
    0x34D3_99FF, // emerald
    0xFBBF_24FF, // amber
    0xF871_71FF, // coral
    0xA78B_FAFF, // violet
    0xF472_B6FF, // rose
    0x94A3_B8FF, // slate
];

/// T3 Code `sidebar.tsx:36-40` exact desktop constants (`16rem` = `256px`).
pub(crate) const SIDEBAR_DEFAULT_WIDTH: u16 = 256;
pub(crate) const SIDEBAR_MIN_WIDTH: u16 = 256;
pub(crate) const SIDEBAR_MAX_WIDTH: u16 = 380;
pub(crate) const SIDEBAR_COLLAPSE_RATIO: f32 = 0.75;
/// T3 Code `SIDEBAR_MOBILE_QUERY = "(max-width: 767px)"`.
pub(crate) const SIDEBAR_OVERLAY_BREAKPOINT: f32 = 768.0;

/// UI zoom scaling constants driving `window.set_rem_size(...)`.
pub(crate) const UI_SCALE_DEFAULT: u16 = 100;
pub(crate) const UI_SCALE_MIN: u16 = 80;
pub(crate) const UI_SCALE_MAX: u16 = 150;
pub(crate) const UI_SCALE_STEP: i16 = 10;

pub(crate) fn clamp_ui_scale(scale: u16) -> u16 {
    scale.clamp(UI_SCALE_MIN, UI_SCALE_MAX)
}

pub(crate) fn step_ui_scale(current: u16, delta: i16) -> u16 {
    let next = (current as i16).saturating_add(delta);
    clamp_ui_scale(next.max(0) as u16)
}

pub(crate) fn ui_rem_px(scale_percent: u16) -> f32 {
    16.0 * (f32::from(clamp_ui_scale(scale_percent)) / 100.0)
}

pub(crate) fn clamp_sidebar_width(width: f32) -> u16 {
    width
        .round()
        .clamp(SIDEBAR_MIN_WIDTH as f32, SIDEBAR_MAX_WIDTH as f32) as u16
}

pub(crate) fn should_collapse_sidebar_drag(pointer_x: f32) -> bool {
    pointer_x < (SIDEBAR_MIN_WIDTH as f32) * SIDEBAR_COLLAPSE_RATIO
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) enum ThemePreference {
    #[default]
    Dark,
    Light,
    System,
}

impl ThemePreference {
    /// Application is dark-mode only; saved Light/System preferences resolve to Dark.
    pub(crate) fn resolve(self, _system_dark: bool) -> ThemeMode {
        ThemeMode::Dark
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) enum SidebarSort {
    #[default]
    Manual,
    Alphabetical,
    Recent,
}

impl SidebarSort {
    pub(crate) const ALL: [Self; 3] = [Self::Manual, Self::Alphabetical, Self::Recent];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Manual => "Manual",
            Self::Alphabetical => "A–Z",
            Self::Recent => "Recent",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct SidebarLabel {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub color_hex: Option<u32>,
    #[serde(default)]
    pub collapsed: bool,
}

fn default_true() -> bool {
    true
}

/// Compatible local preferences persisted separately from Codex storage.
/// Never written in `--preview` mode.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct Preferences {
    pub theme: ThemePreference,
    pub navigation: bool,
    pub reduced_motion: bool,
    #[serde(default)]
    pub onboarding_completed: bool,
    #[serde(default = "default_true")]
    pub enter_sends: bool,
    pub terminal_height: u16,
    pub terminal_shell: String,
    pub left_width: u16,
    pub right_panel_width: u16,
    pub ui_scale_percent: u16,
    pub projects: Vec<PathBuf>,
    pub project: Option<PathBuf>,
    pub pinned: Vec<String>,
    pub collapsed_projects: Vec<String>,
    pub projects_section_collapsed: bool,
    pub recents_section_collapsed: bool,
    pub pinned_section_collapsed: bool,
    pub hidden_projects: Vec<String>,
    pub project_display_names: HashMap<String, String>,
    pub sidebar_labels: Vec<SidebarLabel>,
    pub project_groups: HashMap<String, String>,
    pub thread_groups: HashMap<String, String>,
    pub project_order: Vec<String>,
    pub thread_order: HashMap<String, Vec<String>>,
    pub sidebar_sort: SidebarSort,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: ThemePreference::Dark,
            navigation: true,
            reduced_motion: false,
            onboarding_completed: false,
            enter_sends: true,
            terminal_height: 0,
            terminal_shell: String::new(),
            left_width: SIDEBAR_DEFAULT_WIDTH,
            right_panel_width: 0,
            ui_scale_percent: UI_SCALE_DEFAULT,
            projects: Vec::new(),
            project: None,
            pinned: Vec::new(),
            collapsed_projects: Vec::new(),
            projects_section_collapsed: false,
            recents_section_collapsed: false,
            pinned_section_collapsed: false,
            hidden_projects: Vec::new(),
            project_display_names: HashMap::new(),
            sidebar_labels: Vec::new(),
            project_groups: HashMap::new(),
            thread_groups: HashMap::new(),
            project_order: Vec::new(),
            thread_order: HashMap::new(),
            sidebar_sort: SidebarSort::Manual,
        }
    }
}

impl Preferences {
    pub(crate) fn load() -> Self {
        let Some(data) = preferences_path().and_then(|path| std::fs::read(path).ok()) else {
            return Self::default();
        };
        let mut prefs: Self = serde_json::from_slice(&data).unwrap_or_default();
        prefs.left_width = clamp_sidebar_width(f32::from(prefs.left_width));
        prefs.ui_scale_percent = clamp_ui_scale(prefs.ui_scale_percent);
        prefs.projects.truncate(32);
        prefs.pinned.truncate(100);
        prefs.collapsed_projects.truncate(128);
        prefs.hidden_projects.truncate(64);
        prefs.sidebar_labels.truncate(MAX_SIDEBAR_LABELS);
        prefs.project_order.truncate(64);
        let valid_labels: HashSet<&str> =
            prefs.sidebar_labels.iter().map(|l| l.id.as_str()).collect();
        prefs
            .project_groups
            .retain(|_, label_id| valid_labels.contains(label_id.as_str()));
        prefs
            .thread_groups
            .retain(|_, label_id| valid_labels.contains(label_id.as_str()));
        prefs
    }

    pub(crate) fn save(&self) -> std::io::Result<()> {
        let Some(path) = preferences_path() else {
            return Ok(());
        };
        let dir = path
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        std::fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(file.as_file_mut(), self)?;
        file.flush()?;
        file.persist(path)?;
        Ok(())
    }
}

fn preferences_path() -> Option<PathBuf> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidebar_resize_bounds_and_collapse_threshold_match_t3_rules() {
        assert_eq!(clamp_sidebar_width(100.0), SIDEBAR_MIN_WIDTH);
        assert_eq!(clamp_sidebar_width(500.0), SIDEBAR_MAX_WIDTH);
        assert_eq!(clamp_sidebar_width(280.4), 280);
        assert!(should_collapse_sidebar_drag(150.0));
        assert!(!should_collapse_sidebar_drag(220.0));
    }

    #[test]
    fn onboarding_completed_defaults_false_and_round_trips() {
        let legacy: Preferences = serde_json::from_str("{}").unwrap();
        assert!(!legacy.onboarding_completed);

        let completed = Preferences {
            onboarding_completed: true,
            ..Preferences::default()
        };
        let encoded = serde_json::to_string(&completed).unwrap();
        let decoded: Preferences = serde_json::from_str(&encoded).unwrap();
        assert!(decoded.onboarding_completed);
    }

    #[test]
    fn ui_scale_clamps_steps_and_converts_to_root_rem_pixels() {
        assert_eq!(clamp_ui_scale(40), UI_SCALE_MIN);
        assert_eq!(clamp_ui_scale(220), UI_SCALE_MAX);
        assert_eq!(step_ui_scale(100, UI_SCALE_STEP), 110);
        assert_eq!(step_ui_scale(80, -UI_SCALE_STEP), 80);
        assert_eq!(step_ui_scale(150, UI_SCALE_STEP), 150);
        assert!((ui_rem_px(100) - 16.0).abs() < f32::EPSILON);
        assert!((ui_rem_px(125) - 20.0).abs() < 0.01);
    }

    #[test]
    fn theme_preference_resolves_explicit_and_system_modes() {
        assert_eq!(ThemePreference::Dark.resolve(false), ThemeMode::Dark);
        assert_eq!(ThemePreference::Light.resolve(true), ThemeMode::Dark);
        assert_eq!(ThemePreference::System.resolve(true), ThemeMode::Dark);
        assert_eq!(ThemePreference::System.resolve(false), ThemeMode::Dark);
    }

    #[test]
    fn sidebar_organization_prefs_round_trip_through_json() {
        let mut prefs = Preferences {
            sidebar_sort: SidebarSort::Alphabetical,
            sidebar_labels: vec![SidebarLabel {
                id: "lbl-1".into(),
                name: "Core Work".into(),
                color_hex: Some(SIDEBAR_LABEL_COLORS[0]),
                collapsed: true,
            }],
            project_order: vec!["c:/work/alpha".into()],
            ..Preferences::default()
        };
        prefs
            .project_groups
            .insert("c:/work/alpha".into(), "lbl-1".into());
        prefs.thread_groups.insert("t-1".into(), "lbl-1".into());
        prefs
            .thread_order
            .insert("__group__:lbl-1".into(), vec!["t-1".into()]);

        let json = serde_json::to_vec(&prefs).unwrap();
        let decoded: Preferences = serde_json::from_slice(&json).unwrap();
        assert_eq!(decoded, prefs);

        // Older preference files without org fields deserialize cleanly via #[serde(default)].
        let legacy: Preferences = serde_json::from_str(r#"{"left_width":280}"#).unwrap();
        assert_eq!(legacy.left_width, 280);
        assert_eq!(legacy.sidebar_sort, SidebarSort::Manual);
        assert!(legacy.sidebar_labels.is_empty());
        assert!(legacy.hidden_projects.is_empty());
        assert!(legacy.project_display_names.is_empty());
        assert!(!legacy.projects_section_collapsed);
        assert!(!legacy.recents_section_collapsed);
        assert!(!legacy.pinned_section_collapsed);
    }
}
