use crate::{
    Error, Result,
    office::{Agent, Office, Status},
    providers::Output,
    random,
};
use rusqlite::{Connection, params};
use serde::Serialize;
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
