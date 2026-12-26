use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use super::FormState;
use crate::modules::protondb::{ProtonDbClient, SteamGameMatch};

/// "Steam Match (Optional)" section: match the game to its Steam AppID to
/// enable cover art and the ProtonDB rating.
pub(super) fn group(form: &Rc<FormState>) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title("Steam Match (Optional)")
        .description("Match the game to its Steam AppID for cover art and ProtonDB rating.")
        .build();

    let search_box = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .margin_top(12)
        .margin_bottom(4)
        .build();
    let search_entry = gtk::SearchEntry::builder()
        .placeholder_text("Search Steam for this game…")
        .hexpand(true)
        .build();
    let search_btn = gtk::Button::builder()
        .label("Search")
        .css_classes(["suggested-action"])
        .valign(gtk::Align::Center)
        .build();
    search_box.append(&search_entry);
    search_box.append(&search_btn);
    group.add(&search_box);

    let match_row = adw::ActionRow::builder().visible(false).build();
    let match_clear = gtk::Button::builder()
        .label("Clear")
        .css_classes(["flat"])
        .valign(gtk::Align::Center)
        .build();
    match_row.add_suffix(&match_clear);
    group.add(&match_row);

    let custom_art_row = adw::ActionRow::builder()
        .title("Custom Cover Art")
        .subtitle("Works for any game — select an image from disk")
        .visible(true)
        .build();
    let custom_art_browse = gtk::Button::builder()
        .label("Browse…")
        .css_classes(["flat"])
        .valign(gtk::Align::Center)
        .build();
    let has_custom = form
        .custom_cover
        .borrow()
        .as_deref()
        .map(|p| std::path::Path::new(p).is_file())
        .unwrap_or(false);
    let custom_art_remove = gtk::Button::builder()
        .icon_name("user-trash-symbolic")
        .tooltip_text("Remove custom cover art")
        .css_classes(["flat", "destructive-action"])
        .valign(gtk::Align::Center)
        .visible(has_custom)
        .build();
    if let Some(ref p) = *form.custom_cover.borrow() {
        if std::path::Path::new(p).is_file() {
            custom_art_row.set_subtitle(p);
        }
    }
    custom_art_row.add_suffix(&custom_art_browse);
    custom_art_row.add_suffix(&custom_art_remove);
    group.add(&custom_art_row);

    let search_results = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .visible(false)
        .build();
    group.add(&search_results);

    // Show the existing match when editing.
    set_match_display(&match_row, form.matched_appid.borrow().as_ref().copied(), None);

    {
        let form = form.clone();
        let custom_art_browse_clone = custom_art_browse.clone();
        let custom_art_row_clone = custom_art_row.clone();
        let remove_btn_clone = custom_art_remove.clone();

        custom_art_browse.connect_clicked(move |_| {
            let form_inner = form.clone();
            let row_inner = custom_art_row_clone.clone();
            let remove_btn_inner = remove_btn_clone.clone();

            let Some(root_window) = custom_art_browse_clone
                .root()
                .and_then(|r| r.downcast::<gtk::Window>().ok())
            else {
                return;
            };

            let chooser = gtk::FileDialog::builder()
                .title("Select Custom Cover Art Image")
                .accept_label("Use Image")
                .build();

            let filter = gtk::FileFilter::new();
            filter.set_name(Some("Images (*.png, *.jpg, *.webp)"));
            filter.add_mime_type("image/png");
            filter.add_mime_type("image/jpeg");
            filter.add_mime_type("image/webp");
            let filters = gio::ListStore::new::<gtk::FileFilter>();
            filters.append(&filter);
            chooser.set_filters(Some(&filters));

            let toast_target = form_inner.toast_overlay.clone();
            let browse_covers_dir = form.covers_dir.clone();

            chooser.open(Some(&root_window), gio::Cancellable::NONE, move |result| {
                if let Ok(file) = result {
                    if let Some(src_path) = file.path() {
                        let _ = std::fs::create_dir_all(&browse_covers_dir);
                        let ext = src_path
                            .extension()
                            .and_then(|e| e.to_str())
                            .filter(|e| !e.is_empty())
                            .unwrap_or("png");
                        let ts = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis())
                            .unwrap_or(0);
                        let target_path = browse_covers_dir.join(format!("custom_{}.{}", ts, ext));

                        if std::fs::copy(&src_path, &target_path).is_ok() {
                            if let Some(old) = form_inner.custom_cover.borrow_mut().take() {
                                let old_path = std::path::Path::new(&old);
                                if old_path.starts_with(&browse_covers_dir) && old_path.is_file() {
                                    let _ = std::fs::remove_file(old_path);
                                }
                            }
                            let target_str = target_path.to_string_lossy().to_string();
                            row_inner.set_subtitle(&target_str);
                            *form_inner.custom_cover.borrow_mut() = Some(target_str);
                            remove_btn_inner.set_visible(true);
                            toast_target.add_toast(adw::Toast::new(
                                "Custom cover art applied! Click Save to keep.",
                            ));
                        }
                    }
                }
            });
        });
    }
    // --- Connect Custom Art Remove Button Click Event ---
    {
        let form = form.clone();
        let custom_art_row_clone = custom_art_row.clone();
        let custom_art_remove_clone = custom_art_remove.clone();
        let remove_covers_dir = form.covers_dir.clone();
        custom_art_remove.connect_clicked(move |_| {
            if let Some(old) = form.custom_cover.borrow_mut().take() {
                let old_path = std::path::Path::new(&old);
                if old_path.starts_with(&remove_covers_dir) && old_path.is_file() {
                    let _ = std::fs::remove_file(old_path);
                }
            }
            if let Some(appid) = form.matched_appid.borrow().as_ref().copied() {
                let legacy_path = remove_covers_dir.join(format!("{}.png", appid));
                if legacy_path.is_file() {
                    let _ = std::fs::remove_file(legacy_path);
                }
            }
            custom_art_row_clone.set_subtitle("Works for any game — select an image from disk");
            custom_art_remove_clone.set_visible(false);
            form.toast_overlay
                .add_toast(adw::Toast::new("Custom cover art removed."));
        });
    }
    let search_entry_trig = search_entry.clone();
    let search_btn_trig = search_btn.clone();
    let search_results_trig = search_results.clone();
    let match_row_trig = match_row.clone();
    let form_trig = form.clone();
    let search_trigger = move || {
        let query = search_entry_trig.text().trim().to_string();
        if query.is_empty() {
            return;
        }
        search_btn_trig.set_sensitive(false);
        let (tx, rx) = std::sync::mpsc::channel::<Vec<SteamGameMatch>>();
        std::thread::spawn(move || {
            let _ = tx.send(ProtonDbClient::search_steam_games(&query));
        });

        let search_results = search_results_trig.clone();
        let match_row = match_row_trig.clone();
        let search_btn = search_btn_trig.clone();
        let form = form_trig.clone();
        glib::timeout_add_local(std::time::Duration::from_millis(80), move || {
            let Ok(matches) = rx.try_recv() else {
                return glib::ControlFlow::Continue;
            };
            search_btn.set_sensitive(true);
            populate_results(&search_results, &match_row, &form, &matches);
            glib::ControlFlow::Break
        });
    };

    let t = search_trigger.clone();
    search_btn.connect_clicked(move |_| t());
    let t = search_trigger.clone();
    search_entry.connect_activate(move |_| t());

    {
        let form = form.clone();
        let match_row = match_row.clone();
        match_clear.connect_clicked(move |_| {
            *form.matched_appid.borrow_mut() = None;
            set_match_display(&match_row, None, None);
        });
    }

    group
}

