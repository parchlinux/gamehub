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
    pub icon_name: Option<String>,
    pub heroic_cover: Option<String>,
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

fn find_heroic_cached_cover(config_dir: &Path, url: Option<&str>) -> Option<String> {
    let url = url?.trim();
    if url.is_empty() {
        return None;
    }
    let cache_dir = config_dir.join("images-cache");
    if cache_dir.is_dir() {
        if let Some(file_name) = url.rsplit('/').next().filter(|s| !s.is_empty()) {
            let candidate = cache_dir.join(file_name);
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().to_string());
            }
        }
    }
    Some(url.to_string())
}

/// Discover games from Heroic's `sideload_apps/library.json`, Legendary (Epic),
/// and GOG stores, preserving each game's configured `winePrefix` without copying.
pub fn discover_heroic_games() -> Vec<ImportedGame> {
    let mut games = Vec::new();
    let mut seen_exes = Vec::new();

    for config_dir in heroic_config_dirs() {
        // 1) Sideloaded games
        let sideload = config_dir.join("sideload_apps/library.json");
        if let Ok(content) = std::fs::read_to_string(&sideload) {
            if let Ok(val) = serde_json::from_str::<Value>(&content) {
                if let Some(arr) = val.get("games").and_then(|v| v.as_array()) {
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
                        if exe.trim().is_empty() || seen_exes.contains(&exe.to_string()) {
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
                        let art = item
                            .get("art_cover")
                            .or_else(|| item.get("art_square"))
                            .and_then(|v| v.as_str());
                        let heroic_cover = find_heroic_cached_cover(&config_dir, art);
                        let (prefix_path, proton_version) =
                            read_heroic_game_config(&config_dir, app_name);
                        seen_exes.push(exe.to_string());
                        games.push(ImportedGame {
                            name: title.to_string(),
                            exe_path: exe.to_string(),
                            workdir,
                            args: Vec::new(),
                            proton_version,
                            steam_appid: None,
                            prefix_path,
                            source: GameSource::Heroic,
                            icon_name: None,
                            heroic_cover,
                        });
                    }
                }
            }
        }

        // 2) Legendary (Epic Games) installed games
        let legendary_installed = config_dir.join("legendaryConfig/legendary/installed.json");
        if let Ok(content) = std::fs::read_to_string(&legendary_installed) {
            if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&content) {
                for (app_name, item) in map {
                    let is_dlc = item.get("is_dlc").and_then(|v| v.as_bool()).unwrap_or(false);
                    if is_dlc {
                        continue;
                    }
                    let Some(install_path) = item.get("install_path").and_then(|v| v.as_str())
                    else {
                        continue;
                    };
                    let Some(rel_exe) = item.get("executable").and_then(|v| v.as_str()) else {
                        continue;
                    };
                    let exe_path = Path::new(install_path).join(rel_exe);
                    let exe_str = exe_path.to_string_lossy().to_string();
                    if !exe_path.is_file() || seen_exes.contains(&exe_str) {
                        continue;
                    }
                    let title = item
                        .get("title")
                        .and_then(|v| v.as_str())
                        .unwrap_or(&app_name)
                        .to_string();
                    let (prefix_path, proton_version) =
                        read_heroic_game_config(&config_dir, &app_name);
                    seen_exes.push(exe_str.clone());
                    games.push(ImportedGame {
                        name: title,
                        exe_path: exe_str,
                        workdir: Some(install_path.to_string()),
                        args: Vec::new(),
                        proton_version,
                        steam_appid: None,
                        prefix_path,
                        source: GameSource::Heroic,
                        icon_name: None,
                        heroic_cover: None,
                    });
                }
            }
        }

        // 3) GOG installed games via Heroic (`gog_store/installed.json`)
        let gog_installed = config_dir.join("gog_store/installed.json");
        if let Ok(content) = std::fs::read_to_string(&gog_installed) {
            if let Ok(val) = serde_json::from_str::<Value>(&content) {
                if let Some(arr) = val.get("installed").and_then(|v| v.as_array()) {
                    for item in arr {
                        let Some(app_name) = item.get("appName").and_then(|v| v.as_str()) else {
                            continue;
                        };
                        let Some(install_path) = item.get("install_path").and_then(|v| v.as_str())
                        else {
                            continue;
                        };
                        let Some(exe_rel) = item.get("executable").and_then(|v| v.as_str()) else {
                            continue;
                        };
                        let exe_path = if Path::new(exe_rel).is_absolute() {
                            PathBuf::from(exe_rel)
                        } else {
                            Path::new(install_path).join(exe_rel)
                        };
                        let exe_str = exe_path.to_string_lossy().to_string();
                        if !exe_path.is_file() || seen_exes.contains(&exe_str) {
                            continue;
                        }
                        let title = item
                            .get("title")
                            .and_then(|v| v.as_str())
                            .unwrap_or(app_name)
                            .to_string();
                        let (prefix_path, proton_version) =
                            read_heroic_game_config(&config_dir, app_name);
                        seen_exes.push(exe_str.clone());
                        games.push(ImportedGame {
                            name: title,
                            exe_path: exe_str,
                            workdir: Some(install_path.to_string()),
                            args: Vec::new(),
                            proton_version,
                            steam_appid: None,
                            prefix_path,
                            source: GameSource::Heroic,
                            icon_name: None,
                            heroic_cover: None,
                        });
                    }
                }
            }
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

pub fn parse_steam_library_paths(vdf_content: &str) -> Vec<PathBuf> {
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
                icon_name: None,
                heroic_cover: None,
            });
        }
    }

    games
}

