use crate::{
    Error, Result,
    office::{Agent, Edit, Item, Office, Status},
    providers::Output,
    providers::Provider,
    random,
};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    net::SocketAddr,
    time::{Duration, Instant},
};
use tokio::sync::oneshot;

#[derive(Clone, Serialize)]
pub struct User {
    pub name: String,
    pub admin: bool,
}

pub struct Store {
    pub db: Connection,
    pub setup: Option<String>,
    sessions: HashMap<String, (Instant, User)>,
    pub attempts: HashMap<std::net::IpAddr, (Instant, u32)>,
    active: Option<(String, oneshot::Sender<()>)>,
}

pub struct Job {
    pub project: i64,
    pub id: String,
    pub agent: Agent,
    pub prompt: String,
    pub cancel: oneshot::Receiver<()>,
}

#[derive(Serialize, Deserialize)]
pub struct Configuration {
    pub version: u8,
    pub offices: Vec<OfficeConfig>,
}

#[derive(Serialize, Deserialize)]
pub struct OfficeConfig {
    name: String,
    items: Vec<Item>,
    agents: Vec<AgentConfig>,
}

#[derive(Serialize, Deserialize)]
struct AgentConfig {
    name: String,
    role: String,
    avatar: u8,
    provider: Provider,
    model: String,
    auto: bool,
    limit: u32,
}