fn populate_results(
    search_results: &gtk::ListBox,
    match_row: &adw::ActionRow,
    form: &Rc<FormState>,
    matches: &[SteamGameMatch],
) {
    while let Some(child) = search_results.first_child() {
        search_results.remove(&child);
    }
    for m in matches.iter().take(6) {
        let row = adw::ActionRow::builder()
            .title(&m.name)
            .subtitle(format!("AppID {}", m.id))
            .activatable(true)
            .build();
        let id = m.id;
        let name = m.name.clone();
        let form = form.clone();
        let row_results = search_results.clone();
        let match_row = match_row.clone();
        row.connect_activated(move |_| {
            *form.matched_appid.borrow_mut() = Some(id);
            set_match_display(&match_row, Some(id), Some(&name));
            row_results.set_visible(false);
        });

        search_results.append(&row);
    }
    search_results.set_visible(!matches.is_empty());
}

fn set_match_display(match_row: &adw::ActionRow, appid: Option<u64>, name: Option<&str>) {
    match (appid, name) {
        (Some(id), Some(n)) => {
            match_row.set_title(&format!("Matched: {}", n));
            match_row.set_subtitle(&format!("Steam AppID {}", id));
            match_row.set_visible(true);
        }
        (Some(id), None) => {
            match_row.set_title(&format!("Matched AppID {}", id));
            match_row.set_subtitle("Cover art and ProtonDB rating enabled");
            match_row.set_visible(true);
        }
        (None, _) => {
            match_row.set_visible(false);
        }
    }
}
