use anyhow::{Context as _, Result, bail};
use rusqlite::{Connection, OptionalExtension, Row, named_params};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::model::{Priority, Stats, StatusFilter, Todo, TodoDraft, normalize_due_date};

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS todos (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    title      TEXT    NOT NULL CHECK (length(trim(title)) > 0),
    notes      TEXT    NOT NULL DEFAULT '',
    priority   TEXT    NOT NULL DEFAULT 'medium'
                       CHECK (priority IN ('low', 'medium', 'high')),
    completed  INTEGER NOT NULL DEFAULT 0 CHECK (completed IN (0, 1)),
    due_date   TEXT    CHECK (due_date IS NULL OR due_date GLOB '????-??-??'),
    created_at TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE INDEX IF NOT EXISTS idx_todos_completed ON todos (completed);
CREATE INDEX IF NOT EXISTS idx_todos_due_date ON todos (due_date);

CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
"#;

const LIST_SQL: &str = r#"
SELECT id, title, notes, priority, completed, due_date, created_at, updated_at
FROM todos
WHERE (:search IS NULL OR title LIKE :search ESCAPE '\' OR notes LIKE :search ESCAPE '\')
  AND (:completed IS NULL OR completed = :completed)
ORDER BY
    completed ASC,
    CASE WHEN completed = 0 AND due_date IS NOT NULL THEN 0 ELSE 1 END ASC,
    due_date ASC,
    CASE priority WHEN 'high' THEN 0 WHEN 'medium' THEN 1 ELSE 2 END ASC,
    updated_at DESC
"#;

pub struct Store {
    conn: Connection,
    path: Option<PathBuf>,
}

impl Store {
    /// Opens the user-facing database, seeding sample data on first launch.
    pub fn open_default() -> Result<Self> {
        let path = default_db_path()?;
        let store = Self::open_file(&path)?;
        store.seed_if_needed()?;
        Ok(store)
    }

    pub fn open_file(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .with_context(|| format!("cannot create {}", parent.display()))?;
        }
        let conn = Connection::open(&path)
            .with_context(|| format!("cannot open database {}", path.display()))?;
        Self::init(conn, Some(path))
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory().context("cannot open in-memory database")?;
        Self::init(conn, None)
    }

    fn init(conn: Connection, path: Option<PathBuf>) -> Result<Self> {
        conn.pragma_update(None, "journal_mode", "WAL")
            .context("cannot enable WAL mode")?;
        conn.busy_timeout(Duration::from_secs(5))
            .context("cannot set busy timeout")?;
        conn.pragma_update(None, "foreign_keys", "ON")
            .context("cannot enable foreign keys")?;
        conn.execute_batch(SCHEMA).context("cannot create schema")?;
        Ok(Self { conn, path })
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn list(&self, filter: StatusFilter, search: &str) -> Result<Vec<Todo>> {
        let search = search.trim();
        let pattern = if search.is_empty() {
            None
        } else {
            Some(format!("%{}%", escape_like(search)))
        };
        let completed = match filter {
            StatusFilter::All => None,
            StatusFilter::Active => Some(0i64),
            StatusFilter::Completed => Some(1i64),
        };

        let mut stmt = self.conn.prepare(LIST_SQL)?;
        let todos = stmt
            .query_map(
                named_params! {
                    ":search": pattern.as_deref(),
                    ":completed": completed,
                },
                todo_from_row,
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(todos)
    }

    pub fn create(&self, draft: &TodoDraft) -> Result<i64> {
        let draft = prepare_draft(draft)?;
        self.conn
            .execute(
                "INSERT INTO todos (title, notes, priority, due_date)
                 VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![
                    draft.title,
                    draft.notes,
                    draft.priority.as_str(),
                    draft.due_date,
                ],
            )
            .context("cannot create todo")?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn update(&self, id: i64, draft: &TodoDraft) -> Result<()> {
        let draft = prepare_draft(draft)?;
        let changed = self
            .conn
            .execute(
                "UPDATE todos
                 SET title = ?2,
                     notes = ?3,
                     priority = ?4,
                     due_date = ?5,
                     updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
                 WHERE id = ?1",
                rusqlite::params![
                    id,
                    draft.title,
                    draft.notes,
                    draft.priority.as_str(),
                    draft.due_date,
                ],
            )
            .context("cannot update todo")?;
        if changed == 0 {
            bail!("todo {id} no longer exists");
        }
        Ok(())
    }

    pub fn set_completed(&self, id: i64, completed: bool) -> Result<()> {
        let changed = self
            .conn
            .execute(
                "UPDATE todos
                 SET completed = ?2,
                     updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
                 WHERE id = ?1",
                rusqlite::params![id, i64::from(completed)],
            )
            .context("cannot update completion")?;
        if changed == 0 {
            bail!("todo {id} no longer exists");
        }
        Ok(())
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM todos WHERE id = ?1", [id])
            .context("cannot delete todo")?;
        Ok(())
    }

    pub fn clear_completed(&self) -> Result<usize> {
        self.conn
            .execute("DELETE FROM todos WHERE completed = 1", [])
            .context("cannot clear completed todos")
    }

    pub fn stats(&self) -> Result<Stats> {
        let (total, active, completed, overdue) = self.conn.query_row(
            "SELECT COUNT(*),
                    COALESCE(SUM(completed = 0), 0),
                    COALESCE(SUM(completed = 1), 0),
                    COALESCE(SUM(completed = 0
                                 AND due_date IS NOT NULL
                                 AND due_date < date('now', 'localtime')), 0)
             FROM todos",
            [],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            },
        )?;
        Ok(Stats {
            total: total.max(0) as usize,
            active: active.max(0) as usize,
            completed: completed.max(0) as usize,
            overdue: overdue.max(0) as usize,
        })
    }

    pub fn today(&self) -> Result<String> {
        let today = self
            .conn
            .query_row("SELECT date('now', 'localtime')", [], |row| row.get(0))
            .context("cannot read today's date")?;
        Ok(today)
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        let value = self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?;
        Ok(value)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn
            .execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [key, value],
            )
            .context("cannot save setting")?;
        Ok(())
    }

    fn seed_if_needed(&self) -> Result<()> {
        if self.get_setting("seeded")?.is_some() {
            return Ok(());
        }
        self.conn
            .execute_batch(
                "INSERT INTO todos (title, notes, priority, due_date) VALUES
                   ('Review the release checklist',
                    'Ship the first desktop build.', 'high',
                    date('now', 'localtime')),
                   ('Write the onboarding guide',
                    'Cover install, first todo, and keyboard shortcuts.', 'medium',
                    date('now', 'localtime', '+3 day')),
                   ('Try the new dashboard',
                    'Click around and note rough edges.', 'low',
                    date('now', 'localtime', '-1 day'));",
            )
            .context("cannot seed sample todos")?;
        self.set_setting("seeded", "1")?;
        Ok(())
    }
}

fn prepare_draft(draft: &TodoDraft) -> Result<TodoDraft> {
    draft.validate().map_err(anyhow::Error::msg)?;
    let due_date = match draft.due_date.as_deref() {
        Some(raw) => normalize_due_date(raw).map_err(anyhow::Error::msg)?,
        None => None,
    };
    Ok(TodoDraft {
        title: draft.title.trim().to_string(),
        notes: draft.notes.trim().to_string(),
        priority: draft.priority,
        due_date,
    })
}

fn todo_from_row(row: &Row<'_>) -> rusqlite::Result<Todo> {
    let priority: String = row.get(3)?;
    let completed: i64 = row.get(4)?;
    Ok(Todo {
        id: row.get(0)?,
        title: row.get(1)?,
        notes: row.get(2)?,
        priority: Priority::from_db_str(&priority),
        completed: completed != 0,
        due_date: row.get(5)?,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

fn escape_like(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for ch in input.chars() {
        if matches!(ch, '%' | '_' | '\\') {
            escaped.push('\\');
        }
        escaped.push(ch);
    }
    escaped
}

fn default_db_path() -> Result<PathBuf> {
    if let Ok(custom) = std::env::var("TODO_GPUI_DB")
        && !custom.trim().is_empty()
    {
        return Ok(PathBuf::from(custom));
    }

    if let Some(dirs) = directories::ProjectDirs::from("", "", "todo-gpui") {
        return Ok(dirs.data_dir().join("todo.db"));
    }

    Ok(PathBuf::from("todo.db"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn store() -> Store {
        Store::open_in_memory().expect("in-memory store")
    }

    fn draft(title: &str) -> TodoDraft {
        TodoDraft {
            title: title.to_string(),
            ..Default::default()
        }
    }

    fn temp_db_path(name: &str) -> PathBuf {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "todo-gpui-test-{}-{name}-{unique}.db",
            std::process::id()
        ))
    }

    #[test]
    fn creates_and_orders_todos() {
        let store = store();
        let no_due = store.create(&draft("No due date")).unwrap();
        let later = store
            .create(&TodoDraft {
                title: "Later".into(),
                due_date: Some("2099-01-02".into()),
                ..Default::default()
            })
            .unwrap();
        let sooner = store
            .create(&TodoDraft {
                title: "Sooner".into(),
                priority: Priority::Low,
                due_date: Some("2099-01-01".into()),
                ..Default::default()
            })
            .unwrap();

        let ids: Vec<i64> = store
            .list(StatusFilter::All, "")
            .unwrap()
            .iter()
            .map(|todo| todo.id)
            .collect();
        assert_eq!(ids, vec![sooner, later, no_due]);
    }

    #[test]
    fn toggles_filters_and_clears() {
        let store = store();
        let first = store.create(&draft("First")).unwrap();
        let second = store.create(&draft("Second")).unwrap();
        store.set_completed(first, true).unwrap();

        assert_eq!(store.list(StatusFilter::All, "").unwrap().len(), 2);
        assert_eq!(store.list(StatusFilter::Active, "").unwrap().len(), 1);
        assert_eq!(store.list(StatusFilter::Completed, "").unwrap().len(), 1);
        assert_eq!(store.list(StatusFilter::Active, "").unwrap()[0].id, second);

        assert_eq!(store.clear_completed().unwrap(), 1);
        assert_eq!(store.list(StatusFilter::All, "").unwrap().len(), 1);
    }

    #[test]
    fn searches_title_and_notes_ignoring_wildcards() {
        let store = store();
        store.create(&draft("Buy milk")).unwrap();
        store
            .create(&TodoDraft {
                title: "Plan trip".into(),
                notes: "Book the milk train".into(),
                ..Default::default()
            })
            .unwrap();
        store.create(&draft("100% done")).unwrap();

        assert_eq!(store.list(StatusFilter::All, "milk").unwrap().len(), 2);
        assert_eq!(store.list(StatusFilter::All, "100%").unwrap().len(), 1);
        assert_eq!(store.list(StatusFilter::All, "%").unwrap().len(), 1);
        assert_eq!(store.list(StatusFilter::All, "_").unwrap().len(), 0);
        assert_eq!(store.list(StatusFilter::All, "missing").unwrap().len(), 0);
    }

    #[test]
    fn updates_fields_without_losing_completion() {
        let store = store();
        let id = store
            .create(&TodoDraft {
                title: "Old".into(),
                notes: "old notes".into(),
                ..Default::default()
            })
            .unwrap();
        store.set_completed(id, true).unwrap();
        store
            .update(
                id,
                &TodoDraft {
                    title: "New".into(),
                    notes: "new notes".into(),
                    priority: Priority::High,
                    due_date: Some("2030-05-06".into()),
                },
            )
            .unwrap();

        let todo = store.list(StatusFilter::All, "").unwrap().remove(0);
        assert_eq!(todo.title, "New");
        assert_eq!(todo.notes, "new notes");
        assert_eq!(todo.priority, Priority::High);
        assert_eq!(todo.due_date.as_deref(), Some("2030-05-06"));
        assert!(todo.completed);
    }

    #[test]
    fn stats_count_overdue_active_todos() {
        let store = store();
        store
            .create(&TodoDraft {
                title: "Overdue".into(),
                due_date: Some("2000-01-01".into()),
                ..Default::default()
            })
            .unwrap();
        let done_overdue = store
            .create(&TodoDraft {
                title: "Done overdue".into(),
                due_date: Some("2000-01-01".into()),
                ..Default::default()
            })
            .unwrap();
        let done = store.create(&draft("Done")).unwrap();
        store.create(&draft("Active")).unwrap();
        store.set_completed(done_overdue, true).unwrap();
        store.set_completed(done, true).unwrap();

        let stats = store.stats().unwrap();
        assert_eq!(
            stats,
            Stats {
                total: 4,
                active: 2,
                completed: 2,
                overdue: 1,
            }
        );
    }

    #[test]
    fn deletes_todos() {
        let store = store();
        let id = store.create(&draft("Delete me")).unwrap();
        store.delete(id).unwrap();
        assert!(store.list(StatusFilter::All, "").unwrap().is_empty());
        assert!(store.update(id, &draft("gone")).is_err());
        assert!(store.set_completed(id, true).is_err());
    }

    #[test]
    fn rejects_invalid_drafts() {
        let store = store();
        assert!(store.create(&draft("   ")).is_err());
        assert!(
            store
                .create(&TodoDraft {
                    title: "Bad date".into(),
                    due_date: Some("2026-02-30".into()),
                    ..Default::default()
                })
                .is_err()
        );
    }

    #[test]
    fn settings_roundtrip() {
        let store = store();
        assert_eq!(store.get_setting("theme").unwrap(), None);
        store.set_setting("theme", "dark").unwrap();
        store.set_setting("theme", "light").unwrap();
        assert_eq!(
            store.get_setting("theme").unwrap().as_deref(),
            Some("light")
        );
    }

    #[test]
    fn file_database_persists_between_opens() {
        let path = temp_db_path("persist");
        {
            let store = Store::open_file(&path).unwrap();
            store.create(&draft("Survives restart")).unwrap();
            store.set_setting("theme", "dark").unwrap();
        }
        {
            let store = Store::open_file(&path).unwrap();
            let todos = store.list(StatusFilter::All, "").unwrap();
            assert_eq!(todos.len(), 1);
            assert_eq!(todos[0].title, "Survives restart");
            assert_eq!(store.get_setting("theme").unwrap().as_deref(), Some("dark"));
        }
        for suffix in ["", "-wal", "-shm"] {
            let _ = fs::remove_file(format!("{}{suffix}", path.display()));
        }
    }

    #[test]
    fn seeds_only_once_for_default_store() {
        let path = temp_db_path("seed");
        {
            let store = Store::open_file(&path).unwrap();
            store.seed_if_needed().unwrap();
            assert_eq!(store.list(StatusFilter::All, "").unwrap().len(), 3);
            store.seed_if_needed().unwrap();
        }
        {
            let store = Store::open_file(&path).unwrap();
            store.seed_if_needed().unwrap();
            assert_eq!(store.list(StatusFilter::All, "").unwrap().len(), 3);
        }
        for suffix in ["", "-wal", "-shm"] {
            let _ = fs::remove_file(format!("{}{suffix}", path.display()));
        }
    }

    #[test]
    fn reads_today_in_iso_format() {
        let store = store();
        let today = store.today().unwrap();
        assert_eq!(today.len(), 10);
        assert!(normalize_due_date(&today).unwrap().is_some());
    }
}
