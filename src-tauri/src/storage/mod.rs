//! Local persistence: SQLite database in the user's AppData folder.
//!
//! Safety measures:
//! - WAL journal + transactions for every multi-step write.
//! - Schema migrations tracked with `PRAGMA user_version`.
//! - Automatic backups (daily, before migrations, before import/restore).
//! - If the database is corrupt it is moved aside and the newest valid backup
//!   is restored; if there is none, a fresh database is created.

pub mod collections;
pub mod environments;
pub mod games;
pub mod profiles;
pub mod sessions;

use crate::error::{AppError, AppResult};
use crate::models::{now_millis, BackupInfo};
use crate::settings::Settings;
use rusqlite::{Connection, ErrorCode, OptionalExtension};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const DB_FILE: &str = "library.db";
/// The data folder's name while the app was called LAMA LAUNCHER.
const OLD_DATA_DIR: &str = "com.lamalauncher.app";
const MAX_BACKUPS: usize = 10;
const AUTO_BACKUP_INTERVAL_MS: i64 = 24 * 60 * 60 * 1000;

pub(crate) const MIGRATIONS: &[&str] = &[
    // v1: initial schema
    r#"
    CREATE TABLE profiles (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        enabled INTEGER NOT NULL DEFAULT 1,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL
    );
    CREATE TABLE companions (
        id INTEGER PRIMARY KEY,
        profile_id INTEGER NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
        position INTEGER NOT NULL,
        name TEXT NOT NULL,
        exe_path TEXT NOT NULL,
        args TEXT NOT NULL DEFAULT '',
        working_dir TEXT,
        enabled INTEGER NOT NULL DEFAULT 1,
        delay_ms INTEGER NOT NULL DEFAULT 0,
        close_on_exit INTEGER NOT NULL DEFAULT 0,
        detect_name TEXT
    );
    CREATE INDEX companions_profile ON companions(profile_id, position);
    CREATE TABLE games (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        platform TEXT NOT NULL,
        platform_id TEXT,
        install_dir TEXT,
        exe_path TEXT,
        user_exe INTEGER NOT NULL DEFAULT 0,
        launch_args TEXT NOT NULL DEFAULT '',
        working_dir TEXT,
        launch_uri TEXT,
        launch_mode TEXT NOT NULL DEFAULT 'executable',
        detected_artwork TEXT,
        custom_artwork TEXT,
        favorite INTEGER NOT NULL DEFAULT 0,
        tags TEXT NOT NULL DEFAULT '[]',
        profile_id INTEGER REFERENCES profiles(id) ON DELETE SET NULL,
        detected INTEGER NOT NULL DEFAULT 0,
        removed INTEGER NOT NULL DEFAULT 0,
        missing INTEGER NOT NULL DEFAULT 0,
        added_at INTEGER NOT NULL,
        last_played_at INTEGER,
        play_count INTEGER NOT NULL DEFAULT 0,
        playtime_secs INTEGER NOT NULL DEFAULT 0
    );
    CREATE UNIQUE INDEX games_platform_key ON games(platform, platform_id) WHERE platform_id IS NOT NULL;
    CREATE TABLE settings (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
    "#,
    // v2: per-profile app cleanup, removal no longer blacklists games,
    // downloaded artwork.
    r#"
    ALTER TABLE profiles ADD COLUMN close_apps_on_exit INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE companions ADD COLUMN keep_open INTEGER NOT NULL DEFAULT 0;
    UPDATE profiles SET close_apps_on_exit = 1
        WHERE id IN (SELECT profile_id FROM companions WHERE close_on_exit = 1);
    UPDATE companions SET keep_open = 1
        WHERE close_on_exit = 0 AND profile_id IN (SELECT id FROM profiles WHERE close_apps_on_exit = 1);
    ALTER TABLE companions DROP COLUMN close_on_exit;
    DELETE FROM games WHERE removed = 1;
    ALTER TABLE games DROP COLUMN removed;
    ALTER TABLE games ADD COLUMN fetched_artwork TEXT;
    ALTER TABLE games ADD COLUMN artwork_checked_at INTEGER;
    "#,
    // v3: several profiles per game (games.profile_id is the default),
    // profile game options and notes, per-game profile choice.
    r#"
    CREATE TABLE game_profiles (
        game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
        profile_id INTEGER NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
        PRIMARY KEY (game_id, profile_id)
    );
    CREATE INDEX game_profiles_profile ON game_profiles(profile_id);
    INSERT INTO game_profiles (game_id, profile_id) SELECT id, profile_id FROM games WHERE profile_id IS NOT NULL;
    ALTER TABLE games ADD COLUMN profile_pick TEXT NOT NULL DEFAULT 'default';
    ALTER TABLE games ADD COLUMN last_profile_id INTEGER REFERENCES profiles(id) ON DELETE SET NULL;
    ALTER TABLE profiles ADD COLUMN game_args TEXT NOT NULL DEFAULT '';
    ALTER TABLE profiles ADD COLUMN game_working_dir TEXT;
    ALTER TABLE profiles ADD COLUMN game_env TEXT NOT NULL DEFAULT '[]';
    ALTER TABLE profiles ADD COLUMN notes TEXT NOT NULL DEFAULT '';
    "#,
    // v4: gaming environments.
    r#"
    CREATE TABLE environments (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        close_apps_on_exit INTEGER NOT NULL DEFAULT 0,
        game_id INTEGER REFERENCES games(id) ON DELETE SET NULL,
        profile_id INTEGER REFERENCES profiles(id) ON DELETE SET NULL,
        notes TEXT NOT NULL DEFAULT '',
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL
    );
    CREATE TABLE environment_apps (
        id INTEGER PRIMARY KEY,
        environment_id INTEGER NOT NULL REFERENCES environments(id) ON DELETE CASCADE,
        position INTEGER NOT NULL,
        name TEXT NOT NULL,
        exe_path TEXT NOT NULL,
        args TEXT NOT NULL DEFAULT '',
        working_dir TEXT,
        enabled INTEGER NOT NULL DEFAULT 1,
        delay_ms INTEGER NOT NULL DEFAULT 0,
        keep_open INTEGER NOT NULL DEFAULT 0,
        detect_name TEXT
    );
    CREATE INDEX environment_apps_env ON environment_apps(environment_id, position);
    "#,
    // v5: collections (nested; smart ones store rules), hidden games, game notes.
    r#"
    CREATE TABLE collections (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        parent_id INTEGER REFERENCES collections(id) ON DELETE CASCADE,
        rules TEXT,
        created_at INTEGER NOT NULL
    );
    CREATE TABLE collection_games (
        collection_id INTEGER NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
        game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
        PRIMARY KEY (collection_id, game_id)
    );
    CREATE INDEX collection_games_game ON collection_games(game_id);
    ALTER TABLE games ADD COLUMN hidden INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE games ADD COLUMN notes TEXT NOT NULL DEFAULT '';
    "#,
    // v6: automatic profile rules and advanced launch options.
    r#"
    ALTER TABLE profiles ADD COLUMN auto_rules TEXT NOT NULL DEFAULT '[]';
    ALTER TABLE profiles ADD COLUMN priority TEXT NOT NULL DEFAULT 'normal';
    ALTER TABLE profiles ADD COLUMN game_delay_ms INTEGER NOT NULL DEFAULT 0;
    -- v6 also merges environments into profiles (see environments::merge_into_profiles).
    -- Existing profiles were made for games: with apps -> game + apps, without -> game only.
    ALTER TABLE profiles ADD COLUMN kind TEXT NOT NULL DEFAULT 'gameApps';
    UPDATE profiles SET kind = 'game' WHERE NOT EXISTS (SELECT 1 FROM companions WHERE companions.profile_id = profiles.id);
    -- The environments tables are kept (not deleted); this records where each one went.
    ALTER TABLE environments ADD COLUMN merged_into_profile INTEGER;
    "#,
    // v7: play session history (one row per finished session).
    r#"
    CREATE TABLE sessions (
        id            INTEGER PRIMARY KEY,
        game_id       INTEGER REFERENCES games(id) ON DELETE SET NULL,
        game_name     TEXT NOT NULL,
        profile_id    INTEGER REFERENCES profiles(id) ON DELETE SET NULL,
        profile_name  TEXT,
        started_at    INTEGER NOT NULL,
        ended_at      INTEGER,
        duration_secs INTEGER,
        apps          TEXT NOT NULL DEFAULT '[]',
        outcome       TEXT NOT NULL
    );
    CREATE INDEX sessions_by_time ON sessions(started_at DESC);
    CREATE INDEX sessions_by_game ON sessions(game_id, started_at DESC);
    "#,
    // v8: the separate "game only" profile type was folded into "game + apps"
    // (a game profile whose app list may be empty). Nothing else changes.
    r#"
    UPDATE profiles SET kind = 'gameApps' WHERE kind = 'game';
    "#,
    // v9: Raspberry X can now read covers from the new Epic launcher's catalog. Epic
    // games that only got a program icon are looked up again on next start
    // instead of waiting a week.
    r#"
    UPDATE games SET artwork_checked_at = NULL
     WHERE platform = 'epic' AND (fetched_artwork IS NULL OR fetched_artwork LIKE '%-icon.png');
    "#,
    // v10: the library's custom order (set by dragging games).
    r#"
    ALTER TABLE games ADD COLUMN sort_index INTEGER;
    "#,
    // v11: playtime a store (Steam, GOG Galaxy) recorded, shown as a note.
    // Filled in by the next scan.
    r#"
    ALTER TABLE games ADD COLUMN imported_playtime_secs INTEGER NOT NULL DEFAULT 0;
    "#,
    // v12: Raspberry X can now find the covers of newer Steam games. Games that got
    // no cover (or only a program icon) are looked up again on next start.
    r#"
    UPDATE games SET artwork_checked_at = NULL
     WHERE platform NOT IN ('roblox', 'riot') AND (fetched_artwork IS NULL OR fetched_artwork LIKE '%-icon.png');
    "#,
];

pub struct Db {
    conn: Mutex<Connection>,
    pub backups_dir: PathBuf,
}

enum OpenError {
    Corrupt(String),
    Other(AppError),
}

/// Take over the data folder from the time the app was called LAMA LAUNCHER.
/// The folder is renamed, never copied or merged, so there is always exactly
/// one library. Each step can be repeated if it was interrupted.
pub fn adopt_old_data(data_dir: &Path) -> AppResult<()> {
    if data_dir.join(DB_FILE).exists() {
        return Ok(());
    }
    let old_dir = data_dir.with_file_name(OLD_DATA_DIR);
    if !data_dir.join("lama.db").exists() && old_dir.join("lama.db").exists() {
        // Only removes an empty folder.
        let _ = std::fs::remove_dir(data_dir);
        std::fs::rename(&old_dir, data_dir)
            .map_err(|e| AppError::new(format!("The library of the old version could not be taken over. Close LAMA LAUNCHER and try again. ({e})")))?;
    }
    if !data_dir.join("lama.db").exists() {
        return Ok(());
    }
    for b in std::fs::read_dir(data_dir.join("backups")).into_iter().flatten().flatten() {
        if let Some(rest) = b.file_name().to_str().and_then(|n| n.strip_prefix("lama-")) {
            let _ = std::fs::rename(b.path(), b.path().with_file_name(format!("library-{rest}")));
        }
    }
    // The write-ahead log first: it may hold the latest changes, and the
    // database's own name decides whether this step is done.
    for ext in ["db-wal", "db-shm", "db"] {
        let from = data_dir.join(format!("lama.{ext}"));
        if from.exists() {
            std::fs::rename(&from, data_dir.join(format!("library.{ext}")))?;
        }
    }
    Ok(())
}

/// The same for WebView2's folder (it only holds the chosen library sorting
/// and caches, so a failure doesn't matter). Must run before any window exists.
pub fn adopt_old_webview() {
    let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else { return };
    let (old, new) = (local.join(OLD_DATA_DIR), local.join("com.raspberryx.launcher"));
    if old.exists() && !new.exists() {
        let _ = std::fs::rename(old, new);
    }
}

/// Covers are stored with their full path: follow the renamed data folder
/// (also after an older backup was restored).
fn repoint_covers(c: &Connection, data_dir: &Path) -> AppResult<()> {
    let old = format!("{}\\", data_dir.with_file_name(OLD_DATA_DIR).display());
    let new = format!("{}\\", data_dir.display());
    for col in ["custom_artwork", "fetched_artwork"] {
        c.execute(
            &format!("UPDATE games SET {col} = ?2 || substr({col}, length(?1) + 1) WHERE lower(substr({col}, 1, length(?1))) = lower(?1)"),
            [&old, &new],
        )?;
    }
    Ok(())
}

impl Db {
    /// Open (or create) the database in `data_dir`. Returns user-facing notices
    /// about any recovery that happened.
    pub fn open(data_dir: &Path) -> AppResult<(Db, Vec<String>)> {
        std::fs::create_dir_all(data_dir)?;
        let backups_dir = data_dir.join("backups");
        std::fs::create_dir_all(&backups_dir)?;
        let path = data_dir.join(DB_FILE);
        let mut notices = Vec::new();

        let conn = match try_open(&path, &backups_dir, &mut notices) {
            Ok(c) => c,
            Err(OpenError::Other(e)) => return Err(e),
            Err(OpenError::Corrupt(reason)) => {
                let moved = quarantine(&path)?;
                notices.push(tr!(
                    "Your Raspberry X database was damaged ({reason}). The damaged file was kept as {file}.",
                    reason = reason,
                    file = moved.file_name().and_then(|n| n.to_str()).unwrap_or(".corrupt")
                ));
                let mut restored = None;
                for b in list_backup_files(&backups_dir) {
                    let candidate = backups_dir.join(&b.file_name);
                    if std::fs::copy(&candidate, &path).is_ok() {
                        match try_open(&path, &backups_dir, &mut notices) {
                            Ok(c) => {
                                restored = Some((c, b.file_name));
                                break;
                            }
                            Err(_) => {
                                let _ = std::fs::remove_file(&path);
                            }
                        }
                    }
                }
                match restored {
                    Some((c, name)) => {
                        notices.push(tr!("Your data was restored from backup {name}.", name = name));
                        c
                    }
                    None => {
                        notices.push(tr!("No usable backup was found, so Raspberry X started with an empty library."));
                        match try_open(&path, &backups_dir, &mut notices) {
                            Ok(c) => c,
                            Err(OpenError::Corrupt(r)) => return Err(AppError::new(r)),
                            Err(OpenError::Other(e)) => return Err(e),
                        }
                    }
                }
            }
        };

        repoint_covers(&conn, data_dir)?;
        let db = Db { conn: Mutex::new(conn), backups_dir };
        db.auto_backup();
        Ok((db, notices))
    }

    /// Run `f` with exclusive access to the connection.
    pub fn with<T>(&self, f: impl FnOnce(&mut Connection) -> AppResult<T>) -> AppResult<T> {
        let mut guard = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    }

    pub fn load_settings(&self) -> AppResult<(Settings, bool)> {
        self.with(|c| {
            let raw: Option<String> = c
                .query_row("SELECT value FROM settings WHERE key = 'app'", [], |r| r.get(0))
                .optional()?;
            Ok(match raw {
                Some(raw) => Settings::from_json_tolerant(&raw),
                None => (Settings::default(), false),
            })
        })
    }

    pub fn save_settings(&self, s: &Settings) -> AppResult<()> {
        let json = serde_json::to_string(s)?;
        self.with(|c| {
            c.execute(
                "INSERT INTO settings (key, value) VALUES ('app', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [json],
            )?;
            Ok(())
        })
    }

    /// Write a consistent copy of the database to the backups folder.
    pub fn create_backup(&self) -> AppResult<BackupInfo> {
        let name = format!("library-{}.db", now_millis());
        let target = self.backups_dir.join(&name);
        self.with(|c| {
            c.execute("VACUUM INTO ?1", [target.to_string_lossy().to_string()])?;
            Ok(())
        })?;
        prune_backups(&self.backups_dir);
        let size_bytes = std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0);
        Ok(BackupInfo { created_at: parse_backup_time(&name).unwrap_or(0), file_name: name, size_bytes })
    }

    fn auto_backup(&self) {
        let newest = list_backup_files(&self.backups_dir).first().map(|b| b.created_at);
        let due = match newest {
            Some(t) => now_millis() - t > AUTO_BACKUP_INTERVAL_MS,
            None => true,
        };
        let has_data = self
            .with(|c| Ok(c.query_row("SELECT (SELECT COUNT(*) FROM games) + (SELECT COUNT(*) FROM profiles)", [], |r| r.get::<_, i64>(0))?))
            .unwrap_or(0)
            > 0;
        if due && has_data {
            let _ = self.create_backup();
        }
    }
}

