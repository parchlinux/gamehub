![](data/icons/com.parchlinux.gamehub.svg)

# Parch Linux Gamehub

A native GTK4 / Libadwaita game launcher and gaming environment manager for Parch Linux.

### Features

- **Unified Game Library**: Manage custom Proton/Wine games (`umu-launcher`, Lutris Wine, system Wine), Heroic games (Sideload, Epic/Legendary, and GOG), Lutris games (with linked prefixes), Steam games (one-click launch), and native Linux games
- **Per-Game Optimizer & Prefix Tools**: Per-game overrides for Dedicated GPU, DLSS/NVAPI, HDR, Esync/Fsync, MangoHud, Proton FSR, Wayland Proton, Gamescope (resolution & FPS limit), custom environment variables, `Run EXE in Prefix`, Quick Winetricks Runtimes (`vcrun2022`, `d3dcompiler_47`, `dotnet48`, `corefonts`), `winecfg`, Save Backups (`.tar.gz`), and shader cache cleanup
- **Auto-Discovery & Metadata**: Automatically detects installed Steam, Heroic, Lutris, and native Linux games, supports standalone custom cover art for any game, and links directly to ProtonDB and PCGamingWiki
- **Favorites, Hidden Games, Groups & Shortcuts**: Star favorites, hide/unhide entries, organize into editable color-coded sidebar groups, add `.desktop` App Menu shortcuts, and filter/sort by source, name, last played, or playtime
- **Compatibility & Proton Tools**: Browse, install, and manage GE-Proton, Proton-CachyOS, GE-Proton-RTSP, DXVK, and VKD3D-Proton alongside Steam's compatibility folders
- **ProtonDB Compatibility Checker**: Verify game ratings and compare system hardware against minimum/recommended requirements
- **Dedicated Steam Gaming Session**: Check and configure Steam, Gamescope, dedicated `steam` user, Big Picture autostart, and gaming optimizations
- **Launch Defaults & System Tweaks**: GSettings-backed Default Proton, GameMode, MangoHud, FSR, Wayland Proton, theme switcher, CPU governor, kernel parameters, and Esync/Fsync
- **Parch Ecosystem Integration**: Quick access to Parch Kernel Manager, Pastor, and Parch Repository Manager (`mirrorman`) when installed
- **Polkit-based privilege escalation**: Clean GUI authentication without terminal password prompts

### Install

**From Parch Linux repository**

```
sudo pacman -S gamehub
```

**From source**

Requires Rust 1.75+ and GTK4/libadwaita development packages.

```
git clone https://github.com/parchlinux/gamehub.git
cd gamehub
./run.sh
```

To compile the GSettings schema and run manually:

```
glib-compile-schemas data/
GSETTINGS_SCHEMA_DIR=$PWD/data cargo run
```

### Build

```
cargo build --release
```

The binary is at `target/release/gamehub`.

### License

AGPL-3.0
