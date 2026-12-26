mod folder_scan;
mod steam_match;

use std::cell::RefCell;
use std::path::Path;
use std::path::PathBuf; 
use std::rc::Rc;

use adw::prelude::*;

use crate::modules::game_library::{GameEntry, GameLibrary, GameSource, TriState};
use crate::modules::game_runner::GameRunner;
use crate::modules::paths;

/// Widgets and state shared between the form sections. Fields are updated by
/// the executable/working-directory pickers, the folder scanner and the Steam
/// matcher, then read once on Save.
pub(super) struct FormState {
    pub(super) exe_path: Rc<RefCell<String>>,
    pub(super) workdir: Rc<RefCell<Option<String>>>,
    pub(super) matched_appid: Rc<RefCell<Option<u64>>>,
    pub(super) custom_cover: Rc<RefCell<Option<String>>>,
    pub(super) name_row: adw::EntryRow,
    pub(super) exe_row: adw::ActionRow,
    pub(super) workdir_row: adw::ActionRow,
    pub(super) covers_dir: PathBuf,
    pub(super) toast_overlay: adw::ToastOverlay,
}

/// Add/edit dialog for a game entry: executable picker, folder scan for exe
/// candidates, Proton version, GameMode toggle, and optional Steam match
/// (drives cover art and ProtonDB rating).
pub fn show(
    parent: &gtk::Window,
    library: Rc<RefCell<GameLibrary>>,
    existing: Option<GameEntry>,
    on_saved: Box<dyn FnOnce(GameEntry) + 'static>,
) {
    let is_edit = existing.is_some();
    let dialog = adw::Dialog::builder()
        .title(if is_edit { "Edit Game" } else { "Add Game" })
        .content_width(600)
        .content_height(740)
        .build();

    let toolbar = adw::ToolbarView::new();

    let header = adw::HeaderBar::builder()
        .title_widget(&adw::WindowTitle::new(
            if is_edit { "Edit Game" } else { "Add Game" },
            "",
        ))
        .build();

    let cancel_btn = gtk::Button::with_label("Cancel");
    let dlg_cancel = dialog.clone();
    cancel_btn.connect_clicked(move |_| dlg_cancel.force_close());

    let save_btn = gtk::Button::builder().label("Save").build();
    save_btn.add_css_class("suggested-action");

    header.pack_start(&cancel_btn);
    header.pack_end(&save_btn);
    toolbar.add_top_bar(&header);

    let page = adw::PreferencesPage::new();

    let toast_overlay = adw::ToastOverlay::new();

    // --- Shared form state ----------------------------------------------------
    let covers_dir = paths::covers_dir();
    let _ = std::fs::create_dir_all(&covers_dir);
    let form = Rc::new(FormState {
        exe_path: Rc::new(RefCell::new(
            existing.as_ref().map(|g| g.exe_path.clone()).unwrap_or_default(),
        )),
        workdir: Rc::new(RefCell::new(existing.as_ref().and_then(|g| g.workdir.clone()))),
        matched_appid: Rc::new(RefCell::new(existing.as_ref().and_then(|g| g.steam_appid))),
        custom_cover: Rc::new(RefCell::new(
            existing.as_ref().and_then(|g| g.custom_cover.clone()),
        )),
        name_row: adw::EntryRow::builder()
            .title("Game Name")
            .text(existing.as_ref().map(|g| g.name.as_str()).unwrap_or(""))
            .build(),
        exe_row: adw::ActionRow::builder()
            .title("Executable")
            .subtitle_lines(0)
            .build(),
        workdir_row: adw::ActionRow::builder()
            .title("Working Directory")
            .subtitle_lines(0)
            .build(),
        covers_dir,
        toast_overlay: toast_overlay.clone(),
    });
    let initial_exe = form.exe_path.borrow().clone();
    form.exe_row.set_subtitle(if initial_exe.is_empty() {
        "Not selected"
    } else {
        &initial_exe
    });
    form.workdir_row.set_subtitle(
        &form
            .workdir
            .borrow()
            .clone()
            .unwrap_or_else(|| "Automatic (executable's folder)".to_string()),
    );

    // --- Game details ---------------------------------------------------------
    let details = details_group(parent, &form, &library, existing.as_ref());
    page.add(&details.group);

    // --- Folder import ----------------------------------------------------------
    page.add(&folder_scan::group(parent, &form));

    // --- Steam match ------------------------------------------------------------
    page.add(&steam_match::group(&form));

    toast_overlay.set_child(Some(&page));
    toolbar.set_content(Some(&toast_overlay));
    dialog.set_child(Some(&toolbar));
    dialog.present(Some(parent));

    // --- Save ---------------------------------------------------------------------
    let on_saved_cell = RefCell::new(Some(on_saved));
    {
        let dialog = dialog.clone();
        let form = form.clone();
        let library = library.clone();
        let args_row = details.args_row;
        let proton_row = details.proton_row;
        let proton_names = details.proton_names;
        let platform_row = details.platform_row;
        let group_row = details.group_row;
        let group_ids = details.group_ids;
        let gamemode_row = details.gamemode_row;
        let dgpu_row = details.dgpu_row;
        let nvapi_row = details.nvapi_row;
        let hdr_row = details.hdr_row;
        let esync_row = details.esync_row;
        let mangohud_row = details.mangohud_row;
        let fsr_row = details.fsr_row;
        let wayland_row = details.wayland_row;
        let gamescope_row = details.gamescope_row;
        let gamescope_res_row = details.gamescope_res_row;
        let gamescope_fps_row = details.gamescope_fps_row;
        let env_row = details.env_row;
        save_btn.connect_clicked(move |_| {
            let name = form.name_row.text().trim().to_string();
            let exe = form.exe_path.borrow().clone();
            if name.is_empty() {
                form.name_row.add_css_class("error");
                form.name_row.set_title("Game Name (required)");
                return;
            }
            let src_kind = match existing.as_ref() {
                Some(e)
                    if matches!(
                        e.source,
                        GameSource::Steam | GameSource::Heroic | GameSource::Lutris
                    ) =>
                {
                    e.source.clone()
                }
                _ => {
                    if platform_row.selected() == 1 {
                        GameSource::Native
                    } else {
                        GameSource::Custom
                    }
                }
            };
            let exe_valid = match src_kind {
                GameSource::Steam => true,
                GameSource::Native => {
                    !exe.trim().is_empty() && (Path::new(&exe).is_file() || GameRunner::which(&exe))
                }
                GameSource::Custom | GameSource::Heroic | GameSource::Lutris => {
                    !exe.is_empty() && Path::new(&exe).is_file()
                }
            };
            if !exe_valid {
                toast_overlay.add_toast(adw::Toast::new(
                    "Pick a valid game executable first",
                ));
                return;
            }

            let proton_version = match proton_row.selected() {
                0 => None,
                idx => proton_names.get(idx as usize).cloned(),
            };

            let group_id = match group_row.selected() {
                0 => None,
                idx => group_ids.get(idx as usize).cloned().flatten(),
            };

            let gamescope_res = {
                let s = gamescope_res_row.text().trim().to_string();
                if s.is_empty() { None } else { Some(s) }
            };
            let gamescope_fps = gamescope_fps_row.text().trim().parse::<u32>().ok().filter(|&f| f > 0);
            let env_vars: Vec<String> = env_row
                .text()
                .split_whitespace()
                .filter(|s| s.contains('='))
                .map(String::from)
                .collect();

            let entry = GameEntry {
                id: match &existing {
                    Some(e) => e.id.clone(),
                    None => library.borrow().unique_id(&name),
                },
                name,
                exe_path: exe,
                workdir: form.workdir.borrow().clone(),
                args: args_row
                    .text()
                    .split_whitespace()
                    .map(String::from)
                    .collect(),
                proton_version,
                steam_appid: form.matched_appid.borrow().as_ref().copied(),
                use_gamemode: gamemode_row.property::<bool>("active"),
                last_played: existing.as_ref().and_then(|e| e.last_played),
                playtime_secs: existing.as_ref().map(|e| e.playtime_secs).unwrap_or(0),
                prefix_path: existing.as_ref().and_then(|e| e.prefix_path.clone()),
                source: src_kind,
                group_id,
                mangohud: TriState::from_index(mangohud_row.selected()),
                fsr: TriState::from_index(fsr_row.selected()),
                wayland: TriState::from_index(wayland_row.selected()),
                use_gamescope: gamescope_row.is_active(),
                gamescope_res,
                gamescope_fps,
                env_vars,
                icon_name: existing.as_ref().and_then(|e| e.icon_name.clone()),
                heroic_cover: existing.as_ref().and_then(|e| e.heroic_cover.clone()),
                custom_cover: form.custom_cover.borrow().clone(),
                favorite: existing.as_ref().map(|e| e.favorite).unwrap_or(false),
                hidden: existing.as_ref().map(|e| e.hidden).unwrap_or(false),
                use_dgpu: dgpu_row.is_active(),
                enable_nvapi: nvapi_row.is_active(),
                enable_hdr: hdr_row.is_active(),
                esync_fsync: TriState::from_index(esync_row.selected()),
            };

            let was_edit = library.borrow().get(&entry.id).is_some();
            if was_edit {
                library.borrow_mut().update(entry.clone());
            } else {
                library.borrow_mut().add(entry.clone());
            }
            dialog.force_close();
            if let Some(cb) = on_saved_cell.borrow_mut().take() {
                cb(entry);
            }
        });
    }
}

