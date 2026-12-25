//! Epic Games Launcher: one JSON `.item` manifest per installed app, in
//! `%ProgramData%\Epic\EpicGamesLauncher\Data\Manifests` (classic launcher)
//! or `%LOCALAPPDATA%\com.epicgames.eglv2\import-scan\v1-items` (games that the
//! new launcher took over). Games installed with the new launcher itself are
//! only in its `installations.jsonl`.

use super::exe_pick::pick_main_exe;
use super::registry::{self, UninstallEntry};
use super::{path_str, DetectedGame};
use crate::error::AppResult;
use crate::models::Platform;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Manifest {
    display_name: Option<String>,
    install_location: Option<String>,
    launch_executable: Option<String>,
    launch_command: Option<String>,
    app_name: Option<String>,
    catalog_namespace: Option<String>,
    catalog_item_id: Option<String>,
    main_game_app_name: Option<String>,
    #[serde(default)]
    app_categories: Vec<String>,
    #[serde(default, rename = "bIsIncompleteInstall")]
    incomplete: bool,
}

/// Where the launcher keeps its install manifests. The classic launcher uses
/// ProgramData; the new launcher (December 2026) keeps the same `.item` files
/// in `%LOCALAPPDATA%\com.epicgames.eglv2\import-scan\v1-items`. Both are read
/// so either version (or a machine mid-migration) is found.
fn manifest_dirs() -> Vec<PathBuf> {
    let program_data = std::env::var_os("PROGRAMDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    let mut dirs = vec![program_data.join(r"Epic\EpicGamesLauncher\Data\Manifests")];
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(PathBuf::from(local).join(r"com.epicgames.eglv2\import-scan\v1-items"));
    }
    dirs.into_iter().filter(|d| d.is_dir()).collect()
}

pub fn detect() -> AppResult<Vec<DetectedGame>> {
    let apps = registry::uninstall_entries();
    let mut lists: Vec<_> = manifest_dirs().iter().map(|d| detect_in(d)).collect();
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let file = PathBuf::from(local).join(r"com.epicgames.eglv2\installations.jsonl");
        if let Ok(raw) = std::fs::read(file) {
            lists.push(installations(&String::from_utf8_lossy(&raw), &apps));
        }
    }
    // Epic also lists every game in "Installed apps". This still works when the
    // launcher changes its own files again.
    lists.push(from_installed_apps(&apps));
    Ok(merge(lists.into_iter()))
}

/// `"...EpicGamesLauncher.exe" "com.epicgames.launcher://apps/<ns>:<item>:<app>?action=uninstall"`
fn from_installed_apps(apps: &[UninstallEntry]) -> Vec<DetectedGame> {
    let read = |a: &UninstallEntry| {
        let app = a.key.strip_prefix("EpicGames-")?;
        let ids = a.uninstall_string.split_once("com.epicgames.launcher://apps/")?.1.split('?').next()?.replace("%3A", ":");
        let [namespace, item, _] = ids.split(':').collect::<Vec<_>>()[..] else { return None };
        let dir = a.install_location.as_deref().map(PathBuf::from).filter(|d| d.is_dir())?;
        let mut g = DetectedGame::new(Platform::Epic, app, a.name.trim());
        g.exe_path = pick_main_exe(&dir, &a.name).map(|p| path_str(&p));
        g.install_dir = Some(path_str(&dir));
        g.launch_uri = Some(launch_uri(namespace, item, app));
        Some(g)
    };
    apps.iter().filter_map(read).collect()
}

/// One line of the new launcher's `installations.jsonl`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Installation {
    installation_id: String,
    #[serde(default)]
    complete: bool,
    /// The installed version. Missing until the first download is done.
    version: Option<String>,
    dir: String,
    namespace: String,
    item_id: String,
    artifact_id: String,
    #[serde(default)]
    launch_command: String,
    #[serde(default)]
    launch_executable: String,
    dependency_config: Option<DependencyConfig>,
}

#[derive(Deserialize)]
struct DependencyConfig {
    #[serde(default)]
    entries: HashMap<String, Dependency>,
}

#[derive(Deserialize)]
struct Dependency {
    #[serde(default)]
    dependencies: Vec<String>,
}

