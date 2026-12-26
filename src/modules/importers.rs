use std::path::{Path, PathBuf};

use regex::Regex;
use serde_json::Value;

use crate::modules::game_library::{GameEntry, GameLibrary, GameSource};

/// A discovered game ready to be imported into GameLibrary.
#[derive(Debug, Clone)]
pub struct ImportedGame {
    pub name: String,
    pub exe_path: String,
    pub workdir: Option<String>,
    pub args: Vec<String>,
    pub proton_version: Option<String>,
    pub steam_appid: Option<u64>,
    pub prefix_path: Option<String>,
    pub source: GameSource,
}

fn heroic_config_dirs() -> Vec<PathBuf> {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    let candidates = [
        PathBuf::from(&home).join(".config/heroic"),
        PathBuf::from(&home).join(".var/app/com.heroicgameslauncher.hgl/config/heroic"),
    ];
    candidates.into_iter().filter(|p| p.is_dir()).collect()
}

fn steam_root_dirs() -> Vec<PathBuf> {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    let candidates = [
        PathBuf::from(&home).join(".steam/root"),
        PathBuf::from(&home).join(".steam/steam"),
        PathBuf::from(&home).join(".local/share/Steam"),
        PathBuf::from(&home).join(".var/app/com.valvesoftware.Steam/data/Steam"),
    ];
    let mut seen = Vec::new();
    let mut result = Vec::new();
    for path in candidates {
        if !path.is_dir() {
            continue;
        }
        let key = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if !seen.contains(&key) {
            seen.push(key);
            result.push(path);
        }
    }
    result
}

/// Read Heroic's per-game config (`GamesConfig/<app_name>.json`) for its
/// configured Wine prefix path (linked, never copied) and Proton version name.
fn read_heroic_game_config(config_dir: &Path, app_name: &str) -> (Option<String>, Option<String>) {
    let path = config_dir.join("GamesConfig").join(format!("{}.json", app_name));
    let Ok(content) = std::fs::read_to_string(&path) else {
        return (None, None);
    };
    let Ok(val) = serde_json::from_str::<Value>(&content) else {
        return (None, None);
    };
    let Some(entry) = val.get(app_name) else {
        return (None, None);
    };
    let prefix_path = entry
        .get("winePrefix")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);
    let proton_version = entry
        .get("wineVersion")
        .and_then(|v| v.get("name"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);
    (prefix_path, proton_version)
}

/// Discover games from Heroic's `sideload_apps/library.json` (and preserve
/// each game's configured `winePrefix` path without copying the prefix).
pub fn discover_heroic_games() -> Vec<ImportedGame> {
    let mut games = Vec::new();
    for config_dir in heroic_config_dirs() {
        let sideload = config_dir.join("sideload_apps/library.json");
        let Ok(content) = std::fs::read_to_string(&sideload) else {
            continue;
        };
        let Ok(val) = serde_json::from_str::<Value>(&content) else {
            continue;
        };
        let Some(arr) = val.get("games").and_then(|v| v.as_array()) else {
            continue;
        };
        for item in arr {
            let installed = item
                .get("is_installed")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            if !installed {
                continue;
            }
            let Some(app_name) = item.get("app_name").and_then(|v| v.as_str()) else {
                continue;
            };
            let Some(title) = item.get("title").and_then(|v| v.as_str()) else {
                continue;
            };
            let Some(exe) = item
                .get("install")
                .and_then(|i| i.get("executable"))
                .and_then(|v| v.as_str())
            else {
                continue;
            };
            if exe.trim().is_empty() {
                continue;
            }
            let workdir = item
                .get("folder_name")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .map(String::from)
                .or_else(|| {
                    Path::new(exe)
                        .parent()
                        .map(|p| p.to_string_lossy().to_string())
                });
            let (prefix_path, proton_version) = read_heroic_game_config(&config_dir, app_name);
            games.push(ImportedGame {
                name: title.to_string(),
                exe_path: exe.to_string(),
                workdir,
                args: Vec::new(),
                proton_version,
                steam_appid: None,
                prefix_path,
                source: GameSource::Heroic,
            });
        }
    }
    games
}

