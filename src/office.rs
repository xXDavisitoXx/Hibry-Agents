use crate::{Error, Result, providers::Provider, random};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};

static WORKSPACE_ROOT: OnceLock<PathBuf> = OnceLock::new();

pub fn workspace_root() -> Result<PathBuf> {
    WORKSPACE_ROOT
        .get()
        .cloned()
        .map(Ok)
        .unwrap_or_else(|| std::env::current_dir().map_err(|_| Error::internal()))
}

pub fn configure_workspace_root(data_dir: &Path) -> Result<PathBuf> {
    let root = if let Ok(value) = std::env::var("HYBRID_WORKSPACE_ROOT") {
        PathBuf::from(value)
    } else {
        let root = data_dir.join("workspaces");
        std::fs::create_dir_all(&root)
            .map_err(|_| Error::bad("No se puede crear la raíz de workspaces"))?;
        root
    };
    let root =
        std::fs::canonicalize(root).map_err(|_| Error::bad("La raíz de workspaces no existe"))?;
    if !root.is_dir() {
        return Err(Error::bad("La raíz de workspaces debe ser una carpeta"));
    }
    let _ = WORKSPACE_ROOT.set(root.clone());
    Ok(root)
}

pub fn workspace_path(value: &str) -> Result<String> {
    if value.len() > 4096 || value.chars().any(char::is_control) || !Path::new(value).is_absolute()
    {
        return Err(Error::bad("Introduce una ruta absoluta de workspace"));
    }
    let path = std::fs::canonicalize(value)
        .map_err(|_| Error::bad("La carpeta del workspace no existe o no es accesible"))?;
    if !path.is_dir() {
        return Err(Error::bad("El workspace debe ser una carpeta"));
    }
    let root = workspace_root()?;
    if !path.starts_with(root) {
        return Err(Error::bad(
            "El workspace debe estar dentro de la raíz permitida del servidor",
        ));
    }
    path.to_str()
        .map(str::to_owned)
        .ok_or(Error::bad("La ruta del workspace debe ser texto UTF-8"))
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub role: String,
    pub avatar: u8,
    pub provider: Provider,
    #[serde(default)]
    pub connection: String,
    pub model: String,
    pub auto: bool,
    pub limit: u32,
    #[serde(default)]
    pub workspace: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pending,
    Running,
    Done,
    Failed,
    Cancelled,
    Interrupted,
}