fn try_open(path: &Path, backups_dir: &Path, notices: &mut Vec<String>) -> Result<Connection, OpenError> {
    let existed = path.exists();
    let conn = Connection::open(path).map_err(classify)?;
    conn.busy_timeout(std::time::Duration::from_secs(5)).map_err(classify)?;
    conn.pragma_update(None, "journal_mode", "WAL").map_err(classify)?;
    conn.pragma_update(None, "synchronous", "NORMAL").map_err(classify)?;
    conn.pragma_update(None, "foreign_keys", "ON").map_err(classify)?;
    if existed {
        let check: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0)).map_err(classify)?;
        if check != "ok" {
            return Err(OpenError::Corrupt(check));
        }
    }
    let mut conn = conn;
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(classify)?;
    if version > MIGRATIONS.len() as i64 {
        notices.push(tr!("This data was created by a newer version of Raspberry X Launcher. Some data may not show correctly."));
        return Ok(conn);
    }
    if version > 0 && version < MIGRATIONS.len() as i64 {
        // Back up before changing the schema of existing data.
        let name = format!("library-{}.db", now_millis());
        let _ = conn.execute("VACUUM INTO ?1", [backups_dir.join(name).to_string_lossy().to_string()]);
    }
    migrate(&mut conn).map_err(OpenError::Other)?;
    Ok(conn)
}

