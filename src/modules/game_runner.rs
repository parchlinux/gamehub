use std::collections::HashMap;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};

use crate::modules::game_library::{GameEntry, GameSource};
use crate::modules::launcher_manager::apply_locale;
use crate::modules::proton_manager::{InstalledVersion, ProtonManager};
use crate::modules::protondb::{CheckRow, CheckVerdict, ProtonDbClient};

/// Pids of running games keyed by game id (the child is its own process group
/// leader, so a negative pid targets the whole game tree).
fn running_registry() -> &'static Mutex<HashMap<String, i32>> {
    static REGISTRY: OnceLock<Mutex<HashMap<String, i32>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

pub struct GameRunner;

fn pid_is_alive(pid: i32) -> bool {
    if pid <= 0 {
        return false;
    }
    let stat_path = format!("/proc/{}/stat", pid);
    let Ok(stat) = std::fs::read_to_string(&stat_path) else {
        return false;
    };
    // Process state character sits right after the closing `)` of comm.
    if let Some(after) = stat.rsplit_once(')').map(|(_, rest)| rest.trim_start()) {
        if let Some(state_ch) = after.chars().next() {
            return !matches!(state_ch, 'Z' | 'X' | 'x');
        }
    }
    true
}

impl GameRunner {
    pub fn is_running(id: &str) -> bool {
        let mut reg = running_registry().lock().unwrap();
        let Some(&pid) = reg.get(id) else {
            return false;
        };
        if pid_is_alive(pid) {
            true
        } else {
            reg.remove(id);
            false
        }
    }