/// Widgets the Save handler reads back from the Game Details section.
struct DetailsWidgets {
    group: adw::PreferencesGroup,
    args_row: adw::EntryRow,
    proton_row: adw::ComboRow,
    proton_names: Vec<String>,
    platform_row: adw::ComboRow,
    group_row: adw::ComboRow,
    group_ids: Vec<Option<String>>,
    gamemode_row: adw::SwitchRow,
    dgpu_row: adw::SwitchRow,
    nvapi_row: adw::SwitchRow,
    hdr_row: adw::SwitchRow,
    esync_row: adw::ComboRow,
    mangohud_row: adw::ComboRow,
    fsr_row: adw::ComboRow,
    wayland_row: adw::ComboRow,
    gamescope_row: adw::SwitchRow,
    gamescope_res_row: adw::EntryRow,
    gamescope_fps_row: adw::EntryRow,
    env_row: adw::EntryRow,
}

/// Name, executable, working directory, arguments, Proton version and
/// GameMode, plus the executable/working-directory pickers.
fn details_group(
    parent: &gtk::Window,
    form: &Rc<FormState>,
    library: &Rc<RefCell<GameLibrary>>,
    existing: Option<&GameEntry>,
) -> DetailsWidgets {
    let group = adw::PreferencesGroup::builder()
        .title("Game Details")
        .description("Point gamehub at the game's executable; it will run through Proton.")
        .build();

    group.add(&form.name_row);

    let platform_model = gtk::StringList::new(&["Windows (Proton / Wine)", "Native Linux"]);
    let is_native_initial = existing
        .map(|g| g.source == GameSource::Native)
        .unwrap_or(false);
    let show_platform_row = existing
        .map(|g| matches!(g.source, GameSource::Custom | GameSource::Native))
        .unwrap_or(true);
    let platform_row = adw::ComboRow::builder()
        .title("Platform")
        .subtitle("Choose whether this executable runs via Proton/Wine or natively")
        .model(&platform_model)
        .selected(if is_native_initial { 1 } else { 0 })
        .visible(show_platform_row)
        .build();
    group.add(&platform_row);

    let exe_browse = gtk::Button::builder()
        .label("Browse…")
        .css_classes(["flat"])
        .valign(gtk::Align::Center)
        .build();
    form.exe_row.add_suffix(&exe_browse);
    group.add(&form.exe_row);

    let workdir_browse = gtk::Button::builder()
        .label("Browse…")
        .css_classes(["flat"])
        .valign(gtk::Align::Center)
        .build();
    form.workdir_row.add_suffix(&workdir_browse);

    let args_row = adw::EntryRow::builder()
        .title("Launch Arguments")
        .text(existing.map(|g| g.args.join(" ")).unwrap_or_default())
        .build();

    let protons = GameRunner::list_installed_protons();
    let mut proton_names = vec!["Automatic (umu-managed if none installed)".to_string()];
    proton_names.extend(protons.iter().map(|p| p.version.clone()));
    let proton_model = gtk::StringList::new(
        &proton_names.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
    );
    let proton_row = adw::ComboRow::builder()
        .title("Proton Version")
        .model(&proton_model)
        .build();
    if let Some(version) = existing.and_then(|g| g.proton_version.as_deref()) {
        if let Some(idx) = proton_names.iter().position(|n| n == version) {
            proton_row.set_selected(idx as u32);
        }
    }
    if protons.is_empty() {
        proton_row.set_subtitle("No local builds — Automatic lets umu-launcher manage UMU-Proton");
    }
    let show_proton = existing
        .map(|g| matches!(g.source, GameSource::Custom | GameSource::Heroic | GameSource::Lutris))
        .unwrap_or(true);
    proton_row.set_visible(show_proton);
    {
        let proton_row_toggle = proton_row.clone();
        platform_row.connect_selected_notify(move |row| {
            proton_row_toggle.set_visible(row.selected() == 0);
        });
    }
    group.add(&proton_row);

    let gamemode_row = adw::SwitchRow::builder()
        .title("GameMode")
        .subtitle("Request performance mode while the game runs (needs gamemoderun)")
        .active(existing.map(|g| g.use_gamemode).unwrap_or(false))
        .build();
    group.add(&gamemode_row);

    let (group_labels, group_ids): (Vec<String>, Vec<Option<String>>) = {
        let lib = library.borrow();
        let mut labels = vec!["None".to_string()];
        let mut ids = vec![None];
        for g in lib.groups() {
            labels.push(g.name.clone());
            ids.push(Some(g.id.clone()));
        }
        (labels, ids)
    };
    let group_model = gtk::StringList::new(
        &group_labels.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
    );
    let group_row = adw::ComboRow::builder()
        .title("Group")
        .model(&group_model)
        .build();
    if let Some(current_gid) = existing.and_then(|g| g.group_id.as_deref()) {
        if let Some(idx) = group_ids
            .iter()
            .position(|id| id.as_deref() == Some(current_gid))
        {
            group_row.set_selected(idx as u32);
        }
    }
    group.add(&group_row);

    let tri_model = || gtk::StringList::new(&["Follow Global", "Enabled", "Disabled"]);
    let mangohud_row = adw::ComboRow::builder()
        .title("MangoHud Overlay")
        .model(&tri_model())
        .selected(existing.map(|g| g.mangohud.to_index()).unwrap_or(0))
        .build();
    let fsr_row = adw::ComboRow::builder()
        .title("Proton FSR Upscaling")
        .model(&tri_model())
        .selected(existing.map(|g| g.fsr.to_index()).unwrap_or(0))
        .build();
    let wayland_row = adw::ComboRow::builder()
        .title("Proton Wayland")
        .model(&tri_model())
        .selected(existing.map(|g| g.wayland.to_index()).unwrap_or(0))
        .build();
    let gamescope_row = adw::SwitchRow::builder()
        .title("Run inside Gamescope")
        .subtitle("Micro-compositor for upscaling and frame limiting")
        .active(existing.map(|g| g.use_gamescope).unwrap_or(false))
        .build();
    let gamescope_res_row = adw::EntryRow::builder()
        .title("Gamescope Resolution (e.g. 1920x1080)")
        .text(existing.and_then(|g| g.gamescope_res.as_deref()).unwrap_or(""))
        .build();
    let gamescope_fps_row = adw::EntryRow::builder()
        .title("Gamescope FPS Limit (e.g. 60)")
        .text(
            existing
                .and_then(|g| g.gamescope_fps)
                .map(|f| f.to_string())
                .unwrap_or_default(),
        )
        .build();
    let env_row = adw::EntryRow::builder()
        .title("Environment Variables (KEY=VAL)")
        .text(existing.map(|g| g.env_vars.join(" ")).unwrap_or_default())
        .build();

    let dgpu_row = adw::SwitchRow::builder()
        .title("Prefer Dedicated GPU")
        .subtitle("Force discrete GPU (DRI_PRIME=1 / NVIDIA offload)")
        .active(existing.map(|g| g.use_dgpu).unwrap_or(false))
        .build();
    let nvapi_row = adw::SwitchRow::builder()
        .title("Enable DLSS / NVAPI")
        .subtitle("Expose NVIDIA NVAPI & DLSS to Proton/DXVK")
        .active(existing.map(|g| g.enable_nvapi).unwrap_or(false))
        .build();
    let hdr_row = adw::SwitchRow::builder()
        .title("Enable HDR")
        .subtitle("Sets DXVK_HDR=1 and ENABLE_HDR_WSI=1")
        .active(existing.map(|g| g.enable_hdr).unwrap_or(false))
        .build();
    let esync_row = adw::ComboRow::builder()
        .title("Esync / Fsync")
        .model(&tri_model())
        .selected(existing.map(|g| g.esync_fsync.to_index()).unwrap_or(0))
        .build();

    let perf_row = adw::ExpanderRow::builder()
        .title("Performance & Compatibility Overrides")
        .subtitle("GPU, HDR, NVAPI, MangoHud, FSR, Wayland, Gamescope, and env vars")
        .expanded(false)
        .build();
    perf_row.add_row(&dgpu_row);
    perf_row.add_row(&nvapi_row);
    perf_row.add_row(&hdr_row);
    perf_row.add_row(&esync_row);
    perf_row.add_row(&mangohud_row);
    perf_row.add_row(&fsr_row);
    perf_row.add_row(&wayland_row);
    perf_row.add_row(&gamescope_row);
    perf_row.add_row(&gamescope_res_row);
    perf_row.add_row(&gamescope_fps_row);
    perf_row.add_row(&env_row);
    group.add(&perf_row);

    let advanced_row = adw::ExpanderRow::builder()
        .title("Advanced")
        .subtitle("Working directory and launch arguments")
        .expanded(false)
        .build();
    advanced_row.add_row(&form.workdir_row);
    advanced_row.add_row(&args_row);
    group.add(&advanced_row);

    // --- Executable picker ------------------------------------------------------
    {
        let form = form.clone();
        let parent = parent.clone();
        exe_browse.connect_clicked(move |_| {
            let chooser = gtk::FileDialog::builder()
                .title("Select game executable")
                .build();
            let form = form.clone();
            chooser.open(Some(&parent), None::<&gio::Cancellable>, move |result| {
                if let Ok(file) = result {
                    if let Some(file) = file.path() {
                        let path_str = file.to_string_lossy().to_string();
                        if form.name_row.text().trim().is_empty() {
                            if let Some(stem) = file.file_stem().and_then(|s| s.to_str()) {
                                form.name_row.set_text(stem);
                            }
                        }
                        if form.workdir.borrow().is_none() {
                            if let Some(parent_dir) = file.parent() {
                                let dir_str = parent_dir.to_string_lossy().to_string();
                                form.workdir_row.set_subtitle(&dir_str);
                                *form.workdir.borrow_mut() = Some(dir_str);
                            }
                        }
                        form.exe_row.set_subtitle(&path_str);
                        *form.exe_path.borrow_mut() = path_str;
                    }
                }
            });
        });
    }

    // --- Working directory picker -------------------------------------------------
    {
        let form = form.clone();
        let parent = parent.clone();
        workdir_browse.connect_clicked(move |_| {
            let chooser = gtk::FileDialog::builder()
                .title("Select working directory")
                .build();
            let form = form.clone();
            chooser.select_folder(Some(&parent), None::<&gio::Cancellable>, move |result| {
                if let Ok(file) = result {
                    if let Some(dir) = file.path() {
                        let dir_str = dir.to_string_lossy().to_string();
                        form.workdir_row.set_subtitle(&dir_str);
                        *form.workdir.borrow_mut() = Some(dir_str);
                    }
                }
            });
        });
    }

    DetailsWidgets {
        group,
        args_row,
        proton_row,
        proton_names,
        platform_row,
        group_row,
        group_ids,
        gamemode_row,
        dgpu_row,
        nvapi_row,
        hdr_row,
        esync_row,
        mangohud_row,
        fsr_row,
        wayland_row,
        gamescope_row,
        gamescope_res_row,
        gamescope_fps_row,
        env_row,
    }
}