/// Games from `installations.jsonl`. The file is a journal: the last line of an
/// installation counts. It has no names, so they come from "Installed apps".
fn installations(text: &str, apps: &[UninstallEntry]) -> Vec<DetectedGame> {
    let mut last: Vec<Installation> = Vec::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        // The first line only describes the file.
        let Ok(entry) = serde_json::from_str::<Installation>(line) else { continue };
        last.retain(|x| x.installation_id != entry.installation_id);
        last.push(entry);
    }
    let mut out = Vec::new();
    for x in last {
        let addon = x.dependency_config.as_ref().and_then(|c| c.entries.get(&x.artifact_id)).is_some_and(|d| !d.dependencies.is_empty());
        let install = PathBuf::from(&x.dir);
        if addon || !(x.complete || x.version.is_some()) || x.launch_executable.is_empty() || !install.is_dir() {
            continue;
        }
        let key = format!("EpicGames-{}", x.artifact_id);
        let folder = install.file_name().map(|n| n.to_string_lossy().into_owned());
        let Some(name) = apps.iter().find(|a| a.key.eq_ignore_ascii_case(&key)).map(|a| a.name.clone()).or(folder) else { continue };
        let mut g = DetectedGame::new(Platform::Epic, x.artifact_id.clone(), name.trim());
        g.install_dir = Some(path_str(&install));
        let exe = install.join(&x.launch_executable);
        if exe.is_file() {
            g.exe_path = Some(path_str(&exe));
            g.launch_args = x.launch_command.trim().to_string();
        }
        g.launch_uri = Some(launch_uri(&x.namespace, &x.item_id, &x.artifact_id));
        out.push(g);
    }
    out
}

fn launch_uri(namespace: &str, item: &str, app: &str) -> String {
    format!("com.epicgames.launcher://apps/{namespace}%3A{item}%3A{app}?action=launch&silent=true")
}

/// One entry per app, the first folder winning.
fn merge(lists: impl Iterator<Item = Vec<DetectedGame>>) -> Vec<DetectedGame> {
    let mut seen = std::collections::HashSet::new();
    lists.flatten().filter(|g| seen.insert(g.platform_id.clone())).collect()
}