fn parse_vdf_field(content: &str, key: &str) -> Option<String> {
    let pattern = format!(r#"(?m)^\s*"{}"\s+"([^"]*)"\s*$"#, regex::escape(key));
    let re = Regex::new(&pattern).ok()?;
    re.captures(content)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
}

fn parse_steam_library_paths(vdf_content: &str) -> Vec<PathBuf> {
    let Ok(re) = Regex::new(r#"(?m)^\s*"path"\s+"([^"]+)"\s*$"#) else {
        return Vec::new();
    };
    re.captures_iter(vdf_content)
        .filter_map(|c| c.get(1).map(|m| PathBuf::from(m.as_str())))
        .collect()
}

fn is_steam_runtime_or_tool(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.starts_with("proton")
        || lower.starts_with("steam linux runtime")
        || lower.contains("steamworks common redistributables")
}

/// Discover installed Steam games across all Steam library folders.
pub fn discover_steam_games() -> Vec<ImportedGame> {
    let mut library_paths: Vec<PathBuf> = Vec::new();
    let mut seen_libs: Vec<PathBuf> = Vec::new();

    for root in steam_root_dirs() {
        let mut candidates = vec![root.clone()];
        let vdf = root.join("steamapps/libraryfolders.vdf");
        if let Ok(content) = std::fs::read_to_string(&vdf) {
            candidates.extend(parse_steam_library_paths(&content));
        }
        for path in candidates {
            if !path.is_dir() {
                continue;
            }
            let key = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
            if !seen_libs.contains(&key) {
                seen_libs.push(key);
                library_paths.push(path);
            }
        }
    }

    let mut seen_appids = Vec::new();
    let mut games = Vec::new();

    for lib in library_paths {
        let steamapps = lib.join("steamapps");
        let Ok(entries) = std::fs::read_dir(&steamapps) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("");
            if !file_name.starts_with("appmanifest_") || !file_name.ends_with(".acf") {
                continue;
            }
            let Ok(content) = std::fs::read_to_string(&path) else {
                continue;
            };
            let Some(appid) = parse_vdf_field(&content, "appid").and_then(|s| s.parse::<u64>().ok())
            else {
                continue;
            };
            let Some(name) = parse_vdf_field(&content, "name") else {
                continue;
            };
            if is_steam_runtime_or_tool(&name) || seen_appids.contains(&appid) {
                continue;
            }
            seen_appids.push(appid);
            games.push(ImportedGame {
                name,
                exe_path: String::new(),
                workdir: None,
                args: Vec::new(),
                proton_version: None,
                steam_appid: Some(appid),
                prefix_path: None,
                source: GameSource::Steam,
            });
        }
    }

    games
}

fn desktop_app_dirs() -> Vec<PathBuf> {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    let candidates = [
        PathBuf::from(&home).join(".local/share/applications"),
        PathBuf::from(&home).join(".local/share/flatpak/exports/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/var/lib/flatpak/exports/share/applications"),
    ];
    candidates.into_iter().filter(|p| p.is_dir()).collect()
}

fn split_desktop_exec(exec: &str) -> (String, Vec<String>) {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escape = false;

    for ch in exec.chars() {
        if escape {
            current.push(ch);
            escape = false;
            continue;
        }
        if ch == '\\' && quote != Some('\'') {
            escape = true;
            continue;
        }
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else {
                current.push(ch);
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            continue;
        }
        if ch.is_whitespace() {
            if !current.is_empty() {
                parts.push(std::mem::take(&mut current));
            }
            continue;
        }
        current.push(ch);
    }
    if !current.is_empty() {
        parts.push(current);
    }

    // Strip desktop entry field codes (%u, %U, %f, %F, %i, %c, %k, etc.).
    let mut filtered: Vec<String> = parts
        .into_iter()
        .filter(|p| !(p.len() == 2 && p.starts_with('%')))
        .collect();

    // Unwrap leading `env KEY=VALUE ... /path/to/binary` (e.g. Lunar Client).
    if filtered.first().map(|s| s.as_str()) == Some("env") {
        let mut idx = 1;
        while idx < filtered.len() && filtered[idx].contains('=') {
            idx += 1;
        }
        if idx < filtered.len() {
            filtered = filtered.split_off(idx);
        }
    }

    let Some((first, rest)) = filtered.split_first() else {
        return (String::new(), Vec::new());
    };
    (first.clone(), rest.to_vec())
}

