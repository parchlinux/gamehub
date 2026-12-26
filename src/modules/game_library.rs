use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::modules::paths;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum GameSource {
    #[default]
    Custom,
    Heroic,
    Steam,
    Native,
    Lutris,
}

/// Per-game override for global launch options (MangoHud, FSR, Wayland).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum TriState {
    #[default]
    Auto,
    Enabled,
    Disabled,
}

impl TriState {
    pub fn resolve(self, global: bool) -> bool {
        match self {
            TriState::Auto => global,
            TriState::Enabled => true,
            TriState::Disabled => false,
        }
    }

    pub fn from_index(idx: u32) -> Self {
        match idx {
            1 => TriState::Enabled,
            2 => TriState::Disabled,
            _ => TriState::Auto,
        }
    }

    pub fn to_index(self) -> u32 {
        match self {
            TriState::Auto => 0,
            TriState::Enabled => 1,
            TriState::Disabled => 2,
        }
    }
}

/// Curated Adwaita dot palette for user-created game groups.
pub const GROUP_COLORS: &[(&str, &str)] = &[
    ("Blue", "#3584e4"),
    ("Teal", "#2190a4"),
    ("Green", "#3a944a"),
    ("Yellow", "#c88800"),
    ("Orange", "#ed5b00"),
    ("Red", "#e62d42"),
    ("Purple", "#9141ac"),
    ("Pink", "#d56199"),
];

/// A user-created game collection/group displayed in the sidebar.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GameGroup {
    pub id: String,
    pub name: String,
    pub color: String,
}

/// A game entry in the library (custom Proton/umu game, imported Heroic game, Steam, or Native game).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GameEntry {
    pub id: String,
    pub name: String,
    pub exe_path: String,
    pub workdir: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub proton_version: Option<String>,
    #[serde(default)]
    pub steam_appid: Option<u64>,
    #[serde(default)]
    pub use_gamemode: bool,
    #[serde(default)]
    pub last_played: Option<u64>,
    #[serde(default)]
    pub playtime_secs: u64,
    #[serde(default)]
    pub prefix_path: Option<String>,
    #[serde(default)]
    pub source: GameSource,
    #[serde(default)]
    pub group_id: Option<String>,
    #[serde(default)]
    pub mangohud: TriState,
    #[serde(default)]
    pub fsr: TriState,
    #[serde(default)]
    pub wayland: TriState,
    #[serde(default)]
    pub use_gamescope: bool,
    #[serde(default)]
    pub gamescope_res: Option<String>,
    #[serde(default)]
    pub gamescope_fps: Option<u32>,
    #[serde(default)]
    pub env_vars: Vec<String>,
    #[serde(default)]
    pub icon_name: Option<String>,
    #[serde(default)]
    pub heroic_cover: Option<String>,
    #[serde(default)]
    pub custom_cover: Option<String>,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub use_dgpu: bool,
    #[serde(default)]
    pub enable_nvapi: bool,
    #[serde(default)]
    pub enable_hdr: bool,
    #[serde(default)]
    pub esync_fsync: TriState,
}

impl GameEntry {
    pub fn slugify(name: &str) -> String {
        let slug: String = name
            .to_lowercase()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c
                } else if c.is_whitespace() || matches!(c, '-' | '_' | '.' | ':') {
                    '-'
                } else {
                    '\0'
                }
            })
            .filter(|c| *c != '\0')
            .collect();
        let collapsed: Vec<&str> = slug.split('-').filter(|s| !s.is_empty()).collect();
        let slug = collapsed.join("-");
        if slug.is_empty() {
            "game".to_string()
        } else {
            slug.chars().take(48).collect()
        }
    }

    pub fn default_prefix_dir(&self) -> PathBuf {
        paths::prefixes_dir().join(&self.id)
    }

    pub fn prefix_dir(&self) -> PathBuf {
        if let Some(ref custom) = self.prefix_path {
            if !custom.trim().is_empty() {
                return PathBuf::from(custom);
            }
        }
        self.default_prefix_dir()
    }

    pub fn exe_dir(&self) -> Option<PathBuf> {
        std::path::Path::new(&self.exe_path)
            .parent()
            .map(|p| p.to_path_buf())
    }
}

pub fn data_dir() -> PathBuf {
    paths::data_dir()
}

