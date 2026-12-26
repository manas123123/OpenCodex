//! Pure data model for Skills, Plugins & MCP extensions matching `crate::codex::library`.
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/settings/SettingsItemRow.tsx`
//! - `apps/web/src/components/settings/SettingsGroup.tsx`

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum ExtensionsTab {
    #[default]
    Skills,
    Plugins,
    Mcp,
}

impl ExtensionsTab {
    pub(crate) const ALL: [Self; 3] = [Self::Skills, Self::Plugins, Self::Mcp];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Skills => "Skills",
            Self::Plugins => "Plugins",
            Self::Mcp => "MCP Servers",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SkillEntry {
    pub id: String,
    pub name: String,
    pub description: String,
    pub path: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PluginEntry {
    pub id: String,
    pub name: String,
    pub marketplace: String,
    pub description: String,
    pub installed: bool,
    pub enabled: bool,
    pub requires_auth: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct McpServerEntry {
    pub id: String,
    pub name: String,
    pub auth_status: String,
    pub description: String,
    pub tools: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ExtensionsState {
    pub active_tab: ExtensionsTab,
    pub search_query: String,
    pub expanded_mcp_id: Option<String>,
    pub skills: Vec<SkillEntry>,
    pub plugins: Vec<PluginEntry>,
    pub mcp_servers: Vec<McpServerEntry>,
}

impl ExtensionsState {
    pub(crate) fn filtered_skills(&self) -> Vec<&SkillEntry> {
        let q = self.search_query.trim().to_ascii_lowercase();
        self.skills
            .iter()
            .filter(|s| {
                q.is_empty()
                    || s.name.to_ascii_lowercase().contains(&q)
                    || s.description.to_ascii_lowercase().contains(&q)
                    || s.path.to_ascii_lowercase().contains(&q)
            })
            .collect()
    }

    pub(crate) fn filtered_plugins(&self) -> Vec<&PluginEntry> {
        let q = self.search_query.trim().to_ascii_lowercase();
        self.plugins
            .iter()
            .filter(|p| {
                q.is_empty()
                    || p.name.to_ascii_lowercase().contains(&q)
                    || p.marketplace.to_ascii_lowercase().contains(&q)
                    || p.description.to_ascii_lowercase().contains(&q)
            })
            .collect()
    }

    pub(crate) fn filtered_mcp(&self) -> Vec<&McpServerEntry> {
        let q = self.search_query.trim().to_ascii_lowercase();
        self.mcp_servers
            .iter()
            .filter(|m| {
                q.is_empty()
                    || m.name.to_ascii_lowercase().contains(&q)
                    || m.description.to_ascii_lowercase().contains(&q)
                    || m.tools.iter().any(|t| t.to_ascii_lowercase().contains(&q))
            })
            .collect()
    }

    pub(crate) fn toggle_skill(&mut self, id: &str) -> Option<(String, bool)> {
        let entry = self.skills.iter_mut().find(|s| s.id == id)?;
        entry.enabled = !entry.enabled;
        Some((entry.name.clone(), entry.enabled))
    }

    pub(crate) fn install_plugin(&mut self, id: &str) -> Option<String> {
        let entry = self.plugins.iter_mut().find(|p| p.id == id)?;
        if entry.requires_auth || entry.installed {
            return None;
        }
        entry.installed = true;
        entry.enabled = true;
        Some(entry.name.clone())
    }

    pub(crate) fn uninstall_plugin(&mut self, id: &str) -> Option<String> {
        let entry = self.plugins.iter_mut().find(|p| p.id == id)?;
        if !entry.installed {
            return None;
        }
        entry.installed = false;
        entry.enabled = false;
        Some(entry.name.clone())
    }

    pub(crate) fn toggle_mcp_expanded(&mut self, id: &str) {
        if self.expanded_mcp_id.as_deref() == Some(id) {
            self.expanded_mcp_id = None;
        } else {
            self.expanded_mcp_id = Some(id.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_state() -> ExtensionsState {
        ExtensionsState {
            active_tab: ExtensionsTab::Skills,
            search_query: String::new(),
            expanded_mcp_id: None,
            skills: vec![
                SkillEntry {
                    id: "sk1".into(),
                    name: "TDD Loop".into(),
                    description: "Red-green-refactor workflow".into(),
                    path: "C:/skills/tdd/SKILL.md".into(),
                    enabled: true,
                },
                SkillEntry {
                    id: "sk2".into(),
                    name: "Code Review".into(),
                    description: "Audit modularity".into(),
                    path: "C:/skills/review/SKILL.md".into(),
                    enabled: false,
                },
            ],
            plugins: vec![
                PluginEntry {
                    id: "pl1".into(),
                    name: "GitHub".into(),
                    marketplace: "official".into(),
                    description: "Pull requests & issues".into(),
                    installed: true,
                    enabled: true,
                    requires_auth: false,
                },
                PluginEntry {
                    id: "pl2".into(),
                    name: "Linear".into(),
                    marketplace: "partners".into(),
                    description: "Issue tracker".into(),
                    installed: false,
                    enabled: false,
                    requires_auth: true,
                },
                PluginEntry {
                    id: "pl3".into(),
                    name: "Docs Search".into(),
                    marketplace: "official".into(),
                    description: "Local index lookup".into(),
                    installed: false,
                    enabled: false,
                    requires_auth: false,
                },
            ],
            mcp_servers: vec![McpServerEntry {
                id: "mcp1".into(),
                name: "filesystem".into(),
                auth_status: "Connected".into(),
                description: "Read-only workspace tools".into(),
                tools: vec!["read_file".into(), "list_dir".into()],
            }],
        }
    }

    #[test]
    fn search_filters_skills_plugins_and_mcp_tools() {
        let mut st = sample_state();
        st.search_query = "tdd".into();
        assert_eq!(st.filtered_skills().len(), 1);
        assert_eq!(st.filtered_skills()[0].id, "sk1");

        st.search_query = "list_dir".into();
        assert_eq!(st.filtered_mcp().len(), 1);
    }

    #[test]
    fn toggle_skill_and_plugin_install_respect_auth_gate() {
        let mut st = sample_state();
        assert_eq!(st.toggle_skill("sk1"), Some(("TDD Loop".into(), false)));
        assert!(!st.skills[0].enabled);

        assert_eq!(st.install_plugin("pl2"), None); // requires_auth blocks install
        assert_eq!(st.install_plugin("pl3"), Some("Docs Search".into()));
        assert!(st.plugins[2].installed);
        assert_eq!(st.uninstall_plugin("pl1"), Some("GitHub".into()));
        assert!(!st.plugins[0].installed);
    }
}
