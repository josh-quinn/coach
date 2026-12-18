use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};

const SCHEMA_VERSION: i64 = 7;

const SCHEMA: &str = "
CREATE TABLE tasks (
    id         INTEGER PRIMARY KEY,
    text       TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    status     TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'done', 'skipped')),
    slot       TEXT CHECK (slot IS NULL OR slot IN ('work', 'after', 'weekend')),
    actual_min INTEGER CHECK (actual_min IS NULL OR actual_min > 0),
    skip_reason TEXT CHECK (skip_reason IS NULL OR skip_reason IN
        ('frozen', 'cant-start', 'distracted', 'low-energy', 'no-time', 'other')),
    priority     INTEGER CHECK (priority IS NULL OR priority BETWEEN 1 AND 3),
    estimate_min INTEGER CHECK (estimate_min IS NULL OR estimate_min BETWEEN 1 AND 480),
    planned_at   INTEGER,
    closed_at    INTEGER,
    grp          TEXT,
    if_then      TEXT,
    obstacle_plan TEXT
);
CREATE TABLE steps (
    task_id  INTEGER NOT NULL REFERENCES tasks(id),
    position INTEGER NOT NULL,
    text     TEXT NOT NULL,
    PRIMARY KEY (task_id, position)
);
CREATE TABLE checkins (
    id         INTEGER PRIMARY KEY,
    created_at INTEGER NOT NULL,
    sleep      INTEGER NOT NULL CHECK (sleep BETWEEN 1 AND 5),
    energy     INTEGER NOT NULL CHECK (energy BETWEEN 1 AND 5),
    mood       INTEGER NOT NULL CHECK (mood BETWEEN 1 AND 5),
    note       TEXT,
    food       INTEGER CHECK (food IS NULL OR food IN (0, 1)),
    rest       INTEGER CHECK (rest IS NULL OR rest IN (0, 1)),
    exercise   INTEGER CHECK (exercise IS NULL OR exercise IN (0, 1)),
    enjoyment  INTEGER CHECK (enjoyment IS NULL OR enjoyment IN (0, 1)),
    social     INTEGER CHECK (social IS NULL OR social IN (0, 1))
);
";

const MIGRATE_V1_TO_V2: &str = "
ALTER TABLE tasks ADD COLUMN actual_min INTEGER CHECK (actual_min IS NULL OR actual_min > 0);
ALTER TABLE tasks ADD COLUMN skip_reason TEXT CHECK (skip_reason IS NULL OR skip_reason IN
    ('frozen', 'cant-start', 'distracted', 'low-energy', 'no-time', 'other'));
";

const MIGRATE_V2_TO_V3: &str = "
ALTER TABLE tasks ADD COLUMN priority INTEGER CHECK (priority IS NULL OR priority BETWEEN 1 AND 3);
ALTER TABLE tasks ADD COLUMN estimate_min INTEGER CHECK (estimate_min IS NULL OR estimate_min BETWEEN 1 AND 480);
ALTER TABLE tasks ADD COLUMN planned_at INTEGER;
CREATE TABLE steps (
    task_id  INTEGER NOT NULL REFERENCES tasks(id),
    position INTEGER NOT NULL,
    text     TEXT NOT NULL,
    PRIMARY KEY (task_id, position)
);
";

const MIGRATE_V3_TO_V4: &str = "
CREATE TABLE checkins (
    id         INTEGER PRIMARY KEY,
    created_at INTEGER NOT NULL,
    sleep      INTEGER NOT NULL CHECK (sleep BETWEEN 1 AND 5),
    energy     INTEGER NOT NULL CHECK (energy BETWEEN 1 AND 5),
    mood       INTEGER NOT NULL CHECK (mood BETWEEN 1 AND 5),
    note       TEXT,
    food       INTEGER CHECK (food IS NULL OR food IN (0, 1)),
    rest       INTEGER CHECK (rest IS NULL OR rest IN (0, 1)),
    exercise   INTEGER CHECK (exercise IS NULL OR exercise IN (0, 1)),
    enjoyment  INTEGER CHECK (enjoyment IS NULL OR enjoyment IN (0, 1)),
    social     INTEGER CHECK (social IS NULL OR social IN (0, 1))
);
";

const MIGRATE_V4_TO_V5: &str = "
ALTER TABLE tasks ADD COLUMN closed_at INTEGER;
";

const MIGRATE_V5_TO_V6: &str = "
ALTER TABLE tasks ADD COLUMN grp TEXT;
";

// Planner mode keeps its if-then plan and its plan for the likely obstacle (ADR 0010).
const MIGRATE_V6_TO_V7: &str = "
ALTER TABLE tasks ADD COLUMN if_then TEXT;
ALTER TABLE tasks ADD COLUMN obstacle_plan TEXT;
";
/// Turns what the owner typed into a group path such as `work/projx`: lower case, `/` between
/// levels, no spaces. `none` is not a path; callers handle it before they get here.
pub fn normalize_group(raw: &str) -> Result<String, String> {
    let path = raw.trim().trim_matches('/').to_lowercase();
    let bad = |why: &str| format!("bad group {raw:?}: {why}\nexample: work/projx");
    if path.is_empty() {
        return Err(bad("it is empty"));
    }
    for part in path.split('/') {
        if part.is_empty() {
            return Err(bad("it has an empty level"));
        }
        if part.chars().any(|c| c.is_whitespace() || c == '@') {
            return Err(bad("levels cannot contain spaces or @"));
        }
    }
    Ok(path)
}
/// SQL that keeps a task when it is in group `?1` or anywhere under it, or when `?1` is null.
const IN_GROUP: &str = "(?1 IS NULL OR grp = ?1 OR substr(grp, 1, length(?1) + 1) = ?1 || '/')";
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Open,
    Done,
    Skipped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Work,
    After,
    Weekend,
}

/// Why the owner skipped a task. The data later features use to spot patterns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    Frozen,
    CantStart,
    Distracted,
    LowEnergy,
    NoTime,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub id: i64,
    pub text: String,
    pub created_at: i64,
    pub status: Status,
    pub slot: Option<Slot>,
    pub actual_min: Option<i64>,
    pub skip_reason: Option<SkipReason>,
    pub priority: Option<i64>,
    pub estimate_min: Option<i64>,
    pub planned_at: Option<i64>,
    pub group: Option<String>,
}

/// A whole-number rating from 1 to 5.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Score(u8);

impl Score {
    pub fn new(n: i64) -> Option<Self> {
        u8::try_from(n)
            .ok()
            .filter(|n| (1..=5).contains(n))
            .map(Score)
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

/// Optional yes/no answers to the self-care questions. `None` means not answered.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SelfCare {
    pub food: Option<bool>,
    pub rest: Option<bool>,
    pub exercise: Option<bool>,
    pub enjoyment: Option<bool>,
    pub social: Option<bool>,
}

/// One morning check-in, ready to store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewCheckin {
    pub sleep: Score,
    pub energy: Score,
    pub mood: Score,
    pub note: Option<String>,
    pub self_care: SelfCare,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkin {
    pub id: i64,
    pub created_at: i64,
    pub entry: NewCheckin,
}

/// What planner mode adds to a plan: the if-then cue and what to do if the likely obstacle shows up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanNotes {
    pub if_then: String,
    pub obstacle_plan: String,
}

/// A validated plan for one task, ready to store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedTask {
    pub id: i64,
    pub priority: i64,
    pub slot: Slot,
    pub estimate_min: i64,
    pub steps: Vec<String>,
}