impl Store {
    pub fn open(db: Connection) -> Result<Self> {
        db.execute_batch("PRAGMA foreign_keys=ON;
            CREATE TABLE IF NOT EXISTS users(name TEXT PRIMARY KEY,hash TEXT NOT NULL,admin INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS projects(id INTEGER PRIMARY KEY,owner TEXT NOT NULL REFERENCES users(name),name TEXT NOT NULL,body TEXT NOT NULL,ready INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS settings(id INTEGER PRIMARY KEY,listen TEXT NOT NULL);
            INSERT OR IGNORE INTO settings VALUES(1,'127.0.0.1:8443');")?;
        let empty = db.query_row("SELECT NOT EXISTS(SELECT 1 FROM users)", [], |r| {
            r.get::<_, bool>(0)
        })?;
        let mut store = Self {
            db,
            setup: empty.then(|| random()[..12].to_string()),
            sessions: HashMap::new(),
            attempts: HashMap::new(),
            active: None,
        };
        let ids = store
            .db
            .prepare("SELECT id FROM projects")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<Vec<i64>>>()?;
        for id in ids {
            let mut office = store.load(id)?;
            let mut changed = false;
            for t in &mut office.tasks {
                if t.status == Status::Running {
                    t.status = Status::Interrupted;
                    changed = true;
                }
            }
            if changed || office.next_job().is_some() {
                office.paused = true;
                store.save(id, &mut office)?;
            }
        }
        Ok(store)
    }

    pub fn listen(&self) -> Result<SocketAddr> {
        self.db
            .query_row("SELECT listen FROM settings WHERE id=1", [], |row| {
                row.get::<_, String>(0)
            })?
            .parse()
            .map_err(|_| Error::internal())
    }

    pub fn create_user(&mut self, user: &User, hash: String) -> Result<()> {
        let body = serde_json::to_string(&Office::new("Mi oficina".into())?)?;
        let tx = self.db.transaction()?;
        if tx.execute(
            "INSERT OR IGNORE INTO users VALUES(?1,?2,?3)",
            params![user.name, hash, user.admin],
        )? == 0
        {
            return Err(Error::bad("Usuario existente"));
        }
        tx.execute(
            "INSERT INTO projects(owner,name,body,ready) VALUES(?1,'Mi oficina',?2,0)",
            params![user.name, body],
        )?;
        tx.commit()?;
        self.setup = None;
        Ok(())
    }
    pub fn session(&mut self, user: User) -> String {
        self.sessions
            .retain(|_, (expiry, _)| *expiry > Instant::now());
        let token = random();
        self.sessions.insert(
            token.clone(),
            (Instant::now() + Duration::from_secs(43200), user),
        );
        token
    }
    pub fn auth(&self, token: &str) -> Result<User> {
        self.sessions
            .get(token)
            .filter(|(expiry, _)| *expiry > Instant::now())
            .map(|(_, u)| u.clone())
            .ok_or(Error::auth())
    }
    pub fn logout(&mut self, token: &str) {
        self.sessions.remove(token);
    }
    pub fn projects(&self, user: &User) -> Result<Vec<(i64, String)>> {
        Ok(self
            .db
            .prepare("SELECT id,name FROM projects WHERE owner=?1 ORDER BY id")?
            .query_map([&user.name], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?)
    }
    pub fn create(&self, user: &User, name: String) -> Result<i64> {
        if self.projects(user)?.len() >= 50 {
            return Err(Error::bad("Máximo de 50 proyectos"));
        }
        let office = Office::new(name)?;
        self.db.execute(
            "INSERT INTO projects(owner,name,body,ready) VALUES(?1,?2,?3,0)",
            params![user.name, office.name, serde_json::to_string(&office)?],
        )?;
        Ok(self.db.last_insert_rowid())
    }
    pub fn export_config(&self, user: &User) -> Result<Configuration> {
        let offices = self
            .projects(user)?
            .into_iter()
            .map(|(id, _)| {
                let office = self.load(id)?;
                Ok(OfficeConfig {
                    name: office.name,
                    items: office.items,
                    agents: office
                        .agents
                        .into_iter()
                        .map(|a| AgentConfig {
                            name: a.name,
                            role: a.role,
                            avatar: a.avatar,
                            provider: a.provider,
                            model: a.model,
                            auto: a.auto,
                            limit: a.limit,
                        })
                        .collect(),
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Configuration {
            version: 1,
            offices,
        })
    }
    pub fn import_config(
        &mut self,
        user: &User,
        config: Configuration,
    ) -> Result<Vec<(i64, String)>> {
        if config.version != 1
            || config.offices.is_empty()
            || config.offices.len() + self.projects(user)?.len() > 50
        {
            return Err(Error::bad(
                "Formato inválido o máximo de 50 oficinas alcanzado",
            ));
        }
        let mut prepared = Vec::with_capacity(config.offices.len());
        for entry in config.offices {
            if entry.agents.len() > 24 {
                return Err(Error::bad("Máximo de 24 agentes por oficina"));
            }
            let mut office = Office::new(entry.name)?;
            office.agents.clear();
            office.edit(Edit::Layout { items: entry.items })?;
            for a in entry.agents {
                office.edit(Edit::Save {
                    agent: Agent {
                        id: String::new(),
                        name: a.name,
                        role: a.role,
                        avatar: a.avatar,
                        provider: a.provider,
                        model: a.model,
                        auto: a.auto,
                        limit: a.limit,
                    },
                })?;
            }
            office.paused = true;
            prepared.push(office);
        }
        let tx = self.db.transaction()?;
        let mut created = Vec::with_capacity(prepared.len());
        for office in prepared {
            tx.execute(
                "INSERT INTO projects(owner,name,body,ready) VALUES(?1,?2,?3,0)",
                params![user.name, office.name, serde_json::to_string(&office)?],
            )?;
            created.push((tx.last_insert_rowid(), office.name));
        }
        tx.commit()?;
        Ok(created)
    }
    pub fn access(&self, user: &User, id: i64) -> Result<Office> {
        if !self.projects(user)?.iter().any(|(i, _)| *i == id) {
            return Err(Error::denied());
        }
        self.load(id)
    }
    fn load(&self, id: i64) -> Result<Office> {
        let body: String =
            self.db
                .query_row("SELECT body FROM projects WHERE id=?1", [id], |r| r.get(0))?;
        Ok(serde_json::from_str(&body)?)
    }
    pub fn save(&mut self, id: i64, o: &mut Office) -> Result<()> {
        o.revision += 1;
        self.db.execute(
            "UPDATE projects SET name=?1,body=?2,ready=?3 WHERE id=?4",
            params![
                o.name,
                serde_json::to_string(o)?,
                o.next_job().is_some(),
                id
            ],
        )?;
        if let Some((task, _)) = &self.active
            && o.tasks
                .iter()
                .any(|t| t.id == *task && t.status == Status::Cancelled)
            && let Some((_, tx)) = self.active.take()
        {
            let _ = tx.send(());
        }
        Ok(())
    }
    pub fn claim(&mut self) -> Result<Option<Job>> {
        let project: Option<i64> =
            self.db
                .query_row("SELECT min(id) FROM projects WHERE ready", [], |r| r.get(0))?;
        let Some(project) = project else {
            return Ok(None);
        };
        let mut office = self.load(project)?;
        let (id, agent, prompt) = office.next_job().ok_or(Error::internal())?;
        let task = office
            .tasks
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or(Error::internal())?;
        task.status = Status::Running;
        self.save(project, &mut office)?;
        let (tx, cancel) = oneshot::channel();
        self.active = Some((id.clone(), tx));
        Ok(Some(Job {
            project,
            id,
            agent,
            prompt,
            cancel,
        }))
    }
    pub fn finish(&mut self, project: i64, id: String, out: Result<Output>) -> Result<()> {
        self.active = None;
        let mut o = self.load(project)?;
        if let Some(t) = o
            .tasks
            .iter_mut()
            .find(|t| t.id == id && t.status == Status::Running)
        {
            match out {
                Ok(data) => {
                    t.result = data.text;
                    t.tokens = data.tokens;
                    t.status = Status::Done;
                }
                Err(e) => {
                    t.result = e.1.into();
                    t.status = Status::Failed;
                }
            }
            self.save(project, &mut o)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configuration_round_trip_keeps_profiles_and_layout_without_tasks() {
        let mut store = Store::open(Connection::open_in_memory().unwrap()).unwrap();
        let user = User {
            name: "admin".into(),
            admin: true,
        };
        store.create_user(&user, "hash".into()).unwrap();
        let id = store.projects(&user).unwrap()[0].0;
        let mut office = store.access(&user, id).unwrap();
        office
            .edit(Edit::Layout {
                items: vec![Item {
                    x: 3,
                    y: 4,
                    kind: "plant".into(),
                }],
            })
            .unwrap();
        office
            .edit(Edit::Assign {
                agent: office.agents[0].id.clone(),
                prompt: "secreto".into(),
                parent: None,
                manual: false,
            })
            .unwrap();
        store.save(id, &mut office).unwrap();
        let config = store.export_config(&user).unwrap();
        let created = store.import_config(&user, config).unwrap();
        let copy = store.access(&user, created[0].0).unwrap();
        assert_eq!(copy.items.len(), 1);
        assert_eq!(copy.agents.len(), 6);
        assert_ne!(copy.agents[0].id, office.agents[0].id);
        assert!(copy.tasks.is_empty());
        assert!(copy.paused);
    }

    #[test]
    fn invalid_import_does_not_create_any_offices() {
        let mut store = Store::open(Connection::open_in_memory().unwrap()).unwrap();
        let user = User {
            name: "admin".into(),
            admin: true,
        };
        store.create_user(&user, "hash".into()).unwrap();
        let mut config = store.export_config(&user).unwrap();
        config.offices.push(OfficeConfig {
            name: "Inválida".into(),
            items: vec![Item {
                x: 16,
                y: 5,
                kind: "desk".into(),
            }],
            agents: vec![],
        });
        assert!(store.import_config(&user, config).is_err());
        assert_eq!(store.projects(&user).unwrap().len(), 1);
    }
}