fn lutris_data_dirs() -> Vec<PathBuf> {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    let candidates = [
        PathBuf::from(&home).join(".local/share/lutris"),
        PathBuf::from(&home).join(".var/app/net.lutris.Lutris/data/lutris"),
    ];
    candidates.into_iter().filter(|p| p.is_dir()).collect()
}

#[derive(Default)]
struct LutrisYamlFields {
    name: Option<String>,
    runner: Option<String>,
    slug: Option<String>,
    exe: Option<String>,
    prefix: Option<String>,
    workdir: Option<String>,
    args: Vec<String>,
}

fn parse_lutris_yaml_fields(content: &str) -> LutrisYamlFields {
    let mut fields = LutrisYamlFields::default();
    let mut section = "";

    for raw in content.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = raw.len() - raw.trim_start().len();
        if indent == 0 {
            if let Some((k, v)) = trimmed.split_once(':') {
                let k = k.trim();
                let v = v.trim().trim_matches(|c| c == '\'' || c == '"');
                match k {
                    "game" => {
                        section = "game";
                        continue;
                    }
                    "name" if !v.is_empty() => fields.name = Some(v.to_string()),
                    "runner" if !v.is_empty() => fields.runner = Some(v.to_string()),
                    "slug" if !v.is_empty() => fields.slug = Some(v.to_string()),
                    _ => {}
                }
                section = "";
            }
        } else if section == "game" {
            if let Some((k, v)) = trimmed.split_once(':') {
                let k = k.trim();
                let v = v.trim().trim_matches(|c| c == '\'' || c == '"');
                if v.is_empty() {
                    continue;
                }
                match k {
                    "exe" => fields.exe = Some(v.to_string()),
                    "prefix" => fields.prefix = Some(v.to_string()),
                    "working_dir" => fields.workdir = Some(v.to_string()),
                    "args" => fields.args = v.split_whitespace().map(String::from).collect(),
                    _ => {}
                }
            }
        }
    }
    fields
}

