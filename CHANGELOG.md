# Changelog

All notable changes to Parch Linux Gamehub will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.6.0] - 2026-12-26

### Added

- **Wine & Proton Enhancements**:
  - **Run EXE in Prefix**: Launch installers, mod managers, or patchers directly inside a game's Wine prefix via `umu-run` or Wine.
  - **Quick Winetricks Runtimes**: One-click `vcrun2022`, `d3dcompiler_47`, `dotnet48`, and `corefonts` installers inside Game Details.
  - **Plain Wine & Lutris Wine Runners**: `GameRunner` now detects Lutris Wine runners and system `wine` alongside Proton builds.
  - **Per-Game Hardware & Graphics Overrides**: Added Dedicated GPU (`DRI_PRIME=1` / NVIDIA offload), DLSS / NVAPI (`PROTON_ENABLE_NVAPI=1`, `DXVK_ENABLE_NVAPI=1`), HDR (`DXVK_HDR=1`, `ENABLE_HDR_WSI=1`), and per-game Esync/Fsync `TriState`.
- **Library, Artwork & Discovery**:
  - **Lutris Importer**: Auto-discovers installed Lutris games (`~/.local/share/lutris/games/*.yml` and Flatpak Lutris) and links their Wine prefixes.
  - **Standalone Custom Cover Art**: Browse and apply custom cover images for any game (including Native Linux and unmatched games) without needing a Steam AppID.
  - **Favorites & Hide Game**: Favorite toggle and filter pill (`★` indicator, detail star button, context menu) plus `Hide Game` / `Unhide Game` with a `Show Hidden` toggle in the filter bar.
  - **Save Backups & Desktop Shortcuts**: Archive Windows user save folders from a prefix into `.tar.gz` and create `.desktop` Application Menu shortcuts for any game.
  - **Platform Selector & Quick Links**: Choose `Windows (Proton / Wine)` vs `Native Linux` when adding games, open **ProtonDB** / **PCGamingWiki** directly from Game Details, and copy logs from the **Launch Log** dialog.

## [0.5.0] - 2026-12-26

### Added

- **Per-Game Optimizer (`Edit Game` & `Game Details`)**:
  - Per-game `TriState` (`Follow Global` / `Enabled` / `Disabled`) overrides for **MangoHud**, **Proton FSR**, and **Proton Wayland**.
  - Per-game **Gamescope** integration with optional target resolution (`-W/-H`) and FPS cap (`-r`).
  - Per-game **Environment Variables** (`KEY=VALUE`) applied on launch for both Proton and native Linux games.
  - Added **Run winecfg** and **Clear Shader Cache** actions in Game Details for Wine/Proton games.
- **Games Library UX**:
  - Source filter pills (`All`, `Steam`, `Heroic`, `Linux`, `Custom`) and sort dropdown (`Name`, `Last Played`, `Playtime`).
  - Right-click context menu on game cards (`Play`/`Stop`, `Edit Game`, `Open Folder`, and quick group assignment).
  - Real icon rendering from `.desktop` `Icon=` entries for native Linux games and cached Heroic `art_cover` fallback when no Steam cover exists.
  - Group renaming and recoloring right from the sidebar.
- **Expanded Importer & Multi-Drive Proton**:
  - Heroic importer now discovers **Legendary (Epic)** and **GOG** installed games alongside sideloaded games.
  - Smart Steam AppID matching (`best_steam_match`) prioritizes exact title matches and avoids soundtracks/demos/DLCs.
  - `ProtonManager::steam_common_dirs()` now parses `libraryfolders.vdf` across all drives.
- **Engineering & Ecosystem**:
  - Centralized XDG-compliant paths (`$XDG_DATA_HOME` / `$XDG_CACHE_HOME`) in `src/modules/paths.rs`.
  - Replaced stale `Parch Driver Manager` in Tools with **Pastor**.
  - Added GitHub Actions CI workflow (`.github/workflows/ci.yml`) running `clippy -D warnings` and unit tests.

## [0.4.4] - 2026-12-26

### Fixed

- **Crash when launching Steam games (CS2)**: Fixed a `RefCell already borrowed` panic in `launch_game` caused by calling `library.borrow_mut()` inside an `if let` holding `library.borrow()`.
- **Game card hover effect**: Replaced `.card.activatable` (which only highlighted the footer underneath opaque cover images) with a full-card border + brightness hover transition spanning both the cover and footer uniformly.
- **Pango markup warning**: Replaced unescaped `&` in `Clear Cover and Metadata Cache` row title so GTK no longer logs a markup parse warning.

## [0.4.3] - 2026-12-26

### Fixed

