use adw::prelude::*;

use super::{detail, ensure_meta, toast, State};
use crate::modules::game_library::GameEntry;
use crate::modules::game_runner::GameRunner;

pub(super) fn rebuild_grid(state: &State) {
    while let Some(child) = state.flowbox.first_child() {
        state.flowbox.remove(&child);
    }

    let filter = state.search_entry.text().to_lowercase();
    let group_filter = state.selected_group.borrow().clone();
    let games: Vec<GameEntry> = {
        let lib = state.library.borrow();
        lib.games()
            .iter()
            .filter(|g| {
                let matches_text = filter.is_empty() || g.name.to_lowercase().contains(&filter);
                let matches_group = match &group_filter {
                    Some(gid) => g.group_id.as_deref() == Some(gid.as_str()),
                    None => true,
                };
                matches_text && matches_group
            })
            .cloned()
            .collect()
    };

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

fn build_game_card(state: &State, game: &GameEntry) -> gtk::Box {
    let card = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(0)
        .css_classes(["card", "activatable", "game-card-box"])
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

    match game
        .steam_appid
        .and_then(|id| state.covers.borrow().get(&id).cloned())
    {
        Some(path) => {
            let pic = gtk::Picture::for_filename(path);
            pic.set_content_fit(gtk::ContentFit::Cover);
            pic.set_can_shrink(true);
            pic.set_hexpand(true);
            pic.set_vexpand(true);
            cover_frame.append(&pic);
        }
        None => {
            let icon = gtk::Image::from_icon_name("applications-games-symbolic");
            icon.set_pixel_size(44);
            icon.add_css_class("dim-label");
            icon.set_valign(gtk::Align::Center);
            icon.set_halign(gtk::Align::Center);
            icon.set_vexpand(true);
            cover_frame.append(&icon);
        }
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

    let name = gtk::Label::builder()
        .label(&game.name)
        .css_classes(["heading"])
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .halign(gtk::Align::Start)
        .hexpand(true)
        .build();
    footer.append(&name);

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
                        super::update_header_for_group(&state_saved);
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
    card
}