    pub fn which(binary: &str) -> bool {
        Command::new("which")
            .arg(binary)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    pub fn umu_available() -> bool {
        Self::which("umu-run")
    }

    pub fn gamemode_available() -> bool {
        Self::which("gamemoderun")
    }

    pub fn winetricks_available() -> bool {
        Self::which("winetricks")
    }

    pub fn list_installed_protons() -> Vec<InstalledVersion> {
        let mut seen = Vec::new();
        let mut result = Vec::new();
        // Scan all Steam compatibilitytools.d directories (user, Flatpak, system-wide).
        for dir in ProtonManager::all_compat_dirs() {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if !path.is_dir() || !path.join("proton").is_file() {
                        continue;
                    }
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("")
                        .to_string();
                    if !name.is_empty() && !seen.contains(&name) {
                        seen.push(name.clone());
                        result.push(InstalledVersion { version: name, path });
                    }
                }
            }
        }
        // Official Steam Proton builds in steamapps/common.
        for dir in ProtonManager::steam_common_dirs() {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if !path.is_dir() || !path.join("proton").is_file() {
                        continue;
                    }
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("")
                        .to_string();
                    if name.to_lowercase().starts_with("proton") && !seen.contains(&name) {
                        seen.push(name.clone());
                        result.push(InstalledVersion { version: name, path });
                    }
                }
            }
        }
        // umu's own managed builds (downloaded on first automatic launch).
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        if let Ok(entries) = std::fs::read_dir(
            PathBuf::from(&home).join(".local/share/umu"),
        ) {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_string();
                if path.is_dir() && name.starts_with("UMU-Proton") && !seen.contains(&name) {
                    seen.push(name.clone());
                    result.push(InstalledVersion { version: name, path });
                }
            }
        }
        // Lutris Wine runners.
        for dir in ProtonManager::lutris_wine_dirs() {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() && path.join("bin/wine").is_file() {
                        let raw_name = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("")
                            .to_string();
                        let label = format!("Wine: {}", raw_name);
                        if !raw_name.is_empty() && !seen.contains(&label) {
                            seen.push(label.clone());
                            result.push(InstalledVersion {
                                version: label,
                                path,
                            });
                        }
                    }
                }
            }
        }
        // System Wine fallback.
        if Self::which("wine") && !seen.iter().any(|s| s == "System Wine") {
            result.push(InstalledVersion {
                version: "System Wine".to_string(),
                path: PathBuf::from("/usr/bin/wine"),
            });
        }
        result
    }

    fn is_wine_runner(version: &str) -> bool {
        version == "System Wine" || version.starts_with("Wine: ")
    }

    fn wine_binary(inst: &InstalledVersion) -> PathBuf {
        if inst.version == "System Wine" {
            PathBuf::from("wine")
        } else {
            let bin = inst.path.join("bin/wine");
            if bin.is_file() {
                bin
            } else {
                PathBuf::from("wine")
            }
        }
    }

    /// Resolve the Proton build to use: the named version if present,
    /// then the user's configured default Proton from Settings,
    /// otherwise the first installed build.
    pub fn resolve_proton(version: Option<&str>) -> Option<InstalledVersion> {
        let mut installed = Self::list_installed_protons();
        let default_proton = crate::config::AppConfig::new().default_proton();
        let preferred = version.or((!default_proton.is_empty()).then_some(default_proton.as_str()));
        match preferred {
            Some(v) => match installed.iter().position(|p| p.version == v) {
                Some(i) => Some(installed.swap_remove(i)),
                None => installed.into_iter().next(),
            },
            None => installed.into_iter().next(),
        }
    }

    pub fn log_path(id: &str) -> PathBuf {
        crate::modules::paths::game_logs_dir().join(format!("{}.log", id))
    }

    fn apply_custom_env(cmd: &mut Command, vars: &[String]) {
        for item in vars {
            if let Some((k, v)) = item.split_once('=') {
                let key = k.trim();
                if !key.is_empty() && !key.contains(char::is_whitespace) {
                    cmd.env(key, v.trim());
                }
            }
        }
    }

    fn build_gamescope_args(game: &GameEntry) -> Vec<String> {
        let mut args = Vec::new();
        if let Some(ref res) = game.gamescope_res {
            if let Some((w, h)) = res.trim().split_once(['x', 'X']) {
                if let (Ok(w), Ok(h)) = (w.trim().parse::<u32>(), h.trim().parse::<u32>()) {
                    args.extend(["-W".into(), w.to_string(), "-H".into(), h.to_string()]);
                }
            }
        }
        if let Some(fps) = game.gamescope_fps {
            if fps > 0 {
                args.extend(["-r".into(), fps.to_string()]);
            }
        }
        args.push("--".into());
        args
    }

    pub fn launch(
        game: &GameEntry,
        on_exit: Box<dyn FnOnce(u64, bool) + 'static>,
    ) -> Result<(), String> {
        if game.source == GameSource::Steam {
            let appid = game
                .steam_appid
                .ok_or_else(|| "Steam game is missing its AppID".to_string())?;
            let url = format!("steam://rungameid/{}", appid);
            let mut cmd = if Self::which("steam") {
                let mut c = Command::new("steam");
                c.args(["-applaunch", &appid.to_string()]);
                c
            } else {
                let mut c = Command::new("xdg-open");
                c.arg(&url);
                c
            };
            cmd.stdout(Stdio::null()).stderr(Stdio::null());
            apply_locale(&mut cmd);
            let mut child = cmd
                .spawn()
                .map_err(|e| format!("Failed to launch Steam game: {}", e))?;
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            let _ = on_exit;
            return Ok(());
        }

        if Self::is_running(&game.id) {
            return Err("Game is already running".to_string());
        }

        let is_native = game.source == GameSource::Native;

        let exe_path = PathBuf::from(&game.exe_path);
        if !is_native && !exe_path.is_file() {
            return Err(format!("Executable not found: {}", game.exe_path));
        }
        if is_native && exe_path.to_string_lossy().trim().is_empty() {
            return Err("Game executable is empty".to_string());
        }

        let log_path = Self::log_path(&game.id);
        if let Some(parent) = log_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let log_file = std::fs::File::create(&log_path)
            .map_err(|e| format!("Could not open log file: {}", e))?;

        let cfg = crate::config::AppConfig::new();
        let use_gamemode = (game.use_gamemode || cfg.default_gamemode()) && Self::gamemode_available();
        let use_mangohud = game.mangohud.resolve(cfg.default_mangohud());
        let use_fsr = game.fsr.resolve(cfg.enable_fsr());
        let use_wayland = game.wayland.resolve(cfg.enable_wayland_proton());
        let use_esync_fsync = game.esync_fsync.resolve(cfg.esync_fsync());
        let use_gamescope = game.use_gamescope && Self::which("gamescope");

        let mut cmd = if is_native {
            let mut argv: Vec<String> = Vec::new();
            if use_gamescope {
                argv.push("gamescope".into());
                argv.extend(Self::build_gamescope_args(game));
            }
            if use_gamemode {
                argv.push("gamemoderun".into());
            }
            argv.push(game.exe_path.clone());
            argv.extend(game.args.clone());

            let mut c = Command::new(&argv[0]);
            c.args(&argv[1..])
                .stdout(Stdio::from(log_file.try_clone().map_err(|e| e.to_string())?))
                .stderr(Stdio::from(log_file))
                .process_group(0);
            if use_mangohud {
                c.env("MANGOHUD", "1");
            }
            if game.use_dgpu {
                c.env("DRI_PRIME", "1")
                    .env("__NV_PRIME_RENDER_OFFLOAD", "1")
                    .env("__GLX_VENDOR_LIBRARY_NAME", "nvidia");
            }
            Self::apply_custom_env(&mut c, &game.env_vars);
            c
        } else {
            // None means "Automatic": uses configured default Proton or umu-managed build.
            let proton = Self::resolve_proton(game.proton_version.as_deref());
            let using_plain_wine = proton
                .as_ref()
                .map(|p| Self::is_wine_runner(&p.version))
                .unwrap_or(false);

            if !using_plain_wine && !Self::umu_available() {
                return Err(
                    "umu-run was not found. Install umu-launcher (pacman -S umu-launcher) and try again."
                        .to_string(),
                );
            }

            let prefix_dir = game.prefix_dir();
            std::fs::create_dir_all(&prefix_dir)
                .map_err(|e| format!("Could not create prefix directory: {}", e))?;

            let mut argv: Vec<String> = Vec::new();
            if use_gamescope {
                argv.push("gamescope".into());
                argv.extend(Self::build_gamescope_args(game));
            }
            if use_gamemode {
                argv.push("gamemoderun".into());
            }
            if using_plain_wine {
                let wine_bin = proton
                    .as_ref()
                    .map(Self::wine_binary)
                    .unwrap_or_else(|| PathBuf::from("wine"));
                argv.push(wine_bin.to_string_lossy().to_string());
            } else {
                argv.push("umu-run".into());
            }
            argv.push(exe_path.to_string_lossy().to_string());
            argv.extend(game.args.clone());

            let mut c = Command::new(&argv[0]);
            c.args(&argv[1..])
                .stdout(Stdio::from(log_file.try_clone().map_err(|e| e.to_string())?))
                .stderr(Stdio::from(log_file))
                .env("WINEPREFIX", &prefix_dir);
            if !using_plain_wine {
                if let Some(ref proton) = proton {
                    c.env("PROTONPATH", &proton.path);
                }
                c.env(
                    "GAMEID",
                    game.steam_appid
                        .map(|id| format!("umu-{}", id))
                        .unwrap_or_else(|| "umu-0".to_string()),
                )
                .env("PROTON_VERB", "waitforexitandrun");
            }
            if use_mangohud {
                c.env("MANGOHUD", "1");
            }
            if use_fsr {
                c.env("WINE_FULLSCREEN_FSR", "1");
            }
            if use_wayland {
                c.env("PROTON_ENABLE_WAYLAND", "1");
            }
            if !use_esync_fsync {
                c.env("PROTON_NO_ESYNC", "1").env("PROTON_NO_FSYNC", "1");
            }
            if game.use_dgpu {
                c.env("DRI_PRIME", "1")
                    .env("__NV_PRIME_RENDER_OFFLOAD", "1")
                    .env("__GLX_VENDOR_LIBRARY_NAME", "nvidia");
            }
            if game.enable_nvapi {
                c.env("PROTON_ENABLE_NVAPI", "1")
                    .env("DXVK_ENABLE_NVAPI", "1");
            }
            if game.enable_hdr {
                c.env("DXVK_HDR", "1").env("ENABLE_HDR_WSI", "1");
            }
            c.process_group(0);
            Self::apply_custom_env(&mut c, &game.env_vars);
            c
        };

        match game.workdir.as_deref().map(PathBuf::from) {
            Some(dir) if dir.is_dir() => {
                cmd.current_dir(dir);
            }
            _ => {
                if let Some(parent) = exe_path.parent() {
                    cmd.current_dir(parent);
                }
            }
        }
        apply_locale(&mut cmd);

        let mut child = cmd
            .spawn()
            .map_err(|e| {
                if is_native {
                    format!("Failed to start game: {}", e)
                } else {
                    format!("Failed to start umu-run: {}", e)
                }
            })?;
        let pid = child.id() as i32;
        running_registry()
            .lock()
            .unwrap()
            .insert(game.id.clone(), pid);

        let (tx, rx) = std::sync::mpsc::channel::<(u64, bool)>();
        let game_id = game.id.clone();
        std::thread::spawn(move || {
            let started = std::time::Instant::now();
            let ok = child.wait().map(|s| s.success()).unwrap_or(false);
            let secs = started.elapsed().as_secs();
            running_registry().lock().unwrap().remove(&game_id);
            let _ = tx.send((secs, ok));
        });

        // Deliver the exit on the main loop so the callback can touch widgets.
        let mut on_exit = Some(on_exit);
        glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
            match rx.try_recv() {
                Ok((secs, ok)) => {
                    if let Some(cb) = on_exit.take() {
                        cb(secs, ok);
                    }
                    glib::ControlFlow::Break
                }
                Err(_) => glib::ControlFlow::Continue,
            }
        });

        Ok(())
    }

    /// SIGTERM the game's whole process group (umu-run + game + wine).
    pub fn force_stop(id: &str) -> bool {
        let pid = running_registry().lock().unwrap().get(id).copied();
        match pid {
            Some(pid) => Command::new("kill")
                .args(["-TERM", "--", &format!("-{}", pid)])
                .status()
                .map(|s| s.success())
                .unwrap_or(false),
            None => false,
        }
    }

    fn which_detail(binary: &str) -> Option<String> {
        let output = Command::new("which").arg(binary).output().ok()?;
        if output.status.success() {
            Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
        } else {
            None
        }
    }

    /// Pre-launch verification of everything a game needs to run.
    pub fn run_preflight(game: &GameEntry) -> Vec<CheckRow> {
        let mut rows = Vec::new();

        if game.source == GameSource::Steam {
            match game.steam_appid {
                Some(appid) => rows.push(CheckRow {
                    item: "Steam AppID",
                    verdict: CheckVerdict::Pass,
                    detail: format!("AppID {}", appid),
                }),
                None => rows.push(CheckRow {
                    item: "Steam AppID",
                    verdict: CheckVerdict::Fail,
                    detail: "Missing Steam AppID".to_string(),
                }),
            }
            if Self::which("steam") || Self::which("xdg-open") {
                rows.push(CheckRow {
                    item: "Steam client",
                    verdict: CheckVerdict::Pass,
                    detail: "Ready to launch via Steam".to_string(),
                });
            } else {
                rows.push(CheckRow {
                    item: "Steam client",
                    verdict: CheckVerdict::Fail,
                    detail: "Neither steam nor xdg-open was found".to_string(),
                });
            }
            return rows;
        }

        if game.source == GameSource::Native {
            let exe = game.exe_path.trim();
            if !exe.is_empty() && (PathBuf::from(exe).is_file() || Self::which(exe)) {
                rows.push(CheckRow {
                    item: "Game executable",
                    verdict: CheckVerdict::Pass,
                    detail: game.exe_path.clone(),
                });
            } else {
                rows.push(CheckRow {
                    item: "Game executable",
                    verdict: CheckVerdict::Fail,
                    detail: format!("Executable not found: {}", game.exe_path),
                });
            }
            if game.use_gamemode {
                rows.push(CheckRow {
                    item: "GameMode",
                    verdict: if Self::gamemode_available() {
                        CheckVerdict::Pass
                    } else {
                        CheckVerdict::Fail
                    },
                    detail: if Self::gamemode_available() {
                        "gamemoderun found — performance optimizations active on launch".to_string()
                    } else {
                        "gamemoderun not found — install the gamemode package or disable the toggle"
                            .to_string()
                    },
                });
            }
            return rows;
        }

        let proton = Self::resolve_proton(game.proton_version.as_deref());
        let using_plain_wine = proton
            .as_ref()
            .map(|p| Self::is_wine_runner(&p.version))
            .unwrap_or(false);

        if using_plain_wine {
            let wine_bin = proton
                .as_ref()
                .map(Self::wine_binary)
                .unwrap_or_else(|| PathBuf::from("wine"));
            rows.push(CheckRow {
                item: "Wine runner",
                verdict: CheckVerdict::Pass,
                detail: format!("{}", wine_bin.display()),
            });
        } else {
            match Self::which_detail("umu-run") {
                Some(path) => rows.push(CheckRow {
                    item: "umu-launcher",
                    verdict: CheckVerdict::Pass,
                    detail: format!("umu-run found at {}", path),
                }),
                None => rows.push(CheckRow {
                    item: "umu-launcher",
                    verdict: CheckVerdict::Fail,
                    detail: "umu-run not found — install it with: pkexec pacman -S umu-launcher"
                        .to_string(),
                }),
            }

            match proton {
                Some(proton) => rows.push(CheckRow {
                    item: "Proton build",
                    verdict: CheckVerdict::Pass,
                    detail: format!("{} ({})", proton.version, proton.path.display()),
                }),
                None => rows.push(CheckRow {
                    item: "Proton build",
                    verdict: CheckVerdict::Pass,
                    detail: "Automatic — umu-launcher will use its own UMU-Proton (downloaded on first launch)"
                        .to_string(),
                }),
            }
        }

        if PathBuf::from(&game.exe_path).is_file() {
            rows.push(CheckRow {
                item: "Game executable",
                verdict: CheckVerdict::Pass,
                detail: game.exe_path.clone(),
            });
        } else {
            rows.push(CheckRow {
                item: "Game executable",
                verdict: CheckVerdict::Fail,
                detail: format!("File not found: {}", game.exe_path),
            });
        }

        match &game.workdir {
            Some(dir) => {
                let verdict = if PathBuf::from(dir).is_dir() {
                    CheckVerdict::Pass
                } else {
                    CheckVerdict::Fail
                };
                rows.push(CheckRow {
                    item: "Working directory",
                    verdict,
                    detail: dir.clone(),
                });
            }
            None => rows.push(CheckRow {
                item: "Working directory",
                verdict: CheckVerdict::Pass,
                detail: "Not set — the executable's folder will be used".to_string(),
            }),
        }

        let free_disk = ProtonDbClient::get_free_disk_gb();
        rows.push(CheckRow {
            item: "Storage",
            verdict: if free_disk >= 10.0 {
                CheckVerdict::Pass
            } else {
                CheckVerdict::Fail
            },
            detail: format!(
                "{:.1} GB free on home filesystem (prefix and shader cache need a few GB)",
                free_disk
            ),
        });

        let prefix = game.prefix_dir();
        rows.push(CheckRow {
            item: "Wine prefix",
            verdict: CheckVerdict::Pass,
            detail: if prefix.exists() {
                format!("Ready at {}", prefix.display())
            } else {
                format!("Will be created at {}", prefix.display())
            },
        });

        if game.use_gamemode {
            rows.push(CheckRow {
                item: "GameMode",
                verdict: if Self::gamemode_available() {
                    CheckVerdict::Pass
                } else {
                    CheckVerdict::Fail
                },
                detail: if Self::gamemode_available() {
                    "gamemoderun found — performance optimizations active on launch".to_string()
                } else {
                    "gamemoderun not found — install the gamemode package or disable the toggle"
                        .to_string()
                },
            });
        }

        rows
    }

    pub fn preflight_passed(rows: &[CheckRow]) -> bool {
        !rows
            .iter()
            .any(|r| matches!(r.verdict, CheckVerdict::Fail))
    }

    /// Shell command that opens `winecfg` inside the game's Proton/Wine prefix.
    pub fn winecfg_command(game: &GameEntry) -> String {
        Self::run_exe_in_prefix_command(game, "winecfg")
    }

    /// Shell command to run any `.exe` (or `winecfg`) inside this game's prefix.
    pub fn run_exe_in_prefix_command(game: &GameEntry, exe: &str) -> String {
        let prefix = game.prefix_dir();
        let proton = Self::resolve_proton(game.proton_version.as_deref());
        let using_plain_wine = proton
            .as_ref()
            .map(|p| Self::is_wine_runner(&p.version))
            .unwrap_or(false);
        if using_plain_wine {
            let wine_bin = proton
                .as_ref()
                .map(Self::wine_binary)
                .unwrap_or_else(|| PathBuf::from("wine"));
            format!(
                "mkdir -p {prefix} && WINEPREFIX={prefix} {wine} {exe}",
                prefix = shell_escape(&prefix.to_string_lossy()),
                wine = shell_escape(&wine_bin.to_string_lossy()),
                exe = shell_escape(exe),
            )
        } else {
            let proton_part = match proton {
                Some(p) => format!("PROTONPATH={} ", shell_escape(&p.path.to_string_lossy())),
                None => String::new(),
            };
            format!(
                "mkdir -p {prefix} && WINEPREFIX={prefix} {proton_part}GAMEID=umu-0 umu-run {exe}",
                prefix = shell_escape(&prefix.to_string_lossy()),
                exe = shell_escape(exe),
            )
        }
    }

    /// Quietly install a winetricks verb preset (e.g. `vcrun2022 d3dcompiler_47`) into the prefix.
    pub fn winetricks_preset_command(game: &GameEntry, verbs: &str) -> String {
        let prefix = game.prefix_dir();
        let proton_part = match Self::resolve_proton(game.proton_version.as_deref()) {
            Some(p) if !Self::is_wine_runner(&p.version) => {
                format!("PROTONPATH={} ", shell_escape(&p.path.to_string_lossy()))
            }
            _ => String::new(),
        };
        format!(
            "mkdir -p {prefix} && WINEPREFIX={prefix} {proton_part}GAMEID=umu-0 umu-run winetricks -q {verbs}",
            prefix = shell_escape(&prefix.to_string_lossy()),
            verbs = verbs,
        )
    }

    /// Archive Windows user save folders from the game's prefix into `dest_dir/<game>-saves-<ts>.tar.gz`.
    pub fn backup_saves(game: &GameEntry, dest_dir: &std::path::Path) -> Result<PathBuf, String> {
        let prefix = game.prefix_dir();
        let users_dir = prefix.join("drive_c/users");
        if !users_dir.is_dir() {
            return Err("Wine prefix user folder does not exist yet".to_string());
        }
        let mut rel_targets = Vec::new();
        if let Ok(users) = std::fs::read_dir(&users_dir) {
            for user in users.flatten() {
                let uname = user.file_name().to_string_lossy().to_string();
                if uname == "Public" {
                    continue;
                }
                for sub in ["Saved Games", "Documents", "AppData/LocalLow", "AppData/Roaming"] {
                    let candidate = user.path().join(sub);
                    if candidate.is_dir() {
                        rel_targets.push(format!("drive_c/users/{}/{}", uname, sub));
                    }
                }
            }
        }
        if rel_targets.is_empty() {
            return Err("No save folders found inside this prefix".to_string());
        }
        std::fs::create_dir_all(dest_dir).map_err(|e| e.to_string())?;
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let archive_path = dest_dir.join(format!("{}-saves-{}.tar.gz", game.id, ts));
        let status = Command::new("tar")
            .arg("-czf")
            .arg(&archive_path)
            .arg("-C")
            .arg(&prefix)
            .args(&rel_targets)
            .status()
            .map_err(|e| format!("Failed to run tar: {}", e))?;
        if status.success() {
            Ok(archive_path)
        } else {
            Err("tar failed while creating save backup".to_string())
        }
    }

    /// Create a desktop entry in `~/.local/share/applications/gamehub-<id>.desktop`.
    pub fn create_desktop_shortcut(game: &GameEntry) -> Result<PathBuf, String> {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        let apps_dir = PathBuf::from(&home).join(".local/share/applications");
        std::fs::create_dir_all(&apps_dir).map_err(|e| e.to_string())?;
        let desktop_path = apps_dir.join(format!("gamehub-{}.desktop", game.id));

        let exec_line = match game.source {
            GameSource::Steam => {
                let appid = game
                    .steam_appid
                    .ok_or_else(|| "Steam game is missing AppID".to_string())?;
                format!("steam -applaunch {}", appid)
            }
            GameSource::Native => {
                let mut parts = vec![shell_escape(&game.exe_path)];
                for a in &game.args {
                    parts.push(shell_escape(a));
                }
                parts.join(" ")
            }
            GameSource::Custom | GameSource::Heroic | GameSource::Lutris => {
                let prefix = game.prefix_dir();
                let proton_part = match Self::resolve_proton(game.proton_version.as_deref()) {
                    Some(p) if !Self::is_wine_runner(&p.version) => {
                        format!("PROTONPATH={} ", shell_escape(&p.path.to_string_lossy()))
                    }
                    _ => String::new(),
                };
                let mut args_part = String::new();
                for a in &game.args {
                    args_part.push(' ');
                    args_part.push_str(&shell_escape(a));
                }
                format!(
                    "env WINEPREFIX={} {}GAMEID=umu-0 umu-run {}{}",
                    shell_escape(&prefix.to_string_lossy()),
                    proton_part,
                    shell_escape(&game.exe_path),
                    args_part
                )
            }
        };

        let icon_line = game
            .icon_name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("applications-games");
        let workdir_line = game
            .workdir
            .as_deref()
            .map(|w| format!("Path={}\n", w))
            .unwrap_or_default();

        let content = format!(
            "[Desktop Entry]\nType=Application\nName={name}\nExec={exec}\n{workdir}Icon={icon}\nCategories=Game;\n",
            name = game.name,
            exec = exec_line,
            workdir = workdir_line,
            icon = icon_line,
        );
        std::fs::write(&desktop_path, content).map_err(|e| e.to_string())?;
        Ok(desktop_path)
    }

    /// Clear DXVK/VKD3D/Steam shader cache files for a game. Returns number of entries removed.
    pub fn clear_shader_cache(game: &GameEntry) -> Result<usize, String> {
        let mut removed = 0usize;
        let prefix = game.prefix_dir();
        if prefix.is_dir() {
            for rel in [
                "drive_c/users/steamuser/AppData/Local/NVIDIA/DXCache",
                "drive_c/users/steamuser/AppData/Local/AMD/DxCache",
                "drive_c/users/steamuser/AppData/Local/Mesa_shader_cache",
            ] {
                let p = prefix.join(rel);
                if p.is_dir() && std::fs::remove_dir_all(&p).is_ok() {
                    removed += 1;
                }
            }
            if let Ok(entries) = std::fs::read_dir(&prefix) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                        if matches!(ext, "dxvk-cache" | "vkd3d-proton-cache")
                            && std::fs::remove_file(&path).is_ok()
                        {
                            removed += 1;
                        }
                    }
                }
            }
        }
        if let Some(appid) = game.steam_appid {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
            let sc = PathBuf::from(home)
                .join(".local/share/Steam/steamapps/shadercache")
                .join(appid.to_string());
            if sc.is_dir() && std::fs::remove_dir_all(&sc).is_ok() {
                removed += 1;
            }
        }
        Ok(removed)
    }

    /// Shell command that opens the winetricks GUI inside the game's Proton
    /// environment, for use with the terminal dialog.
    pub fn winetricks_command(game: &GameEntry) -> Result<String, String> {
        let prefix = game.prefix_dir();
        let proton_part = match Self::resolve_proton(game.proton_version.as_deref()) {
            Some(proton) => format!("PROTONPATH={} ", shell_escape(&proton.path.to_string_lossy())),
            None => String::new(),
        };
        Ok(format!(
            "WINEPREFIX={prefix} {proton_part}GAMEID=umu-0 umu-run winetricks",
            prefix = shell_escape(&prefix.to_string_lossy()),
        ))
    }
}