- **Terminal dialog exit codes & output draining**: Preserved the real exit status of commands in `terminal.rs` (previously trailing `echo` made every command report success), joined stdout/stderr reader threads before completion, and switched from busy `idle_add_local` polling to 40 ms `timeout_add_local`.
- **Settings `pkexec` synchronization**: `Performance CPU Governor`, `Gaming Kernel Parameters`, and `Enable Esync/Fsync` now persist their GSettings state only after `terminal::show` succeeds and cleanly revert the switch if authentication fails or is cancelled.
- **Custom cover art toasts**: Wired `FormState.toast_overlay` in `game_form` so custom cover apply/remove toasts display inside the dialog instead of silently failing.
- **Proton archive temp isolation**: Downloaded and extracted Proton archives in a private `mktemp -d` directory with `trap` cleanup instead of `/tmp/<asset>`.
- **Clippy cleanliness**: Resolved all remaining `cargo clippy --all-targets` warnings.

## [0.4.2] - 2026-12-26

### Fixed

- **Steam & Native pre-launch checks**: Fixed `GameRunner::run_preflight` so Steam games (like Counter-Strike 2, which have no local `exe_path`) and native Linux games run dedicated checks instead of failing Wine/umu-launcher checks.
- **Steam launch handling**: Stopped invoking `on_exit` synchronously when spawning `steam -applaunch`, and updated `last_played` cleanly with a Steam-specific launch toast.
- **Immediate running/exited UI updates**: Fixed `launch_game` to rebuild the Games grid immediately on launch (without pushing the detail view when launched from a card), poll game exit every 200 ms, and verify `/proc/<pid>/stat` in `is_running()` so card and detail states refresh immediately when a game exits.

## [0.4.1] - 2026-12-26

### Added

- **Move Wine Prefix to Gamehub**: Imported games with an external linked Wine prefix (such as Heroic games) now offer a **Move Prefix to Gamehub** action in Game Details to safely move the prefix into `~/.local/share/gamehub/prefixes/<game-id>` (with symlink preservation across filesystems).

## [0.4.0] - 2026-12-26

### Added

- **Automatic Game Importer (`src/modules/importers.rs`)**:
  - Auto-imports installed **Steam** games (one-click launch via Steam) across all `libraryfolders.vdf` libraries.
  - Auto-imports **Heroic** sideloaded games and links their existing `winePrefix` path without copying prefix files.
  - Auto-imports native Linux games from `.desktop` entries while filtering out launchers and non-game tools, and unwrapping `env KEY=VALUE` prefixes.
  - Added `Auto-import installed games` toggle in Settings plus manual rescan button (`F5`).
- **Sidebar Game Groups**:
  - Create custom colored-dot game groups from the `GROUPS` section in the sidebar, assign games from Edit Game or the `Add Existing Games` dialog, and filter the library by group.
- **Settings Expansion**:
  - Added `Default Proton Version`, `Enable GameMode by default`, `Enable MangoHud overlay`, `Enable Proton FSR upscaling`, `Prefer native Wayland in Proton`, live `Theme` switcher (`Follow System` / `Dark` / `Light`), `Open Gamehub Data Folder`, and `Clear Cover & Metadata Cache`.
  - Removed unwired `Auto-update game launchers` and `Show notifications` toggles.
- **Steam Session Real-Time Checks**:
  - Detects installed/configured state for Steam, Gamescope, the `steam` user, Big Picture autostart, and gaming optimizations instead of always showing action buttons.
- **Parch Ecosystem Integration**:
  - Replaced Driver Manager references on the Dashboard with **Pastor**, and only show **Kernel Manager**, **Pastor**, and **Repository Manager (`mirrorman`)** when installed on the system.

### Changed

- **Games Library & Cards**:
  - Removed the separate Launchers installer page and dashboard launcher list so Gamehub acts directly as a native launcher.
  - Redesigned game cards with uniform sizing (`homogeneous` FlowBox), rounded corners matching Adwaita hover effects, an icon-only Edit button, and a direct `Play` / `Stop` button.
  - Automatically matches unmatched games with Steam in the background and falls back to Steam `appdetails` API for content-hashed `header_image` cover URLs.
  - Tucked `Working Directory` and `Launch Arguments` into an `Advanced` expander row in the Add/Edit Game dialog and fixed dialog scroll clipping.
  - Standardized all sidebar and page icons to `-symbolic` monochrome icons; moved `Settings` to the bottom of the sidebar and placed the sidebar toggle button at the top-left corner.
- **Proton Detection**:
  - Deduplicated `compatibilitytools.d` scans, added `/usr/share/steam/compatibilitytools.d` and `steamapps/common/Proton*` detection, and fixed Proton-CachyOS matching for `cachyos-*` directories.

### Packaging

- Bumped `PKGBUILD` to `0.4.0`, removed unused `vte4` dependency, and added `mangohud` to `optdepends`.

## [0.3.0] - 2026-10-24

### Added

- **Game Library & Proton Runner**:
  - Full game management library to add, view, edit, and organize Windows and custom games.
  - Dedicated Games page with responsive card grid view and quick-action run/kill buttons.
  - Game Details pane displaying playtime, Proton version, prefix path, launch options, and game cover.
  - Add/Edit Game dialog with automatic executable discovery and heuristic candidate ranking.
  - Steam match detection with automatic artwork (header/capsule/icon) and AppID fetching from Steam Store API.
  - Direct Winetricks integration for per-prefix component and DLL management.
  - Process monitoring and one-click game termination support.
