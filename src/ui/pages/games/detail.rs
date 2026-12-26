use adw::prelude::*;

use super::{
    ensure_meta, format_last_played, format_playtime, now_secs, tier_badge, toast, State,
};
use crate::modules::game_library::{GameEntry, GameSource};
use crate::modules::game_runner::GameRunner;
use crate::modules::pacman::PacmanManager;
use crate::modules::protondb::CheckVerdict;

fn preflight_icon(verdict: CheckVerdict) -> (&'static str, &'static str) {
    match verdict {
        CheckVerdict::Pass => ("emblem-ok-symbolic", "success"),
        CheckVerdict::Fail => ("dialog-error-symbolic", "error"),
        CheckVerdict::Unknown => ("dialog-information-symbolic", "dim-label"),
    }
}

/// (Re)build the detail page for a game and push it onto the navigation view
/// if it is not the page already being shown.
pub(super) fn populate_detail(state: &State, id: &str) {
    let game = match state.library.borrow().get(id).cloned() {
        Some(g) => g,
        None => return,
    };
    *state.current_detail.borrow_mut() = Some(game.id.clone());

    let page = build_detail_page(state, &game);

    state.detail_title.set_title(&game.name);
    state.detail_title.set_subtitle(&match game.steam_appid {
        Some(appid) => format!("Steam AppID {}", appid),
        None => "Local game".to_string(),
    });
    state.detail_toolbar.set_content(Some(&page));

    let already_showing = state
        .nav_view
        .visible_page_tag()
        .map(|t| t == "detail")
        .unwrap_or(false);
    if !already_showing {
        state.nav_view.push(&state.detail_page);
    }
}

fn build_detail_page(state: &State, game: &GameEntry) -> gtk::ScrolledWindow {
    let clamp = adw::Clamp::builder()
        .maximum_size(720)
        .tightening_threshold(600)
        .build();

    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(18)
        .margin_top(18)
        .margin_bottom(24)
        .margin_start(12)
        .margin_end(12)
        .build();

    content.append(&build_header_card(state, game));
    content.append(&build_launch_group(state, game));
    if matches!(
        game.source,
        GameSource::Custom | GameSource::Heroic | GameSource::Lutris
    ) {
        content.append(&build_checks_group(state, game));
    }
    content.append(&build_manage_group(state, game));

    clamp.set_child(Some(&content));
    gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .vexpand(true)
        .child(&clamp)
        .build()
}

fn build_header_card(state: &State, game: &GameEntry) -> gtk::Box {
    let card = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(0)
        .css_classes(["card"])
        .overflow(gtk::Overflow::Hidden)
        .build();

    let cover_path = game
        .custom_cover
        .as_deref()
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| {
            game.steam_appid
                .and_then(|appid| state.covers.borrow().get(&appid).cloned())
        })
        .or_else(|| state.fallback_covers.borrow().get(&game.id).cloned());

    if let Some(path) = cover_path {
        let pic = gtk::Picture::for_filename(path);
        pic.set_content_fit(gtk::ContentFit::Cover);
        pic.set_can_shrink(true);
        pic.set_size_request(-1, 220);
        pic.set_hexpand(true);
        card.append(&pic);
    }

    let meta = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .margin_start(16)
        .margin_end(16)
        .margin_top(16)
        .margin_bottom(16)
        .build();

    let title_row = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .build();

    let title = gtk::Label::builder()
        .label(&game.name)
        .css_classes(["title-2"])
        .halign(gtk::Align::Start)
        .hexpand(true)
        .wrap(true)
        .build();
    title_row.append(&title);

    let fav_btn = gtk::Button::builder()
        .icon_name(if game.favorite {
            "starred-symbolic"
        } else {
            "non-starred-symbolic"
        })
        .css_classes(if game.favorite {
            vec!["flat", "circular", "warning"]
        } else {
            vec!["flat", "circular"]
        })
        .tooltip_text(if game.favorite {
            "Remove from Favorites"
        } else {
            "Add to Favorites"
        })
        .valign(gtk::Align::Center)
        .build();
    {
        let state = state.clone();
        let gid = game.id.clone();
        fav_btn.connect_clicked(move |_| {
            let existing = state.library.borrow().get(&gid).cloned();
            if let Some(mut entry) = existing {
                entry.favorite = !entry.favorite;
                state.library.borrow_mut().update(entry);
                super::grid::rebuild_grid(&state);
                populate_detail(&state, &gid);
            }
        });
    }
    title_row.append(&fav_btn);
    meta.append(&title_row);

    let badge_row = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .build();

    let tier = game
        .steam_appid
        .and_then(|appid| state.tiers.borrow().get(&appid).cloned());
    let (badge_text, badge_class, tier_desc) = match &tier {
        Some(t) => {
            let (text, class) = tier_badge(t);
            let desc = match t.as_str() {
                "platinum" => "Runs flawlessly out of the box.",
                "gold" => "Runs perfectly after minor tweaks.",
                "silver" => "Runs with minor issues.",
                "bronze" => "Runs but crashes or glitches frequently.",
                "borked" => "Does not run or is unplayable.",
                _ => "No community reports yet.",
            };
            (text, class, desc.to_string())
        }
        None => (
            "NO DATA",
            "card",
            if game.steam_appid.is_some() {
                "Fetching ProtonDB rating…".to_string()
            } else {
                "No Steam match — edit the game to match it for a rating.".to_string()
            },
        ),
    };
    let badge = gtk::Label::builder()
        .label(format!("ProtonDB: {}", badge_text))
        .css_classes([badge_class, "pill", "heading"])
        .halign(gtk::Align::Start)
        .build();
    badge_row.append(&badge);

    if let Some(appid) = game.steam_appid {
        let pdb_btn = gtk::Button::builder()
            .label("ProtonDB")
            .css_classes(["flat", "pill"])
            .tooltip_text("Open ProtonDB reports in browser")
            .build();
        pdb_btn.connect_clicked(move |_| {
            let url = format!("https://www.protondb.com/app/{}", appid);
            let _ = std::process::Command::new("xdg-open").arg(url).spawn();
        });
        badge_row.append(&pdb_btn);

        let pcgw_btn = gtk::Button::builder()
            .label("PCGamingWiki")
            .css_classes(["flat", "pill"])
            .tooltip_text("Open PCGamingWiki page in browser")
            .build();
        pcgw_btn.connect_clicked(move |_| {
            let url = format!("https://www.pcgamingwiki.com/api/appid.php?appid={}", appid);
            let _ = std::process::Command::new("xdg-open").arg(url).spawn();
        });
        badge_row.append(&pcgw_btn);
    }

    meta.append(&badge_row);

    let tier_desc_label = gtk::Label::builder()
        .label(&tier_desc)
        .css_classes(["dim-label"])
        .halign(gtk::Align::Start)
        .wrap(true)
        .build();
    meta.append(&tier_desc_label);

    let proton_version = game
        .proton_version
        .clone()
        .unwrap_or_else(|| "Automatic".to_string());
    let info_label = gtk::Label::builder()
        .label(format!(
            "Proton: {} • Last played: {} • Playtime: {}",
            proton_version,
            game.last_played
                .map(format_last_played)
                .unwrap_or_else(|| "Never".to_string()),
            format_playtime(game.playtime_secs),
        ))
        .css_classes(["dim-label", "caption"])
        .halign(gtk::Align::Start)
        .wrap(true)
        .build();
    meta.append(&info_label);
    card.append(&meta);
    card
}

