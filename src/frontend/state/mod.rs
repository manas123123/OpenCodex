//! Pure, GPUI-independent state model shared identically by both the live app
//! (`--new-app`) and the isolated fixture preview (`--preview`).
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/chat/ChatHeader.tsx` (`resolveRenameCommit`)
//! - `apps/web/src/components/sidebar/SidebarProjectFolderHeader.tsx` (`resolveSidebarFolderDot`)

pub(crate) mod preferences;

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use crate::codex::{Event, ThreadSummary};

pub(crate) use preferences::{
    MAX_SIDEBAR_LABELS, Preferences, SIDEBAR_DEFAULT_WIDTH, SIDEBAR_LABEL_COLORS,
    SIDEBAR_OVERLAY_BREAKPOINT, SidebarLabel, SidebarSort, UI_SCALE_DEFAULT, UI_SCALE_MAX,
    UI_SCALE_MIN, UI_SCALE_STEP, clamp_sidebar_width, should_collapse_sidebar_drag, step_ui_scale,
    ui_rem_px,
};

use super::transcript::model::ThreadTranscript;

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

/// Stable display key for a project folder (slash- and case-normalized on Windows).
pub(crate) fn project_key(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let normalized = raw
        .strip_prefix("//?/UNC/")
        .map(|rest| format!("//{rest}"))
        .or_else(|| raw.strip_prefix("//?/").map(str::to_owned))
        .unwrap_or(raw);
    let is_windows_subpath = normalized.len() > 3 && normalized.as_bytes().get(1) == Some(&b':');
    let is_posix_subpath = normalized.len() > 1 && normalized.starts_with('/');
    let trimmed = if is_windows_subpath || is_posix_subpath {
        normalized.trim_end_matches('/')
    } else {
        normalized.as_str()
    };
    if cfg!(windows) {
        trimmed.to_ascii_lowercase()
    } else {
        trimmed.to_owned()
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

#[derive(Clone, Debug)]
pub(crate) struct OrgGroup<'a> {
    pub id: String,
    pub name: String,
    pub color_hex: Option<u32>,
    pub collapsed: bool,
    pub projects: Vec<ProjectGroup<'a>>,
    pub direct_threads: Vec<&'a ThreadSummary>,
    pub folder_dot: Option<FolderDot>,
    pub thread_count: usize,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct SidebarModel<'a> {
    pub pinned: Vec<&'a ThreadSummary>,
    pub groups: Vec<OrgGroup<'a>>,
    pub projects: Vec<ProjectGroup<'a>>,
    pub recents: Vec<&'a ThreadSummary>,
    pub total_matches: usize,
    pub scoped_project_name: Option<String>,
    pub hidden_project_count: usize,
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

    pub(crate) fn set_sidebar_sort(&mut self, sort: SidebarSort) -> bool {
        if self.prefs.sidebar_sort == sort {
            return false;
        }
        self.prefs.sidebar_sort = sort;
        true
    }

    pub(crate) fn create_label(&mut self, name: &str, color_hex: Option<u32>) -> Option<String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return None;
        }
        if self.prefs.sidebar_labels.len() >= MAX_SIDEBAR_LABELS {
            self.notice = Some(format!("Maximum of {MAX_SIDEBAR_LABELS} groups reached"));
            return None;
        }
        let mut seq = self.prefs.sidebar_labels.len() + 1;
        let id = loop {
            let candidate = format!("lbl-{seq}");
            if !self.prefs.sidebar_labels.iter().any(|l| l.id == candidate) {
                break candidate;
            }
            seq += 1;
        };
        let color = color_hex.or_else(|| {
            SIDEBAR_LABEL_COLORS
                .get(seq % SIDEBAR_LABEL_COLORS.len())
                .copied()
        });
        self.prefs.sidebar_labels.push(SidebarLabel {
            id: id.clone(),
            name: trimmed.to_owned(),
            color_hex: color,
            collapsed: false,
        });
        Some(id)
    }

    pub(crate) fn rename_label(&mut self, id: &str, next: &str) -> RenameCommit {
        let Some(label) = self.prefs.sidebar_labels.iter_mut().find(|l| l.id == id) else {
            return RenameCommit::Noop;
        };
        let outcome = resolve_rename_commit(next, &label.name);
        if let RenameCommit::Commit(ref name) = outcome {
            label.name = name.clone();
        }
        outcome
    }

    /// Deletes a custom organizational label without deleting any underlying project or thread.
    pub(crate) fn delete_label(&mut self, id: &str) -> bool {
        let prev = self.prefs.sidebar_labels.len();
        self.prefs.sidebar_labels.retain(|l| l.id != id);
        if self.prefs.sidebar_labels.len() == prev {
            return false;
        }
        self.prefs.project_groups.retain(|_, lid| lid != id);
        self.prefs.thread_groups.retain(|_, lid| lid != id);
        self.prefs.thread_order.remove(&format!("__group__:{id}"));
        true
    }

    pub(crate) fn toggle_label_collapsed(&mut self, id: &str) -> bool {
        let Some(label) = self.prefs.sidebar_labels.iter_mut().find(|l| l.id == id) else {
            return false;
        };
        label.collapsed = !label.collapsed;
        true
    }

    pub(crate) fn cycle_label_color(&mut self, id: &str) -> bool {
        let Some(label) = self.prefs.sidebar_labels.iter_mut().find(|l| l.id == id) else {
            return false;
        };
        let next_idx = label
            .color_hex
            .and_then(|cur| SIDEBAR_LABEL_COLORS.iter().position(|c| *c == cur))
            .map_or(0, |idx| (idx + 1) % SIDEBAR_LABEL_COLORS.len());
        label.color_hex = Some(SIDEBAR_LABEL_COLORS[next_idx]);
        true
    }

    pub(crate) fn reorder_labels(&mut self, from_id: &str, to_id: &str) -> bool {
        if from_id == to_id {
            return false;
        }
        let Some(from_idx) = self
            .prefs
            .sidebar_labels
            .iter()
            .position(|l| l.id == from_id)
        else {
            return false;
        };
        let Some(to_idx) = self.prefs.sidebar_labels.iter().position(|l| l.id == to_id) else {
            return false;
        };
        let item = self.prefs.sidebar_labels.remove(from_idx);
        self.prefs.sidebar_labels.insert(to_idx, item);
        true
    }

    pub(crate) fn move_label_by(&mut self, id: &str, delta: isize) -> bool {
        let Some(idx) = self.prefs.sidebar_labels.iter().position(|l| l.id == id) else {
            return false;
        };
        let max_idx = self.prefs.sidebar_labels.len().saturating_sub(1) as isize;
        let next = (idx as isize + delta).clamp(0, max_idx) as usize;
        if next == idx {
            return false;
        }
        let item = self.prefs.sidebar_labels.remove(idx);
        self.prefs.sidebar_labels.insert(next, item);
        true
    }

    pub(crate) fn assign_project_to_label(
        &mut self,
        project_key: &str,
        label_id: Option<String>,
    ) -> bool {
        if let Some(lid) = &label_id
            && !self.prefs.sidebar_labels.iter().any(|l| &l.id == lid)
        {
            return false;
        }
        match label_id {
            Some(lid) => {
                self.prefs
                    .project_groups
                    .insert(project_key.to_owned(), lid)
                    .as_deref()
                    != self
                        .prefs
                        .project_groups
                        .get(project_key)
                        .map(String::as_str)
            }
            None => self.prefs.project_groups.remove(project_key).is_some(),
        }
    }

    pub(crate) fn assign_thread_to_label(
        &mut self,
        thread_id: &str,
        label_id: Option<String>,
    ) -> bool {
        if let Some(lid) = &label_id
            && !self.prefs.sidebar_labels.iter().any(|l| &l.id == lid)
        {
            return false;
        }
        match label_id {
            Some(lid) => {
                self.prefs
                    .thread_groups
                    .insert(thread_id.to_owned(), lid)
                    .as_deref()
                    != self.prefs.thread_groups.get(thread_id).map(String::as_str)
            }
            None => self.prefs.thread_groups.remove(thread_id).is_some(),
        }
    }

    pub(crate) fn reorder_project(
        &mut self,
        dragged_key: &str,
        target_key: &str,
        target_label: Option<Option<String>>,
    ) -> bool {
        let mut changed = match target_label {
            Some(label_id) => self.assign_project_to_label(dragged_key, label_id),
            None => false,
        };
        if dragged_key == target_key {
            return changed;
        }
        // Snapshot current project key order so reordering stays stable.
        let mut order = self.prefs.project_order.clone();
        for (key, _, _) in self.known_projects() {
            if !order.contains(&key) {
                order.push(key);
            }
        }
        order.retain(|k| k != dragged_key);
        let insert_at = order
            .iter()
            .position(|k| k == target_key)
            .unwrap_or(order.len());
        order.insert(insert_at, dragged_key.to_owned());
        order.truncate(64);
        if self.prefs.project_order != order {
            self.prefs.project_order = order;
            self.prefs.sidebar_sort = SidebarSort::Manual;
            changed = true;
        }
        changed
    }

    pub(crate) fn reorder_thread(
        &mut self,
        dragged_id: &str,
        target_id: &str,
        container_key: &str,
        target_label: Option<Option<String>>,
    ) -> bool {
        let mut changed = match target_label {
            Some(label_id) => self.assign_thread_to_label(dragged_id, label_id),
            None => false,
        };
        if dragged_id == target_id {
            return changed;
        }
        let mut order = self
            .prefs
            .thread_order
            .get(container_key)
            .cloned()
            .unwrap_or_default();
        if !order.iter().any(|id| id == target_id) {
            for t in &self.threads {
                if !order.contains(&t.id) {
                    order.push(t.id.clone());
                }
            }
        }
        order.retain(|id| id != dragged_id);
        let insert_at = order
            .iter()
            .position(|id| id == target_id)
            .unwrap_or(order.len());
        order.insert(insert_at, dragged_id.to_owned());
        if self.prefs.thread_order.get(container_key) != Some(&order) {
            self.prefs
                .thread_order
                .insert(container_key.to_owned(), order);
            self.prefs.sidebar_sort = SidebarSort::Manual;
            changed = true;
        }
        changed
    }

    fn sort_threads(&self, container_key: &str, threads: &mut [&ThreadSummary]) {
        match self.prefs.sidebar_sort {
            SidebarSort::Recent => {}
            SidebarSort::Alphabetical => {
                threads.sort_by(|a, b| {
                    a.title
                        .to_ascii_lowercase()
                        .cmp(&b.title.to_ascii_lowercase())
                        .then_with(|| a.id.cmp(&b.id))
                });
            }
            SidebarSort::Manual => {
                if let Some(order) = self.prefs.thread_order.get(container_key) {
                    let rank = |id: &str| {
                        order
                            .iter()
                            .position(|existing| existing == id)
                            .unwrap_or(usize::MAX)
                    };
                    threads.sort_by_key(|t| rank(&t.id));
                }
            }
        }
    }

    fn sort_projects(&self, projects: &mut [ProjectGroup<'_>]) {
        match self.prefs.sidebar_sort {
            SidebarSort::Recent => {
                projects.sort_by_key(|p| p.key == "__unassigned__");
            }
            SidebarSort::Alphabetical => {
                projects.sort_by(|a, b| {
                    (a.key == "__unassigned__")
                        .cmp(&(b.key == "__unassigned__"))
                        .then_with(|| {
                            a.name
                                .to_ascii_lowercase()
                                .cmp(&b.name.to_ascii_lowercase())
                        })
                });
            }
            SidebarSort::Manual => {
                let order = &self.prefs.project_order;
                projects.sort_by_key(|p| {
                    let unassigned = p.key == "__unassigned__";
                    let rank = order
                        .iter()
                        .position(|existing| existing == &p.key)
                        .unwrap_or(usize::MAX);
                    (unassigned, rank)
                });
            }
        }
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
        // Re-adding a previously hidden project restores it cleanly.
        self.prefs.hidden_projects.retain(|h| h != &key);
        self.prefs.project = Some(path.clone());
        self.active_project = Some(path);
        self.navigate_to(None);
        true
    }

    pub(crate) fn effective_project_name(&self, key: &str, path: Option<&Path>) -> String {
        if let Some(custom) = self.prefs.project_display_names.get(key)
            && !custom.trim().is_empty()
        {
            return custom.clone();
        }
        path.map(project_display_name)
            .unwrap_or_else(|| "Other chats".into())
    }

    pub(crate) fn set_project_display_name(&mut self, key: &str, next: &str) -> bool {
        let trimmed = next.trim();
        if trimmed.is_empty() {
            return self.prefs.project_display_names.remove(key).is_some();
        }
        if self
            .prefs
            .project_display_names
            .get(key)
            .map(String::as_str)
            == Some(trimmed)
        {
            return false;
        }
        self.prefs
            .project_display_names
            .insert(key.to_owned(), trimmed.to_owned());
        true
    }

    pub(crate) fn is_project_hidden(&self, key: &str) -> bool {
        self.prefs.hidden_projects.iter().any(|h| h == key)
    }

    /// Hides a project from the automatic Projects section without deleting files or chats.
    pub(crate) fn hide_project(&mut self, key: &str) -> bool {
        if self.is_project_hidden(key) {
            return false;
        }
        if self.prefs.hidden_projects.len() >= 64 {
            return false;
        }
        self.prefs.hidden_projects.push(key.to_owned());
        if self.scoped_project_key.as_deref() == Some(key) {
            self.scoped_project_key = None;
        }
        true
    }

    pub(crate) fn restore_project(&mut self, key: &str) -> bool {
        let prev = self.prefs.hidden_projects.len();
        self.prefs.hidden_projects.retain(|h| h != key);
        self.prefs.hidden_projects.len() != prev
    }

    pub(crate) fn restore_all_hidden_projects(&mut self) -> bool {
        if self.prefs.hidden_projects.is_empty() {
            return false;
        }
        self.prefs.hidden_projects.clear();
        true
    }

    pub(crate) fn collapse_all_projects(&mut self) -> bool {
        let mut changed = false;
        for (key, _, _) in self.known_projects() {
            if !self.is_project_collapsed(&key) {
                self.prefs.collapsed_projects.push(key.clone());
                changed = true;
            }
            for label in &self.prefs.sidebar_labels {
                let scoped = format!("{}::{key}", label.id);
                if !self.is_project_collapsed(&scoped) {
                    self.prefs.collapsed_projects.push(scoped);
                    changed = true;
                }
            }
        }
        changed
    }

    pub(crate) fn toggle_projects_section_collapsed(&mut self) -> bool {
        self.prefs.projects_section_collapsed = !self.prefs.projects_section_collapsed;
        true
    }

    pub(crate) fn toggle_recents_section_collapsed(&mut self) -> bool {
        self.prefs.recents_section_collapsed = !self.prefs.recents_section_collapsed;
        true
    }

    pub(crate) fn toggle_pinned_section_collapsed(&mut self) -> bool {
        let next = !self.prefs.pinned_section_collapsed;
        self.prefs.pinned_section_collapsed = next;
        self.pinned_collapsed = next;
        true
    }

    /// Returns all known project `(key, display_name, path)` entries for menus.
    pub(crate) fn known_projects(&self) -> Vec<(String, String, PathBuf)> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for path in &self.prefs.projects {
            let key = project_key(path);
            if seen.insert(key.clone()) {
                let name = self.effective_project_name(&key, Some(path));
                out.push((key, name, path.clone()));
            }
        }
        for thread in &self.threads {
            if let Some(path) = &thread.cwd {
                let key = project_key(path);
                if seen.insert(key.clone()) {
                    let name = self.effective_project_name(&key, Some(path));
                    out.push((key, name, path.clone()));
                }
            }
        }
        out
    }

    /// Derives non-exclusive built-in collections (`Pinned`, `Projects`, `Recents`)
    /// alongside user-defined custom collections (`groups`).
    ///
    /// - Pinning never removes a thread from `Projects`, `Recents`, or custom collections.
    /// - Adding a project or thread to a custom collection adds a reference while
    ///   keeping it eligible in `Projects` and `Recents`.
    /// - Each item belongs to at most one custom collection by default.
    pub(crate) fn sidebar_model(&self) -> SidebarModel<'_> {
        let query = self.search_query.trim().to_ascii_lowercase();
        let scope = self.scoped_project_key.as_deref();
        let matches_thread = |t: &ThreadSummary| {
            let proj_name_ok = !query.is_empty()
                && t.cwd.as_deref().is_some_and(|cwd| {
                    let pk = project_key(cwd);
                    self.effective_project_name(&pk, Some(cwd))
                        .to_ascii_lowercase()
                        .contains(&query)
                });
            let text_ok =
                query.is_empty() || t.title.to_ascii_lowercase().contains(&query) || proj_name_ok;
            let scope_ok = scope.is_none_or(|wanted| {
                t.cwd
                    .as_deref()
                    .is_some_and(|cwd| project_key(cwd) == wanted)
            });
            text_ok && scope_ok
        };

        let valid_labels: HashSet<&str> = self
            .prefs
            .sidebar_labels
            .iter()
            .map(|l| l.id.as_str())
            .collect();

        // Collect all known workspace projects (key -> (path, name, threads)).
        let mut all_proj_order: Vec<String> = Vec::new();
        let mut all_proj_map: HashMap<String, (Option<PathBuf>, String, Vec<&ThreadSummary>)> =
            HashMap::new();
        let mut hidden_project_count = 0usize;

        for path in &self.prefs.projects {
            let key = project_key(path);
            if scope.is_some_and(|wanted| wanted != key) {
                continue;
            }
            let name = self.effective_project_name(&key, Some(path));
            if !query.is_empty() && !name.to_ascii_lowercase().contains(&query) {
                continue;
            }
            all_proj_map.entry(key.clone()).or_insert_with(|| {
                all_proj_order.push(key);
                (Some(path.clone()), name, Vec::new())
            });
        }

        let mut pinned: Vec<&ThreadSummary> = Vec::new();
        let mut recents: Vec<&ThreadSummary> = Vec::new();
        let mut direct_group_threads: HashMap<String, Vec<&ThreadSummary>> = HashMap::new();
        let mut total_matches = 0usize;

        for thread in &self.threads {
            if !matches_thread(thread) {
                continue;
            }
            total_matches += 1;
            recents.push(thread);

            if self.is_pinned(&thread.id) {
                pinned.push(thread);
            }

            if let Some(lid) = self.prefs.thread_groups.get(&thread.id)
                && valid_labels.contains(lid.as_str())
            {
                direct_group_threads
                    .entry(lid.clone())
                    .or_default()
                    .push(thread);
            }

            if let Some(cwd) = &thread.cwd {
                let key = project_key(cwd);
                let name = self.effective_project_name(&key, Some(cwd));
                let entry = all_proj_map.entry(key.clone()).or_insert_with(|| {
                    all_proj_order.push(key);
                    (Some(cwd.clone()), name, Vec::new())
                });
                entry.2.push(thread);
            }
        }

        // Recents stays in backend recency order; cap to 15 when not searching.
        if query.is_empty() {
            recents.truncate(15);
        }
        self.sort_threads("__pinned__", &mut pinned);

        let scoped_project_name = scope.and_then(|wanted| {
            self.known_projects()
                .into_iter()
                .find(|(k, _, _)| k == wanted)
                .map(|(_, name, _)| name)
        });

        // Build automatic Projects section (non-hidden projects, regardless of custom collection).
        let mut builtin_projects: Vec<ProjectGroup<'_>> = Vec::new();
        for key in &all_proj_order {
            if self.is_project_hidden(key) {
                hidden_project_count += 1;
                continue;
            }
            let Some((path, name, mut threads)) = all_proj_map.get(key).cloned() else {
                continue;
            };
            self.sort_threads(key, &mut threads);
            let collapsed = query.is_empty() && self.is_project_collapsed(key);
            let folder_dot = if collapsed {
                resolve_folder_dot(threads.iter().map(|t| self.meta(&t.id).status))
            } else {
                None
            };
            builtin_projects.push(ProjectGroup {
                key: key.clone(),
                path,
                name,
                threads,
                collapsed,
                folder_dot,
            });
        }
        self.sort_projects(&mut builtin_projects);

        // Build custom collections with referenced projects + standalone threads.
        let mut groups = Vec::new();
        for label in &self.prefs.sidebar_labels {
            let mut projects = Vec::new();
            for key in &all_proj_order {
                if self.prefs.project_groups.get(key).map(String::as_str) != Some(label.id.as_str())
                {
                    continue;
                }
                let Some((path, name, mut threads)) = all_proj_map.get(key).cloned() else {
                    continue;
                };
                self.sort_threads(key, &mut threads);
                let scoped_collapse_key = format!("{}::{key}", label.id);
                let collapsed = query.is_empty() && self.is_project_collapsed(&scoped_collapse_key);
                let folder_dot = if collapsed {
                    resolve_folder_dot(threads.iter().map(|t| self.meta(&t.id).status))
                } else {
                    None
                };
                projects.push(ProjectGroup {
                    key: key.clone(),
                    path,
                    name,
                    threads,
                    collapsed,
                    folder_dot,
                });
            }
            self.sort_projects(&mut projects);

            let mut direct_threads = direct_group_threads.remove(&label.id).unwrap_or_default();
            self.sort_threads(&format!("__group__:{}", label.id), &mut direct_threads);
            let has_content = !projects.is_empty() || !direct_threads.is_empty();
            if (!query.is_empty() || scope.is_some()) && !has_content {
                continue;
            }
            let thread_count: usize =
                direct_threads.len() + projects.iter().map(|p| p.threads.len()).sum::<usize>();
            let collapsed = query.is_empty() && label.collapsed;
            let folder_dot = if collapsed {
                let statuses = direct_threads
                    .iter()
                    .chain(projects.iter().flat_map(|p| p.threads.iter()))
                    .map(|t| self.meta(&t.id).status);
                resolve_folder_dot(statuses)
            } else {
                None
            };
            groups.push(OrgGroup {
                id: label.id.clone(),
                name: label.name.clone(),
                color_hex: label.color_hex,
                collapsed,
                projects,
                direct_threads,
                folder_dot,
                thread_count,
            });
        }

        SidebarModel {
            pinned,
            groups,
            projects: builtin_projects,
            recents,
            total_matches,
            scoped_project_name,
            hidden_project_count,
        }
    }

    /// Ordered, deduplicated visible thread IDs for Up/Down keyboard navigation.
    pub(crate) fn visible_thread_ids(&self) -> Vec<String> {
        let model = self.sidebar_model();
        let mut seen = HashSet::new();
        let mut ids = Vec::new();
        let mut push = |id: &str| {
            if seen.insert(id.to_owned()) {
                ids.push(id.to_owned());
            }
        };
        if !self.prefs.pinned_section_collapsed {
            for t in &model.pinned {
                push(&t.id);
            }
        }
        for org in &model.groups {
            if !org.collapsed {
                for project in &org.projects {
                    if !project.collapsed {
                        for t in &project.threads {
                            push(&t.id);
                        }
                    }
                }
                for t in &org.direct_threads {
                    push(&t.id);
                }
            }
        }
        if !self.prefs.projects_section_collapsed {
            for group in &model.projects {
                if !group.collapsed {
                    for t in &group.threads {
                        push(&t.id);
                    }
                }
            }
        }
        if !self.prefs.recents_section_collapsed {
            for t in &model.recents {
                push(&t.id);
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
                let removed_group = self.prefs.thread_groups.remove(&id).is_some();
                for list in self.prefs.thread_order.values_mut() {
                    list.retain(|existing| existing != &id);
                }
                if self.selected_thread.as_deref() == Some(id.as_str()) {
                    self.selected_thread = None;
                }
                self.notice = Some("Thread archived".into());
                self.prefs.pinned.len() != prev_pins || removed_group
            }
            Event::ThreadArchiveFailed(id, message) => {
                self.archiving.remove(&id);
                self.notice = Some(format!("Could not archive thread: {message}"));
                false
            }
            Event::Notice(msg) => {
                self.loading_threads = false;
                self.notice = Some(msg);
                false
            }
            Event::Disconnected(reason) => {
                self.loading_threads = false;
                self.archiving.clear();
                self.connection = ConnectionState::Disconnected(reason);
                false
            }
            // Phase 2 integration events: matched exhaustively (no wildcard `_`) so new
            // `codex::Event` variants force an explicit decision. Debug builds log the
            // variant name only (never payloads, prompts, tokens, or secrets).
            other => {
                let variant = match other {
                    Event::CommandOutput { .. } => "CommandOutput",
                    Event::LibraryChanged(_) => "LibraryChanged",
                    Event::Library { .. } => "Library",
                    Event::Models(_) => "Models",
                    Event::WorkspaceSettings(_, _) => "WorkspaceSettings",
                    Event::Approval(_) => "Approval",
                    Event::ApprovalResolved(_) => "ApprovalResolved",
                    Event::ApprovalRejected(_) => "ApprovalRejected",
                    Event::RateLimits(_) => "RateLimits",
                    Event::AccountTokens(_) => "AccountTokens",
                    Event::ThreadTokens { .. } => "ThreadTokens",
                    Event::History { .. } => "History",
                    Event::HistoryFailed { .. } => "HistoryFailed",
                    Event::TurnAccepted { .. } => "TurnAccepted",
                    Event::SendRejected(_) => "SendRejected",
                    Event::ReviewAccepted { .. } => "ReviewAccepted",
                    Event::ReviewRejected(_) => "ReviewRejected",
                    Event::ActivityOutput { .. } => "ActivityOutput",
                    Event::Delta { .. } => "Delta",
                    Event::AgentMessage { .. } => "AgentMessage",
                    Event::TurnFinished { .. } => "TurnFinished",
                    Event::InterruptAccepted { .. } => "InterruptAccepted",
                    Event::InterruptFailed { .. } => "InterruptFailed",
                    Event::AccountStatus(_) => "AccountStatus",
                    Event::LoginStarted(_) => "LoginStarted",
                    Event::LoginCompleted { .. } => "LoginCompleted",
                    Event::LoggedOut(_) => "LoggedOut",
                    Event::Connected
                    | Event::Threads(_)
                    | Event::ThreadRenamed { .. }
                    | Event::ThreadArchived(_)
                    | Event::ThreadArchiveFailed(_, _)
                    | Event::Notice(_)
                    | Event::Disconnected(_) => unreachable!("handled above"),
                };
                #[cfg(debug_assertions)]
                eprintln!("[frontend] deferred Phase 2 codex::Event::{variant}");
                let _ = variant;
                false
            }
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
    fn deferred_phase2_events_leave_state_and_prefs_unchanged() {
        let mut state = AppState::new(Preferences::default(), None);
        let before_prefs = state.prefs.clone();
        let before_conn = state.connection.clone();
        for ev in [
            Event::Models(Ok(Vec::new())),
            Event::AccountTokens(Ok(Some(42))),
            Event::Delta {
                item_id: "i1".into(),
                thread_id: "t1".into(),
                turn_id: "u1".into(),
                text: "tok".into(),
            },
            Event::TurnFinished {
                thread_id: "t1".into(),
                turn_id: "u1".into(),
                status: crate::codex::TurnStatus::Completed,
                duration_ms: Some(100),
            },
        ] {
            assert!(!state.apply_event(ev));
        }
        assert_eq!(state.prefs, before_prefs);
        assert_eq!(state.connection, before_conn);
        assert!(state.threads.is_empty());
        assert!(state.notice.is_none());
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
        // Non-exclusive built-ins: pinned thread stays in Projects & Recents.
        assert_eq!(model.projects.len(), 3); // empty, alpha, beta (unassigned goes to Recents only)
        assert_eq!(model.recents.len(), 4);

        // Project scoping limits pinned, Projects, and Recents.
        state.scoped_project_key = Some(project_key(Path::new("C:/work/beta")));
        let scoped = state.sidebar_model();
        assert_eq!(scoped.total_matches, 1);
        assert_eq!(scoped.scoped_project_name.as_deref(), Some("beta"));
        assert!(scoped.pinned.is_empty());
        assert_eq!(scoped.recents.len(), 1);

        state.scoped_project_key = None;
        state.search_query = "ARCHITECTURE".into();
        let filtered = state.sidebar_model();
        assert_eq!(filtered.total_matches, 1);
        assert_eq!(filtered.pinned.len(), 1);
        assert_eq!(filtered.projects.len(), 1); // alpha stays visible because t2 matches
        assert_eq!(filtered.recents.len(), 1);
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
    fn org_labels_hierarchy_delete_and_backend_refresh_preserve_metadata() {
        let mut state = AppState::new(Preferences::default(), None);
        state.threads = vec![
            thread("t1", "Zebra task", Some("C:/work/beta")),
            thread("t2", "Alpha task", Some("C:/work/alpha")),
            thread("t3", "Direct note", None),
        ];

        let core_id = state.create_label("Core", Some(0x60A5_FAFF)).unwrap();
        let ops_id = state.create_label("Ops", None).unwrap();
        assert_eq!(state.prefs.sidebar_labels.len(), 2);

        let beta_key = project_key(Path::new("C:/work/beta"));
        assert!(state.assign_project_to_label(&beta_key, Some(core_id.clone())));
        assert!(state.assign_thread_to_label("t3", Some(core_id.clone())));

        let model = state.sidebar_model();
        assert_eq!(model.groups.len(), 2);
        assert_eq!(model.groups[0].projects.len(), 1);
        assert_eq!(model.groups[0].projects[0].key, beta_key);
        assert_eq!(model.groups[0].direct_threads.len(), 1);
        assert_eq!(model.groups[0].direct_threads[0].id, "t3");
        // Reference semantics: beta remains in built-in Projects and t3 remains in Recents!
        assert_eq!(model.projects.len(), 2);
        assert_eq!(model.recents.len(), 3);

        // Moving between custom collections transfers membership rather than duplicating.
        assert!(state.assign_project_to_label(&beta_key, Some(ops_id.clone())));
        let transferred = state.sidebar_model();
        assert!(transferred.groups[0].projects.is_empty());
        assert_eq!(transferred.groups[1].projects.len(), 1);
        assert_eq!(transferred.projects.len(), 2);
        assert!(state.assign_project_to_label(&beta_key, Some(core_id.clone())));

        // Backend refresh keeps all local org metadata intact.
        state.apply_event(Event::Threads(state.threads.clone()));
        assert_eq!(state.prefs.sidebar_labels.len(), 2);
        assert_eq!(
            state
                .prefs
                .project_groups
                .get(&beta_key)
                .map(String::as_str),
            Some(core_id.as_str())
        );
        assert_eq!(
            state.prefs.thread_groups.get("t3").map(String::as_str),
            Some(core_id.as_str())
        );

        // Reorder groups.
        assert!(state.reorder_labels(&ops_id, &core_id));
        assert_eq!(state.prefs.sidebar_labels[0].id, ops_id);

        // Deleting a label removes metadata only without deleting projects/threads.
        assert!(state.delete_label(&core_id));
        assert_eq!(state.threads.len(), 3);
        let after = state.sidebar_model();
        assert_eq!(after.groups.len(), 1);
        assert_eq!(after.projects.len(), 2);
        assert_eq!(after.recents.len(), 3);
    }

    #[test]
    fn windows_path_normalization_hide_restore_and_display_names() {
        let k1 = project_key(Path::new(r"C:\Work\Alpha\"));
        let k2 = project_key(Path::new("c:/work/alpha"));
        let k3 = project_key(Path::new("c:/work/alpha2"));
        #[cfg(windows)]
        assert_eq!(k1, k2);
        assert_ne!(k2, k3);

        let mut state = AppState::new(Preferences::default(), None);
        state.threads = vec![
            thread("t1", "Chat 1", Some("C:/work/alpha")),
            thread("t2", "Chat 2", Some("C:/work/beta")),
        ];
        let alpha = project_key(Path::new("C:/work/alpha"));
        assert!(state.set_project_display_name(&alpha, "Alpha Main"));
        assert_eq!(
            state.effective_project_name(&alpha, Some(Path::new("C:/work/alpha"))),
            "Alpha Main"
        );
        assert!(state.hide_project(&alpha));
        let hidden = state.sidebar_model();
        assert_eq!(hidden.hidden_project_count, 1);
        assert_eq!(hidden.projects.len(), 1);
        assert_eq!(hidden.recents.len(), 2); // hiding project never deletes chats
        assert!(state.collapse_all_projects());
        assert!(state.restore_all_hidden_projects());
        assert_eq!(state.sidebar_model().projects.len(), 2);
    }

    #[test]
    fn sidebar_sorting_and_manual_reorder_modes() {
        let mut state = AppState::new(Preferences::default(), None);
        state.threads = vec![
            thread("t1", "Zulu", Some("C:/work/proj")),
            thread("t2", "Alpha", Some("C:/work/proj")),
            thread("t3", "Mango", Some("C:/work/proj")),
        ];
        let pkey = project_key(Path::new("C:/work/proj"));

        // Recent keeps backend order.
        state.set_sidebar_sort(SidebarSort::Recent);
        let recent_ids: Vec<_> = state.sidebar_model().projects[0]
            .threads
            .iter()
            .map(|t| t.id.as_str())
            .collect();
        assert_eq!(recent_ids, vec!["t1", "t2", "t3"]);

        // Alphabetical sorts case-insensitively.
        state.set_sidebar_sort(SidebarSort::Alphabetical);
        let alpha_ids: Vec<_> = state.sidebar_model().projects[0]
            .threads
            .iter()
            .map(|t| t.id.as_str())
            .collect();
        assert_eq!(alpha_ids, vec!["t2", "t3", "t1"]);

        // Manual drag-reorder puts t3 before t1 and switches sort to Manual.
        assert!(state.reorder_thread("t3", "t1", &pkey, Some(None)));
        assert_eq!(state.prefs.sidebar_sort, SidebarSort::Manual);
        let manual_ids: Vec<_> = state.sidebar_model().projects[0]
            .threads
            .iter()
            .map(|t| t.id.as_str())
            .collect();
        assert_eq!(manual_ids, vec!["t3", "t1", "t2"]);
    }

    #[test]
    fn project_key_strips_windows_verbatim_prefix() {
        let plain = project_key(Path::new(r"C:\Users\dev\OpenCodex"));
        let verbatim = project_key(Path::new(r"\\?\C:\Users\dev\OpenCodex"));
        assert_eq!(plain, verbatim);
        assert!(!verbatim.starts_with("//?/"));
    }
}