/// Escape a value for interpolation into a single-quoted shell string.
pub fn shell_escape(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shell_escape() {
        assert_eq!(shell_escape("/home/user/game dir"), "'/home/user/game dir'");
        assert_eq!(shell_escape("it's"), r"'it'\''s'");
    }

    #[test]
    fn test_preflight_missing_exe() {
        let game = GameEntry {
            id: "test-game".into(),
            name: "Test Game".into(),
            exe_path: "/nonexistent/path/game.exe".into(),
            ..Default::default()
        };
        let rows = GameRunner::run_preflight(&game);
        let exe_row = rows.iter().find(|r| r.item == "Game executable").unwrap();
        assert!(matches!(exe_row.verdict, CheckVerdict::Fail));
        assert!(!GameRunner::preflight_passed(&rows));
    }

    #[test]
    fn test_preflight_steam_game_passes_without_exe() {
        let game = GameEntry {
            id: "counter-strike-2".into(),
            name: "Counter-Strike 2".into(),
            steam_appid: Some(730),
            source: GameSource::Steam,
            ..Default::default()
        };
        let rows = GameRunner::run_preflight(&game);
        assert!(rows.iter().any(|r| r.item == "Steam AppID" && matches!(r.verdict, CheckVerdict::Pass)));
    }

    #[test]
    fn test_gamescope_args_builder() {
        let game = GameEntry {
            gamescope_res: Some("1920x1080".into()),
            gamescope_fps: Some(60),
            ..Default::default()
        };
        assert_eq!(
            GameRunner::build_gamescope_args(&game),
            vec!["-W", "1920", "-H", "1080", "-r", "60", "--"]
        );
    }
}