fn build_launch_group(state: &State, game: &GameEntry) -> adw::PreferencesGroup {
    let launch_group = adw::PreferencesGroup::builder()
        .title("Launch")
        .description(match game.source {
            GameSource::Steam => "Launches directly through Steam",
            GameSource::Native => "Runs natively on Linux",
            GameSource::Custom | GameSource::Heroic | GameSource::Lutris => {
                "Runs through Proton / Wine"
            }
        })
        .build();

    let action_row = adw::ActionRow::new();
    if GameRunner::is_running(&game.id) {
        action_row.set_title("Game is running");
        action_row.set_subtitle("Use Force Stop if the process becomes unresponsive");

        let running_pill = gtk::Label::builder()
            .label("● Running")
            .css_classes(["success", "pill", "heading"])
            .valign(gtk::Align::Center)
            .build();
        action_row.add_suffix(&running_pill);

        let stop_btn = gtk::Button::builder()
            .label("Force Stop")
            .css_classes(["destructive-action", "pill"])
            .valign(gtk::Align::Center)
            .build();
        {
            let state = state.clone();
            let game_id = game.id.clone();
            let game_name = game.name.clone();
            stop_btn.connect_clicked(move |_| {
                if GameRunner::force_stop(&game_id) {
                    toast(&state, &format!("Stopping {}…", game_name));
                } else {
                    toast(&state, "Could not stop the game process");
                }
            });
        }
        action_row.add_suffix(&stop_btn);
    } else {
        let sub_text = match game.source {
            GameSource::Steam => "Steam (one-click launch)".to_string(),
            GameSource::Native => {
                if game.args.is_empty() {
                    "Native Linux".to_string()
                } else {
                    format!("Native Linux • {}", game.args.join(" "))
                }
            }
            GameSource::Custom | GameSource::Heroic | GameSource::Lutris => {
                let proton_label = game
                    .proton_version
                    .clone()
                    .unwrap_or_else(|| "Automatic".to_string());
                format!("Runner: {}", proton_label)
            }
        };
        action_row.set_title("Ready to play");
        action_row.set_subtitle(&sub_text);

        let launch_btn = gtk::Button::builder()
            .css_classes(["suggested-action", "pill"])
            .valign(gtk::Align::Center)
            .build();
        launch_btn.set_child(Some(
            &adw::ButtonContent::builder()
                .icon_name("media-playback-start-symbolic")
                .label("Play")
                .build(),
        ));
        {
            let state = state.clone();
            let game = game.clone();
            launch_btn.connect_clicked(move |btn| {
                btn.set_sensitive(false);
                launch_game(state.clone(), game.clone());
            });
        }
        action_row.add_suffix(&launch_btn);
    }
    launch_group.add(&action_row);
    launch_group
}