pub fn detect_in(dir: &Path) -> Vec<DetectedGame> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else { return out };
    for e in entries.flatten() {
        if e.path().extension().and_then(|x| x.to_str()) != Some("item") {
            continue;
        }
        let Ok(bytes) = std::fs::read(e.path()) else { continue };
        // Manifests may carry a BOM or non-UTF-8 characters in display names.
        let text = String::from_utf8_lossy(&bytes);
        let Ok(m) = serde_json::from_str::<Manifest>(text.trim_start_matches('\u{feff}')) else { continue };
        let (Some(name), Some(app), Some(loc)) = (m.display_name, m.app_name, m.install_location) else { continue };
        // Skip DLC/add-ons (they name a different main game), engines,
        // plugins and hidden content packs. An empty main game name means the
        // item is a game itself.
        if m.incomplete
            || m.main_game_app_name.as_deref().map(|x| !x.is_empty() && x != app).unwrap_or(false)
            || m.app_categories.iter().any(|c| matches!(c.as_str(), "engines" | "plugins" | "addons" | "hidden"))
        {
            continue;
        }
        let install = PathBuf::from(&loc);
        if !install.is_dir() {
            continue;
        }
        let mut g = DetectedGame::new(Platform::Epic, app.clone(), name.trim());
        g.install_dir = Some(path_str(&install));
        if let Some(exe) = m.launch_executable.filter(|x| !x.is_empty()) {
            let p = install.join(exe);
            if p.is_file() {
                g.exe_path = Some(path_str(&p));
                g.launch_args = m.launch_command.unwrap_or_default().trim().to_string();
            }
        }
        if let (Some(ns), Some(item)) = (m.catalog_namespace, m.catalog_item_id) {
            g.launch_uri = Some(launch_uri(&ns, &item, &app));
        }
        out.push(g);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_manifests_and_skips_dlc() {
        let d = tempfile::tempdir().unwrap();
        let game_dir = tempfile::tempdir().unwrap();
        std::fs::write(game_dir.path().join("Game.exe"), b"x").unwrap();
        let loc = game_dir.path().to_string_lossy().replace('\\', "\\\\");
        std::fs::write(
            d.path().join("a.item"),
            format!(r#"{{"DisplayName":"Fortnite","InstallLocation":"{loc}","LaunchExecutable":"Game.exe","AppName":"Fortnite","CatalogNamespace":"fn","CatalogItemId":"abc","MainGameAppName":"Fortnite","AppCategories":["public","games"]}}"#),
        )
        .unwrap();
        std::fs::write(
            d.path().join("b.item"),
            format!(r#"{{"DisplayName":"Some DLC","InstallLocation":"{loc}","AppName":"dlc1","MainGameAppName":"Fortnite"}}"#),
        )
        .unwrap();
        // Real Fortnite manifests use an empty main game name; content packs are "hidden".
        std::fs::write(
            d.path().join("c.item"),
            format!(r#"{{"DisplayName":"Other Game","InstallLocation":"{loc}","AppName":"Other","MainGameAppName":"","AppCategories":["games","applications"]}}"#),
        )
        .unwrap();
        std::fs::write(
            d.path().join("d.item"),
            format!(r#"{{"DisplayName":"Content pack","InstallLocation":"{loc}","AppName":"pack1","MainGameAppName":"Fortnite","AppCategories":["hidden"]}}"#),
        )
        .unwrap();
        std::fs::write(d.path().join("broken.item"), "{oops").unwrap();
        let mut g = detect_in(d.path());
        g.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(g.len(), 2);
        assert_eq!(g[1].name, "Other Game");
        g.truncate(1);
        assert_eq!(g[0].name, "Fortnite");
        assert!(g[0].exe_path.as_deref().unwrap().ends_with("Game.exe"));
        assert_eq!(
            g[0].launch_uri.as_deref(),
            Some("com.epicgames.launcher://apps/fn%3Aabc%3AFortnite?action=launch&silent=true")
        );
    }

    #[test]
    fn reads_the_journal_of_the_new_launcher() {
        let d = tempfile::tempdir().unwrap();
        let game = d.path().join("Fortnite");
        std::fs::create_dir_all(game.join("Win64")).unwrap();
        std::fs::write(game.join(r"Win64\Boot.exe"), b"x").unwrap();
        let dir = game.to_string_lossy().replace('\\', "\\\\");
        let line = |id: &str, app: &str, state: &str, dir: &str| {
            format!(r#"{{"installationId":"{id}",{state},"dir":"{dir}","namespace":"fn","itemId":"abc","artifactId":"{app}","dependencyConfig":{{"entries":{{"Fortnite":{{"dependencies":[]}},"pack":{{"dependencies":["Fortnite"]}}}}}},"launchCommand":" -x=1","launchExecutable":"Win64/Boot.exe"}}"#)
        };
        let half = r#""complete":false,"pendingVersion":"1""#;
        let done = r#""complete":true,"version":"1""#;
        let text = [
            r#"{"version":1,"entries":5}"#.to_string(),
            line("1", "Fortnite", half, &dir),
            line("1", "Fortnite", done, &dir),
            line("2", "pack", done, &dir),
            line("3", "Loading", half, &dir),
            line("4", "Gone", done, "C:\\\\does-not-exist-rx"),
            "{oops".to_string(),
        ]
        .join("\n");
        let app = UninstallEntry { key: "EpicGames-Fortnite".into(), name: "Fortnite Name".into(), publisher: String::new(), install_location: None, uninstall_string: String::new() };
        let g = installations(&text, &[app]);
        assert_eq!(g.len(), 1);
        assert_eq!((g[0].platform_id.as_str(), g[0].name.as_str(), g[0].launch_args.as_str()), ("Fortnite", "Fortnite Name", "-x=1"));
        assert!(g[0].exe_path.as_deref().unwrap().ends_with(r"Win64\Boot.exe"));
        assert_eq!(g[0].launch_uri.as_deref(), Some("com.epicgames.launcher://apps/fn%3Aabc%3AFortnite?action=launch&silent=true"));
        // Without an entry in "Installed apps" the folder gives the name.
        assert_eq!(installations(&text, &[])[0].name, "Fortnite");
    }

    #[test]
    fn installed_apps_are_the_last_resort() {
        let d = tempfile::tempdir().unwrap();
        let entry = |key: &str, uninstall: &str| UninstallEntry {
            key: key.into(),
            name: "Some Game".into(),
            publisher: String::new(),
            install_location: Some(d.path().to_string_lossy().into_owned()),
            uninstall_string: uninstall.into(),
        };
        let g = from_installed_apps(&[
            entry("EpicGames-Some", r#""C:\E.exe" "com.epicgames.launcher://apps/ns:item:Some?action=uninstall""#),
            entry("EpicGames-Broken", "nothing"),
            entry("Other", "com.epicgames.launcher://apps/a:b:c?action=uninstall"),
        ]);
        assert_eq!(g.len(), 1);
        assert_eq!((g[0].platform_id.as_str(), g[0].name.as_str()), ("Some", "Some Game"));
        assert_eq!(g[0].launch_uri.as_deref(), Some("com.epicgames.launcher://apps/ns%3Aitem%3ASome?action=launch&silent=true"));
    }

    #[test]
    fn both_folders_merge_without_duplicates() {
        let a = vec![DetectedGame::new(Platform::Epic, "Fortnite", "Fortnite")];
        let b = vec![DetectedGame::new(Platform::Epic, "Fortnite", "Fortnite"), DetectedGame::new(Platform::Epic, "Other", "Other")];
        let m = merge([a, b].into_iter());
        assert_eq!(m.iter().map(|g| g.platform_id.as_str()).collect::<Vec<_>>(), ["Fortnite", "Other"]);
    }

    /// Reads this machine's Epic manifests (run with --ignored).
    #[test]
    #[ignore]
    fn real_machine() {
        for g in detect().unwrap() {
            println!("{} | {} | {:?}", g.platform_id, g.name, g.exe_path);
        }
    }
}