fn classify(e: rusqlite::Error) -> OpenError {
    match &e {
        rusqlite::Error::SqliteFailure(f, msg)
            if matches!(f.code, ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) =>
        {
            OpenError::Corrupt(msg.clone().unwrap_or_else(|| f.to_string()))
        }
        _ => OpenError::Other(e.into()),
    }
}

pub fn migrate(conn: &mut Connection) -> AppResult<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(version.max(0) as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        if i + 1 == 6 {
            environments::merge_into_profiles(&tx)?;
        }
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

/// Move a damaged database (and its WAL files) out of the way.
fn quarantine(path: &Path) -> AppResult<PathBuf> {
    let stamp = now_millis();
    let target = path.with_file_name(format!("library.corrupt-{stamp}.db"));
    std::fs::rename(path, &target)?;
    for ext in ["db-wal", "db-shm"] {
        let side = path.with_extension(ext);
        if side.exists() {
            let _ = std::fs::rename(&side, target.with_extension(format!("{ext}")));
        }
    }
    Ok(target)
}

fn parse_backup_time(name: &str) -> Option<i64> {
    name.strip_prefix("library-")?.strip_suffix(".db")?.parse().ok()
}

/// Backups sorted newest first.
fn list_backup_files(dir: &Path) -> Vec<BackupInfo> {
    let mut out: Vec<BackupInfo> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let created_at = parse_backup_time(&name)?;
            let size_bytes = e.metadata().ok()?.len();
            Some(BackupInfo { file_name: name, created_at, size_bytes })
        })
        .collect();
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    out
}