fn build_checks_group(state: &State, game: &GameEntry) -> adw::PreferencesGroup {
    let checks_group = adw::PreferencesGroup::builder()
        .title("Pre-Launch Checks")
        .description("Verified before every launch")
        .build();

    let checks_list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();

    match state.preflight.borrow().get(&game.id).cloned() {
        Some(rows) => {
            for check in rows {
                let (icon_name, icon_class) = preflight_icon(check.verdict);
                let row = adw::ActionRow::builder()
                    .title(check.item)
                    .subtitle(&check.detail)
                    .title_lines(0)
                    .subtitle_lines(0)
                    .build();
                let icon = gtk::Image::from_icon_name(icon_name);
                icon.set_css_classes(&[icon_class]);
                row.add_prefix(&icon);
                checks_list.append(&row);
            }
        }
        None => {
            let placeholder = adw::ActionRow::builder()
                .title("Checking environment…")
                .build();
            let spinner = gtk::Spinner::new();
            spinner.start();
            placeholder.add_prefix(&spinner);
            checks_list.append(&placeholder);
            kick_preflight(state, game.clone());
        }
    }

    let recheck_row = adw::ActionRow::builder()
        .title("Re-check")
        .subtitle("Run the environment checks again")
        .build();
    let recheck_btn = gtk::Button::builder()
        .label("Check")
        .css_classes(["flat"])
        .valign(gtk::Align::Center)
        .build();
    {
        let state = state.clone();
        let game = game.clone();
        recheck_btn.connect_clicked(move |_| {
            state.preflight.borrow_mut().remove(&game.id);
            populate_detail(&state, &game.id);
        });
    }
    recheck_row.add_suffix(&recheck_btn);
    checks_list.append(&recheck_row);

    checks_group.add(&checks_list);
    checks_group
}