/// Recursively copy `src` to `dst`, preserving symlinks without following them
/// (essential for Wine prefixes whose `dosdevices/` contain symlinks like `z: -> /`).
fn copy_dir_preserving_symlinks(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if file_type.is_symlink() {
            let target = std::fs::read_link(&from)?;
            std::os::unix::fs::symlink(target, &to)?;
        } else if file_type.is_dir() {
            copy_dir_preserving_symlinks(&from, &to)?;
        } else {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

/// Move a Wine prefix directory from `src` to `dst`. Uses an atomic `rename`
/// when both paths are on the same filesystem, falling back to a symlink-safe
/// copy + delete across filesystems.
pub fn move_prefix_dir(src: &std::path::Path, dst: &std::path::Path) -> Result<(), String> {
    if !src.is_dir() {
        return Err(format!("Source prefix not found: {}", src.display()));
    }
    if let (Ok(cs), Ok(cd)) = (std::fs::canonicalize(src), std::fs::canonicalize(dst)) {
        if cs == cd {
            return Ok(());
        }
    }
    if dst.exists() {
        let is_empty = dst
            .read_dir()
            .map(|mut d| d.next().is_none())
            .unwrap_or(false);
        if is_empty {
            let _ = std::fs::remove_dir(dst);
        } else {
            return Err(format!(
                "Destination prefix already exists and is not empty: {}",
                dst.display()
            ));
        }
    }
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create prefix parent directory: {}", e))?;
    }

    if std::fs::rename(src, dst).is_ok() {
        return Ok(());
    }

    let tmp_dst = dst.with_extension("moving");
    if tmp_dst.exists() {
        let _ = std::fs::remove_dir_all(&tmp_dst);
    }
    copy_dir_preserving_symlinks(src, &tmp_dst).map_err(|e| {
        let _ = std::fs::remove_dir_all(&tmp_dst);
        format!("Failed to copy prefix: {}", e)
    })?;
    std::fs::rename(&tmp_dst, dst).map_err(|e| {
        let _ = std::fs::remove_dir_all(&tmp_dst);
        format!("Failed to finalize moved prefix: {}", e)
    })?;
    std::fs::remove_dir_all(src)
        .map_err(|e| format!("Copied prefix, but could not remove original: {}", e))?;
    Ok(())
}

/// JSON-backed store of the user's game library at ~/.local/share/gamehub/games.json
/// and groups at ~/.local/share/gamehub/groups.json.
pub struct GameLibrary {
    games: Vec<GameEntry>,
    groups: Vec<GameGroup>,
    path: PathBuf,
    groups_path: PathBuf,
}

impl GameLibrary {
    pub fn load() -> Self {
        let dir = data_dir();
        let path = dir.join("games.json");
        let groups_path = dir.join("groups.json");
        let games = std::fs::read_to_string(&path)
            .ok()
            .and_then(|content| serde_json::from_str(&content).ok())
            .unwrap_or_default();
        let groups = std::fs::read_to_string(&groups_path)
            .ok()
            .and_then(|content| serde_json::from_str(&content).ok())
            .unwrap_or_default();
        Self {
            games,
            groups,
            path,
            groups_path,
        }
    }

    pub fn save(&self) {
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp = self.path.with_extension("json.tmp");
        if let Ok(content) = serde_json::to_string_pretty(&self.games) {
            if std::fs::write(&tmp, content).is_ok() {
                let _ = std::fs::rename(&tmp, &self.path);
            }
        }
    }

    pub fn save_groups(&self) {
        if let Some(parent) = self.groups_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp = self.groups_path.with_extension("json.tmp");
        if let Ok(content) = serde_json::to_string_pretty(&self.groups) {
            if std::fs::write(&tmp, content).is_ok() {
                let _ = std::fs::rename(&tmp, &self.groups_path);
            }
        }
    }

    pub fn groups(&self) -> &[GameGroup] {
        &self.groups
    }

    pub fn get_group(&self, id: &str) -> Option<&GameGroup> {
        self.groups.iter().find(|g| g.id == id)
    }

    pub fn unique_group_id(&self, base: &str) -> String {
        let base = GameEntry::slugify(base);
        let mut id = base.clone();
        let mut n = 2;
        while self.groups.iter().any(|g| g.id == id) {
            id = format!("{}-{}", base, n);
            n += 1;
        }
        id
    }

    pub fn add_group(&mut self, name: String, color: String) -> GameGroup {
        let id = self.unique_group_id(&name);
        let group = GameGroup { id, name, color };
        self.groups.push(group.clone());
        self.save_groups();
        group
    }

    pub fn update_group(&mut self, id: &str, name: String, color: String) -> bool {
        if let Some(group) = self.groups.iter_mut().find(|g| g.id == id) {
            group.name = name;
            group.color = color;
            self.save_groups();
            true
        } else {
            false
        }
    }

    pub fn remove_group(&mut self, id: &str) -> bool {
        let Some(idx) = self.groups.iter().position(|g| g.id == id) else {
            return false;
        };
        self.groups.remove(idx);
        self.save_groups();
        let mut changed_games = false;
        for g in &mut self.games {
            if g.group_id.as_deref() == Some(id) {
                g.group_id = None;
                changed_games = true;
            }
        }
        if changed_games {
            self.save();
        }
        true
    }

    pub fn group_game_count(&self, group_id: &str) -> usize {
        self.games
            .iter()
            .filter(|g| g.group_id.as_deref() == Some(group_id))
            .count()
    }

    pub fn games(&self) -> &[GameEntry] {
        &self.games
    }

    pub fn get(&self, id: &str) -> Option<&GameEntry> {
        self.games.iter().find(|g| g.id == id)
    }

    /// An id based on the slug that is not yet taken (foo, foo-2, foo-3...).
    pub fn unique_id(&self, base: &str) -> String {
        let base = GameEntry::slugify(base);
        let mut id = base.clone();
        let mut n = 2;
        while self.games.iter().any(|g| g.id == id) {
            id = format!("{}-{}", base, n);
            n += 1;
        }
        id
    }

    pub fn add(&mut self, entry: GameEntry) {
        self.games.push(entry);
        self.save();
    }

    pub fn update(&mut self, entry: GameEntry) {
        if let Some(slot) = self.games.iter_mut().find(|g| g.id == entry.id) {
            *slot = entry;
            self.save();
        }
    }

    pub fn remove(&mut self, id: &str) -> Option<GameEntry> {
        let idx = self.games.iter().position(|g| g.id == id)?;
        let entry = self.games.remove(idx);
        self.save();
        Some(entry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_slugify() {
        assert_eq!(GameEntry::slugify("Cyberpunk 2077"), "cyberpunk-2077");
        assert_eq!(GameEntry::slugify("Elden Ring: Nightreign"), "elden-ring-nightreign");
        assert_eq!(GameEntry::slugify("  "), "game");
        assert_eq!(GameEntry::slugify("لعبة"), "game");
    }

    #[test]
    fn test_unique_id() {
        let mut lib = GameLibrary {
            games: vec![],
            groups: vec![],
            path: PathBuf::from("/tmp/never-used-games.json"),
            groups_path: PathBuf::from("/tmp/never-used-groups.json"),
        };
        assert_eq!(lib.unique_id("My Game"), "my-game");
        lib.add(GameEntry {
            id: "my-game".into(),
            name: "My Game".into(),
            ..Default::default()
        });
        assert_eq!(lib.unique_id("My Game"), "my-game-2");
    }

    #[test]
    fn test_group_lifecycle() {
        let mut lib = GameLibrary {
            games: vec![],
            groups: vec![],
            path: PathBuf::from("/tmp/never-used-games-grp.json"),
            groups_path: PathBuf::from("/tmp/never-used-groups-grp.json"),
        };
        let grp = lib.add_group("RPG".into(), "#3584e4".into());
        assert_eq!(grp.id, "rpg");
        let grp2 = lib.add_group("RPG".into(), "#e62d42".into());
        assert_eq!(grp2.id, "rpg-2");
        lib.add(GameEntry {
            id: "elden-ring".into(),
            name: "Elden Ring".into(),
            group_id: Some(grp.id.clone()),
            ..Default::default()
        });
        assert_eq!(lib.group_game_count(&grp.id), 1);
        assert!(lib.remove_group(&grp.id));
        assert_eq!(lib.get("elden-ring").unwrap().group_id, None);
    }

    #[test]
    fn test_move_prefix_dir_preserves_symlinks() {
        let base = std::env::temp_dir().join(format!("gamehub-prefix-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let src = base.join("src_prefix");
        let dst = base.join("dst/default_prefix");
        std::fs::create_dir_all(src.join("dosdevices")).unwrap();
        std::fs::write(src.join("system.reg"), b"REGEDIT4").unwrap();
        std::os::unix::fs::symlink("../drive_c", src.join("dosdevices/c:")).unwrap();

        move_prefix_dir(&src, &dst).unwrap();
        assert!(!src.exists());
        assert!(dst.join("system.reg").is_file());
        assert_eq!(
            std::fs::read_link(dst.join("dosdevices/c:")).unwrap(),
            PathBuf::from("../drive_c")
        );
        let _ = std::fs::remove_dir_all(&base);
    }
}