/// An open, planned task with its first step, as the focus picker reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenPlannedTask {
    pub id: i64,
    pub text: String,
    pub slot: Slot,
    pub priority: i64,
    pub estimate_min: i64,
    pub first_step: String,
}

/// A task closed by `done` or `skip` at a known time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosedTask {
    pub status: Status,
    pub skip_reason: Option<SkipReason>,
    pub estimate_min: Option<i64>,
    pub actual_min: Option<i64>,
    pub closed_at: i64,
}

const TASK_COLUMNS: &str = "id, text, created_at, status, slot, actual_min, skip_reason, priority, estimate_min, planned_at, grp";

impl Status {
    #[cfg(test)]
    fn as_str(self) -> &'static str {
        match self {
            Status::Open => "open",
            Status::Done => "done",
            Status::Skipped => "skipped",
        }
    }

    fn parse(s: &str) -> Result<Self, String> {
        match s {
            "open" => Ok(Status::Open),
            "done" => Ok(Status::Done),
            "skipped" => Ok(Status::Skipped),
            other => Err(format!("unknown status {other:?} in database")),
        }
    }
}

impl Slot {
    pub fn as_str(self) -> &'static str {
        match self {
            Slot::Work => "work",
            Slot::After => "after",
            Slot::Weekend => "weekend",
        }
    }

    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "work" => Ok(Slot::Work),
            "after" => Ok(Slot::After),
            "weekend" => Ok(Slot::Weekend),
            other => Err(format!("unknown slot {other:?} in database")),
        }
    }
}

impl SkipReason {
    pub const ALL: [SkipReason; 6] = [
        SkipReason::Frozen,
        SkipReason::CantStart,
        SkipReason::Distracted,
        SkipReason::LowEnergy,
        SkipReason::NoTime,
        SkipReason::Other,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            SkipReason::Frozen => "frozen",
            SkipReason::CantStart => "cant-start",
            SkipReason::Distracted => "distracted",
            SkipReason::LowEnergy => "low-energy",
            SkipReason::NoTime => "no-time",
            SkipReason::Other => "other",
        }
    }

    pub fn meaning(self) -> &'static str {
        match self {
            SkipReason::Frozen => "worried it won't be good enough",
            SkipReason::CantStart => "not sure how to begin",
            SkipReason::Distracted => "did other things instead",
            SkipReason::LowEnergy => "not enough energy today",
            SkipReason::NoTime => "not enough time today",
            SkipReason::Other => "something else",
        }
    }

    pub fn parse(s: &str) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|r| r.as_str() == s)
            .ok_or_else(|| format!("unknown skip reason {s:?}"))
    }
}

pub struct Store {
    conn: Connection,
}