fn build_manage_group(state: &State, game: &GameEntry) -> adw::PreferencesGroup {
    let manage_group = adw::PreferencesGroup::builder().title("Manage").build();

    let manage_list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();

    let uses_wine = matches!(
        game.source,
        GameSource::Custom | GameSource::Heroic | GameSource::Lutris
    );

    // Run Winetricks, Run EXE, Quick Runtimes, Winecfg, Shader Cache, Backup Saves (Wine/Proton games only)
    if uses_wine {
        let run_exe_row = adw::ActionRow::builder()
            .title("Run EXE in Prefix")
            .subtitle("Run an installer, mod manager, or patcher inside this game's prefix")
            .activatable(true)
            .build();
        run_exe_row.add_prefix(&gtk::Image::from_icon_name(
            "application-x-executable-symbolic",
        ));
        {
            let game = game.clone();
            run_exe_row.connect_activated(move |row| {
                let Some(window) = row.root().and_downcast_ref::<gtk::Window>().cloned() else {
                    return;
                };
                let chooser = gtk::FileDialog::builder()
                    .title("Select Executable to Run in Prefix")
                    .build();
                let filter = gtk::FileFilter::new();
                filter.set_name(Some("Windows Executables (*.exe, *.msi, *.bat)"));
                filter.add_pattern("*.exe");
                filter.add_pattern("*.EXE");
                filter.add_pattern("*.msi");
                filter.add_pattern("*.bat");
                let filters = gio::ListStore::new::<gtk::FileFilter>();
                filters.append(&filter);
                chooser.set_filters(Some(&filters));

                let game_inner = game.clone();
                let window_open = window.clone();
                chooser.open(Some(&window), gio::Cancellable::NONE, move |res| {
                    if let Ok(file) = res {
                        if let Some(path) = file.path() {
                            let cmd = GameRunner::run_exe_in_prefix_command(
                                &game_inner,
                                &path.to_string_lossy(),
                            );
                            let label = path
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| "EXE".to_string());
                            crate::ui::dialogs::terminal::show(
                                &window_open,
                                &format!("Run {} — {}", label, game_inner.name),
                                &cmd,
                                None,
                            );
                        }
                    }
                });
            });
        }
        manage_list.append(&run_exe_row);

        let winetricks_row = adw::ActionRow::builder()
            .title("Run Winetricks")
            .subtitle("Install Windows components (vcrun, dotnet, d3d…) into this game's prefix")
            .activatable(true)
            .build();
        winetricks_row.add_prefix(&gtk::Image::from_icon_name("package-x-generic-symbolic"));
        {
            let state = state.clone();
            let game = game.clone();
            winetricks_row.connect_activated(move |row| {
                if let Some(window) = row.root().and_downcast_ref::<gtk::Window>() {
                    run_winetricks(&state, window, &game);
                }
            });
        }
        manage_list.append(&winetricks_row);

        let runtimes_row = adw::ExpanderRow::builder()
            .title("Quick Runtimes / DLLs")
            .subtitle("One-click winetricks presets for common dependencies")
            .expanded(false)
            .build();
        runtimes_row.add_prefix(&gtk::Image::from_icon_name(
            "system-software-install-symbolic",
        ));
        for (label, subtitle, verbs) in [
            ("Visual C++ 2022", "vcrun2022 runtime libraries", "vcrun2022"),
            (
                "DirectX Shader Compiler",
                "d3dcompiler_47 DLL",
                "d3dcompiler_47",
            ),
            (".NET Framework 4.8", "dotnet48 runtime", "dotnet48"),
            ("Windows Core Fonts", "corefonts typography pack", "corefonts"),
        ] {
            let sub = adw::ActionRow::builder()
                .title(label)
                .subtitle(subtitle)
                .build();
            let btn = gtk::Button::builder()
                .label("Install")
                .css_classes(["flat"])
                .valign(gtk::Align::Center)
                .build();
            let game_rt = game.clone();
            btn.connect_clicked(move |b| {
                let Some(window) = b.root().and_downcast_ref::<gtk::Window>().cloned() else {
                    return;
                };
                if !GameRunner::winetricks_available() {
                    let window_for_cb = window.clone();
                    let confirm = adw::AlertDialog::builder()
                        .heading("winetricks is not installed")
                        .body("Install winetricks from the official repositories first?")
                        .build();
                    confirm.add_response("cancel", "Cancel");
                    confirm.add_response("install", "Install winetricks");
                    confirm.set_response_appearance("install", adw::ResponseAppearance::Suggested);
                    confirm.set_default_response(Some("cancel"));
                    confirm.connect_response(None, move |_, resp| {
                        if resp == "install" {
                            let cmd = PacmanManager::install_command(&["winetricks".to_string()]);
                            crate::ui::dialogs::terminal::show(
                                &window_for_cb,
                                "Install winetricks",
                                &cmd,
                                None,
                            );
                        }
                    });
                    confirm.present(Some(&window));
                    return;
                }
                let cmd = GameRunner::winetricks_preset_command(&game_rt, verbs);
                crate::ui::dialogs::terminal::show(
                    &window,
                    &format!("Install {} — {}", verbs, game_rt.name),
                    &cmd,
                    None,
                );
            });
            sub.add_suffix(&btn);
            runtimes_row.add_row(&sub);
        }
        manage_list.append(&runtimes_row);

        let winecfg_row = adw::ActionRow::builder()
            .title("Run winecfg")
            .subtitle("Configure Windows version, DLL overrides, and audio in this prefix")
            .activatable(true)
            .build();
        winecfg_row.add_prefix(&gtk::Image::from_icon_name("preferences-system-symbolic"));
        {
            let state = state.clone();
            let game = game.clone();
            winecfg_row.connect_activated(move |row| {
                if !GameRunner::umu_available() {
                    toast(&state, "umu-run is required for winecfg");
                    return;
                }
                if let Some(window) = row.root().and_downcast_ref::<gtk::Window>() {
                    let cmd = GameRunner::winecfg_command(&game);
                    crate::ui::dialogs::terminal::show(
                        window,
                        &format!("winecfg — {}", game.name),
                        &cmd,
                        None,
                    );
                }
            });
        }
        manage_list.append(&winecfg_row);

        let cache_row = adw::ActionRow::builder()
            .title("Clear Shader Cache")
            .subtitle("Remove DXVK, VKD3D, and Steam shader cache files for this game")
            .activatable(true)
            .build();
        cache_row.add_prefix(&gtk::Image::from_icon_name("edit-clear-all-symbolic"));
        {
            let state = state.clone();
            let game = game.clone();
            cache_row.connect_activated(move |_| {
                match GameRunner::clear_shader_cache(&game) {
                    Ok(0) => toast(&state, "No shader cache files found"),
                    Ok(n) => toast(&state, &format!("Cleared {} shader cache item(s)", n)),
                    Err(e) => toast(&state, &e),
                }
            });
        }
        manage_list.append(&cache_row);

        let backup_row = adw::ActionRow::builder()
            .title("Backup Saves")
            .subtitle("Archive Windows save folders from this prefix as .tar.gz")
            .activatable(true)
            .build();
        backup_row.add_prefix(&gtk::Image::from_icon_name("document-save-symbolic"));
        {
            let state = state.clone();
            let game = game.clone();
            backup_row.connect_activated(move |row| {
                let Some(window) = row.root().and_downcast_ref::<gtk::Window>().cloned() else {
                    return;
                };
                let chooser = gtk::FileDialog::builder()
                    .title("Choose Folder for Save Backup")
                    .build();
                let st = state.clone();
                let gm = game.clone();
                chooser.select_folder(Some(&window), gio::Cancellable::NONE, move |res| {
                    let Ok(folder) = res else { return };
                    let Some(dest_dir) = folder.path() else {
                        return;
                    };
                    toast(&st, "Backing up saves…");
                    let (tx, rx) = std::sync::mpsc::channel::<Result<std::path::PathBuf, String>>();
                    std::thread::spawn(move || {
                        let _ = tx.send(GameRunner::backup_saves(&gm, &dest_dir));
                    });
                    let st_done = st.clone();
                    glib::timeout_add_local(std::time::Duration::from_millis(80), move || {
                        let Ok(outcome) = rx.try_recv() else {
                            return glib::ControlFlow::Continue;
                        };
                        match outcome {
                            Ok(path) => toast(
                                &st_done,
                                &format!("Saves backed up to {}", path.display()),
                            ),
                            Err(e) => toast(&st_done, &e),
                        }
                        glib::ControlFlow::Break
                    });
                });
            });
        }
        manage_list.append(&backup_row);
    }

    // View log
    let log_row = adw::ActionRow::builder()
        .title("View Launch Log")
        .subtitle("Proton and game output from the last launch")
        .activatable(true)
        .build();
    log_row.add_prefix(&gtk::Image::from_icon_name("text-x-generic-symbolic"));
    {
        let game = game.clone();
        log_row.connect_activated(move |row| {
            if let Some(window) = row.root().and_downcast_ref::<gtk::Window>() {
                show_log_dialog(window, &game);
            }
        });
    }
    manage_list.append(&log_row);

    // Open game folder
    let game_folder_row = adw::ActionRow::builder()
        .title("Open Game Folder")
        .subtitle(game.workdir.clone().unwrap_or_else(|| {
            game.exe_dir()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default()
        }))
        .subtitle_lines(0)
        .activatable(true)
        .build();
    game_folder_row.add_prefix(&gtk::Image::from_icon_name("folder-open-symbolic"));
    {
        let game = game.clone();
        game_folder_row.connect_activated(move |_| {
            let dir = game
                .workdir
                .clone()
                .or_else(|| game.exe_dir().map(|p| p.to_string_lossy().to_string()));
            if let Some(dir) = dir {
                let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
            }
        });
    }
    manage_list.append(&game_folder_row);

    // Open prefix (Wine/Proton games only)
    if uses_wine {
        let prefix_title = if game.prefix_path.is_some() {
            "Open Linked Wine Prefix (not copied)"
        } else {
            "Open Wine Prefix"
        };
        let prefix_row = adw::ActionRow::builder()
            .title(prefix_title)
            .subtitle(game.prefix_dir().to_string_lossy().to_string())
            .subtitle_lines(0)
            .activatable(true)
            .build();
        prefix_row.add_prefix(&gtk::Image::from_icon_name("folder-templates-symbolic"));
        {
            let prefix = game.prefix_dir();
            prefix_row.connect_activated(move |_| {
                let _ = std::process::Command::new("xdg-open")
                    .arg(prefix.to_string_lossy().to_string())
                    .spawn();
            });
        }
        manage_list.append(&prefix_row);

        if game.prefix_path.is_some() {
            let dst = game.default_prefix_dir();
            let move_row = adw::ActionRow::builder()
                .title("Move Prefix to Gamehub")
                .subtitle(format!("Move into {}", dst.display()))
                .subtitle_lines(0)
                .activatable(true)
                .build();
            move_row.add_prefix(&gtk::Image::from_icon_name("folder-visiting-symbolic"));
            {
                let state = state.clone();
                let game = game.clone();
                move_row.connect_activated(move |row| {
                    if GameRunner::is_running(&game.id) {
                        toast(&state, "Stop the game before moving its prefix");
                        return;
                    }
                    let Some(window) = row.root().and_downcast_ref::<gtk::Window>().cloned()
                    else {
                        return;
                    };
                    let src = game.prefix_dir();
                    let dst = game.default_prefix_dir();
                    let dlg = adw::AlertDialog::builder()
                        .heading("Move Wine Prefix?")
                        .body(format!(
                            "Move the prefix from:\n{}\n\nto Gamehub's default folder:\n{}",
                            src.display(),
                            dst.display()
                        ))
                        .build();
                    dlg.add_response("cancel", "Cancel");
                    dlg.add_response("move", "Move Prefix");
                    dlg.set_response_appearance("move", adw::ResponseAppearance::Suggested);
                    dlg.set_default_response(Some("cancel"));
                    dlg.set_close_response("cancel");

                    let state_dlg = state.clone();
                    let game_id = game.id.clone();
                    let row_ref = row.clone();
                    dlg.choose(Some(&window), gio::Cancellable::NONE, move |resp| {
                        if resp != "move" {
                            return;
                        }
                        row_ref.set_sensitive(false);
                        toast(&state_dlg, "Moving Wine prefix…");
                        let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
                        let src_w = src.clone();
                        let dst_w = dst.clone();
                        std::thread::spawn(move || {
                            let _ = tx.send(crate::modules::game_library::move_prefix_dir(
                                &src_w, &dst_w,
                            ));
                        });
                        let state_done = state_dlg.clone();
                        let gid = game_id.clone();
                        let row_done = row_ref.clone();
                        glib::timeout_add_local(
                            std::time::Duration::from_millis(100),
                            move || {
                                let Ok(res) = rx.try_recv() else {
                                    return glib::ControlFlow::Continue;
                                };
                                row_done.set_sensitive(true);
                                match res {
                                    Ok(()) => {
                                        {
                                            let mut lib = state_done.library.borrow_mut();
                                            if let Some(mut entry) = lib.get(&gid).cloned() {
                                                entry.prefix_path = None;
                                                lib.update(entry);
                                            }
                                        }
                                        state_done.preflight.borrow_mut().remove(&gid);
                                        if state_done.current_detail.borrow().as_deref()
                                            == Some(gid.as_str())
                                        {
                                            populate_detail(&state_done, &gid);
                                        }
                                        toast(&state_done, "Prefix moved to Gamehub");
                                    }
                                    Err(e) => {
                                        toast(&state_done, &format!("Move failed: {}", e));
                                    }
                                }
                                glib::ControlFlow::Break
                            },
                        );
                    });
                });
            }
            manage_list.append(&move_row);
        }
    }

    // Edit
    let edit_row = adw::ActionRow::builder()
        .title("Edit Game")
        .subtitle("Executable, Proton version, arguments, Steam match")
        .activatable(true)
        .build();
    edit_row.add_prefix(&gtk::Image::from_icon_name("document-edit-symbolic"));
    {
        let state = state.clone();
        let game = game.clone();
        edit_row.connect_activated(move |row| {
            if let Some(window) = row.root().and_downcast_ref::<gtk::Window>() {
                let state_cb = state.clone();
                let game_cb = game.clone();
                let game_id = game.id.clone();
                open_edit_dialog(
                    &state,
                    window,
                    game_cb,
                    Box::new(move |entry| {
                        state_cb.preflight.borrow_mut().remove(&game_id);
                        super::grid::rebuild_grid(&state_cb);
                        populate_detail(&state_cb, &entry.id);
                        ensure_meta(&state_cb);
                    }),
                );
            }
        });
    }
    manage_list.append(&edit_row);

    // Create Desktop / App Menu Shortcut
    let shortcut_row = adw::ActionRow::builder()
        .title("Add to App Menu")
        .subtitle("Create a .desktop launcher entry for this game")
        .activatable(true)
        .build();
    shortcut_row.add_prefix(&gtk::Image::from_icon_name("list-add-symbolic"));
    {
        let state = state.clone();
        let game = game.clone();
        shortcut_row.connect_activated(move |_| {
            match GameRunner::create_desktop_shortcut(&game) {
                Ok(path) => toast(
                    &state,
                    &format!("Shortcut saved: {}", path.display()),
                ),
                Err(e) => toast(&state, &format!("Shortcut failed: {}", e)),
            }
        });
    }
    manage_list.append(&shortcut_row);

    // Hide / Unhide Game
    let hide_row = adw::ActionRow::builder()
        .title(if game.hidden { "Unhide Game" } else { "Hide Game" })
        .subtitle(if game.hidden {
            "Restore this game to the main library grid"
        } else {
            "Hide from the grid without removing it (toggle Show Hidden to view)"
        })
        .activatable(true)
        .build();
    hide_row.add_prefix(&gtk::Image::from_icon_name(if game.hidden {
        "view-reveal-symbolic"
    } else {
        "view-conceal-symbolic"
    }));
    {
        let state = state.clone();
        let gid = game.id.clone();
        hide_row.connect_activated(move |_| {
            let existing = state.library.borrow().get(&gid).cloned();
            if let Some(mut entry) = existing {
                entry.hidden = !entry.hidden;
                let now_hidden = entry.hidden;
                state.library.borrow_mut().update(entry);
                super::grid::rebuild_grid(&state);
                populate_detail(&state, &gid);
                toast(
                    &state,
                    if now_hidden {
                        "Game hidden from library"
                    } else {
                        "Game restored to library"
                    },
                );
            }
        });
    }
    manage_list.append(&hide_row);

    // Remove
    let remove_row = adw::ActionRow::builder()
        .title("Remove Game")
        .subtitle("Remove from the library, optionally deleting its prefix")
        .activatable(true)
        .build();
    remove_row.add_prefix(&gtk::Image::from_icon_name("user-trash-symbolic"));
    {
        let state = state.clone();
        let game = game.clone();
        remove_row.connect_activated(move |row| {
            if let Some(window) = row.root().and_downcast_ref::<gtk::Window>() {
                confirm_remove(&state, window, &game);
            }
        });
    }
    manage_list.append(&remove_row);

    manage_group.add(&manage_list);
    manage_group
}

