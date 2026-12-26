![](data/icons/com.parchlinux.gamehub.svg)

# Parch Linux Gamehub

A native GTK4 / Libadwaita game launcher and gaming environment manager for Parch Linux.

### Features

- **Unified Game Library**: Manage custom Proton games (`umu-launcher`), Heroic games (Sideload, Epic/Legendary, and GOG with linked prefixes and optional prefix move), Steam games (one-click launch), and native Linux games
- **Per-Game Optimizer**: Per-game overrides for MangoHud, Proton FSR, Wayland Proton, Gamescope (resolution & FPS limit), custom environment variables, `winecfg`, Winetricks, and shader cache cleanup
- **Auto-Discovery & Steam Metadata**: Automatically detects installed Steam, Heroic, and native Linux games, intelligently matches Steam AppIDs, and uses Steam covers, Heroic artwork, or native `.desktop` icons
- **Custom Groups, Filters & Sort**: Organize games into editable color-coded groups from the sidebar, right-click cards for quick actions, and filter/sort by source, name, last played, or playtime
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
