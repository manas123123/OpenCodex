//! Pure, GPUI-independent state model shared identically by both the live app
//! (`--new-app`) and the isolated fixture preview (`--preview`).
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/ui/sidebar.tsx` (`SIDEBAR_WIDTH = 16rem`, `min = 256`, `0.75` ratio)
//! - `apps/web/src/components/chat/ChatHeader.tsx` (`resolveRenameCommit`)
//! - `apps/web/src/components/sidebar/SidebarProjectFolderHeader.tsx` (`resolveSidebarFolderDot`)

use std::{
    collections::{HashMap, HashSet},
    io::Write,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::codex::{Event, ThreadSummary};

use super::{theme::ThemeMode, transcript::model::ThreadTranscript};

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
    pub(crate) fn resolve(self, system_dark: bool) -> ThemeMode {
        match self {
            Self::Dark => ThemeMode::Dark,
            Self::Light => ThemeMode::Light,
            Self::System => {
                if system_dark {
                    ThemeMode::Dark
                } else {
                    ThemeMode::Light
                }
            }
        }
    }
}

/// Compatible local preferences persisted separately from Codex storage.
/// Never written in `--preview` mode.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct Preferences {
    pub theme: ThemePreference,
    pub navigation: bool,
    pub reduced_motion: bool,
    pub left_width: u16,
    pub ui_scale_percent: u16,
    pub projects: Vec<PathBuf>,
    pub project: Option<PathBuf>,
    pub pinned: Vec<String>,
    pub collapsed_projects: Vec<String>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: ThemePreference::Dark,
            navigation: true,
            reduced_motion: false,
            left_width: SIDEBAR_DEFAULT_WIDTH,
            ui_scale_percent: UI_SCALE_DEFAULT,
            projects: Vec::new(),
            project: None,
            pinned: Vec::new(),
            collapsed_projects: Vec::new(),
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
        prefs.collapsed_projects.truncate(64);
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ConnectionState {
    Connecting,
    Connected,
    Disconnected(String),
}

impl ConnectionState {
    pub(crate) fn is_connected(&self) -> bool {
        matches!(self, Self::Connected)
    }
}

/// Active shell destination matching `SidebarChrome.tsx:266-350`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum ShellRoute {
    #[default]
    Thread,
    Settings,
    Usage,
    Extensions,
}

impl ShellRoute {
    pub(crate) fn is_utility(self) -> bool {
        self != Self::Thread
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Thread => "Thread",
            Self::Settings => "Settings",
            Self::Usage => "Usage",
            Self::Extensions => "Skills, Plugins & MCP",
        }
    }
}

/// Per-thread visual status matching T3 Code `SidebarThreadRow.tsx` & `SidebarProjectFolderHeader.tsx`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum ThreadStatus {
    #[default]
    Settled,
    Working,
    Attention,
    Unread,
    Failed,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ThreadMeta {
    pub status: ThreadStatus,
    pub relative_time: Option<String>,
    pub branch: Option<String>,
    pub has_draft: bool,
}

/// Priority folder dot shown when a collapsed folder contains threads needing attention.
/// Priority mirrors T3 Code `resolveSidebarFolderDot`: Attention > Failed > Working > Unread.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FolderDot {
    Attention,
    Failed,
    Working,
    Unread,
}

pub(crate) fn resolve_folder_dot(
    statuses: impl IntoIterator<Item = ThreadStatus>,
) -> Option<FolderDot> {
    let mut best: Option<FolderDot> = None;
    for status in statuses {
        let candidate = match status {
            ThreadStatus::Attention => Some(FolderDot::Attention),
            ThreadStatus::Failed => Some(FolderDot::Failed),
            ThreadStatus::Working => Some(FolderDot::Working),
            ThreadStatus::Unread => Some(FolderDot::Unread),
            ThreadStatus::Settled => None,
        };
        let rank = |dot: FolderDot| match dot {
            FolderDot::Attention => 4,
            FolderDot::Failed => 3,
            FolderDot::Working => 2,
            FolderDot::Unread => 1,
        };
        if let Some(c) = candidate
            && best.is_none_or(|b| rank(c) > rank(b))
        {
            best = Some(c);
        }
    }
    best
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum RenameCommit {
    Commit(String),
    RejectEmpty,
    Noop,
}

/// Mirrors `resolveRenameCommit` in T3 Code `ChatHeader.tsx:78-85`.
pub(crate) fn resolve_rename_commit(next: &str, original: &str) -> RenameCommit {
    let trimmed = next.trim();
    if trimmed.is_empty() {
        RenameCommit::RejectEmpty
    } else if trimmed == original {
        RenameCommit::Noop
    } else {
        RenameCommit::Commit(trimmed.to_owned())
    }
}

/// Stable display key for a project folder (case-normalized on Windows).
pub(crate) fn project_key(path: &Path) -> String {
    let raw = path.to_string_lossy();
    if cfg!(windows) {
        raw.to_ascii_lowercase()
    } else {
        raw.into_owned()
    }
}

pub(crate) fn project_display_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

#[derive(Clone, Debug)]
pub(crate) struct ProjectGroup<'a> {
    pub key: String,
    pub path: Option<PathBuf>,
    pub name: String,
    pub threads: Vec<&'a ThreadSummary>,
    pub collapsed: bool,
    pub folder_dot: Option<FolderDot>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct SidebarModel<'a> {
    pub pinned: Vec<&'a ThreadSummary>,
    pub projects: Vec<ProjectGroup<'a>>,
    pub total_matches: usize,
    pub scoped_project_name: Option<String>,
}

/// Centralized non-UI state owned by `AppShell`.
pub(crate) struct AppState {
    pub prefs: Preferences,
    pub connection: ConnectionState,
    pub loading_threads: bool,
    pub route: ShellRoute,
    pub threads: Vec<ThreadSummary>,
    pub thread_meta: HashMap<String, ThreadMeta>,
    pub transcripts: HashMap<String, ThreadTranscript>,
    pub selected_thread: Option<String>,
    pub active_project: Option<PathBuf>,
    pub scoped_project_key: Option<String>,
    pub search_query: String,
    pub pinned_collapsed: bool,
    pub archiving: HashSet<String>,
    pub notice: Option<String>,
    pub default_workspace: Option<PathBuf>,
    // Navigation history powering SidebarChromeHeader back/forward buttons.
    history: Vec<Option<String>>,
    history_index: usize,
}

impl AppState {
    pub(crate) fn new(prefs: Preferences, default_workspace: Option<PathBuf>) -> Self {
        let active_project = prefs.project.clone().or_else(|| default_workspace.clone());
        Self {
            prefs,
            connection: ConnectionState::Connecting,
            loading_threads: true,
            route: ShellRoute::Thread,
            threads: Vec::new(),
            thread_meta: HashMap::new(),
            transcripts: HashMap::new(),
            selected_thread: None,
            active_project,
            scoped_project_key: None,
            search_query: String::new(),
            pinned_collapsed: false,
            archiving: HashSet::new(),
            notice: None,
            default_workspace,
            history: vec![None],
            history_index: 0,
        }
    }

    pub(crate) fn selected(&self) -> Option<&ThreadSummary> {
        let id = self.selected_thread.as_deref()?;
        self.threads.iter().find(|t| t.id == id)
    }

    pub(crate) fn meta(&self, thread_id: &str) -> ThreadMeta {
        self.thread_meta.get(thread_id).cloned().unwrap_or_default()
    }

    pub(crate) fn active_project_path(&self) -> Option<&Path> {
        self.selected()
            .and_then(|t| t.cwd.as_deref())
            .or(self.active_project.as_deref())
            .or(self.default_workspace.as_deref())
    }

    pub(crate) fn navigate_to(&mut self, target: Option<String>) {
        self.route = ShellRoute::Thread;
        if let Some(id) = &target
            && let Some(meta) = self.thread_meta.get_mut(id)
            && meta.status == ThreadStatus::Unread
        {
            meta.status = ThreadStatus::Settled;
        }
        if self.selected_thread == target {
            return;
        }
        self.selected_thread = target.clone();
        self.history.truncate(self.history_index + 1);
        self.history.push(target);
        if self.history.len() > 64 {
            self.history.remove(0);
        }
        self.history_index = self.history.len() - 1;
    }

    pub(crate) fn can_go_back(&self) -> bool {
        self.history_index > 0
    }

    pub(crate) fn can_go_forward(&self) -> bool {
        self.history_index + 1 < self.history.len()
    }

    pub(crate) fn go_back(&mut self) -> bool {
        if !self.can_go_back() {
            return false;
        }
        self.history_index -= 1;
        self.selected_thread = self.history[self.history_index].clone();
        self.route = ShellRoute::Thread;
        true
    }

    pub(crate) fn go_forward(&mut self) -> bool {
        if !self.can_go_forward() {
            return false;
        }
        self.history_index += 1;
        self.selected_thread = self.history[self.history_index].clone();
        self.route = ShellRoute::Thread;
        true
    }

    pub(crate) fn is_pinned(&self, thread_id: &str) -> bool {
        self.prefs.pinned.iter().any(|id| id == thread_id)
    }

    pub(crate) fn toggle_pin(&mut self, thread_id: &str) -> bool {
        if let Some(pos) = self.prefs.pinned.iter().position(|id| id == thread_id) {
            self.prefs.pinned.remove(pos);
            false
        } else {
            if self.prefs.pinned.len() >= 100 {
                self.notice = Some("Maximum of 100 pinned threads reached".into());
                return false;
            }
            self.prefs.pinned.push(thread_id.to_owned());
            true
        }
    }

    pub(crate) fn toggle_project_collapsed(&mut self, key: &str) {
        if let Some(pos) = self
            .prefs
            .collapsed_projects
            .iter()
            .position(|existing| existing == key)
        {
            self.prefs.collapsed_projects.remove(pos);
        } else {
            self.prefs.collapsed_projects.push(key.to_owned());
        }
    }

    pub(crate) fn is_project_collapsed(&self, key: &str) -> bool {
        self.prefs.collapsed_projects.iter().any(|k| k == key)
    }

    pub(crate) fn add_project(&mut self, path: PathBuf) -> bool {
        let key = project_key(&path);
        if !self.prefs.projects.iter().any(|p| project_key(p) == key) {
            if self.prefs.projects.len() >= 32 {
                self.notice = Some("Project list already holds 32 folders".into());
                return false;
            }
            self.prefs.projects.push(path.clone());
        }
        self.prefs.project = Some(path.clone());
        self.active_project = Some(path);
        self.navigate_to(None);
        true
    }

    /// Returns all known project `(key, display_name, path)` entries for the filter menu.
    pub(crate) fn known_projects(&self) -> Vec<(String, String, PathBuf)> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for path in &self.prefs.projects {
            let key = project_key(path);
            if seen.insert(key.clone()) {
                out.push((key, project_display_name(path), path.clone()));
            }
        }
        for thread in &self.threads {
            if let Some(path) = &thread.cwd {
                let key = project_key(path);
                if seen.insert(key.clone()) {
                    out.push((key, project_display_name(path), path.clone()));
                }
            }
        }
        out
    }

    /// Derives pinned + project-grouped sidebar sections filtered by search and scope.
    pub(crate) fn sidebar_model(&self) -> SidebarModel<'_> {
        let query = self.search_query.trim().to_ascii_lowercase();
        let scope = self.scoped_project_key.as_deref();
        let matches = |t: &ThreadSummary| {
            let text_ok = query.is_empty() || t.title.to_ascii_lowercase().contains(&query);
            let scope_ok = scope.is_none_or(|wanted| {
                t.cwd
                    .as_deref()
                    .is_some_and(|cwd| project_key(cwd) == wanted)
            });
            text_ok && scope_ok
        };

        let mut pinned = Vec::new();
        let mut group_order: Vec<String> = Vec::new();
        let mut group_map: HashMap<String, (Option<PathBuf>, String, Vec<&ThreadSummary>)> =
            HashMap::new();

        if query.is_empty() {
            for path in &self.prefs.projects {
                let key = project_key(path);
                if scope.is_some_and(|wanted| wanted != key) {
                    continue;
                }
                group_map.entry(key.clone()).or_insert_with(|| {
                    group_order.push(key);
                    (Some(path.clone()), project_display_name(path), Vec::new())
                });
            }
        }

        let mut total_matches = 0usize;
        for thread in &self.threads {
            if !matches(thread) {
                continue;
            }
            total_matches += 1;

            if self.is_pinned(&thread.id) {
                pinned.push(thread);
                continue;
            }

            let (key, path, name) = match &thread.cwd {
                Some(cwd) => (
                    project_key(cwd),
                    Some(cwd.clone()),
                    project_display_name(cwd),
                ),
                None => ("__unassigned__".to_owned(), None, "Other chats".to_owned()),
            };
            let entry = group_map.entry(key.clone()).or_insert_with(|| {
                group_order.push(key);
                (path, name, Vec::new())
            });
            entry.2.push(thread);
        }

        let scoped_project_name = scope.and_then(|wanted| {
            self.known_projects()
                .into_iter()
                .find(|(k, _, _)| k == wanted)
                .map(|(_, name, _)| name)
        });

        let projects = group_order
            .into_iter()
            .filter_map(|key| {
                let (path, name, threads) = group_map.remove(&key)?;
                let collapsed = query.is_empty() && self.is_project_collapsed(&key);
                let folder_dot = if collapsed {
                    resolve_folder_dot(threads.iter().map(|t| self.meta(&t.id).status))
                } else {
                    None
                };
                Some(ProjectGroup {
                    key,
                    path,
                    name,
                    threads,
                    collapsed,
                    folder_dot,
                })
            })
            .collect();

        SidebarModel {
            pinned,
            projects,
            total_matches,
            scoped_project_name,
        }
    }

    /// Ordered visible thread IDs for Up/Down keyboard navigation.
    pub(crate) fn visible_thread_ids(&self) -> Vec<String> {
        let model = self.sidebar_model();
        let mut ids = Vec::new();
        if !self.pinned_collapsed {
            ids.extend(model.pinned.iter().map(|t| t.id.clone()));
        }
        for group in &model.projects {
            if !group.collapsed {
                ids.extend(group.threads.iter().map(|t| t.id.clone()));
            }
        }
        ids
    }

    /// Moves thread selection up (`-1`) or down (`+1`) across visible sidebar rows.
    pub(crate) fn step_thread_selection(&mut self, delta: isize) -> bool {
        let visible = self.visible_thread_ids();
        if visible.is_empty() {
            return false;
        }
        let next_idx = match self
            .selected_thread
            .as_deref()
            .and_then(|cur| visible.iter().position(|id| id == cur))
        {
            Some(idx) => {
                let raw = idx as isize + delta;
                raw.clamp(0, (visible.len() - 1) as isize) as usize
            }
            None => {
                if delta >= 0 {
                    0
                } else {
                    visible.len() - 1
                }
            }
        };
        let target = visible[next_idx].clone();
        if self.selected_thread.as_deref() == Some(target.as_str()) {
            return false;
        }
        self.navigate_to(Some(target));
        true
    }

    /// Applies an App Server (or isolated preview) event. Returns `true` when
    /// local preferences changed and should be persisted (in live mode).
    pub(crate) fn apply_event(&mut self, event: Event) -> bool {
        match event {
            Event::Connected => {
                self.connection = ConnectionState::Connected;
                self.loading_threads = true;
                self.notice = None;
                false
            }
            Event::Threads(threads) => {
                self.connection = ConnectionState::Connected;
                self.loading_threads = false;
                self.threads = threads;
                if let Some(selected) = &self.selected_thread
                    && !self.threads.iter().any(|t| &t.id == selected)
                {
                    self.selected_thread = None;
                }
                false
            }
            Event::ThreadRenamed { id, name } => {
                if let Some(thread) = self.threads.iter_mut().find(|t| t.id == id) {
                    thread.title = name;
                }
                self.notice = Some("Thread renamed".into());
                false
            }
            Event::ThreadArchived(id) => {
                self.archiving.remove(&id);
                self.threads.retain(|t| t.id != id);
                self.thread_meta.remove(&id);
                self.transcripts.remove(&id);
                let prev_pins = self.prefs.pinned.len();
                self.prefs.pinned.retain(|p| p != &id);
                if self.selected_thread.as_deref() == Some(id.as_str()) {
                    self.selected_thread = None;
                }
                self.notice = Some("Thread archived".into());
                self.prefs.pinned.len() != prev_pins
            }
            Event::ThreadArchiveFailed(id, message) => {
                self.archiving.remove(&id);
                self.notice = Some(format!("Could not archive thread: {message}"));
                false
            }
            Event::Notice(msg) => {
                self.notice = Some(msg);
                false
            }
            Event::Disconnected(reason) => {
                self.loading_threads = false;
                self.archiving.clear();
                self.connection = ConnectionState::Disconnected(reason);
                false
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thread(id: &str, title: &str, cwd: Option<&str>) -> ThreadSummary {
        ThreadSummary {
            id: id.into(),
            title: title.into(),
            cwd: cwd.map(PathBuf::from),
        }
    }

    #[test]
    fn rename_commit_trims_and_rejects_empty_or_unchanged() {
        assert_eq!(
            resolve_rename_commit("   ", "Old"),
            RenameCommit::RejectEmpty
        );
        assert_eq!(resolve_rename_commit("Old", "Old"), RenameCommit::Noop);
        assert_eq!(
            resolve_rename_commit("  New Title  ", "Old"),
            RenameCommit::Commit("New Title".into())
        );
    }

    #[test]
    fn sidebar_model_separates_pins_groups_projects_scope_and_search() {
        let mut state = AppState::new(Preferences::default(), None);
        state.prefs.projects.push(PathBuf::from("C:/work/empty"));
        state.prefs.pinned.push("t2".into());
        state.threads = vec![
            thread("t1", "Fix sidebar layout", Some("C:/work/alpha")),
            thread("t2", "Pinned architecture", Some("C:/work/alpha")),
            thread("t3", "Rust tests", Some("C:/work/beta")),
            thread("t4", "Quick scratch", None),
        ];

        let model = state.sidebar_model();
        assert_eq!(model.total_matches, 4);
        assert_eq!(model.pinned.len(), 1);
        assert_eq!(model.pinned[0].id, "t2");
        assert_eq!(model.projects.len(), 4);

        // Project scoping limits both pinned and project sections.
        state.scoped_project_key = Some(project_key(Path::new("C:/work/beta")));
        let scoped = state.sidebar_model();
        assert_eq!(scoped.total_matches, 1);
        assert_eq!(scoped.scoped_project_name.as_deref(), Some("beta"));
        assert!(scoped.pinned.is_empty());

        state.scoped_project_key = None;
        state.search_query = "ARCHITECTURE".into();
        let filtered = state.sidebar_model();
        assert_eq!(filtered.total_matches, 1);
        assert_eq!(filtered.pinned.len(), 1);
        assert!(filtered.projects.is_empty());
    }

    #[test]
    fn folder_dot_prioritizes_attention_over_failed_working_and_unread() {
        assert_eq!(resolve_folder_dot([ThreadStatus::Settled]), None);
        assert_eq!(
            resolve_folder_dot([ThreadStatus::Unread, ThreadStatus::Working]),
            Some(FolderDot::Working)
        );
        assert_eq!(
            resolve_folder_dot([ThreadStatus::Working, ThreadStatus::Failed]),
            Some(FolderDot::Failed)
        );
        assert_eq!(
            resolve_folder_dot([ThreadStatus::Failed, ThreadStatus::Attention]),
            Some(FolderDot::Attention)
        );
    }

    #[test]
    fn history_navigation_and_keyboard_stepping_work_deterministically() {
        let mut state = AppState::new(Preferences::default(), None);
        state.threads = vec![
            thread("a", "Alpha", Some("C:/p")),
            thread("b", "Beta", Some("C:/p")),
        ];
        assert!(!state.can_go_back());
        assert!(state.step_thread_selection(1));
        assert_eq!(state.selected_thread.as_deref(), Some("a"));
        assert!(state.step_thread_selection(1));
        assert_eq!(state.selected_thread.as_deref(), Some("b"));
        assert!(state.can_go_back());
        assert!(state.go_back());
        assert_eq!(state.selected_thread.as_deref(), Some("a"));
        assert!(state.can_go_forward());
        assert!(state.go_forward());
        assert_eq!(state.selected_thread.as_deref(), Some("b"));
    }

    #[test]
    fn archive_event_removes_thread_pin_and_clears_selection() {
        let mut state = AppState::new(Preferences::default(), None);
        state.threads = vec![thread("a", "First", None), thread("b", "Second", None)];
        state.prefs.pinned.push("a".into());
        state.selected_thread = Some("a".into());
        state.archiving.insert("a".into());

        let dirty = state.apply_event(Event::ThreadArchived("a".into()));
        assert!(dirty);
        assert!(state.selected_thread.is_none());
        assert!(state.archiving.is_empty());
        assert_eq!(state.threads.len(), 1);
        assert!(!state.is_pinned("a"));
    }

    #[test]
    fn sidebar_resize_bounds_and_collapse_threshold_match_t3_rules() {
        assert_eq!(clamp_sidebar_width(100.0), SIDEBAR_MIN_WIDTH);
        assert_eq!(clamp_sidebar_width(500.0), SIDEBAR_MAX_WIDTH);
        assert_eq!(clamp_sidebar_width(280.4), 280);
        assert!(should_collapse_sidebar_drag(150.0));
        assert!(!should_collapse_sidebar_drag(220.0));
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
}