impl Store {
    /// Opens the database at `path`, creating its parent directories and schema if needed.
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        }
        let conn =
            Connection::open(path).map_err(|e| format!("cannot open {}: {e}", path.display()))?;
        conn.pragma_update(None, "foreign_keys", true)
            .map_err(db_err)?;
        migrate(&conn)?;
        keep_private(path)?;
        Ok(Store { conn })
    }

    /// Saves `text` as a new open task, in `group` if given, and returns it.
    pub fn add(&self, text: &str, group: Option<&str>) -> Result<Task, String> {
        let created_at = now_unix();
        self.conn
            .execute(
                "INSERT INTO tasks (text, created_at, grp) VALUES (?1, ?2, ?3)",
                params![text, created_at, group],
            )
            .map_err(db_err)?;
        Ok(Task {
            id: self.conn.last_insert_rowid(),
            text: text.to_string(),
            created_at,
            status: Status::Open,
            slot: None,
            actual_min: None,
            skip_reason: None,
            priority: None,
            estimate_min: None,
            planned_at: None,
            group: group.map(str::to_string),
        })
    }

    /// Marks an open task done and stores the minutes it took, if given.
    pub fn complete(&self, id: i64, took: Option<i64>) -> Result<(), String> {
        self.close(
            id,
            "UPDATE tasks SET status = 'done', actual_min = ?2, closed_at = ?3 WHERE id = ?1 AND status = 'open'",
            took,
        )
    }

    /// Marks an open task skipped and stores why.
    pub fn skip(&self, id: i64, reason: SkipReason) -> Result<(), String> {
        self.close(
            id,
            "UPDATE tasks SET status = 'skipped', skip_reason = ?2, closed_at = ?3 WHERE id = ?1 AND status = 'open'",
            reason.as_str(),
        )
    }

    fn close(&self, id: i64, sql: &str, value: impl rusqlite::ToSql) -> Result<(), String> {
        match self
            .conn
            .execute(sql, params![id, value, now_unix()])
            .map_err(db_err)?
        {
            0 => Err(format!("no open task {id}")),
            _ => Ok(()),
        }
    }

    /// Returns the open tasks by group (ungrouped last), then oldest first. With `group`, only that group and its sub-groups.
    pub fn list(&self, group: Option<&str>) -> Result<Vec<Task>, String> {
        self.query_tasks(
            &format!(
                "WHERE status = 'open' AND {IN_GROUP} ORDER BY grp IS NULL, grp, created_at, id"
            ),
            params![group],
        )
    }

    /// Returns the open tasks that have no plan yet, oldest first. `group` filters as in `list`.
    pub fn unplanned(&self, group: Option<&str>) -> Result<Vec<Task>, String> {
        self.query_tasks(
            &format!("WHERE status = 'open' AND planned_at IS NULL AND {IN_GROUP} ORDER BY id"),
            params![group],
        )
    }

    /// Puts a task in `group`, or takes it out of any group with `None`.
    pub fn set_group(&self, id: i64, group: Option<&str>) -> Result<(), String> {
        match self
            .conn
            .execute(
                "UPDATE tasks SET grp = ?2 WHERE id = ?1",
                params![id, group],
            )
            .map_err(db_err)?
        {
            0 => Err(format!("no task {id}")),
            _ => Ok(()),
        }
    }

    /// Returns every group in use plus the parents they imply, sorted, each with the number of
    /// open tasks directly in it.
    pub fn groups(&self) -> Result<Vec<(String, usize)>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT grp, SUM(status = 'open') FROM tasks WHERE grp IS NOT NULL GROUP BY grp",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
            .map_err(db_err)?;
        let mut all = std::collections::BTreeMap::new();
        for row in rows {
            let (path, open) = row.map_err(db_err)?;
            let mut prefix = String::new();
            for part in path.split('/') {
                if !prefix.is_empty() {
                    prefix.push('/');
                }
                prefix.push_str(part);
                all.entry(prefix.clone()).or_insert(0usize);
            }
            all.insert(path, usize::try_from(open).unwrap_or(0));
        }
        Ok(all.into_iter().collect())
    }

    /// Returns the task with `id` in any status, or `None`.
    pub fn get(&self, id: i64) -> Result<Option<Task>, String> {
        Ok(self.query_tasks("WHERE id = ?1", params![id])?.pop())
    }

    /// Returns a task's steps in order.
    pub fn steps(&self, id: i64) -> Result<Vec<String>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT text FROM steps WHERE task_id = ?1 ORDER BY position")
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![id], |r| r.get::<_, String>(0))
            .map_err(db_err)?;
        rows.collect::<Result<_, _>>().map_err(db_err)
    }

    /// Stores every plan in one transaction. Any failure leaves all tasks untouched.
    /// A task that is not open, or already planned, is an error.
    pub fn save_plans(&self, plans: &[PlannedTask]) -> Result<(), String> {
        let planned_at = now_unix();
        let tx = self.conn.unchecked_transaction().map_err(db_err)?;
        for plan in plans {
            write_plan(&tx, plan, None, planned_at)?;
        }
        tx.commit().map_err(db_err)
    }

    /// Stores one planner-mode plan with its notes, in one transaction.
    pub fn save_plan_with_notes(
        &self,
        plan: &PlannedTask,
        notes: &PlanNotes,
    ) -> Result<(), String> {
        let tx = self.conn.unchecked_transaction().map_err(db_err)?;
        write_plan(&tx, plan, Some(notes), now_unix())?;
        tx.commit().map_err(db_err)
    }

    /// The planner-mode notes of a task, if it has any.
    pub fn plan_notes(&self, id: i64) -> Result<Option<PlanNotes>, String> {
        let row: Option<(Option<String>, Option<String>)> = self
            .conn
            .query_row(
                "SELECT if_then, obstacle_plan FROM tasks WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)?;
        Ok(match row {
            Some((Some(if_then), Some(obstacle_plan))) => Some(PlanNotes {
                if_then,
                obstacle_plan,
            }),
            _ => None,
        })
    }

    /// Stores a check-in and returns its id. Every check-in is kept, with its time.
    pub fn add_checkin(&self, entry: &NewCheckin) -> Result<i64, String> {
        let care = &entry.self_care;
        self.conn
            .execute(
                "INSERT INTO checkins
                 (created_at, sleep, energy, mood, note, food, rest, exercise, enjoyment, social)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    now_unix(),
                    entry.sleep.get(),
                    entry.energy.get(),
                    entry.mood.get(),
                    entry.note,
                    care.food,
                    care.rest,
                    care.exercise,
                    care.enjoyment,
                    care.social,
                ],
            )
            .map_err(db_err)?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Returns the most recent check-in, or `None` if there is none.
    pub fn latest_checkin(&self) -> Result<Option<Checkin>, String> {
        self.conn
            .query_row(
                &format!("SELECT {CHECKIN_COLUMNS} FROM checkins ORDER BY created_at DESC, id DESC LIMIT 1"),
                [],
                checkin_from_row,
            )
            .optional()
            .map_err(db_err)?
            .transpose()
    }

    /// Returns check-ins made at or after `since`, oldest first.
    pub fn checkins_since(&self, since: i64) -> Result<Vec<Checkin>, String> {
        let mut stmt = self
            .conn
            .prepare(&format!(
                "SELECT {CHECKIN_COLUMNS} FROM checkins WHERE created_at >= ?1 ORDER BY created_at, id"
            ))
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![since], checkin_from_row)
            .map_err(db_err)?;
        rows.map(|row| row.map_err(db_err)?).collect()
    }

    /// Returns open planned tasks that have a first step, oldest first.
    pub fn open_planned_tasks_with_first_step(
        &self,
        group: Option<&str>,
    ) -> Result<Vec<OpenPlannedTask>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT t.id, t.text, t.slot, t.priority, t.estimate_min, s.text
                 FROM tasks t JOIN steps s ON s.task_id = t.id AND s.position = 1
                 WHERE t.status = 'open' AND t.planned_at IS NOT NULL AND t.slot IS NOT NULL
                   AND t.priority IS NOT NULL AND t.estimate_min IS NOT NULL
                   AND (?1 IS NULL OR t.grp = ?1 OR substr(t.grp, 1, length(?1) + 1) = ?1 || '/')
                 ORDER BY t.id",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![group], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, String>(5)?,
                ))
            })
            .map_err(db_err)?;
        let mut tasks = Vec::new();
        for row in rows {
            let (id, text, slot, priority, estimate_min, first_step) = row.map_err(db_err)?;
            tasks.push(OpenPlannedTask {
                id,
                text,
                slot: Slot::parse(&slot)?,
                priority,
                estimate_min,
                first_step,
            });
        }
        Ok(tasks)
    }

    /// Returns tasks closed at or after `since`. Tasks closed before schema v5 have no time and are left out.
    pub fn closed_since(&self, since: i64) -> Result<Vec<ClosedTask>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT status, skip_reason, estimate_min, actual_min, closed_at FROM tasks
                 WHERE status IN ('done', 'skipped') AND closed_at >= ?1 ORDER BY closed_at, id",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![since], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, Option<i64>>(2)?,
                    r.get::<_, Option<i64>>(3)?,
                    r.get::<_, i64>(4)?,
                ))
            })
            .map_err(db_err)?;
        let mut tasks = Vec::new();
        for row in rows {
            let (status, skip_reason, estimate_min, actual_min, closed_at) = row.map_err(db_err)?;
            tasks.push(ClosedTask {
                status: Status::parse(&status)?,
                skip_reason: skip_reason.as_deref().map(SkipReason::parse).transpose()?,
                estimate_min,
                actual_min,
                closed_at,
            });
        }
        Ok(tasks)
    }

    fn query_tasks(&self, clause: &str, args: impl rusqlite::Params) -> Result<Vec<Task>, String> {
        let mut stmt = self
            .conn
            .prepare(&format!("SELECT {TASK_COLUMNS} FROM tasks {clause}"))
            .map_err(db_err)?;
        let rows = stmt
            .query_map(args, |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, Option<i64>>(5)?,
                    r.get::<_, Option<String>>(6)?,
                    r.get::<_, Option<i64>>(7)?,
                    r.get::<_, Option<i64>>(8)?,
                    r.get::<_, Option<i64>>(9)?,
                    r.get::<_, Option<String>>(10)?,
                ))
            })
            .map_err(db_err)?;
        let mut tasks = Vec::new();
        for row in rows {
            let (
                id,
                text,
                created_at,
                status,
                slot,
                actual_min,
                skip_reason,
                priority,
                estimate_min,
                planned_at,
                group,
            ) = row.map_err(db_err)?;
            tasks.push(Task {
                id,
                text,
                created_at,
                status: Status::parse(&status)?,
                slot: slot.as_deref().map(Slot::parse).transpose()?,
                actual_min,
                skip_reason: skip_reason.as_deref().map(SkipReason::parse).transpose()?,
                priority,
                estimate_min,
                planned_at,
                group,
            });
        }
        Ok(tasks)
    }
}

const CHECKIN_COLUMNS: &str =
    "id, created_at, sleep, energy, mood, note, food, rest, exercise, enjoyment, social";

fn checkin_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Result<Checkin, String>> {
    let scores = [r.get::<_, i64>(2)?, r.get(3)?, r.get(4)?].map(Score::new);
    let [Some(sleep), Some(energy), Some(mood)] = scores else {
        return Ok(Err(
            "check-in has a score outside 1 to 5 in the database".to_string()
        ));
    };
    Ok(Ok(Checkin {
        id: r.get(0)?,
        created_at: r.get(1)?,
        entry: NewCheckin {
            sleep,
            energy,
            mood,
            note: r.get(5)?,
            self_care: SelfCare {
                food: r.get(6)?,
                rest: r.get(7)?,
                exercise: r.get(8)?,
                enjoyment: r.get(9)?,
                social: r.get(10)?,
            },
        },
    }))
}