#[derive(Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub agent: String,
    pub name: String,
    pub prompt: String,
    pub parent: Option<String>,
    pub status: Status,
    pub manual: bool,
    pub result: String,
    pub tokens: Option<u64>,
    pub model: String,
    pub provider: Provider,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Item {
    pub x: u8,
    pub y: u8,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct Office {
    pub name: String,
    #[serde(default)]
    pub workspace: String,
    pub agents: Vec<Agent>,
    pub tasks: Vec<Task>,
    pub items: Vec<Item>,
    pub paused: bool,
    pub revision: u64,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Edit {
    Save {
        agent: Agent,
    },
    Remove {
        id: String,
    },
    Layout {
        items: Vec<Item>,
    },
    Assign {
        agent: String,
        prompt: String,
        parent: Option<String>,
        manual: bool,
    },
    Start {
        id: String,
    },
    Cancel {
        id: String,
    },
    Forget {
        id: String,
    },
    Pause {
        paused: bool,
    },
    Rename {
        name: String,
    },
    Workspace {
        workspace: String,
    },
}

pub fn valid(s: &str, n: usize) -> bool {
    !s.trim().is_empty() && s.len() <= n && !s.chars().any(char::is_control)
}

impl Office {
    pub fn new(name: String, workspace: String) -> Result<Self> {
        if !valid(&name, 60) {
            return Err(Error::bad("Nombre de proyecto inválido"));
        }
        let agents = [
            ("Vera", "Coordinación"),
            ("Leo", "Desarrollo"),
            ("Mía", "Diseño"),
            ("Noah", "Análisis"),
            ("Ada", "Calidad"),
            ("Kai", "Documentación"),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (name, role))| Agent {
            id: random(),
            name: name.into(),
            role: role.into(),
            avatar: i as u8,
            provider: Provider::Llama,
            connection: String::new(),
            model: "Qwen3.5-9B-Q5_K_M".into(),
            auto: false,
            limit: 1024,
            workspace: None,
        })
        .collect();
        Ok(Self {
            name,
            workspace: workspace_path(&workspace)?,
            agents,
            tasks: vec![],
            items: vec![],
            paused: false,
            revision: 0,
        })
    }
    pub fn edit(&mut self, edit: Edit) -> Result<()> {
        match edit {
            Edit::Rename { name } => {
                if !valid(&name, 60) {
                    return Err(Error::bad("Nombre inválido"));
                }
                self.name = name;
            }
            Edit::Workspace { workspace } => self.workspace = workspace_path(&workspace)?,
            Edit::Save { mut agent } => {
                if !valid(&agent.name, 40)
                    || !valid(&agent.role, 240)
                    || !valid(&agent.model, 180)
                    || agent.avatar >= 12
                    || !(64..=4096).contains(&agent.limit)
                {
                    return Err(Error::bad("Revisa el perfil y el límite de salida"));
                }
                agent.workspace = agent.workspace.as_deref().map(workspace_path).transpose()?;
                if agent.id.is_empty() {
                    if self.agents.len() >= 24 {
                        return Err(Error::bad("Máximo de 24 agentes"));
                    }
                    agent.id = random();
                    self.agents.push(agent);
                } else {
                    let old = self
                        .agents
                        .iter_mut()
                        .find(|a| a.id == agent.id)
                        .ok_or(Error::bad("Agente desconocido"))?;
                    if (old.provider != agent.provider
                        || old.connection != agent.connection
                        || old.model != agent.model)
                        && self
                            .tasks
                            .iter()
                            .any(|t| t.agent == old.id && t.status == Status::Pending)
                    {
                        return Err(Error::bad(
                            "Cancela o completa las tareas pendientes antes de cambiar de modelo",
                        ));
                    }
                    *old = agent;
                }
            }
            Edit::Remove { id } => {
                if self
                    .tasks
                    .iter()
                    .any(|t| t.agent == id && matches!(t.status, Status::Running | Status::Pending))
                {
                    return Err(Error::bad("Hay tareas activas de este agente"));
                }
                self.agents.retain(|a| a.id != id);
            }
            Edit::Layout { items } => {
                let mut positions = HashSet::new();
                if items.len() > 200
                    || items.iter().any(|i| {
                        let width = match i.kind.as_str() {
                            "boardTable" => 6,
                            "executiveDesk" => 5,
                            "conferenceScreen" => 4,
                            "officeDesk" => 3,
                            "workstation" | "meetingTable" => 2,
                            _ => 1,
                        };
                        i.x >= 45
                            || i.y >= 20
                            || i.x as usize + width > 45
                            || (i.kind == "sign"
                                && !i.text.as_deref().is_some_and(|text| {
                                    valid(text, 128) && text.chars().count() <= 32
                                }))
                            || (i.kind != "sign" && i.text.is_some())
                            || !matches!(
                                i.kind.as_str(),
                                "plant"
                                    | "books"
                                    | "lamp"
                                    | "readingLamp"
                                    | "speaker"
                                    | "chair"
                                    | "box"
                                    | "wood"
                                    | "tile"
                                    | "carpet"
                                    | "boardCarpet"
                                    | "executiveCarpet"
                                    | "empty"
                                    | "wall"
                                    | "desk"
                                    | "workstation"
                                    | "officeDesk"
                                    | "executiveDesk"
                                    | "boardTable"
                                    | "executiveChair"
                                    | "conferenceScreen"
                                    | "microphone"
                                    | "meetingTable"
                                    | "sofa"
                                    | "cabinet"
                                    | "sideTable"
                                    | "fridge"
                                    | "microwave"
                                    | "counter"
                                    | "coffee"
                                    | "tv"
                                    | "camera"
                                    | "tablet"
                                    | "console"
                                    | "dartboard"
                                    | "cup"
                                    | "arcade"
                                    | "billiards"
                                    | "glass"
                                    | "window"
                                    | "door"
                                    | "rug"
                                    | "sign"
                            )
                            || !(0..width).all(|dx| positions.insert((i.x + dx as u8, i.y)))
                    })
                {
                    return Err(Error::bad("Distribución inválida"));
                }
                self.items = items;
            }
            Edit::Assign {
                agent,
                prompt,
                parent,
                manual,
            } => {
                let a = self
                    .agents
                    .iter()
                    .find(|a| a.id == agent)
                    .ok_or(Error::bad("Selecciona un agente"))?;
                if self.tasks.len() >= 100 || prompt.trim().is_empty() || prompt.len() > 12000 {
                    return Err(Error::bad(
                        "Máximo 100 tareas por proyecto y 12 KB por mensaje",
                    ));
                }
                if let Some(id) = &parent
                    && !self.tasks.iter().any(|t| {
                        &t.id == id
                            && matches!(t.status, Status::Done | Status::Pending | Status::Running)
                    })
                {
                    return Err(Error::bad("Dependencia inválida"));
                }
                self.tasks.push(Task {
                    id: random(),
                    agent,
                    name: a.name.clone(),
                    prompt,
                    parent,
                    manual,
                    status: Status::Pending,
                    result: String::new(),
                    tokens: None,
                    model: a.model.clone(),
                    provider: a.provider,
                });
            }
            Edit::Start { id } => self.task(&id, &[Status::Pending])?.manual = true,
            Edit::Cancel { id } => {
                self.task(&id, &[Status::Pending, Status::Running])?.status = Status::Cancelled
            }
            Edit::Forget { id } => {
                if self.tasks.iter().any(|t| {
                    t.parent.as_ref() == Some(&id)
                        || (t.id == id && matches!(t.status, Status::Running | Status::Pending))
                }) {
                    return Err(Error::bad("Hay trabajo activo o dependiente"));
                }
                self.tasks.retain(|t| t.id != id);
            }
            Edit::Pause { paused } => self.paused = paused,
        }
        Ok(())
    }
    fn task(&mut self, id: &str, states: &[Status]) -> Result<&mut Task> {
        self.tasks
            .iter_mut()
            .find(|t| t.id == id && states.contains(&t.status))
            .ok_or(Error::bad("La tarea ya no está disponible"))
    }
    pub fn next_job(&self) -> Option<(String, Agent, String)> {
        if self.paused {
            return None;
        }
        self.tasks
            .iter()
            .filter(|t| t.status == Status::Pending)
            .find_map(|t| {
                let a = self
                    .agents
                    .iter()
                    .find(|a| a.id == t.agent && (a.auto || t.manual))?;
                let mut prompt = t.prompt.clone();
                if let Some(id) = &t.parent {
                    let parent = self
                        .tasks
                        .iter()
                        .find(|q| q.id == *id && q.status == Status::Done)?;
                    prompt.push_str("\n\nEntrega anterior como referencia:\n");
                    prompt.extend(parent.result.chars().take(10000));
                }
                let mut selected = a.clone();
                if selected.workspace.is_none() && !self.workspace.is_empty() {
                    selected.workspace = Some(self.workspace.clone());
                }
                Some((t.id.clone(), selected, prompt))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn test_workspace() -> String {
        std::env::current_dir()
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned()
    }
    #[test]
    fn workspace_requires_an_existing_absolute_directory() {
        assert!(workspace_path("relative/path").is_err());
        assert!(workspace_path("/missing/hybrid-agents-workspace").is_err());
        assert!(workspace_path(&test_workspace()).is_ok());
    }
    #[test]
    fn agent_uses_current_office_workspace_unless_overridden() {
        let first = test_workspace();
        let second = std::env::current_dir()
            .unwrap()
            .join("src")
            .to_str()
            .unwrap()
            .to_owned();
        let mut office = Office::new("Test".into(), first.clone()).unwrap();
        office
            .edit(Edit::Assign {
                agent: office.agents[0].id.clone(),
                parent: None,
                prompt: "informe".into(),
                manual: true,
            })
            .unwrap();
        assert_eq!(
            office.next_job().unwrap().1.workspace.as_deref(),
            Some(office.workspace.as_str())
        );
        office
            .edit(Edit::Workspace {
                workspace: second.clone(),
            })
            .unwrap();
        assert_eq!(
            office.next_job().unwrap().1.workspace.as_deref(),
            Some(office.workspace.as_str())
        );
        let mut agent = office.agents[0].clone();
        agent.workspace = Some(first);
        office.edit(Edit::Save { agent }).unwrap();
        assert_eq!(
            office.next_job().unwrap().1.workspace,
            office.agents[0].workspace
        );
    }
    #[test]
    fn layout_allows_editing_the_executive_suite() {
        let mut office = Office::new("Test".into(), test_workspace()).unwrap();
        let layout = |x, y| Edit::Layout {
            items: vec![Item {
                x,
                y,
                kind: "chair".into(),
                text: None,
            }],
        };
        for (x, y) in [(10, 0), (16, 5), (22, 8)] {
            assert!(office.edit(layout(x, y)).is_ok());
        }
        for (x, y) in [(3, 4), (9, 8), (23, 8), (16, 9), (42, 15)] {
            assert!(office.edit(layout(x, y)).is_ok());
        }
        assert!(office.edit(layout(44, 15)).is_ok());
        assert!(office.edit(layout(45, 15)).is_err());
    }

    #[test]
    fn new_catalog_objects_respect_multi_tile_footprints() {
        let mut office = Office::new("Test".into(), test_workspace()).unwrap();
        let layout = |items| Edit::Layout { items };
        let item = |x, y, kind: &str| Item {
            x,
            y,
            kind: kind.into(),
            text: None,
        };
        assert!(
            office
                .edit(layout(vec![
                    item(1, 2, "fridge"),
                    item(4, 2, "glass"),
                    item(6, 2, "rug")
                ]))
                .is_ok()
        );
        assert!(office.edit(layout(vec![item(9, 2, "workstation")])).is_ok());
        assert!(
            office
                .edit(layout(vec![item(14, 3, "executiveDesk")]))
                .is_ok()
        );
        assert!(office.edit(layout(vec![item(2, 3, "boardTable")])).is_ok());
        assert!(
            office
                .edit(layout(vec![item(3, 1, "conferenceScreen")]))
                .is_ok()
        );
        assert!(
            office
                .edit(layout(vec![
                    item(1, 2, "speaker"),
                    item(2, 2, "readingLamp"),
                    item(3, 2, "boardCarpet"),
                    item(4, 2, "executiveCarpet")
                ]))
                .is_ok()
        );
        assert!(
            office
                .edit(layout(vec![item(40, 3, "boardTable")]))
                .is_err()
        );
        assert!(
            office
                .edit(layout(vec![item(2, 3, "boardTable"), item(7, 3, "chair")]))
                .is_err()
        );
        assert!(
            office
                .edit(layout(vec![item(43, 15, "officeDesk")]))
                .is_err()
        );
        assert!(
            office
                .edit(layout(vec![
                    item(30, 15, "meetingTable"),
                    item(31, 15, "chair")
                ]))
                .is_err()
        );
    }

    #[test]
    fn signs_keep_custom_text_and_reject_invalid_text() {
        let mut office = Office::new("Test".into(), test_workspace()).unwrap();
        let sign = |text: Option<&str>| Item {
            x: 5,
            y: 7,
            kind: "sign".into(),
            text: text.map(str::to_owned),
        };
        assert!(
            office
                .edit(Edit::Layout {
                    items: vec![sign(None)]
                })
                .is_err()
        );
        assert!(
            office
                .edit(Edit::Layout {
                    items: vec![sign(Some(" "))]
                })
                .is_err()
        );
        assert!(
            office
                .edit(Edit::Layout {
                    items: vec![sign(Some("a".repeat(33).as_str()))]
                })
                .is_err()
        );
        office
            .edit(Edit::Layout {
                items: vec![sign(Some("My studio"))],
            })
            .unwrap();
        assert_eq!(office.items[0].text.as_deref(), Some("My studio"));
        let encoded = serde_json::to_string(&office.items).unwrap();
        let decoded: Vec<Item> = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded[0].text.as_deref(), Some("My studio"));
    }

    #[test]
    fn only_ready_work_runs() {
        let mut o = Office::new("Test".into(), test_workspace()).unwrap();
        o.agents[1].auto = true;
        assert!(o.next_job().is_none());
        o.edit(Edit::Assign {
            agent: o.agents[0].id.clone(),
            parent: None,
            prompt: "informe".into(),
            manual: false,
        })
        .unwrap();
        o.edit(Edit::Assign {
            agent: o.agents[1].id.clone(),
            parent: Some(o.tasks[0].id.clone()),
            prompt: "revisa".into(),
            manual: false,
        })
        .unwrap();
        assert!(o.next_job().is_none());
        o.edit(Edit::Start {
            id: o.tasks[0].id.clone(),
        })
        .unwrap();
        assert_eq!(o.next_job().unwrap().2, "informe");
        o.tasks[0].status = Status::Done;
        o.tasks[0].result = "entrega".into();
        assert!(o.next_job().unwrap().2.ends_with("entrega"));
        o.paused = true;
        assert!(o.next_job().is_none());
    }
}