- **Proton & Gaming optimizations**:
  - `umu-launcher` integration with automatic fallback to system Proton.
  - GameMode integration for low-latency gaming execution.
  - Custom environment variables, command arguments, and prefix architecture isolation.

### Packaging

- Added `umu-launcher`, `gamemode`, and `winetricks` as optional dependencies in `PKGBUILD`.
- Added `git` to `makedepends` in `PKGBUILD`.

## [0.1.1] - 2026-07-21

### Fixed

- **Application not exiting on window close**: Closing the window with the X button now properly terminates the process. Previously, the process continued running in the background consuming CPU/memory due to a missing `app.quit` action and no `close_request` handler on the window.
- **Proton page never loading**: The Proton compatibility tools page would spin forever and never display content. The idle callback was resetting its results accumulator on every tick, discarding previously received GitHub API responses.
- **Proton refresh button**: Fixed the same accumulator bug in the refresh handler, and removed a double `try_recv()` call that silently consumed and discarded results.
- **Launcher locale leak**: Strip `LANGUAGE` fallbacks before spawning child processes to prevent locale issues. (commit 2bbd784)
- **PKGBUILD dependency**: Fixed `rsvg-convert` dependency - it's part of `librsvg`. (commit 2e03618)
- **Proton-CachyOS RTSP collision**: Added `match_fn` to `CompatTool` to disambiguate installed version detection. Previously `GE-Proton-RTSP` was incorrectly listed under both `GE-Proton` and `GE-Proton-RTSP`. (commit f78be4d)
- **Proton-CachyOS no releases showing**: Two bugs: (1) `asset_filter` regex `r"proton-cachyos.*\.tar\.zst"` didn't match any CachyOS releases - they use `.tar.xz` format. Changed to `r"proton-cachyos.*\.tar\.(?:xz|zst)"`. (2) `arch_filter: Some("x86_64")` matched all arch variants (`x86_64`, `x86_64_v2`, `x86_64_v3`, `x86_64_v4`) via substring, usually picking the experimental `x86_64_v4` asset. Changed to `Some("-x86_64.tar")` to only match the standard variant.
- **curl error handling**: Removed `-f` flag so HTTP errors (4xx/5xx, rate limits) are captured in the response body instead of silently failing, with dedicated rate-limit error messaging.
- **PKGBUILD tag reference**: Fixed hardcoded `v0.1` tag - now interpolates `$pkgver` so building from source matches the release version.

### Changed

- **Proton page revamped to follow GNOME HIG**: Complete redesign of the Proton/Compatibility Tools page using proper GNOME Human Interface Guidelines patterns:
  - `AdwStatusPage` for loading state with descriptive text
  - `AdwComboRow` for tool selection (replaces raw dropdown in ActionRow)
  - Tool description row with info icon that updates on tool selection
  - `AdwExpanderRow` for release notes (replaces raw TextView)
  - Proper `boxed-list` styled ListBoxes for available and installed versions
  - Per-row trash button for removing individual installed versions
  - Pill-style action buttons with proper alignment
  - `AdwToastOverlay` for user feedback (refresh complete, no selection, etc.)
  - Refresh button as a flat icon in the group header suffix
  - Proper icon prefixes on all rows (package, folder, checkmark, warning)
  - Install command now respects custom Steam library paths from `ProtonManager::steam_install_dirs()` and auto-detects tarball compression format (zst, xz, gz).
- **Dashboard polling**: Switched from `idle_add_local` to `timeout_add_local(Duration::from_millis(100))` for status updates. Reduces unnecessary CPU wakeups when no data is available, yielding ~3 FPS improvement.
- **Settings page**: CPU governor, kernel parameters, and esync/fsync switches now execute their respective system commands via the terminal dialog with `pkexec` elevation instead of just persisting the config toggle.

### Added

- `Ctrl+Q` keyboard shortcut now properly quits the application (action was previously registered but never created)
- **`apply_locale()` utility**: New helper in `launcher_manager` that sanitises `LANG`, `LANGUAGE`, and `LC_MESSAGES` before spawning child processes. Applied to launcher launches, dashboard quick-launch, terminal operations, and tool page invocations.
- **Minigalaxy detection**: Added to the installed launchers list in system info.
- **Per-row installed version removal**: Each installed version row has a trash button that opens a terminal dialog to `rm -rf` the install directory.

## [0.1.0] - 2025-07-14

### Added

- Initial release of Parch Linux Gamehub
- Dashboard with system status (GPU, drivers, Vulkan, Chaotic AUR)
- Launcher management (Steam, Lutris, Heroic, Bottles, Minigalaxy)
- Proton/Wine compatibility tool management (GE-Proton, Proton-CachyOS, DXVK, VKD3D-Proton)
- Steam Session management
- Gaming tools installation (Wine, performance tools, Chaotic AUR)
- Settings page for gaming optimizations
- Terminal dialog for package operations
- Icon caching for launcher icons
- Welcome banner with dismissal persistence via GSettings