fn migrate(conn: &Connection) -> Result<(), String> {
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(db_err)?;
    let steps = match version {
        0 => &[SCHEMA][..],
        1 => &[
            MIGRATE_V1_TO_V2,
            MIGRATE_V2_TO_V3,
            MIGRATE_V3_TO_V4,
            MIGRATE_V4_TO_V5,
            MIGRATE_V5_TO_V6,
            MIGRATE_V6_TO_V7,
        ],
        2 => &[
            MIGRATE_V2_TO_V3,
            MIGRATE_V3_TO_V4,
            MIGRATE_V4_TO_V5,
            MIGRATE_V5_TO_V6,
            MIGRATE_V6_TO_V7,
        ],
        3 => &[
            MIGRATE_V3_TO_V4,
            MIGRATE_V4_TO_V5,
            MIGRATE_V5_TO_V6,
            MIGRATE_V6_TO_V7,
        ],
        4 => &[MIGRATE_V4_TO_V5, MIGRATE_V5_TO_V6, MIGRATE_V6_TO_V7],
        5 => &[MIGRATE_V5_TO_V6, MIGRATE_V6_TO_V7],
        6 => &[MIGRATE_V6_TO_V7],
        SCHEMA_VERSION => return Ok(()),
        other => {
            return Err(format!(
                "database schema version {other} is newer than this coach supports ({SCHEMA_VERSION})"
            ));
        }
    };
    conn.execute_batch(&format!(
        "BEGIN; {} PRAGMA user_version = {SCHEMA_VERSION}; COMMIT;",
        steps.concat()
    ))
    .map_err(db_err)
}

fn write_plan(
    tx: &rusqlite::Transaction<'_>,
    plan: &PlannedTask,
    notes: Option<&PlanNotes>,
    planned_at: i64,
) -> Result<(), String> {
    let changed = tx
        .execute(
            "UPDATE tasks SET priority = ?2, slot = ?3, estimate_min = ?4, planned_at = ?5,
                    if_then = ?6, obstacle_plan = ?7
             WHERE id = ?1 AND status = 'open' AND planned_at IS NULL",
            params![
                plan.id,
                plan.priority,
                plan.slot.as_str(),
                plan.estimate_min,
                planned_at,
                notes.map(|n| n.if_then.as_str()),
                notes.map(|n| n.obstacle_plan.as_str())
            ],
        )
        .map_err(db_err)?;
    if changed == 0 {
        return Err(format!("task {} cannot be planned", plan.id));
    }
    for (position, text) in (1_i64..).zip(&plan.steps) {
        tx.execute(
            "INSERT INTO steps (task_id, position, text) VALUES (?1, ?2, ?3)",
            params![plan.id, position, text],
        )
        .map_err(db_err)?;
    }
    Ok(())
}

/// Tasks and check-ins are personal, so only the owner may read the file.
#[cfg(unix)]
fn keep_private(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|e| format!("cannot make {} private: {e}", path.display()))
}

#[cfg(not(unix))]
fn keep_private(_: &Path) -> Result<(), String> {
    Ok(())
}

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

