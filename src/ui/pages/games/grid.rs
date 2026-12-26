use std::path::Path;

use adw::prelude::*;

use super::{detail, ensure_meta, toast, update_header_for_group, SortMode, SourceFilter, State};
use crate::modules::game_library::{GameEntry, GameSource};
use crate::modules::game_runner::GameRunner;

pub(super) fn rebuild_grid(state: &State) {
    while let Some(child) = state.flowbox.first_child() {
        state.flowbox.remove(&child);
    }

    let filter = state.search_entry.text().to_lowercase();
    let group_filter = state.selected_group.borrow().clone();
    let source_filter = *state.source_filter.borrow();
    let sort_mode = *state.sort_mode.borrow();
    let show_hidden = *state.show_hidden.borrow();

    let mut games: Vec<GameEntry> = {
        let lib = state.library.borrow();
        lib.games()
            .iter()
            .filter(|g| {
                let matches_hidden = show_hidden || !g.hidden;
                let matches_text = filter.is_empty() || g.name.to_lowercase().contains(&filter);
                let matches_group = match &group_filter {
                    Some(gid) => g.group_id.as_deref() == Some(gid.as_str()),
                    None => true,
                };
                let matches_source = match source_filter {
                    SourceFilter::All => true,
                    SourceFilter::Favorites => g.favorite,
                    SourceFilter::Steam => g.source == GameSource::Steam,
                    SourceFilter::Heroic => g.source == GameSource::Heroic,
                    SourceFilter::Lutris => g.source == GameSource::Lutris,
                    SourceFilter::Native => g.source == GameSource::Native,
                    SourceFilter::Custom => g.source == GameSource::Custom,
                };
                matches_hidden && matches_text && matches_group && matches_source
            })
            .cloned()
            .collect()
    };

    match sort_mode {
        SortMode::Name => games.sort_by_key(|a| a.name.to_lowercase()),
        SortMode::LastPlayed => games.sort_by(|a, b| {
            b.last_played
                .unwrap_or(0)
                .cmp(&a.last_played.unwrap_or(0))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        }),
        SortMode::Playtime => games.sort_by(|a, b| {
            b.playtime_secs
                .cmp(&a.playtime_secs)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        }),
    }

    let empty = games.is_empty();
    state.flowbox.set_visible(!empty);
    state.empty_box.set_visible(empty);

    for game in games {
        let child = gtk::FlowBoxChild::new();
        child.set_widget_name(&game.id);
        child.add_css_class("game-card-child");
        child.set_halign(gtk::Align::Fill);
        child.set_valign(gtk::Align::Fill);
        child.set_child(Some(&build_game_card(state, &game)));
        state.flowbox.append(&child);
    }
}