/// Open the Edit Game dialog for an existing entry.
pub(super) fn open_edit_dialog(
    state: &State,
    window: &gtk::Window,
    game: GameEntry,
    on_saved: Box<dyn FnOnce(GameEntry) + 'static>, // No underscore needed, we are using it now!
) {
    let state_clone = state.clone();
    crate::ui::dialogs::game_form::show(
        window,
        state.library.clone(),
        Some(game),
        Box::new(move |entry| {
            // 1. Invalidate cache: Remove AppID from memory so it is forced to check disk again
            if let Some(appid) = entry.steam_appid {
                state_clone.covers.borrow_mut().remove(&appid);
            }

            // 2. Refresh sidebar group counts and call the original on_saved closure
            (state_clone.on_groups_changed)();
            on_saved(entry);
        }),
    );
}


/// Background preflight for the detail page; result is cached and the detail
/// view is refreshed if it is still the one on screen.
fn kick_preflight(state: &State, game: GameEntry) {
    let (tx, rx) = std::sync::mpsc::channel::<Vec<crate::modules::protondb::CheckRow>>();
    let game_id = game.id.clone();
    std::thread::spawn(move || {
        let _ = tx.send(GameRunner::run_preflight(&game));
    });
    let state = state.clone();
    glib::timeout_add_local(std::time::Duration::from_millis(120), move || {
        let Ok(rows) = rx.try_recv() else {
            return glib::ControlFlow::Continue;
        };
        state.preflight.borrow_mut().insert(game_id.clone(), rows);
        if state.current_detail.borrow().as_deref() == Some(game_id.as_str()) {
            populate_detail(&state, &game_id);
        }
        glib::ControlFlow::Break
    });
}