fn is_excluded_desktop_game(file_name: &str, name: &str, exe: &str, categories: &str) -> bool {
    let hay = format!("{} {} {}", file_name, name, exe).to_lowercase();
    let cats_lower = categories.to_lowercase();

    // Exclude launchers, mod managers, utilities, and non-game apps tagged as Game.
    const EXCLUDED: &[&str] = &[
        "steam",
        "lutris",
        "heroic",
        "bottles",
        "minigalaxy",
        "gamehub",
        "parch-gamehub",
        "protonup",
        "protonplus",
        "winetricks",
        "goverlay",
        "corectrl",
        "mangohud",
        "gamemode",
        "itch",
        "launcher",
        "hydra",
        "electro",
        "prism",
        "multimc",
        "modrinth",
        "curseforge",
        "r2modman",
        "cartridges",
        "faugus",
        "parchdroid",
        "discord",
        "teamspeak",
        "obs-studio",
    ];
    if EXCLUDED.iter().any(|k| hay.contains(k)) {
        return true;
    }

    // Skip package managers / network apps that happen to list `Game;`
    // (unless it's an explicitly known game client like Lunar Client).
    if !hay.contains("lunar")
        && cats_lower
            .split(';')
            .any(|c| matches!(c.trim(), "packagemanager" | "network" | "utility" | "system"))
    {
        return true;
    }

    false
}

/// Discover installed native Linux games from `.desktop` files categorized under `Game`.
pub fn discover_native_games() -> Vec<ImportedGame> {
    let mut seen_names = Vec::new();
    let mut seen_exes = Vec::new();
    let mut games = Vec::new();

    for dir in desktop_app_dirs() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            let Ok(content) = std::fs::read_to_string(&path) else {
                continue;
            };

            let mut in_desktop_entry = false;
            let mut app_type = String::new();
            let mut name = String::new();
            let mut exec = String::new();
            let mut workdir: Option<String> = None;
            let mut categories = String::new();
            let mut no_display = false;
            let mut hidden = false;

            for raw in content.lines() {
                let line = raw.trim();
                if line.starts_with('[') && line.ends_with(']') {
                    in_desktop_entry = line == "[Desktop Entry]";
                    continue;
                }
                if !in_desktop_entry || line.is_empty() || line.starts_with('#') {
                    continue;
                }
                if let Some((k, v)) = line.split_once('=') {
                    match k.trim() {
                        "Type" => app_type = v.trim().to_string(),
                        "Name" if name.is_empty() => name = v.trim().to_string(),
                        "Exec" if exec.is_empty() => exec = v.trim().to_string(),
                        "Path" if workdir.is_none() => {
                            let p = v.trim();
                            if !p.is_empty() {
                                workdir = Some(p.to_string());
                            }
                        }
                        "Categories" => categories = v.trim().to_string(),
                        "NoDisplay" => no_display = v.trim().eq_ignore_ascii_case("true"),
                        "Hidden" => hidden = v.trim().eq_ignore_ascii_case("true"),
                        _ => {}
                    }
                }
            }

            if app_type != "Application" || no_display || hidden {
                continue;
            }
            let is_game = categories.split(';').any(|c| c.trim() == "Game");
            if !is_game || name.is_empty() || exec.is_empty() {
                continue;
            }
            let (exe_path, args) = split_desktop_exec(&exec);
            if exe_path.is_empty()
                || is_excluded_desktop_game(&file_name, &name, &exe_path, &categories)
            {
                continue;
            }
            // Skip steam:// protocol launchers (handled by Steam importer).
            if args.iter().any(|a| a.starts_with("steam://")) {
                continue;
            }
            let name_key = name.to_lowercase();
            if seen_names.contains(&name_key) || seen_exes.contains(&exe_path) {
                continue;
            }
            seen_names.push(name_key);
            seen_exes.push(exe_path.clone());
            games.push(ImportedGame {
                name,
                exe_path,
                workdir,
                args,
                proton_version: None,
                steam_appid: None,
                prefix_path: None,
                source: GameSource::Native,
            });
        }
    }

    games
}

