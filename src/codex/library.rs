use serde_json::{Value, json};
use std::path::PathBuf;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum Library {
    Skills,
    Plugins,
    Account,
    Mcp,
}

pub(crate) struct LibraryEntry {
    pub name: String,
    pub description: String,
    pub status: String,
    pub tools: Vec<String>,
    pub action: Option<LibraryAction>,
}

#[derive(Clone)]
pub(crate) enum LibraryAction {
    Skill {
        path: PathBuf,
        enable: bool,
    },
    Install {
        name: String,
        marketplace: Option<PathBuf>,
        remote: Option<String>,
    },
    Uninstall {
        id: String,
    },
}

impl LibraryAction {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Skill { enable: true, .. } => "Enable",
            Self::Skill { enable: false, .. } => "Disable",
            Self::Install { .. } => "Install",
            Self::Uninstall { .. } => "Uninstall",
        }
    }

    pub(super) fn request(self) -> (Library, &'static str, Value) {
        match self {
            Self::Skill { path, enable } => (
                Library::Skills,
                "skills/config/write",
                json!({"path":path,"enabled":enable}),
            ),
            Self::Install {
                name,
                marketplace,
                remote,
            } => (
                Library::Plugins,
                "plugin/install",
                json!({"pluginName":name,"marketplacePath":marketplace,"remoteMarketplaceName":remote}),
            ),
            Self::Uninstall { id } => {
                (Library::Plugins, "plugin/uninstall", json!({"pluginId":id}))
            }
        }
    }
}

impl Library {
    pub(super) fn request(self, cwd: PathBuf) -> (&'static str, Value) {
        let cwds: Vec<_> = (!cwd.as_os_str().is_empty())
            .then_some(cwd)
            .into_iter()
            .collect();
        match self {
            Self::Skills => ("skills/list", json!({"cwds":cwds})),
            Self::Plugins => ("plugin/list", json!({"cwds":cwds})),
            Self::Account => ("account/read", json!({"refreshToken":false})),
            Self::Mcp => (
                "mcpServerStatus/list",
                json!({"limit":100,"detail":"toolsAndAuthOnly"}),
            ),
        }
    }

    pub(super) fn parse(self, result: &Value) -> Result<Vec<LibraryEntry>, String> {
        let array = |key: &str| {
            result[key]
                .as_array()
                .ok_or_else(|| format!("App Server result is missing {key}"))
        };
        match self {
            Self::Skills => Ok(entries(array("data")?, "skills")
                .filter_map(|item| {
                    let enabled = item["enabled"] == true;
                    let action = item["path"]
                        .as_str()
                        .map(PathBuf::from)
                        .filter(|path| path.is_absolute())
                        .map(|path| LibraryAction::Skill {
                            path,
                            enable: !enabled,
                        });
                    entry(item, if enabled { "Enabled" } else { "Disabled" }, action)
                })
                .take(300)
                .collect()),
            Self::Plugins => Ok(array("marketplaces")?
                .iter()
                .flat_map(|market| {
                    market["plugins"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(move |item| (market, item))
                })
                .filter_map(|(market, item)| {
                    let status = if item["enabled"] == true {
                        "Enabled"
                    } else if item["installed"] == true {
                        "Installed"
                    } else {
                        "Available"
                    };
                    let action = if item["installed"] == true {
                        item["id"]
                            .as_str()
                            .map(|id| LibraryAction::Uninstall { id: id.into() })
                    } else if item["disabledReason"].is_null()
                        && item["mustShowInstallationInterstitial"] != true
                    {
                        item["name"].as_str().and_then(|name| {
                            let marketplace = market["path"].as_str().map(PathBuf::from);
                            let remote = if marketplace.is_none() {
                                market["name"].as_str().map(str::to_owned)
                            } else {
                                None
                            };
                            (marketplace.is_some() || remote.is_some()).then(|| {
                                LibraryAction::Install {
                                    name: name.into(),
                                    marketplace,
                                    remote,
                                }
                            })
                        })
                    } else {
                        None
                    };
                    entry(item, status, action)
                })
                .take(300)
                .collect()),
            Self::Mcp => Ok(array("data")?
                .iter()
                .filter_map(|server| {
                    let name = server["name"].as_str()?.chars().take(150).collect();
                    let status = server["authStatus"]
                        .as_str()
                        .unwrap_or("Unknown")
                        .to_owned();
                    let mut tools: Vec<String> = server["tools"]
                        .as_object()
                        .map(|map| map.keys().take(200).cloned().collect())
                        .unwrap_or_default();
                    tools.sort();
                    let tool_count = server["tools"].as_object().map_or(0, |t| t.len());
                    let description = format!(
                        "{tool_count} tool{}",
                        if tool_count == 1 { "" } else { "s" }
                    );
                    Some(LibraryEntry {
                        name,
                        description,
                        status,
                        tools,
                        action: None,
                    })
                })
                .take(100)
                .collect()),
            Self::Account => {
                let account = &result["account"];
                let name = match account["type"].as_str() {
                    Some("apiKey") => "API key",
                    Some("chatgpt") => "ChatGPT",
                    Some(_) => "Codex account",
                    None => return Ok(Vec::new()),
                };
                Ok(vec![LibraryEntry {
                    name: name.into(),
                    description: account["planType"].as_str().unwrap_or_default().to_owned(),
                    status: "Connected".into(),
                    tools: Vec::new(),
                    action: None,
                }])
            }
        }
    }
}

fn entries<'a>(groups: &'a [Value], key: &'a str) -> impl Iterator<Item = &'a Value> {
    groups
        .iter()
        .filter_map(move |group| group[key].as_array())
        .flatten()
}

fn entry(value: &Value, status: &str, action: Option<LibraryAction>) -> Option<LibraryEntry> {
    let interface = &value["interface"];
    let name = interface["displayName"]
        .as_str()
        .or_else(|| value["name"].as_str())?;
    let description = interface["shortDescription"]
        .as_str()
        .or_else(|| value["description"].as_str())
        .unwrap_or_default();
    Some(LibraryEntry {
        name: name.chars().take(150).collect(),
        description: description.chars().take(768).collect(),
        status: status.into(),
        tools: Vec::new(),
        action,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_actions_use_server_identifiers_and_respect_install_requirements() {
        let items = Library::Plugins
            .parse(&json!({"marketplaces":[{
                "name":"trusted-catalog",
                "plugins":[
                    {"name":"Example","id":"Example@trusted-catalog","installed":true},
                    {"name":"Requires login","mustShowInstallationInterstitial":true},
                    {"name":"Ready"}
                ]
            }]}))
            .unwrap();
        assert_eq!(items.len(), 3);
        assert!(items[1].action.is_none());
        let (_, method, params) = items[0].action.clone().unwrap().request();
        assert_eq!(method, "plugin/uninstall");
        assert_eq!(params["pluginId"], "Example@trusted-catalog");
        let (_, method, params) = items[2].action.clone().unwrap().request();
        assert_eq!(method, "plugin/install");
        assert_eq!(params["remoteMarketplaceName"], "trusted-catalog");
    }

    #[test]
    fn mcp_server_parse_extracts_sorted_tool_names_and_counts() {
        let items = Library::Mcp
            .parse(&json!({"data":[{
                "name":"codex_apps",
                "authStatus":"bearerToken",
                "tools":{"zeta":{},"alpha":{}}
            }]}))
            .unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].description, "2 tools");
        assert_eq!(items[0].status, "bearerToken");
        assert_eq!(items[0].tools, vec!["alpha", "zeta"]);
    }
}