/// Preflight in the background, then launch or surface the failures.
pub(super) fn launch_game(state: State, game: GameEntry) {
    let (tx, rx) = std::sync::mpsc::channel::<Vec<crate::modules::protondb::CheckRow>>();
    let game_for_thread = game.clone();
    std::thread::spawn(move || {
        let _ = tx.send(GameRunner::run_preflight(&game_for_thread));
    });

    glib::timeout_add_local(std::time::Duration::from_millis(120), move || {
        let Ok(rows) = rx.try_recv() else {
            return glib::ControlFlow::Continue;
        };
        state
            .preflight
            .borrow_mut()
            .insert(game.id.clone(), rows.clone());

        if GameRunner::preflight_passed(&rows) {
            let state_cb = state.clone();
            let game_id = game.id.clone();
            let game_name = game.name.clone();
            let result = GameRunner::launch(
                &game,
                Box::new(move |secs, ok| {
                    let mut updated = state_cb.library.borrow().get(&game_id).cloned();
                    if let Some(ref mut entry) = updated {
                        entry.last_played = Some(now_secs());
                        entry.playtime_secs += secs;
                    }
                    if let Some(entry) = updated {
                        state_cb.library.borrow_mut().update(entry);
                    }
                    state_cb.preflight.borrow_mut().remove(&game_id);
                    let msg = if ok {
                        format!("{} exited", game_name)
                    } else {
                        format!("{} exited with an error — check the launch log", game_name)
                    };
                    toast(&state_cb, &msg);
                    super::grid::rebuild_grid(&state_cb);
                    if state_cb.current_detail.borrow().as_deref() == Some(game_id.as_str()) {
                        populate_detail(&state_cb, &game_id);
                    }
                }),
            );
            match result {
                Ok(()) => {
                    if game.source == GameSource::Steam {
                        let existing = state.library.borrow().get(&game.id).cloned();
                        if let Some(mut entry) = existing {
                            entry.last_played = Some(now_secs());
                            state.library.borrow_mut().update(entry);
                        }
                        toast(&state, &format!("Launching {} via Steam…", game.name));
                    } else if game.source == GameSource::Native {
                        toast(&state, &format!("Launching {}…", game.name));
                    } else {
                        toast(&state, &format!("Launching {} with Proton…", game.name));
                    }
                    super::grid::rebuild_grid(&state);
                    if state.current_detail.borrow().as_deref() == Some(game.id.as_str()) {
                        populate_detail(&state, &game.id);
                    }
                }
                Err(e) => {
                    toast(&state, &e);
                    super::grid::rebuild_grid(&state);
                    if state.current_detail.borrow().as_deref() == Some(game.id.as_str()) {
                        populate_detail(&state, &game.id);
                    }
                }
            }
        } else {
            toast(&state, "Pre-launch checks failed — fix the highlighted rows");
            super::grid::rebuild_grid(&state);
            if state.current_detail.borrow().as_deref() == Some(game.id.as_str()) {
                populate_detail(&state, &game.id);
            }
        }
        glib::ControlFlow::Break
    });
}