fn prune_backups(dir: &Path) {
    for old in list_backup_files(dir).into_iter().skip(MAX_BACKUPS) {
        let _ = std::fs::remove_file(dir.join(old.file_name));
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn temp_db() -> (tempfile::TempDir, Db) {
        let dir = tempfile::tempdir().unwrap();
        let (db, notices) = Db::open(dir.path()).unwrap();
        assert!(notices.is_empty());
        (dir, db)
    }

    #[test]
    fn old_data_folder_is_taken_over() {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join(OLD_DATA_DIR);
        let new = root.path().join("com.raspberryx.launcher");
        let cover = old.join("covers").join("1.jpg");
        {
            let (db, _) = Db::open(&old).unwrap();
            db.with(|c| {
                c.execute(
                    "INSERT INTO games (name, platform, fetched_artwork, custom_artwork, added_at) VALUES ('A', 'manual', ?1, 'D:\\mine.png', 0)",
                    [cover.to_string_lossy()],
                )?;
                Ok(())
            })
            .unwrap();
            db.create_backup().unwrap();
        }
        // Names used by the old version.
        std::fs::rename(old.join("library.db"), old.join("lama.db")).unwrap();
        for b in std::fs::read_dir(old.join("backups")).unwrap().flatten() {
            let n = b.file_name().to_string_lossy().replace("library-", "lama-");
            std::fs::rename(b.path(), b.path().with_file_name(n)).unwrap();
        }
        std::fs::create_dir_all(&new).unwrap();

        adopt_old_data(&new).unwrap();
        adopt_old_data(&new).unwrap();
        assert!(!old.exists());
        let (db, notices) = Db::open(&new).unwrap();
        assert!(notices.is_empty());
        let (fetched, custom): (String, String) =
            db.with(|c| Ok(c.query_row("SELECT fetched_artwork, custom_artwork FROM games", [], |r| Ok((r.get(0)?, r.get(1)?)))?)).unwrap();
        assert_eq!(std::path::PathBuf::from(fetched), new.join("covers").join("1.jpg"));
        assert_eq!(custom, "D:\\mine.png", "files elsewhere keep their path");
        assert!(!list_backup_files(&new.join("backups")).is_empty());
    }

    #[test]
    fn creates_schema_and_persists_settings() {
        let dir = tempfile::tempdir().unwrap();
        {
            let (db, _) = Db::open(dir.path()).unwrap();
            let mut s = Settings::default();
            s.start_minimized = true;
            s.card_size = crate::settings::CardSize::Large;
            db.save_settings(&s).unwrap();
        }
        let (db, _) = Db::open(dir.path()).unwrap();
        let (s, repaired) = db.load_settings().unwrap();
        assert!(!repaired);
        assert!(s.start_minimized);
        assert_eq!(s.card_size, crate::settings::CardSize::Large);
    }

    #[test]
    fn corrupt_database_is_recovered_from_backup() {
        let dir = tempfile::tempdir().unwrap();
        {
            let (db, _) = Db::open(dir.path()).unwrap();
            db.with(|c| {
                c.execute("INSERT INTO profiles (name, enabled, created_at, updated_at) VALUES ('Kept', 1, 0, 0)", [])?;
                Ok(())
            })
            .unwrap();
            db.create_backup().unwrap();
        }
        // Overwrite the database with garbage.
        let path = dir.path().join(DB_FILE);
        let _ = std::fs::remove_file(path.with_extension("db-wal"));
        let _ = std::fs::remove_file(path.with_extension("db-shm"));
        std::fs::write(&path, vec![0x42u8; 8192]).unwrap();

        let (db, notices) = Db::open(dir.path()).unwrap();
        assert!(notices.iter().any(|n| n.contains("restored from backup")), "{notices:?}");
        let name: String = db.with(|c| Ok(c.query_row("SELECT name FROM profiles", [], |r| r.get(0))?)).unwrap();
        assert_eq!(name, "Kept");
        assert!(std::fs::read_dir(dir.path()).unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains("corrupt")));
    }

    #[test]
    fn corrupt_database_without_backup_starts_fresh() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(DB_FILE), vec![0x13u8; 4096]).unwrap();
        let (db, notices) = Db::open(dir.path()).unwrap();
        assert!(notices.iter().any(|n| n.contains("empty library")));
        let n: i64 = db.with(|c| Ok(c.query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))?)).unwrap();
        assert_eq!(n, 0);
    }


    /// `RX_DB_COPY=<folder with a copy of library.db, or a folder that doesn't
    /// exist yet next to a copied com.lamalauncher.app> cargo test migrate_real_copy -- --ignored --nocapture`
    /// upgrades a copy of a real database and checks that nothing was lost.
    #[test]
    #[ignore]
    fn migrate_real_copy() {
        let Ok(dir) = std::env::var("RX_DB_COPY") else { return };
        let dir = std::path::PathBuf::from(dir);
        adopt_old_data(&dir).unwrap();
        let before: (i64, i64, i64, i64) = {
            let c = Connection::open(dir.join(DB_FILE)).unwrap();
            let envs = c.query_row("SELECT COUNT(*) FROM environments", [], |r| r.get(0)).unwrap_or(0);
            (
                c.query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0)).unwrap(),
                c.query_row("SELECT COUNT(*) FROM profiles", [], |r| r.get(0)).unwrap(),
                c.query_row("SELECT COUNT(*) FROM games WHERE profile_id IS NOT NULL", [], |r| r.get(0)).unwrap(),
                envs,
            )
        };
        let (db, notices) = Db::open(&dir).unwrap();
        assert!(notices.is_empty(), "{notices:?}");
        db.with(|c| {
            let version: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
            let games = games::list(c)?;
            let profiles = profiles::list(c)?;
            println!("schema v{version}: {} games, {} profiles (before: {before:?})", games.len(), profiles.len());
            assert_eq!(version as usize, MIGRATIONS.len());
            assert_eq!(games.len() as i64, before.0);
            // Every environment became a profile; nothing else was added or lost.
            assert_eq!(profiles.len() as i64, before.1 + before.3);
            let kept: i64 = c.query_row("SELECT COUNT(*) FROM environments", [], |r| r.get(0))?;
            assert_eq!(kept, before.3, "environment rows are kept");
            let with_default = games.iter().filter(|g| g.profile_id.is_some()).count() as i64;
            assert_eq!(with_default, before.2);
            for g in &games {
                if let Some(p) = g.profile_id {
                    assert!(g.profile_ids.contains(&p), "{} keeps its profile", g.name);
                }
            }
            Ok(())
        })
        .unwrap();
    }
}