/// Merge discovered games into `library`, skipping entries that already exist.
/// Returns the number of newly added games.
pub fn merge_into_library(library: &mut GameLibrary, imported: Vec<ImportedGame>) -> usize {
    let mut added = 0;
    for item in imported {
        let already_exists = match item.source {
            GameSource::Steam => library.games().iter().any(|g| {
                g.source == GameSource::Steam && g.steam_appid == item.steam_appid
            }),
            GameSource::Heroic | GameSource::Custom | GameSource::Native => library
                .games()
                .iter()
                .any(|g| !item.exe_path.is_empty() && g.exe_path == item.exe_path),
        };
        if already_exists {
            continue;
        }
        let id = library.unique_id(&item.name);
        library.add(GameEntry {
            id,
            name: item.name,
            exe_path: item.exe_path,
            workdir: item.workdir,
            args: item.args,
            proton_version: item.proton_version,
            steam_appid: item.steam_appid,
            use_gamemode: false,
            last_played: None,
            playtime_secs: 0,
            prefix_path: item.prefix_path,
            source: item.source,
            group_id: None,
        });
        added += 1;
    }
    added
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_vdf_manifest() {
        let acf = r#"
"AppState"
{
	"appid"		"730"
	"name"		"Counter-Strike 2"
}
"#;
        assert_eq!(parse_vdf_field(acf, "appid").as_deref(), Some("730"));
        assert_eq!(
            parse_vdf_field(acf, "name").as_deref(),
            Some("Counter-Strike 2")
        );
    }

    #[test]
    fn test_parse_steam_library_paths() {
        let vdf = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"/home/user/.local/share/Steam"
	}
	"1"
	{
		"path"		"/mnt/games/SteamLibrary"
	}
}
"#;
        let paths = parse_steam_library_paths(vdf);
        assert_eq!(paths.len(), 2);
        assert_eq!(paths[1], PathBuf::from("/mnt/games/SteamLibrary"));
    }

    #[test]
    fn test_filter_runtimes() {
        assert!(is_steam_runtime_or_tool("Proton - Experimental"));
        assert!(is_steam_runtime_or_tool("Steam Linux Runtime 3.0 (sniper)"));
        assert!(is_steam_runtime_or_tool("Steamworks Common Redistributables"));
        assert!(!is_steam_runtime_or_tool("Counter-Strike 2"));
    }

    #[test]
    fn test_split_desktop_exec_unwraps_env() {
        let (exe, args) = split_desktop_exec("env DESKTOPINTEGRATION=false /usr/bin/lunarclient %U");
        assert_eq!(exe, "/usr/bin/lunarclient");
        assert!(args.is_empty());
    }

    #[test]
    fn test_excluded_native_launchers() {
        assert!(is_excluded_desktop_game("hydra.desktop", "Hydra Launcher", "/home/u/.local/bin/hydra.AppImage", "Game;"));
        assert!(is_excluded_desktop_game("electro.desktop", "Electro", "/home/u/Electro.AppImage", "Network;Game;"));
        assert!(is_excluded_desktop_game("org.prismlauncher.PrismLauncher.desktop", "Prism Launcher", "prismlauncher", "Game;PackageManager;"));
        assert!(!is_excluded_desktop_game("lunarclient.desktop", "Lunar Client", "/usr/bin/lunarclient", "Game;"));
    }
}