fn run_winetricks(state: &State, window: &gtk::Window, game: &GameEntry) {
    let window = window.clone();
    let game = game.clone();
    if !GameRunner::winetricks_available() {
        let window_for_cb = window.clone();
        let confirm = adw::AlertDialog::builder()
            .heading("winetricks is not installed")
            .body("winetricks installs Windows components into the game's prefix. Install it now from the official repositories?")
            .build();
        confirm.add_response("cancel", "Cancel");
        confirm.add_response("install", "Install winetricks");
        confirm.set_response_appearance("install", adw::ResponseAppearance::Suggested);
        confirm.set_default_response(Some("cancel"));
        confirm.connect_response(None, move |_, resp| {
            if resp == "install" {
                let cmd = PacmanManager::install_command(&["winetricks".to_string()]);
                crate::ui::dialogs::terminal::show(
                    &window_for_cb,
                    "Install winetricks",
                    &cmd,
                    None,
                );
            }
        });
        confirm.present(Some(&window));
        return;
    }

    match GameRunner::winetricks_command(&game) {
        Ok(cmd) => {
            crate::ui::dialogs::terminal::show(
                &window,
                &format!("Winetricks — {}", game.name),
                &cmd,
                None,
            );
        }
        Err(e) => toast(state, &e),
    }
}