fn db_err(e: rusqlite::Error) -> String {
    format!("database error: {e}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_db(name: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("coach-store-{name}-{}", std::process::id())); // nosemgrep
        let _ = fs::remove_dir_all(&dir);
        (dir.join("nested/coach.db"), dir)
    }

    #[cfg(unix)]
    #[test]
    fn the_database_is_private_to_the_owner_new_or_old() {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let (path, dir) = temp_db("private");
        drop(Store::open(&path).unwrap());
        assert_eq!(mode(&path), 0o600);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        drop(Store::open(&path).unwrap());
        assert_eq!(mode(&path), 0o600, "an existing file is tightened");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn add_returns_an_open_unslotted_task_and_list_shows_it() {
        let (path, dir) = temp_db("add");
        let store = Store::open(&path).unwrap();
        let task = store.add("buy milk", None).unwrap();
        assert_eq!(task.text, "buy milk");
        assert_eq!(task.status, Status::Open);
        assert_eq!(task.slot, None);
        assert!(task.created_at > 1_700_000_000);
        assert_eq!(store.list(None).unwrap(), vec![task]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn list_is_in_insertion_order_and_survives_reopen() {
        let (path, dir) = temp_db("order");
        let store = Store::open(&path).unwrap();
        store.add("first", None).unwrap();
        store.add("second", None).unwrap();
        drop(store);
        let texts: Vec<String> = Store::open(&path)
            .unwrap()
            .list(None)
            .unwrap()
            .into_iter()
            .map(|t| t.text)
            .collect();
        assert_eq!(texts, ["first", "second"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn list_skips_tasks_that_are_not_open() {
        let (path, dir) = temp_db("status");
        let store = Store::open(&path).unwrap();
        store.add("keep", None).unwrap();
        let gone = store.add("gone", None).unwrap();
        store
            .conn
            .execute(
                "UPDATE tasks SET status = ?1 WHERE id = ?2",
                params![Status::Done.as_str(), gone.id],
            )
            .unwrap();
        let texts: Vec<String> = store
            .list(None)
            .unwrap()
            .into_iter()
            .map(|t| t.text)
            .collect();
        assert_eq!(texts, ["keep"]);
        fs::remove_dir_all(dir).unwrap();
    }

    const V1_SCHEMA: &str = "
CREATE TABLE tasks (
    id         INTEGER PRIMARY KEY,
    text       TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    status     TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'done', 'skipped')),
    slot       TEXT CHECK (slot IS NULL OR slot IN ('work', 'after', 'weekend'))
);
";

    fn v1_database(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let conn = Connection::open(path).unwrap();
        conn.execute_batch(&format!(
            "{V1_SCHEMA} PRAGMA user_version = 1;
             INSERT INTO tasks (text, created_at) VALUES ('old open', 100);
             INSERT INTO tasks (text, created_at, status, slot) VALUES ('old done', 200, 'done', 'work');"
        ))
        .unwrap();
    }

    fn user_version(path: &Path) -> i64 {
        Connection::open(path)
            .unwrap()
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap()
    }

    fn row(store: &Store, id: i64) -> (String, Option<i64>, Option<String>) {
        store
            .conn
            .query_row(
                "SELECT status, actual_min, skip_reason FROM tasks WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap()
    }

    #[test]
    fn a_v1_database_migrates_to_v5_and_keeps_its_rows() {
        let (path, dir) = temp_db("v1");
        v1_database(&path);
        let store = Store::open(&path).unwrap();
        assert_eq!(user_version(&path), SCHEMA_VERSION);
        let open = store.list(None).unwrap();
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].text, "old open");
        assert_eq!(open[0].created_at, 100);
        assert_eq!((open[0].actual_min, open[0].skip_reason), (None, None));
        let (status, _, _) = row(&store, 2);
        assert_eq!(status, "done");
        store.complete(1, Some(5)).unwrap();
        assert_eq!(row(&store, 1), ("done".into(), Some(5), None));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_v6_database_gains_the_planner_columns_and_keeps_its_plans() {
        let (path, dir) = temp_db("v6");
        let store = Store::open(&path).unwrap();
        let task = store.add("pay rent", None).unwrap();
        store
            .save_plans(&[plan(task.id, 2, &["open bank", "pay", "file receipt"])])
            .unwrap();
        drop(store);
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(
            "ALTER TABLE tasks DROP COLUMN if_then; ALTER TABLE tasks DROP COLUMN obstacle_plan;
             PRAGMA user_version = 6;",
        )
        .unwrap();
        drop(conn);
        let store = Store::open(&path).unwrap();
        assert_eq!(user_version(&path), 7);
        assert_eq!(store.steps(task.id).unwrap().len(), 3);
        assert_eq!(store.get(task.id).unwrap().unwrap().priority, Some(2));
        assert_eq!(store.plan_notes(task.id).unwrap(), None);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn plan_notes_are_saved_with_the_plan_and_default_mode_leaves_them_empty() {
        let (path, dir) = temp_db("notes");
        let store = Store::open(&path).unwrap();
        let a = store.add("a", None).unwrap();
        let b = store.add("b", None).unwrap();
        store
            .save_plans(&[plan(a.id, 1, &["x", "y", "z"])])
            .unwrap();
        let notes = PlanNotes {
            if_then: "If it is 9:00, then I open the file".into(),
            obstacle_plan: "If I get stuck, then I write one line".into(),
        };
        store
            .save_plan_with_notes(&plan(b.id, 2, &["x", "y", "z"]), &notes)
            .unwrap();
        assert_eq!(store.plan_notes(a.id).unwrap(), None);
        assert_eq!(store.plan_notes(b.id).unwrap(), Some(notes.clone()));
        assert_eq!(store.steps(b.id).unwrap().len(), 3);
        let again = store.save_plan_with_notes(&plan(b.id, 2, &["x", "y", "z"]), &notes);
        assert!(again.unwrap_err().contains("cannot be planned"));
        assert_eq!(
            store.steps(b.id).unwrap().len(),
            3,
            "a refused save adds no steps"
        );
        assert_eq!(store.plan_notes(99).unwrap(), None);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn migrating_twice_is_a_no_op() {
        let (path, dir) = temp_db("twice");
        v1_database(&path);
        drop(Store::open(&path).unwrap());
        let store = Store::open(&path).unwrap();
        assert_eq!(user_version(&path), SCHEMA_VERSION);
        assert_eq!(store.list(None).unwrap().len(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_failed_migration_rolls_back_and_stays_at_v1() {
        let (path, dir) = temp_db("rollback");
        v1_database(&path);
        Connection::open(&path)
            .unwrap()
            .execute_batch("ALTER TABLE tasks ADD COLUMN skip_reason TEXT")
            .unwrap();
        assert!(Store::open(&path).is_err());
        assert_eq!(user_version(&path), 1);
        let cols: i64 = Connection::open(&path)
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('tasks') WHERE name = 'actual_min'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(cols, 0);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn complete_stores_minutes_or_null() {
        let (path, dir) = temp_db("complete");
        let store = Store::open(&path).unwrap();
        let a = store.add("a", None).unwrap();
        let b = store.add("b", None).unwrap();
        store.complete(a.id, Some(25)).unwrap();
        store.complete(b.id, None).unwrap();
        assert_eq!(row(&store, a.id), ("done".into(), Some(25), None));
        assert_eq!(row(&store, b.id), ("done".into(), None, None));
        assert!(store.list(None).unwrap().is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn skip_stores_each_reason() {
        let (path, dir) = temp_db("skip");
        let store = Store::open(&path).unwrap();
        for reason in SkipReason::ALL {
            let task = store.add("t", None).unwrap();
            store.skip(task.id, reason).unwrap();
            let expected = (
                "skipped".to_string(),
                None,
                Some(reason.as_str().to_string()),
            );
            assert_eq!(row(&store, task.id), expected);
            assert_eq!(SkipReason::parse(reason.as_str()), Ok(reason));
        }
        assert!(SkipReason::parse("nonsense").is_err());
        assert!(store.list(None).unwrap().is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn complete_and_skip_refuse_unknown_and_closed_tasks_and_change_nothing() {
        let (path, dir) = temp_db("closed");
        let store = Store::open(&path).unwrap();
        let done = store.add("done", None).unwrap();
        let skipped = store.add("skipped", None).unwrap();
        store.complete(done.id, Some(10)).unwrap();
        store.skip(skipped.id, SkipReason::Frozen).unwrap();
        assert_eq!(store.complete(99, None), Err("no open task 99".into()));
        assert_eq!(
            store.skip(99, SkipReason::Other),
            Err("no open task 99".into())
        );
        assert!(store.complete(done.id, Some(99)).is_err());
        assert!(store.skip(done.id, SkipReason::Other).is_err());
        assert!(store.complete(skipped.id, None).is_err());
        assert!(store.skip(skipped.id, SkipReason::NoTime).is_err());
        assert_eq!(row(&store, done.id), ("done".into(), Some(10), None));
        assert_eq!(
            row(&store, skipped.id),
            ("skipped".into(), None, Some("frozen".into()))
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn check_constraints_reject_bad_minutes_and_reasons() {
        let (path, dir) = temp_db("check2");
        let store = Store::open(&path).unwrap();
        for bad in [
            "INSERT INTO tasks (text, created_at, actual_min) VALUES ('x', 0, 0)",
            "INSERT INTO tasks (text, created_at, actual_min) VALUES ('x', 0, -3)",
            "INSERT INTO tasks (text, created_at, skip_reason) VALUES ('x', 0, 'nope')",
        ] {
            assert!(store.conn.execute(bad, []).is_err(), "{bad}");
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn schema_version_is_set_and_a_newer_one_is_refused() {
        let (path, dir) = temp_db("version");
        drop(Store::open(&path).unwrap());
        let conn = Connection::open(&path).unwrap();
        let v: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, SCHEMA_VERSION);
        conn.execute_batch("PRAGMA user_version = 99").unwrap();
        drop(conn);
        let err = Store::open(&path).err().unwrap();
        assert!(err.contains("newer"), "{err}");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn check_constraints_reject_unknown_status_and_slot() {
        let (path, dir) = temp_db("check");
        let store = Store::open(&path).unwrap();
        let bad_status = store.conn.execute(
            "INSERT INTO tasks (text, created_at, status) VALUES ('x', 0, 'nope')",
            [],
        );
        let bad_slot = store.conn.execute(
            "INSERT INTO tasks (text, created_at, slot) VALUES ('x', 0, 'nope')",
            [],
        );
        assert!(bad_status.is_err() && bad_slot.is_err());
        assert_eq!(Slot::parse("work"), Ok(Slot::Work));
        assert_eq!(Slot::parse("after"), Ok(Slot::After));
        assert_eq!(Slot::parse("weekend"), Ok(Slot::Weekend));
        assert!(Slot::parse("nope").is_err());
        for status in [Status::Open, Status::Done, Status::Skipped] {
            assert_eq!(Status::parse(status.as_str()), Ok(status));
        }
        fs::remove_dir_all(dir).unwrap();
    }

    const V2_SCHEMA: &str = "
CREATE TABLE tasks (
    id         INTEGER PRIMARY KEY,
    text       TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    status     TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'done', 'skipped')),
    slot       TEXT CHECK (slot IS NULL OR slot IN ('work', 'after', 'weekend')),
    actual_min INTEGER CHECK (actual_min IS NULL OR actual_min > 0),
    skip_reason TEXT CHECK (skip_reason IS NULL OR skip_reason IN
        ('frozen', 'cant-start', 'distracted', 'low-energy', 'no-time', 'other'))
);
";

    fn v2_database(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let conn = Connection::open(path).unwrap();
        conn.execute_batch(&format!(
            "{V2_SCHEMA} PRAGMA user_version = 2;
             INSERT INTO tasks (text, created_at) VALUES ('v2 open', 100);
             INSERT INTO tasks (text, created_at, status, actual_min) VALUES ('v2 done', 200, 'done', 30);"
        ))
        .unwrap();
    }

    const V3_SCHEMA: &str = "
CREATE TABLE tasks (
    id         INTEGER PRIMARY KEY,
    text       TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    status     TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'done', 'skipped')),
    slot       TEXT CHECK (slot IS NULL OR slot IN ('work', 'after', 'weekend')),
    actual_min INTEGER CHECK (actual_min IS NULL OR actual_min > 0),
    skip_reason TEXT CHECK (skip_reason IS NULL OR skip_reason IN
        ('frozen', 'cant-start', 'distracted', 'low-energy', 'no-time', 'other')),
    priority     INTEGER CHECK (priority IS NULL OR priority BETWEEN 1 AND 3),
    estimate_min INTEGER CHECK (estimate_min IS NULL OR estimate_min BETWEEN 1 AND 480),
    planned_at   INTEGER
);
CREATE TABLE steps (
    task_id  INTEGER NOT NULL REFERENCES tasks(id),
    position INTEGER NOT NULL,
    text     TEXT NOT NULL,
    PRIMARY KEY (task_id, position)
);
";

    fn v3_database(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let conn = Connection::open(path).unwrap();
        conn.execute_batch(&format!(
            "{V3_SCHEMA} PRAGMA user_version = 3;
             INSERT INTO tasks (text, created_at) VALUES ('v3 open', 100);
             INSERT INTO steps (task_id, position, text) VALUES (1, 1, 'first step');"
        ))
        .unwrap();
    }

    fn checkin_count(path: &Path) -> i64 {
        Connection::open(path)
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name = 'checkins'",
                [],
                |r| r.get(0),
            )
            .unwrap()
    }

    #[test]
    fn a_v3_database_migrates_to_v5_and_keeps_its_rows() {
        let (path, dir) = temp_db("v3");
        v3_database(&path);
        let store = Store::open(&path).unwrap();
        assert_eq!(user_version(&path), SCHEMA_VERSION);
        assert_eq!(checkin_count(&path), 1);
        assert_eq!(store.list(None).unwrap()[0].text, "v3 open");
        assert_eq!(store.steps(1).unwrap(), ["first step"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn migrating_v3_twice_is_a_no_op() {
        let (path, dir) = temp_db("v3twice");
        v3_database(&path);
        drop(Store::open(&path).unwrap());
        let store = Store::open(&path).unwrap();
        assert_eq!(user_version(&path), SCHEMA_VERSION);
        assert_eq!(store.list(None).unwrap().len(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_failed_v3_migration_rolls_back_and_stays_at_v3() {
        let (path, dir) = temp_db("v3rollback");
        v3_database(&path);
        Connection::open(&path)
            .unwrap()
            .execute_batch("CREATE TABLE checkins (id INTEGER PRIMARY KEY)")
            .unwrap();
        assert!(Store::open(&path).is_err());
        assert_eq!(user_version(&path), 3);
        let tasks: i64 = Connection::open(&path)
            .unwrap()
            .query_row("SELECT COUNT(*) FROM tasks", [], |r| r.get(0))
            .unwrap();
        assert_eq!(tasks, 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_fresh_database_has_the_checkins_table_with_its_checks() {
        let (path, dir) = temp_db("v4fresh");
        let store = Store::open(&path).unwrap();
        assert_eq!(user_version(&path), SCHEMA_VERSION);
        assert_eq!(checkin_count(&path), 1);
        let insert = |cols: &str, vals: &str| {
            store.conn.execute(
                &format!("INSERT INTO checkins (created_at, sleep, energy, mood{cols}) VALUES (0, {vals})"),
                [],
            )
        };
        assert!(insert("", "3, 3, 3").is_ok());
        for bad in ["0, 3, 3", "3, 6, 3", "3, 3, 0"] {
            assert!(insert("", bad).is_err(), "{bad}");
        }
        assert!(insert(", food", "3, 3, 3, 2").is_err());
        assert!(insert(", social", "3, 3, 3, 1").is_ok());
        fs::remove_dir_all(dir).unwrap();
    }

    fn sample_checkin() -> NewCheckin {
        let score = |n| Score::new(n).unwrap();
        NewCheckin {
            sleep: score(2),
            energy: score(4),
            mood: score(5),
            note: Some("a quiet day".into()),
            self_care: SelfCare {
                food: Some(true),
                rest: Some(false),
                exercise: None,
                enjoyment: Some(true),
                social: None,
            },
        }
    }

    #[test]
    fn score_accepts_only_one_to_five() {
        for n in 1..=5 {
            assert_eq!(Score::new(n).map(Score::get), Some(n as u8));
        }
        for n in [0, 6, -1, 256, i64::MAX] {
            assert_eq!(Score::new(n), None, "{n}");
        }
    }

    #[test]
    fn a_checkin_round_trips_and_the_latest_wins() {
        let (path, dir) = temp_db("checkin");
        let store = Store::open(&path).unwrap();
        assert_eq!(store.latest_checkin().unwrap(), None);
        let first = store.add_checkin(&sample_checkin()).unwrap();
        let bare = NewCheckin {
            note: None,
            self_care: SelfCare::default(),
            ..sample_checkin()
        };
        let second = store.add_checkin(&bare).unwrap();
        assert_eq!((first, second), (1, 2));
        let latest = store.latest_checkin().unwrap().unwrap();
        assert_eq!((latest.id, latest.entry), (2, bare));
        assert!(latest.created_at > 1_700_000_000);
        let stored: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM checkins", [], |r| r.get(0))
            .unwrap();
        assert_eq!(stored, 2);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_checkin_keeps_every_field_across_reopen() {
        let (path, dir) = temp_db("checkin-reopen");
        drop(Store::open(&path).unwrap().add_checkin(&sample_checkin()));
        let latest = Store::open(&path).unwrap().latest_checkin().unwrap();
        assert_eq!(latest.unwrap().entry, sample_checkin());
        fs::remove_dir_all(dir).unwrap();
    }

    fn plan(id: i64, priority: i64, steps: &[&str]) -> PlannedTask {
        PlannedTask {
            id,
            priority,
            slot: Slot::After,
            estimate_min: 20,
            steps: steps.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn a_v2_database_migrates_to_v5_and_keeps_its_rows() {
        let (path, dir) = temp_db("v2");
        v2_database(&path);
        let store = Store::open(&path).unwrap();
        assert_eq!(user_version(&path), SCHEMA_VERSION);
        let open = store.list(None).unwrap();
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].text, "v2 open");
        assert_eq!(open[0].planned_at, None);
        assert_eq!(row(&store, 2), ("done".into(), Some(30), None));
        store.save_plans(&[plan(1, 1, &["a", "b", "c"])]).unwrap();
        assert_eq!(store.steps(1).unwrap(), ["a", "b", "c"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn migrating_v2_twice_is_a_no_op() {
        let (path, dir) = temp_db("v2twice");
        v2_database(&path);
        drop(Store::open(&path).unwrap());
        let store = Store::open(&path).unwrap();
        assert_eq!(user_version(&path), SCHEMA_VERSION);
        assert_eq!(store.list(None).unwrap().len(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_failed_v2_migration_rolls_back_and_stays_at_v2() {
        let (path, dir) = temp_db("v2rollback");
        v2_database(&path);
        Connection::open(&path)
            .unwrap()
            .execute_batch("ALTER TABLE tasks ADD COLUMN planned_at INTEGER")
            .unwrap();
        assert!(Store::open(&path).is_err());
        assert_eq!(user_version(&path), 2);
        let tables: i64 = Connection::open(&path)
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name = 'steps'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(tables, 0);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn foreign_keys_are_enforced_and_planning_checks_reject_bad_values() {
        let (path, dir) = temp_db("v3checks");
        let store = Store::open(&path).unwrap();
        store.add("x", None).unwrap();
        for bad in [
            "INSERT INTO steps (task_id, position, text) VALUES (99, 1, 'orphan')",
            "UPDATE tasks SET priority = 0",
            "UPDATE tasks SET priority = 4",
            "UPDATE tasks SET estimate_min = 0",
            "UPDATE tasks SET estimate_min = 481",
        ] {
            assert!(store.conn.execute(bad, []).is_err(), "{bad}");
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn save_plans_stores_results_and_hides_planned_tasks_from_unplanned() {
        let (path, dir) = temp_db("save");
        let store = Store::open(&path).unwrap();
        store.add("one", None).unwrap();
        store.add("two", None).unwrap();
        assert_eq!(store.unplanned(None).unwrap().len(), 2);
        store.save_plans(&[plan(2, 3, &["x", "y", "z"])]).unwrap();
        let left = store.unplanned(None).unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].id, 1);
        let two = store.get(2).unwrap().unwrap();
        assert_eq!(
            (two.priority, two.slot, two.estimate_min),
            (Some(3), Some(Slot::After), Some(20))
        );
        assert!(two.planned_at.unwrap() > 1_700_000_000);
        assert_eq!(store.steps(2).unwrap(), ["x", "y", "z"]);
        assert_eq!(store.get(1).unwrap().unwrap().planned_at, None);
        assert_eq!(store.get(99).unwrap(), None);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unplanned_skips_closed_tasks_and_is_oldest_first() {
        let (path, dir) = temp_db("unplanned");
        let store = Store::open(&path).unwrap();
        for t in ["a", "b", "c"] {
            store.add(t, None).unwrap();
        }
        store.skip(2, SkipReason::Other).unwrap();
        let ids: Vec<i64> = store
            .unplanned(None)
            .unwrap()
            .iter()
            .map(|t| t.id)
            .collect();
        assert_eq!(ids, [1, 3]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn save_plans_rolls_back_everything_when_one_plan_fails() {
        let (path, dir) = temp_db("txn");
        let store = Store::open(&path).unwrap();
        store.add("one", None).unwrap();
        store.add("two", None).unwrap();
        let result = store.save_plans(&[plan(1, 1, &["a", "b", "c"]), plan(99, 1, &["a"])]);
        assert!(result.is_err());
        assert_eq!(store.unplanned(None).unwrap().len(), 2);
        assert!(store.steps(1).unwrap().is_empty());
        let again = store.save_plans(&[plan(1, 1, &["a", "b", "c"])]);
        assert!(again.is_ok());
        assert!(store.save_plans(&[plan(1, 2, &["q", "r", "s"])]).is_err());
        assert_eq!(store.steps(1).unwrap(), ["a", "b", "c"]);
        fs::remove_dir_all(dir).unwrap();
    }

    fn closed_at(store: &Store, id: i64) -> Option<i64> {
        store
            .conn
            .query_row(
                "SELECT closed_at FROM tasks WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .unwrap()
    }

    #[test]
    fn done_and_skip_set_closed_at_to_now() {
        let (path, dir) = temp_db("closedat");
        let store = Store::open(&path).unwrap();
        let (a, b, c) = (
            store.add("a", None).unwrap(),
            store.add("b", None).unwrap(),
            store.add("c", None).unwrap(),
        );
        let before = now_unix();
        store.complete(a.id, None).unwrap();
        store.skip(b.id, SkipReason::Frozen).unwrap();
        let after = now_unix();
        for id in [a.id, b.id] {
            let at = closed_at(&store, id).expect("closed_at is set");
            assert!((before..=after).contains(&at), "{at}");
        }
        assert_eq!(closed_at(&store, c.id), None);
        fs::remove_dir_all(dir).unwrap();
    }

    const V4_SCHEMA: &str = "
CREATE TABLE tasks (
    id         INTEGER PRIMARY KEY,
    text       TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    status     TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'done', 'skipped')),
    slot       TEXT CHECK (slot IS NULL OR slot IN ('work', 'after', 'weekend')),
    actual_min INTEGER CHECK (actual_min IS NULL OR actual_min > 0),
    skip_reason TEXT CHECK (skip_reason IS NULL OR skip_reason IN
        ('frozen', 'cant-start', 'distracted', 'low-energy', 'no-time', 'other')),
    priority     INTEGER CHECK (priority IS NULL OR priority BETWEEN 1 AND 3),
    estimate_min INTEGER CHECK (estimate_min IS NULL OR estimate_min BETWEEN 1 AND 480),
    planned_at   INTEGER
);
CREATE TABLE steps (
    task_id  INTEGER NOT NULL REFERENCES tasks(id),
    position INTEGER NOT NULL,
    text     TEXT NOT NULL,
    PRIMARY KEY (task_id, position)
);
CREATE TABLE checkins (
    id         INTEGER PRIMARY KEY,
    created_at INTEGER NOT NULL,
    sleep      INTEGER NOT NULL CHECK (sleep BETWEEN 1 AND 5),
    energy     INTEGER NOT NULL CHECK (energy BETWEEN 1 AND 5),
    mood       INTEGER NOT NULL CHECK (mood BETWEEN 1 AND 5),
    note       TEXT,
    food       INTEGER CHECK (food IS NULL OR food IN (0, 1)),
    rest       INTEGER CHECK (rest IS NULL OR rest IN (0, 1)),
    exercise   INTEGER CHECK (exercise IS NULL OR exercise IN (0, 1)),
    enjoyment  INTEGER CHECK (enjoyment IS NULL OR enjoyment IN (0, 1)),
    social     INTEGER CHECK (social IS NULL OR social IN (0, 1))
);
";

    fn v4_database(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let conn = Connection::open(path).unwrap();
        conn.execute_batch(&format!(
            "{V4_SCHEMA} PRAGMA user_version = 4;
             INSERT INTO tasks (text, created_at, status, actual_min) VALUES ('v4 done', 100, 'done', 12);
             INSERT INTO tasks (text, created_at) VALUES ('v4 open', 200);"
        ))
        .unwrap();
    }

    #[test]
    fn a_v4_database_migrates_to_v5_and_keeps_its_rows_with_null_closed_at() {
        let (path, dir) = temp_db("v4");
        v4_database(&path);
        let store = Store::open(&path).unwrap();
        assert_eq!(user_version(&path), SCHEMA_VERSION);
        assert_eq!(store.list(None).unwrap()[0].text, "v4 open");
        assert_eq!(row(&store, 1), ("done".into(), Some(12), None));
        assert_eq!(closed_at(&store, 1), None);
        store.complete(2, None).unwrap();
        assert!(closed_at(&store, 2).is_some());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn migrating_v4_twice_is_a_no_op() {
        let (path, dir) = temp_db("v4twice");
        v4_database(&path);
        drop(Store::open(&path).unwrap());
        let store = Store::open(&path).unwrap();
        assert_eq!(user_version(&path), SCHEMA_VERSION);
        assert_eq!(store.list(None).unwrap().len(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_failed_v4_migration_rolls_back_and_stays_at_v4() {
        let (path, dir) = temp_db("v4rollback");
        v4_database(&path);
        Connection::open(&path)
            .unwrap()
            .execute_batch("ALTER TABLE tasks ADD COLUMN closed_at INTEGER")
            .unwrap();
        assert!(Store::open(&path).is_err());
        assert_eq!(user_version(&path), 4);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_fresh_database_is_at_v5() {
        let (path, dir) = temp_db("v5fresh");
        drop(Store::open(&path).unwrap());
        assert_eq!(user_version(&path), SCHEMA_VERSION);
        fs::remove_dir_all(dir).unwrap();
    }

    fn insert_checkin_at(store: &Store, created_at: i64, energy: i64) {
        store
            .conn
            .execute(
                "INSERT INTO checkins (created_at, sleep, energy, mood) VALUES (?1, 3, ?2, 3)",
                params![created_at, energy],
            )
            .unwrap();
    }

    #[test]
    fn the_latest_check_in_is_the_newest_by_time_not_by_id() {
        let (path, dir) = temp_db("latest_by_time");
        let store = Store::open(&path).unwrap();
        insert_checkin_at(&store, 300, 5);
        insert_checkin_at(&store, 100, 1);
        assert_eq!(store.latest_checkin().unwrap().unwrap().created_at, 300);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn checkins_since_returns_the_window_oldest_first() {
        let (path, dir) = temp_db("checkins_since");
        let store = Store::open(&path).unwrap();
        insert_checkin_at(&store, 100, 1);
        insert_checkin_at(&store, 200, 2);
        insert_checkin_at(&store, 300, 3);
        let got: Vec<(i64, u8)> = store
            .checkins_since(200)
            .unwrap()
            .iter()
            .map(|c| (c.created_at, c.entry.energy.get()))
            .collect();
        assert_eq!(got, [(200, 2), (300, 3)]);
        assert!(store.checkins_since(301).unwrap().is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn open_planned_tasks_carry_their_first_step_and_skip_everything_else() {
        let (path, dir) = temp_db("open_planned");
        let store = Store::open(&path).unwrap();
        for text in ["planned", "unplanned", "finished", "later"] {
            store.add(text, None).unwrap();
        }
        store
            .save_plans(&[
                plan(1, 2, &["open the doc", "write a line"]),
                plan(3, 1, &["x"]),
                plan(4, 3, &["call", "wait"]),
            ])
            .unwrap();
        store.complete(3, None).unwrap();
        let got = store.open_planned_tasks_with_first_step(None).unwrap();
        assert_eq!(
            got,
            [
                OpenPlannedTask {
                    id: 1,
                    text: "planned".into(),
                    slot: Slot::After,
                    priority: 2,
                    estimate_min: 20,
                    first_step: "open the doc".into(),
                },
                OpenPlannedTask {
                    id: 4,
                    text: "later".into(),
                    slot: Slot::After,
                    priority: 3,
                    estimate_min: 20,
                    first_step: "call".into(),
                },
            ]
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn closed_since_returns_closed_tasks_in_the_window_and_ignores_the_rest() {
        let (path, dir) = temp_db("closed_since");
        let store = Store::open(&path).unwrap();
        for text in ["a", "b", "c", "d", "e"] {
            store.add(text, None).unwrap();
        }
        store
            .conn
            .execute_batch(
                "UPDATE tasks SET status = 'done', actual_min = 30, estimate_min = 20, closed_at = 500 WHERE id = 1;
                 UPDATE tasks SET status = 'skipped', skip_reason = 'frozen', closed_at = 600 WHERE id = 2;
                 UPDATE tasks SET status = 'done', closed_at = 100 WHERE id = 3;
                 UPDATE tasks SET status = 'done' WHERE id = 4;",
            )
            .unwrap();
        let mut got = store.closed_since(400).unwrap();
        got.sort_by_key(|c| c.closed_at);
        assert_eq!(
            got,
            [
                ClosedTask {
                    status: Status::Done,
                    skip_reason: None,
                    estimate_min: Some(20),
                    actual_min: Some(30),
                    closed_at: 500,
                },
                ClosedTask {
                    status: Status::Skipped,
                    skip_reason: Some(SkipReason::Frozen),
                    estimate_min: None,
                    actual_min: None,
                    closed_at: 600,
                },
            ]
        );
        fs::remove_dir_all(dir).unwrap();
    }

    fn temp_store(name: &str) -> (Store, PathBuf) {
        let (path, dir) = temp_db(name);
        (Store::open(&path).unwrap(), dir)
    }

    #[test]
    fn group_paths_are_tidied_and_bad_ones_refused() {
        assert_eq!(normalize_group(" /Work/ProjX/ "), Ok("work/projx".into()));
        for bad in ["", "  ", "/", "work//x", "my work", "a@b"] {
            assert!(normalize_group(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_group_filter_includes_sub_groups_but_not_look_alike_names() {
        let (store, dir) = temp_store("groups-filter");
        for (text, group) in [
            ("a", Some("work")),
            ("b", Some("work/projx")),
            ("c", Some("workshop")),
            ("d", Some("personal")),
            ("e", None),
        ] {
            store.add(text, group).unwrap();
        }
        let texts =
            |g| -> Vec<String> { store.list(g).unwrap().into_iter().map(|t| t.text).collect() };
        assert_eq!(texts(Some("work")), ["a", "b"]);
        assert_eq!(texts(Some("work/projx")), ["b"]);
        assert_eq!(texts(Some("nothing")), Vec::<String>::new());
        assert_eq!(texts(None), ["d", "a", "b", "c", "e"]);
        assert_eq!(store.unplanned(Some("personal")).unwrap().len(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn set_group_moves_a_task_and_none_clears_it() {
        let (store, dir) = temp_store("groups-move");
        let task = store.add("x", None).unwrap();
        store.set_group(task.id, Some("work/projx")).unwrap();
        assert_eq!(store.list(Some("work")).unwrap().len(), 1);
        store.set_group(task.id, None).unwrap();
        assert!(store.list(Some("work")).unwrap().is_empty());
        assert_eq!(store.list(None).unwrap().len(), 1);
        assert_eq!(store.set_group(99, None), Err("no task 99".to_string()));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn groups_lists_implied_parents_with_open_counts() {
        let (store, dir) = temp_store("groups-list");
        store.add("a", Some("work/projx")).unwrap();
        let b = store.add("b", Some("work/projx")).unwrap();
        store.add("c", Some("personal")).unwrap();
        store.add("loose", None).unwrap();
        store.complete(b.id, None).unwrap();
        assert_eq!(
            store.groups().unwrap(),
            [
                ("personal".to_string(), 1),
                ("work".to_string(), 0),
                ("work/projx".to_string(), 1),
            ]
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_v5_database_migrates_to_v6_with_no_groups() {
        let (path, dir) = temp_db("v5");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(&format!(
                "{V4_SCHEMA} ALTER TABLE tasks ADD COLUMN closed_at INTEGER;
                 PRAGMA user_version = 5;
                 INSERT INTO tasks (text, created_at) VALUES ('old', 1);"
            ))
            .unwrap();
        }
        let store = Store::open(&path).unwrap();
        assert_eq!(user_version(&path), SCHEMA_VERSION);
        assert_eq!(store.list(None).unwrap().len(), 1);
        assert!(store.groups().unwrap().is_empty());
        fs::remove_dir_all(dir).unwrap();
    }
}