fn attach_context_menu(card: &gtk::Box, state: &State, game: &GameEntry) {
    let popover = gtk::Popover::builder().has_arrow(false).build();
    popover.set_parent(card);

    let box_ = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(2)
        .margin_top(6)
        .margin_bottom(6)
        .margin_start(6)
        .margin_end(6)
        .build();

    let is_running = GameRunner::is_running(&game.id);
    let play_item = gtk::Button::builder()
        .label(if is_running { "Stop" } else { "Play" })
        .css_classes(["flat"])
        .halign(gtk::Align::Fill)
        .build();
    {
        let pop = popover.clone();
        let st = state.clone();
        let gm = game.clone();
        play_item.connect_clicked(move |_| {
            pop.popdown();
            if GameRunner::is_running(&gm.id) {
                GameRunner::force_stop(&gm.id);
            } else {
                detail::launch_game(st.clone(), gm.clone());
            }
        });
    }
    box_.append(&play_item);

    let edit_item = gtk::Button::builder()
        .label("Edit Game")
        .css_classes(["flat"])
        .halign(gtk::Align::Fill)
        .build();
    {
        let pop = popover.clone();
        let st = state.clone();
        let gm = game.clone();
        edit_item.connect_clicked(move |btn| {
            pop.popdown();
            if let Some(window) = btn.root().and_downcast_ref::<gtk::Window>() {
                let st_saved = st.clone();
                detail::open_edit_dialog(
                    &st,
                    window,
                    gm.clone(),
                    Box::new(move |_| {
                        update_header_for_group(&st_saved);
                        rebuild_grid(&st_saved);
                        ensure_meta(&st_saved);
                        (st_saved.on_groups_changed)();
                    }),
                );
            }
        });
    }
    box_.append(&edit_item);

    let fav_item = gtk::Button::builder()
        .label(if game.favorite { "Remove Favorite" } else { "Add to Favorites" })
        .css_classes(["flat"])
        .halign(gtk::Align::Fill)
        .build();
    {
        let pop = popover.clone();
        let st = state.clone();
        let gid = game.id.clone();
        fav_item.connect_clicked(move |_| {
            pop.popdown();
            let existing = st.library.borrow().get(&gid).cloned();
            if let Some(mut entry) = existing {
                entry.favorite = !entry.favorite;
                st.library.borrow_mut().update(entry);
                rebuild_grid(&st);
            }
        });
    }
    box_.append(&fav_item);

    let hide_item = gtk::Button::builder()
        .label(if game.hidden { "Unhide Game" } else { "Hide Game" })
        .css_classes(["flat"])
        .halign(gtk::Align::Fill)
        .build();
    {
        let pop = popover.clone();
        let st = state.clone();
        let gid = game.id.clone();
        hide_item.connect_clicked(move |_| {
            pop.popdown();
            let existing = st.library.borrow().get(&gid).cloned();
            if let Some(mut entry) = existing {
                entry.hidden = !entry.hidden;
                let hidden = entry.hidden;
                st.library.borrow_mut().update(entry);
                rebuild_grid(&st);
                toast(
                    &st,
                    if hidden { "Game hidden" } else { "Game unhidden" },
                );
            }
        });
    }
    box_.append(&hide_item);

    if let Some(dir) = game
        .workdir
        .clone()
        .or_else(|| game.exe_dir().map(|p| p.to_string_lossy().to_string()))
    {
        let folder_item = gtk::Button::builder()
            .label("Open Folder")
            .css_classes(["flat"])
            .halign(gtk::Align::Fill)
            .build();
        let pop = popover.clone();
        folder_item.connect_clicked(move |_| {
            pop.popdown();
            let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
        });
        box_.append(&folder_item);
    }

    let groups = state.library.borrow().groups().to_vec();
    if !groups.is_empty() {
        box_.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        for grp in groups {
            let in_grp = game.group_id.as_deref() == Some(grp.id.as_str());
            let label = if in_grp {
                format!("✓ {}", grp.name)
            } else {
                format!("Move to {}", grp.name)
            };
            let grp_btn = gtk::Button::builder()
                .label(&label)
                .css_classes(["flat"])
                .halign(gtk::Align::Fill)
                .build();
            let pop = popover.clone();
            let st = state.clone();
            let gid = game.id.clone();
            let target_grp = if in_grp { None } else { Some(grp.id.clone()) };
            grp_btn.connect_clicked(move |_| {
                pop.popdown();
                let existing = st.library.borrow().get(&gid).cloned();
                if let Some(mut entry) = existing {
                    entry.group_id = target_grp.clone();
                    st.library.borrow_mut().update(entry);
                    update_header_for_group(&st);
                    rebuild_grid(&st);
                    (st.on_groups_changed)();
                }
            });
            box_.append(&grp_btn);
        }
    }

    popover.set_child(Some(&box_));

    let gesture = gtk::GestureClick::builder().button(3).build();
    let pop_show = popover.clone();
    gesture.connect_pressed(move |_, _, x, y| {
        pop_show.set_pointing_to(Some(&gtk::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        pop_show.popup();
    });
    card.add_controller(gesture);
}

fn build_game_card(state: &State, game: &GameEntry) -> gtk::Box {
    let card = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(0)
        .css_classes(["card", "game-card-box"])
        .overflow(gtk::Overflow::Hidden)
        .hexpand(true)
        .vexpand(true)
        .build();

    let cover_frame = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .hexpand(true)
        .vexpand(true)
        .height_request(165)
        .width_request(260)
        .overflow(gtk::Overflow::Hidden)
        .build();

    let cover_path = game
        .custom_cover
        .as_deref()
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| {
            game.steam_appid
                .and_then(|id| state.covers.borrow().get(&id).cloned())
        })
        .or_else(|| state.fallback_covers.borrow().get(&game.id).cloned());

    if let Some(path) = cover_path {
        let pic = gtk::Picture::for_filename(path);
        pic.set_content_fit(gtk::ContentFit::Cover);
        pic.set_can_shrink(true);
        pic.set_hexpand(true);
        pic.set_vexpand(true);
        cover_frame.append(&pic);
    } else if let Some(ref icon_ref) = game.icon_name {
        let icon = if Path::new(icon_ref).is_file() {
            gtk::Image::from_file(icon_ref)
        } else {
            gtk::Image::from_icon_name(icon_ref)
        };
        icon.set_pixel_size(64);
        icon.set_valign(gtk::Align::Center);
        icon.set_halign(gtk::Align::Center);
        icon.set_vexpand(true);
        cover_frame.append(&icon);
    } else {
        let icon = gtk::Image::from_icon_name("applications-games-symbolic");
        icon.set_pixel_size(44);
        icon.add_css_class("dim-label");
        icon.set_valign(gtk::Align::Center);
        icon.set_halign(gtk::Align::Center);
        icon.set_vexpand(true);
        cover_frame.append(&icon);
    }
    card.append(&cover_frame);

    let footer = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(10)
        .valign(gtk::Align::End)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();

    let title_row = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(6)
        .build();

    let name = gtk::Label::builder()
        .label(&game.name)
        .css_classes(["heading"])
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .halign(gtk::Align::Start)
        .hexpand(true)
        .build();
    title_row.append(&name);

    if game.favorite {
        let fav_icon = gtk::Image::from_icon_name("starred-symbolic");
        fav_icon.add_css_class("warning");
        fav_icon.set_tooltip_text(Some("Favorite"));
        title_row.append(&fav_icon);
    }
    if game.hidden {
        let hidden_icon = gtk::Image::from_icon_name("view-conceal-symbolic");
        hidden_icon.add_css_class("dim-label");
        hidden_icon.set_tooltip_text(Some("Hidden"));
        title_row.append(&hidden_icon);
    }
    footer.append(&title_row);

    let action_row = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .build();

    let edit_btn = gtk::Button::builder()
        .icon_name("emblem-system-symbolic")
        .css_classes(["flat", "circular"])
        .tooltip_text("Edit Game")
        .valign(gtk::Align::Center)
        .build();
    {
        let state_edit = state.clone();
        let game_edit = game.clone();
        edit_btn.connect_clicked(move |btn| {
            if let Some(window) = btn.root().and_downcast_ref::<gtk::Window>() {
                let state_saved = state_edit.clone();
                detail::open_edit_dialog(
                    &state_edit,
                    window,
                    game_edit.clone(),
                    Box::new(move |_entry| {
                        update_header_for_group(&state_saved);
                        rebuild_grid(&state_saved);
                        ensure_meta(&state_saved);
                        (state_saved.on_groups_changed)();
                    }),
                );
            }
        });
    }
    action_row.append(&edit_btn);

    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    action_row.append(&spacer);

    if GameRunner::is_running(&game.id) {
        let stop_btn = gtk::Button::builder()
            .css_classes(["destructive-action", "pill"])
            .valign(gtk::Align::Center)
            .build();
        stop_btn.set_child(Some(
            &adw::ButtonContent::builder()
                .icon_name("media-playback-stop-symbolic")
                .label("Stop")
                .build(),
        ));
        let state_stop = state.clone();
        let game_id = game.id.clone();
        let game_name = game.name.clone();
        stop_btn.connect_clicked(move |_| {
            if GameRunner::force_stop(&game_id) {
                toast(&state_stop, &format!("Stopping {}…", game_name));
            } else {
                toast(&state_stop, "Could not stop the game process");
            }
        });
        action_row.append(&stop_btn);
    } else {
        let play_btn = gtk::Button::builder()
            .css_classes(["suggested-action", "pill"])
            .valign(gtk::Align::Center)
            .build();
        play_btn.set_child(Some(
            &adw::ButtonContent::builder()
                .icon_name("media-playback-start-symbolic")
                .label("Play")
                .build(),
        ));
        let state_play = state.clone();
        let game_play = game.clone();
        play_btn.connect_clicked(move |btn| {
            btn.set_sensitive(false);
            detail::launch_game(state_play.clone(), game_play.clone());
        });
        action_row.append(&play_btn);
    }

    footer.append(&action_row);
    card.append(&footer);
    attach_context_menu(&card, state, game);
    card
}