fn show_log_dialog(parent: &gtk::Window, game: &GameEntry) {
    let game = game.clone();
    let dialog = adw::Dialog::builder()
        .title(format!("Launch Log — {}", game.name))
        .content_width(780)
        .content_height(520)
        .build();

    let toolbar = adw::ToolbarView::new();
    let header = adw::HeaderBar::builder()
        .title_widget(&adw::WindowTitle::new(&game.name, "Launch log"))
        .build();

    let refresh_btn = gtk::Button::with_label("Refresh");
    let copy_btn = gtk::Button::builder()
        .icon_name("edit-copy-symbolic")
        .tooltip_text("Copy log to clipboard")
        .build();
    let close_btn = gtk::Button::with_label("Close");
    let dlg_close = dialog.clone();
    close_btn.connect_clicked(move |_| dlg_close.force_close());
    header.pack_start(&refresh_btn);
    header.pack_start(&copy_btn);
    header.pack_end(&close_btn);
    toolbar.add_top_bar(&header);

    let text_view = gtk::TextView::builder()
        .vexpand(true)
        .hexpand(true)
        .editable(false)
        .monospace(true)
        .wrap_mode(gtk::WrapMode::None)
        .left_margin(12)
        .right_margin(12)
        .top_margin(12)
        .bottom_margin(12)
        .build();

    let load_log = {
        let buffer = text_view.buffer();
        move || {
            let path = GameRunner::log_path(&game.id);
            let content = std::fs::read_to_string(&path).unwrap_or_else(|_| {
                "No log yet — launch the game once and its output will appear here.".to_string()
            });
            buffer.set_text(&tail_text(&content, 256 * 1024));
        }
    };
    load_log();

    let scrolled = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Automatic)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .vexpand(true)
        .child(&text_view)
        .build();
    toolbar.set_content(Some(&scrolled));
    dialog.set_child(Some(&toolbar));

    let refresh = load_log.clone();
    refresh_btn.connect_clicked(move |_| refresh());

    let copy_buf = text_view.buffer();
    copy_btn.connect_clicked(move |btn| {
        let text = copy_buf.text(&copy_buf.start_iter(), &copy_buf.end_iter(), false);
        btn.display().clipboard().set_text(&text);
    });

    dialog.present(Some(parent));
}

/// Keep only the last `cap` bytes worth of lines, without splitting UTF-8.
fn tail_text(content: &str, cap: usize) -> String {
    if content.len() <= cap {
        return content.to_string();
    }
    let lines: Vec<&str> = content.lines().collect();
    let mut size = 0;
    let mut start = lines.len();
    while start > 0 {
        size += lines[start - 1].len() + 1;
        if size > cap {
            break;
        }
        start -= 1;
    }
    lines[start..].join("\n")
}

fn confirm_remove(state: &State, window: &gtk::Window, game: &GameEntry) {
    let state = state.clone();
    let game = game.clone();
    let confirm = adw::AlertDialog::builder()
        .heading(format!("Remove {}?", game.name))
        .body("The game files on disk are not touched. The Wine prefix can be deleted to reclaim space.")
        .build();
    confirm.add_response("cancel", "Cancel");
    confirm.add_response("remove", "Remove Entry");
    confirm.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
    confirm.add_response("remove-prefix", "Remove + Delete Prefix");
    confirm.set_response_appearance("remove-prefix", adw::ResponseAppearance::Destructive);
    confirm.set_default_response(Some("cancel"));
    confirm.connect_response(None, move |_, resp| {
        let delete_prefix = resp == "remove-prefix";
        if resp == "remove" || delete_prefix {
            state.library.borrow_mut().remove(&game.id);
            if delete_prefix {
                let _ = std::fs::remove_dir_all(game.prefix_dir());
            }
            state.preflight.borrow_mut().remove(&game.id);
            *state.current_detail.borrow_mut() = None;
            if state
                .nav_view
                .visible_page_tag()
                .map(|t| t == "detail")
                .unwrap_or(false)
            {
                state.nav_view.pop();
            }
            super::grid::rebuild_grid(&state);
            toast(&state, &format!("Removed {}", game.name));
        }
    });
    confirm.present(Some(window));
}
