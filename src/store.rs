use crate::model::{Priority, Project, Status, Task};
use anyhow::{Context, Result, bail};
use chrono::{NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Db {
    next_project_id: u32,
    next_task_id: u32,
    pub projects: Vec<Project>,
    pub tasks: Vec<Task>,
}

/// Fields used when creating a task.
pub struct NewTask {
    pub name: String,
    pub description: String,
    pub status: Status,
    pub priority: Priority,
    pub due: Option<NaiveDate>,
}

pub fn default_path() -> PathBuf {
    if let Ok(p) = std::env::var("TASKS_DB") {
        return PathBuf::from(p);
    }
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("tasks-tracker")
        .join("db.json")
}

impl Db {
    pub fn load(path: &Path) -> Result<Db> {
        if !path.exists() {
            return Ok(Db::default());
        }
        let raw = fs::read_to_string(path)
            .with_context(|| format!("reading {}", path.display()))?;
        serde_json::from_str(&raw).with_context(|| format!("parsing {}", path.display()))
    }

    /// Writes to a temp file and renames it, so a crash never leaves a half-written db.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        fs::rename(&tmp, path).with_context(|| format!("writing {}", path.display()))?;
        Ok(())
    }

    // ---- projects ----------------------------------------------------------

    /// Find a project by numeric id or (case-insensitive) name.
    pub fn find_project(&self, key: &str) -> Option<&Project> {
        if let Ok(id) = key.parse::<u32>() {
            if let Some(p) = self.projects.iter().find(|p| p.id == id) {
                return Some(p);
            }
        }
        self.projects
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(key.trim()))
    }

    pub fn project_name(&self, id: u32) -> &str {
        self.projects
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.as_str())
            .unwrap_or("?")
    }

    pub fn add_project(&mut self, name: &str, description: &str) -> Result<u32> {
        let name = name.trim();
        if name.is_empty() {
            bail!("project name cannot be empty");
        }
        if self.find_project(name).is_some() {
            bail!("project '{name}' already exists");
        }
        self.next_project_id += 1;
        let now = Utc::now();
        self.projects.push(Project {
            id: self.next_project_id,
            name: name.to_string(),
            description: description.trim().to_string(),
            created_at: now,
            updated_at: now,
        });
        Ok(self.next_project_id)
    }

    /// Returns the id of the project, creating it if it does not exist. The bool is true if created.
    pub fn ensure_project(&mut self, name: &str) -> Result<(u32, bool)> {
        match self.find_project(name) {
            Some(p) => Ok((p.id, false)),
            None => Ok((self.add_project(name, "")?, true)),
        }
    }

    pub fn project_mut(&mut self, id: u32) -> Option<&mut Project> {
        self.projects.iter_mut().find(|p| p.id == id)
    }

    /// Removes a project and all of its tasks; returns the number of tasks removed.
    pub fn remove_project(&mut self, id: u32) -> usize {
        self.projects.retain(|p| p.id != id);
        let before = self.tasks.len();
        self.tasks.retain(|t| t.project_id != id);
        before - self.tasks.len()
    }

    // ---- tasks -------------------------------------------------------------

    pub fn add_task(&mut self, project_id: u32, t: NewTask) -> Result<u32> {
        if t.name.trim().is_empty() {
            bail!("task name cannot be empty");
        }
        self.next_task_id += 1;
        let now = Utc::now();
        self.tasks.push(Task {
            id: self.next_task_id,
            project_id,
            name: t.name.trim().to_string(),
            description: t.description.trim().to_string(),
            status: t.status,
            priority: t.priority,
            due: t.due,
            created_at: now,
            updated_at: now,
        });
        Ok(self.next_task_id)
    }

    pub fn task(&self, id: u32) -> Result<&Task> {
        self.tasks
            .iter()
            .find(|t| t.id == id)
            .with_context(|| format!("no task with id {id}"))
    }

    pub fn task_mut(&mut self, id: u32) -> Result<&mut Task> {
        self.tasks
            .iter_mut()
            .find(|t| t.id == id)
            .with_context(|| format!("no task with id {id}"))
    }

    pub fn find_task_by_name(&self, project_id: u32, name: &str) -> Option<u32> {
        self.tasks
            .iter()
            .find(|t| t.project_id == project_id && t.name.eq_ignore_ascii_case(name.trim()))
            .map(|t| t.id)
    }

    pub fn remove_task(&mut self, id: u32) -> Result<Task> {
        let idx = self
            .tasks
            .iter()
            .position(|t| t.id == id)
            .with_context(|| format!("no task with id {id}"))?;
        Ok(self.tasks.remove(idx))
    }
}