/// Discover installed games from Lutris YAML configs (`~/.local/share/lutris/games/*.yml`).
pub fn discover_lutris_games() -> Vec<ImportedGame> {
    let mut games = Vec::new();
    let mut seen_exes = Vec::new();

    for lutris_dir in lutris_data_dirs() {
        let games_dir = lutris_dir.join("games");
        let Ok(entries) = std::fs::read_dir(&games_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if !matches!(ext, "yml" | "yaml") {
                continue;
            }
            let Ok(content) = std::fs::read_to_string(&path) else {
                continue;
            };
            let parsed = parse_lutris_yaml_fields(&content);
            let Some(name) = parsed.name else { continue };
            let Some(exe_path) = parsed.exe else { continue };
            if !Path::new(&exe_path).is_file() || seen_exes.contains(&exe_path) {
                continue;
            }
            // Only import wine or linux runner games.
            let runner_str = parsed.runner.as_deref().unwrap_or("wine");
            if !matches!(runner_str, "wine" | "linux") {
                continue;
            }
            seen_exes.push(exe_path.clone());

            let cover = parsed.slug.as_deref().and_then(|s| {
                for folder in ["banners", "coverart"] {
                    for e in ["jpg", "png"] {
                        let p = lutris_dir.join(folder).join(format!("{}.{}", s, e));
                        if p.is_file() {
                            return Some(p.to_string_lossy().to_string());
                        }
                    }
                }
                None
            });

            let source = if runner_str == "linux" {
                GameSource::Native
            } else {
                GameSource::Lutris
            };

            games.push(ImportedGame {
                name,
                exe_path: exe_path.clone(),
                workdir: parsed.workdir.or_else(|| {
                    Path::new(&exe_path)
                        .parent()
                        .map(|p| p.to_string_lossy().to_string())
                }),
                args: parsed.args,
                proton_version: None,
                steam_appid: None,
                prefix_path: parsed.prefix,
                source,
                icon_name: None,
                heroic_cover: cover,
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
            let mut icon: Option<String> = None;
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
                        "Icon" if icon.is_none() => {
                            let val = v.trim();
                            if !val.is_empty() {
                                icon = Some(val.to_string());
                            }
                        }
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
                icon_name: icon,
                heroic_cover: None,
            });
        }
    }

    games
}

/// Merge discovered games into `library`, skipping entries that already exist
/// (while backfilling missing icon_name/heroic_cover metadata). Returns the count
/// of newly added games.
pub fn merge_into_library(library: &mut GameLibrary, imported: Vec<ImportedGame>) -> usize {
    let mut added = 0;
    for item in imported {
        let existing_id = match item.source {
            GameSource::Steam => library
                .games()
                .iter()
                .find(|g| g.source == GameSource::Steam && g.steam_appid == item.steam_appid)
                .map(|g| g.id.clone()),
            GameSource::Heroic | GameSource::Custom | GameSource::Native | GameSource::Lutris => {
                library
                    .games()
                    .iter()
                    .find(|g| !item.exe_path.is_empty() && g.exe_path == item.exe_path)
                    .map(|g| g.id.clone())
            }
        };

        if let Some(id) = existing_id {
            if let Some(mut entry) = library.get(&id).cloned() {
                let mut changed = false;
                if entry.icon_name.is_none() && item.icon_name.is_some() {
                    entry.icon_name = item.icon_name;
                    changed = true;
                }
                if entry.heroic_cover.is_none() && item.heroic_cover.is_some() {
                    entry.heroic_cover = item.heroic_cover;
                    changed = true;
                }
                if changed {
                    library.update(entry);
                }
            }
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
            icon_name: item.icon_name,
            heroic_cover: item.heroic_cover,
            ..Default::default()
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

    #[test]
    fn test_parse_lutris_yaml() {
        let yml = r#"
name: Witcher 3
runner: wine
slug: the-witcher-3
game:
  exe: /games/witcher3/bin/x64/witcher3.exe
  prefix: /games/prefixes/witcher3
  working_dir: /games/witcher3
  args: --skip-intro -dx11
"#;
        let parsed = parse_lutris_yaml_fields(yml);
        assert_eq!(parsed.name.as_deref(), Some("Witcher 3"));
        assert_eq!(parsed.runner.as_deref(), Some("wine"));
        assert_eq!(parsed.slug.as_deref(), Some("the-witcher-3"));
        assert_eq!(
            parsed.exe.as_deref(),
            Some("/games/witcher3/bin/x64/witcher3.exe")
        );
        assert_eq!(
            parsed.prefix.as_deref(),
            Some("/games/prefixes/witcher3")
        );
        assert_eq!(parsed.workdir.as_deref(), Some("/games/witcher3"));
        assert_eq!(parsed.args, vec!["--skip-intro", "-dx11"]);
    }
}
