mod detail;
mod grid;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use crate::modules::game_library::GameLibrary;
use crate::ui::dialogs::game_form;

#[derive(Clone)]
pub struct GamesHandle {
    state: State,
}

impl GamesHandle {
    pub fn set_group_filter(&self, group_id: Option<String>) {
        *self.state.selected_group.borrow_mut() = group_id;
        update_header_for_group(&self.state);
        self.state.nav_view.pop_to_tag("library");
        grid::rebuild_grid(&self.state);
    }

    pub fn refresh_groups(&self) {
        update_header_for_group(&self.state);
        grid::rebuild_grid(&self.state);
    }
}

pub(super) fn update_header_for_group(state: &State) {
    let selected = state.selected_group.borrow().clone();
    if let Some(ref gid) = selected {
        let lib = state.library.borrow();
        if let Some(group) = lib.get_group(gid) {
            let count = lib.group_game_count(gid);
            state.library_title.set_title(&group.name);
            state.library_title.set_subtitle(&if count == 1 {
                "1 game".to_string()
            } else {
                format!("{} games", count)
            });
            state.manage_group_btn.set_visible(true);
            state.delete_group_btn.set_visible(true);
            state.empty_status.set_title("No games in this group");
            state.empty_status.set_description(Some(
                "Pick existing games from your library or add a new game to this group.",
            ));
            state.empty_action_btn.set_label("Add Existing Games");
            return;
        }
    }
    state.library_title.set_title("Games");
    state.library_title.set_subtitle("Your game library");
    state.manage_group_btn.set_visible(false);
    state.delete_group_btn.set_visible(false);
    state.empty_status.set_title("No games yet");
    state.empty_status.set_description(Some(
        "Add a game manually, or install Steam, Heroic, or Linux games and they will appear automatically.",
    ));
    state.empty_action_btn.set_label("Add Your First Game");
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SourceFilter {
    All,
    Favorites,
    Steam,
    Heroic,
    Lutris,
    Native,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SortMode {
    Name,
    LastPlayed,
    Playtime,
}

pub struct PageState {
    pub(super) library: Rc<RefCell<GameLibrary>>,
    pub(super) selected_group: Rc<RefCell<Option<String>>>,
    pub(super) source_filter: Rc<RefCell<SourceFilter>>,
    pub(super) sort_mode: Rc<RefCell<SortMode>>,
    pub(super) show_hidden: Rc<RefCell<bool>>,
    pub(super) on_groups_changed: Rc<dyn Fn()>,
    pub(super) tiers: Rc<RefCell<HashMap<u64, String>>>,
    pub(super) covers: Rc<RefCell<HashMap<u64, PathBuf>>>,
    pub(super) fallback_covers: Rc<RefCell<HashMap<String, PathBuf>>>,
    pub(super) fetching: Rc<RefCell<HashSet<u64>>>,
    pub(super) fallback_fetching: Rc<RefCell<HashSet<String>>>,
    pub(super) auto_match_tried: Rc<RefCell<HashSet<String>>>,
    pub(super) preflight: Rc<RefCell<HashMap<String, Vec<crate::modules::protondb::CheckRow>>>>,
    pub(super) current_detail: Rc<RefCell<Option<String>>>,
    pub(super) nav_view: adw::NavigationView,
    pub(super) detail_page: adw::NavigationPage,
    pub(super) detail_toolbar: adw::ToolbarView,
    pub(super) detail_title: adw::WindowTitle,
    pub(super) library_title: adw::WindowTitle,
    pub(super) manage_group_btn: gtk::Button,
    pub(super) delete_group_btn: gtk::Button,
    pub(super) empty_status: adw::StatusPage,
    pub(super) empty_action_btn: gtk::Button,
    pub(super) flowbox: gtk::FlowBox,
    pub(super) empty_box: gtk::Box,
    pub(super) search_entry: gtk::SearchEntry,
    pub(super) toast: adw::ToastOverlay,
    pub(super) covers_dir: PathBuf,
}

pub(super) type State = Rc<PageState>;

pub fn new(
    sidebar_toggle: &gtk::ToggleButton,
    library: Rc<RefCell<GameLibrary>>,
    on_groups_changed: Rc<dyn Fn()>,
) -> (gtk::Box, gtk::FlowBox, adw::ButtonContent, GamesHandle) {
    let root = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .build();

    let toast_overlay = adw::ToastOverlay::new();
    let nav_view = adw::NavigationView::new();
    toast_overlay.set_child(Some(&nav_view));
    root.append(&toast_overlay);

    // =========================================================================
    // Library page (grid)
    // =========================================================================
    let search_entry = gtk::SearchEntry::builder()
        .placeholder_text("Filter games…")
        .hexpand(true)
        .build();

    let search_bar = gtk::SearchBar::builder().show_close_button(true).build();
    search_bar.set_child(Some(&search_entry));

    let search_toggle = gtk::ToggleButton::builder()
        .icon_name("system-search-symbolic")
        .tooltip_text("Search games")
        .build();
    search_toggle
        .bind_property("active", &search_bar, "search-mode-enabled")
        .bidirectional()
        .sync_create()
        .build();

    let add_content = adw::ButtonContent::builder()
        .icon_name("list-add-symbolic")
        .label("Add Game")
        .build();
        
    let add_btn = gtk::Button::builder()
        .css_classes(["suggested-action"])
        .tooltip_text("Add Game (Ctrl+N)")
        .child(&add_content)
        .build();

    let rescan_btn = gtk::Button::builder()
        .icon_name("view-refresh-symbolic")
        .css_classes(["flat"])
        .tooltip_text("Rescan installed games (F5)")
        .build();

    let library_title = adw::WindowTitle::new("Games", "Your game library");
    let manage_group_btn = gtk::Button::builder()
        .icon_name("view-list-symbolic")
        .css_classes(["flat"])
        .tooltip_text("Add or remove existing games in this group")
        .visible(false)
        .build();
    let delete_group_btn = gtk::Button::builder()
        .icon_name("user-trash-symbolic")
        .css_classes(["flat"])
        .tooltip_text("Delete Group (games will be kept)")
        .visible(false)
        .build();

    let header = adw::HeaderBar::builder()
        .title_widget(&library_title)
        .build();
    header.pack_start(sidebar_toggle);
    header.pack_end(&add_btn);
    header.pack_end(&rescan_btn);
    header.pack_end(&search_toggle);
    header.pack_end(&manage_group_btn);
    header.pack_end(&delete_group_btn);

    let library_toolbar = adw::ToolbarView::new();
    library_toolbar.add_top_bar(&header);
    library_toolbar.add_top_bar(&search_bar);

    let clamp = adw::Clamp::builder()
        .maximum_size(1000)
        .tightening_threshold(800)
        .build();

    let grid_content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(16)
        .margin_top(16)
        .margin_bottom(24)
        .margin_start(12)
        .margin_end(12)
        .build();

    // --- Source filter pills + Sort selector --------------------------------
    let filter_bar = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .build();
    let filter_group_box = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .css_classes(["linked"])
        .build();
    let filter_all = gtk::ToggleButton::builder().label("All").active(true).build();
    let filter_fav = gtk::ToggleButton::builder()
        .label("Favorites")
        .group(&filter_all)
        .build();
    let filter_steam = gtk::ToggleButton::builder().label("Steam").group(&filter_all).build();
    let filter_heroic = gtk::ToggleButton::builder().label("Heroic").group(&filter_all).build();
    let filter_lutris = gtk::ToggleButton::builder().label("Lutris").group(&filter_all).build();
    let filter_native = gtk::ToggleButton::builder().label("Linux").group(&filter_all).build();
    let filter_custom = gtk::ToggleButton::builder().label("Custom").group(&filter_all).build();
    for b in [
        &filter_all,
        &filter_fav,
        &filter_steam,
        &filter_heroic,
        &filter_lutris,
        &filter_native,
        &filter_custom,
    ] {
        filter_group_box.append(b);
    }

    let filter_spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    filter_spacer.set_hexpand(true);

    let show_hidden_btn = gtk::ToggleButton::builder()
        .icon_name("view-reveal-symbolic")
        .tooltip_text("Show hidden games")
        .css_classes(["flat"])
        .valign(gtk::Align::Center)
        .build();

    let sort_model = gtk::StringList::new(&["Sort: Name", "Sort: Last Played", "Sort: Playtime"]);
    let sort_dropdown = gtk::DropDown::builder()
        .model(&sort_model)
        .valign(gtk::Align::Center)
        .build();

    filter_bar.append(&filter_group_box);
    filter_bar.append(&filter_spacer);
    filter_bar.append(&show_hidden_btn);
    filter_bar.append(&sort_dropdown);
    grid_content.append(&filter_bar);

    let flowbox = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .activate_on_single_click(true)
        .min_children_per_line(1)
        .max_children_per_line(3)
        .column_spacing(16)
        .row_spacing(16)
        .homogeneous(true)
        .hexpand(true)
        .valign(gtk::Align::Start)
        .build();
    grid_content.append(&flowbox);

    let empty_status = adw::StatusPage::builder()
        .icon_name("applications-games-symbolic")
        .title("No games yet")
        .description("Add a game manually, or install Steam, Heroic, or Linux games and they will appear automatically.")
        .build();
    let empty_add = gtk::Button::builder()
        .label("Add Your First Game")
        .css_classes(["suggested-action", "pill"])
        .halign(gtk::Align::Center)
        .build();
    let empty_box = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(6)
        .valign(gtk::Align::Center)
        .vexpand(true)
        .visible(false)
        .build();
    empty_box.append(&empty_status);
    empty_box.append(&empty_add);
    grid_content.append(&empty_box);

    clamp.set_child(Some(&grid_content));
    let scrolled = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .vexpand(true)
        .child(&clamp)
        .build();
    library_toolbar.set_content(Some(&scrolled));

    let library_page = adw::NavigationPage::builder()
        .child(&library_toolbar)
        .title("Games")
        .tag("library")
        .build();
    nav_view.add(&library_page);

    // =========================================================================
    // Detail page (content is rebuilt per game by detail::populate_detail)
    // =========================================================================
    let detail_title = adw::WindowTitle::new("Game", "");
    let detail_header = adw::HeaderBar::builder().title_widget(&detail_title).build();
    let detail_toolbar = adw::ToolbarView::new();
    detail_toolbar.add_top_bar(&detail_header);
    let detail_page = adw::NavigationPage::builder()
        .child(&detail_toolbar)
        .title("Game")
        .tag("detail")
        .build();

    let covers_dir = crate::modules::paths::covers_dir();
    let _ = std::fs::create_dir_all(&covers_dir);

    let state: State = Rc::new(PageState {
        library,
        selected_group: Rc::new(RefCell::new(None)),
        source_filter: Rc::new(RefCell::new(SourceFilter::All)),
        sort_mode: Rc::new(RefCell::new(SortMode::Name)),
        show_hidden: Rc::new(RefCell::new(false)),
        on_groups_changed,
        tiers: Rc::new(RefCell::new(HashMap::new())),
        covers: Rc::new(RefCell::new(HashMap::new())),
        fallback_covers: Rc::new(RefCell::new(HashMap::new())),
        fetching: Rc::new(RefCell::new(HashSet::new())),
        fallback_fetching: Rc::new(RefCell::new(HashSet::new())),
        auto_match_tried: Rc::new(RefCell::new(HashSet::new())),
        preflight: Rc::new(RefCell::new(HashMap::new())),
        current_detail: Rc::new(RefCell::new(None)),
        nav_view: nav_view.clone(),
        detail_page: detail_page.clone(),
        detail_toolbar: detail_toolbar.clone(),
        detail_title: detail_title.clone(),
        library_title: library_title.clone(),
        manage_group_btn: manage_group_btn.clone(),
        delete_group_btn: delete_group_btn.clone(),
        empty_status: empty_status.clone(),
        empty_action_btn: empty_add.clone(),
        flowbox: flowbox.clone(),
        empty_box: empty_box.clone(),
        search_entry: search_entry.clone(),
        toast: toast_overlay.clone(),
        covers_dir,
    });

    {
        let state = state.clone();
        manage_group_btn.connect_clicked(move |btn| {
            let gid = state.selected_group.borrow().clone();
            if let Some(gid) = gid {
                if let Some(window) = btn.root().and_downcast_ref::<gtk::Window>() {
                    show_manage_group_dialog(&state, window, &gid);
                }
            }
        });
    }

    {
        let state = state.clone();
        delete_group_btn.connect_clicked(move |_| {
            let gid = state.selected_group.borrow().clone();
            if let Some(gid) = gid {
                let removed = state.library.borrow_mut().remove_group(&gid);
                if removed {
                    *state.selected_group.borrow_mut() = None;
                    update_header_for_group(&state);
                    grid::rebuild_grid(&state);
                    (state.on_groups_changed)();
                    toast(&state, "Group deleted (games kept in library)");
                }
            }
        });
    }

    // --- Wiring ---------------------------------------------------------------

    let state_add = state.clone();
    add_btn.connect_clicked(move |btn| {
        if let Some(window) = btn.root().and_downcast_ref::<gtk::Window>() {
            open_add_dialog(&state_add, window);
        }
    });

    let state_empty = state.clone();
    empty_add.connect_clicked(move |btn| {
        if let Some(window) = btn.root().and_downcast_ref::<gtk::Window>() {
            let gid = state_empty.selected_group.borrow().clone();
            if let Some(gid) = gid {
                show_manage_group_dialog(&state_empty, window, &gid);
            } else {
                open_add_dialog(&state_empty, window);
            }
        }
    });

    {
        let state = state.clone();
        rescan_btn.connect_clicked(move |_| {
            auto_import(&state, true);
        });
    }

    for (btn, filter_val) in [
        (&filter_all, SourceFilter::All),
        (&filter_fav, SourceFilter::Favorites),
        (&filter_steam, SourceFilter::Steam),
        (&filter_heroic, SourceFilter::Heroic),
        (&filter_lutris, SourceFilter::Lutris),
        (&filter_native, SourceFilter::Native),
        (&filter_custom, SourceFilter::Custom),
    ] {
        let st = state.clone();
        btn.connect_toggled(move |b| {
            if b.is_active() {
                *st.source_filter.borrow_mut() = filter_val;
                grid::rebuild_grid(&st);
            }
        });
    }

    {
        let st = state.clone();
        show_hidden_btn.connect_toggled(move |b| {
            *st.show_hidden.borrow_mut() = b.is_active();
            grid::rebuild_grid(&st);
        });
    }

    {
        let st = state.clone();
        sort_dropdown.connect_selected_notify(move |dd| {
            let mode = match dd.selected() {
                1 => SortMode::LastPlayed,
                2 => SortMode::Playtime,
                _ => SortMode::Name,
            };
            *st.sort_mode.borrow_mut() = mode;
            grid::rebuild_grid(&st);
        });
    }

    {
        let state = state.clone();
        let entry = search_entry.clone();
        search_entry.connect_search_changed(move |_| {
            let _ = entry;
            grid::rebuild_grid(&state);
        });
    }

    {
        let state = state.clone();
        flowbox.connect_child_activated(move |_, child| {
            let id = child.widget_name().to_string();
            detail::populate_detail(&state, &id);
        });
    }

    // Returning from a detail page (back button or gesture) refreshes the grid
    // so running indicators and covers are up to date.
    {
        let state = state.clone();
        nav_view.connect_popped(move |_, _page| {
            *state.current_detail.borrow_mut() = None;
            grid::rebuild_grid(&state);
        });
    }

    add_shortcuts(&state, &root, &search_bar, &search_entry);

    grid::rebuild_grid(&state);
    ensure_meta(&state);
    if crate::config::AppConfig::new().auto_import_games() {
        auto_import(&state, false);
    }

    let handle = GamesHandle {
        state: state.clone(),
    };
    (root, flowbox, add_content, handle)
}

/// Page-local shortcuts: Ctrl+N add game, Ctrl+F search, F5 refresh,
/// Escape closes search or pops the detail page.
fn add_shortcuts(
    state: &State,
    root: &gtk::Box,
    search_bar: &gtk::SearchBar,
    search_entry: &gtk::SearchEntry,
) {
    let controller = gtk::ShortcutController::new();
    controller.set_scope(gtk::ShortcutScope::Local);

    let state_n = state.clone();
    controller.add_shortcut(gtk::Shortcut::new(
        Some(gtk::KeyvalTrigger::new(
            gtk::gdk::Key::n,
            gtk::gdk::ModifierType::CONTROL_MASK,
        )),
        Some(gtk::CallbackAction::new(move |widget, _| {
            if let Some(window) = widget.root().and_downcast_ref::<gtk::Window>() {
                open_add_dialog(&state_n, window);
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        })),
    ));

    let search_bar_f = search_bar.clone();
    let search_entry_f = search_entry.clone();
    controller.add_shortcut(gtk::Shortcut::new(
        Some(gtk::KeyvalTrigger::new(
            gtk::gdk::Key::f,
            gtk::gdk::ModifierType::CONTROL_MASK,
        )),
        Some(gtk::CallbackAction::new(move |_, _| {
            search_bar_f.set_search_mode(true);
            search_entry_f.grab_focus();
            glib::Propagation::Stop
        })),
    ));

    let state_r = state.clone();
    controller.add_shortcut(gtk::Shortcut::new(
        Some(gtk::KeyvalTrigger::new(
            gtk::gdk::Key::F5,
            gtk::gdk::ModifierType::empty(),
        )),
        Some(gtk::CallbackAction::new(move |_, _| {
            auto_import(&state_r, true);
            ensure_meta(&state_r);
            glib::Propagation::Stop
        })),
    ));

    let state_e = state.clone();
    let search_bar_e = search_bar.clone();
    controller.add_shortcut(gtk::Shortcut::new(
        Some(gtk::KeyvalTrigger::new(
            gtk::gdk::Key::Escape,
            gtk::gdk::ModifierType::empty(),
        )),
        Some(gtk::CallbackAction::new(move |_, _| {
            if search_bar_e.is_search_mode() {
                search_bar_e.set_search_mode(false);
                return glib::Propagation::Stop;
            }
            if state_e
                .nav_view
                .visible_page_tag()
                .map(|t| t == "detail")
                .unwrap_or(false)
            {
                state_e.nav_view.pop();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        })),
    ));

    root.add_controller(controller);
}

/// Automatically discover games from Steam, Heroic (linking prefixes without
/// copying), and filtered native Linux `.desktop` entries in a background thread.
pub(super) fn auto_import(state: &State, notify_if_none: bool) {
    let (tx, rx) =
        std::sync::mpsc::channel::<Vec<crate::modules::importers::ImportedGame>>();
    std::thread::spawn(move || {
        let mut all = Vec::new();
        all.extend(crate::modules::importers::discover_heroic_games());
        all.extend(crate::modules::importers::discover_lutris_games());
        all.extend(crate::modules::importers::discover_steam_games());
        all.extend(crate::modules::importers::discover_native_games());
        let _ = tx.send(all);
    });

    let state = state.clone();
    glib::timeout_add_local(std::time::Duration::from_millis(120), move || {
        let Ok(discovered) = rx.try_recv() else {
            return glib::ControlFlow::Continue;
        };
        let added = {
            let mut lib = state.library.borrow_mut();
            crate::modules::importers::merge_into_library(&mut lib, discovered)
        };
        if added > 0 {
            update_header_for_group(&state);
            grid::rebuild_grid(&state);
            (state.on_groups_changed)();
            ensure_meta(&state);
            toast(&state, &format!("Auto-imported {} new game(s)", added));
        } else if notify_if_none {
            toast(&state, "Library is up to date");
        }
        glib::ControlFlow::Break
    });
}

/// Dialog allowing the user to pick existing library games to include/exclude
/// in the given group with simple checkboxes.
pub(super) fn show_manage_group_dialog(state: &State, parent: &gtk::Window, group_id: &str) {
    let (group_name, games) = {
        let lib = state.library.borrow();
        let name = lib
            .get_group(group_id)
            .map(|g| g.name.clone())
            .unwrap_or_else(|| "Group".to_string());
        (name, lib.games().to_vec())
    };

    let dialog = adw::Dialog::builder()
        .title(format!("Games in {}", group_name))
        .content_width(460)
        .content_height(520)
        .build();

    let toolbar = adw::ToolbarView::new();
    let header = adw::HeaderBar::builder()
        .title_widget(&adw::WindowTitle::new(&group_name, "Select games in this group"))
        .build();

    let cancel_btn = gtk::Button::with_label("Cancel");
    let dlg_cancel = dialog.clone();
    cancel_btn.connect_clicked(move |_| dlg_cancel.force_close());

    let save_btn = gtk::Button::builder()
        .label("Save")
        .css_classes(["suggested-action"])
        .build();

    header.pack_start(&cancel_btn);
    header.pack_end(&save_btn);
    toolbar.add_top_bar(&header);

    let checks: Rc<RefCell<Vec<(String, gtk::CheckButton)>>> = Rc::new(RefCell::new(Vec::new()));
    let page = adw::PreferencesPage::new();
    let group_box = adw::PreferencesGroup::builder()
        .title("Library Games")
        .description("Check the games that should appear in this group.")
        .build();

    if games.is_empty() {
        let empty = adw::ActionRow::builder()
            .title("No games in your library yet")
            .subtitle("Add a game first using the + Add Game button.")
            .build();
        group_box.add(&empty);
    } else {
        for game in &games {
            let source_label = match game.source {
                crate::modules::game_library::GameSource::Steam => "Steam",
                crate::modules::game_library::GameSource::Heroic => "Heroic",
                crate::modules::game_library::GameSource::Lutris => "Lutris",
                crate::modules::game_library::GameSource::Native => "Native Linux",
                crate::modules::game_library::GameSource::Custom => "Custom",
            };
            let check = gtk::CheckButton::builder()
                .active(game.group_id.as_deref() == Some(group_id))
                .valign(gtk::Align::Center)
                .build();
            let row = adw::ActionRow::builder()
                .title(&game.name)
                .subtitle(source_label)
                .activatable_widget(&check)
                .build();
            row.add_prefix(&check);
            checks.borrow_mut().push((game.id.clone(), check));
            group_box.add(&row);
        }
    }

    page.add(&group_box);
    toolbar.set_content(Some(&page));
    dialog.set_child(Some(&toolbar));

    let state_save = state.clone();
    let gid_owned = group_id.to_string();
    let dlg_save = dialog.clone();
    save_btn.connect_clicked(move |_| {
        {
            let mut lib = state_save.library.borrow_mut();
            for (game_id, check) in checks.borrow().iter() {
                if let Some(mut entry) = lib.get(game_id).cloned() {
                    let should_be_in = check.is_active();
                    let is_in = entry.group_id.as_deref() == Some(gid_owned.as_str());
                    if should_be_in && !is_in {
                        entry.group_id = Some(gid_owned.clone());
                        lib.update(entry);
                    } else if !should_be_in && is_in {
                        entry.group_id = None;
                        lib.update(entry);
                    }
                }
            }
        }
        update_header_for_group(&state_save);
        grid::rebuild_grid(&state_save);
        (state_save.on_groups_changed)();
        dlg_save.force_close();
    });

    dialog.present(Some(parent));
}

/// Open the Add Game dialog and refresh everything after a game is saved.
pub(super) fn open_add_dialog(state: &State, window: &gtk::Window) {
    let state = state.clone();
    let active_group = state.selected_group.borrow().clone();
    game_form::show(
        window,
        state.library.clone(),
        None,
        Box::new(move |mut entry: crate::modules::game_library::GameEntry| {
            if entry.group_id.is_none() {
                if let Some(gid) = active_group {
                    entry.group_id = Some(gid);
                    state.library.borrow_mut().update(entry.clone());
                }
            }
            toast(&state, &format!("Added {} to your library", entry.name));
            update_header_for_group(&state);
            grid::rebuild_grid(&state);
            (state.on_groups_changed)();
            ensure_meta(&state);
        }),
    );
}

pub(super) fn toast(state: &State, msg: &str) {
    state.toast.add_toast(adw::Toast::new(msg));
}

pub(super) fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub(super) fn format_playtime(secs: u64) -> String {
    if secs < 60 {
        return format!("{} sec", secs);
    }
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    if h > 0 {
        format!("{}h {}m", h, m)
    } else {
        format!("{}m", m)
    }
}

pub(super) fn format_last_played(secs: u64) -> String {
    glib::DateTime::from_unix_local(secs as i64)
        .ok()
        .and_then(|dt| dt.format("%Y-%m-%d %H:%M").ok())
        .map(|s| s.to_string())
        .unwrap_or_else(|| "Unknown".to_string())
}

pub(super) fn tier_badge(tier: &str) -> (&'static str, &'static str) {
    match tier {
        "platinum" => ("PLATINUM", "success"),
        "gold" => ("GOLD", "accent"),
        "silver" => ("SILVER", "card"),
        "bronze" => ("BRONZE", "warning"),
        "borked" => ("BORKED", "destructive-action"),
        _ => ("NO DATA", "card"),
    }
}

/// Auto-match unmatched games against Steam (by name), then fetch ProtonDB
/// tiers and cover art for every matched game that is missing either.
/// Guarded so each appid / auto-match attempt is only in flight once.
pub(super) fn ensure_meta(state: &State) {
    let unmatched: Vec<(String, String)> = {
        let lib = state.library.borrow();
        let tried = state.auto_match_tried.borrow();
        lib.games()
            .iter()
            .filter(|g| g.steam_appid.is_none() && !tried.contains(&g.id))
            .map(|g| (g.id.clone(), g.name.clone()))
            .collect()
    };

    if !unmatched.is_empty() {
        {
            let mut tried = state.auto_match_tried.borrow_mut();
            for (gid, _) in &unmatched {
                tried.insert(gid.clone());
            }
        }
        let (tx, rx) = std::sync::mpsc::channel::<Vec<(String, Option<u64>)>>();
        std::thread::spawn(move || {
            let mut matches = Vec::new();
            for (gid, name) in unmatched {
                let appid = crate::modules::protondb::ProtonDbClient::best_steam_match(&name)
                    .map(|m| m.id);
                matches.push((gid, appid));
            }
            let _ = tx.send(matches);
        });

        let state_match = state.clone();
        glib::timeout_add_local(std::time::Duration::from_millis(120), move || {
            let Ok(matches) = rx.try_recv() else {
                return glib::ControlFlow::Continue;
            };
            let mut matched_any = false;
            for (gid, appid) in matches {
                if let Some(appid) = appid {
                    let mut lib = state_match.library.borrow_mut();
                    if let Some(mut entry) = lib.get(&gid).cloned() {
                        if entry.steam_appid.is_none() {
                            entry.steam_appid = Some(appid);
                            lib.update(entry);
                            matched_any = true;
                        }
                    }
                }
            }
            if matched_any {
                ensure_meta(&state_match);
            }
            glib::ControlFlow::Break
        });
    }

    // Fetch Heroic fallback covers for games without a Steam cover.
    let fallback_jobs: Vec<(String, String)> = {
        let lib = state.library.borrow();
        let covers = state.covers.borrow();
        let fb = state.fallback_covers.borrow();
        let fb_fetching = state.fallback_fetching.borrow();
        lib.games()
            .iter()
            .filter(|g| {
                let has_steam = g
                    .steam_appid
                    .map(|id| covers.contains_key(&id))
                    .unwrap_or(false);
                !has_steam && !fb.contains_key(&g.id) && !fb_fetching.contains(&g.id)
            })
            .filter_map(|g| g.heroic_cover.as_ref().map(|u| (g.id.clone(), u.clone())))
            .collect()
    };
    if !fallback_jobs.is_empty() {
        {
            let mut fbf = state.fallback_fetching.borrow_mut();
            for (gid, _) in &fallback_jobs {
                fbf.insert(gid.clone());
            }
        }
        let (tx, rx) = std::sync::mpsc::channel::<Vec<(String, Option<PathBuf>)>>();
        std::thread::spawn(move || {
            let mut out = Vec::new();
            for (gid, url) in fallback_jobs {
                let p = crate::modules::protondb::ProtonDbClient::get_fallback_cover(&gid, &url);
                out.push((gid, p));
            }
            let _ = tx.send(out);
        });
        let st_fb = state.clone();
        glib::timeout_add_local(std::time::Duration::from_millis(120), move || {
            let Ok(res) = rx.try_recv() else {
                return glib::ControlFlow::Continue;
            };
            let mut updated = false;
            for (gid, path) in res {
                st_fb.fallback_fetching.borrow_mut().remove(&gid);
                if let Some(p) = path {
                    st_fb.fallback_covers.borrow_mut().insert(gid, p);
                    updated = true;
                }
            }
            if updated {
                grid::rebuild_grid(&st_fb);
            }
            glib::ControlFlow::Break
        });
    }

    // (appid, need_tier, need_cover) decided up front so the worker thread
    // touches no shared state.
    let covers_dir = state.covers_dir.clone();
    let jobs: Vec<(u64, bool, bool)> = {
        let lib = state.library.borrow();
        let fetching = state.fetching.borrow();
        let tiers = state.tiers.borrow();
        let covers = state.covers.borrow();
        lib.games()
            .iter()
            .filter_map(|g| g.steam_appid)
            .filter(|id| !fetching.contains(id))
            .map(|id| {
                let need_tier = !tiers.contains_key(&id);
                let need_cover = !covers.contains_key(&id);
                (id, need_tier, need_cover)
            })
            .filter(|(_, tier, cover)| *tier || *cover)
            .collect()
    };
    if jobs.is_empty() {
        return;
    }

    {
        let mut fetching = state.fetching.borrow_mut();
        for (id, _, _) in &jobs {
            fetching.insert(*id);
        }
    }

    let (tx, rx) = std::sync::mpsc::channel::<Vec<(u64, Option<String>, Option<PathBuf>)>>();
    let worker_covers_dir = state.covers_dir.clone();

    std::thread::spawn(move || {
        let mut results = Vec::new();

        for (id, need_tier, need_cover) in jobs {
            let tier = if need_tier {
                crate::modules::protondb::ProtonDbClient::get_protondb_summary(id)
                    .map(|s| s.tier)
            } else {
                None
            };
            let cover = if need_cover {
                let local_custom_path = worker_covers_dir.join(format!("{}.png", id));
                if local_custom_path.is_file() {
                    Some(local_custom_path)
                } else {
                    let online_res = crate::modules::protondb::ProtonDbClient::get_cover_image(id);
                    if online_res.is_some() {
                        online_res
                    } else {
                        let default_fallback = covers_dir.join("default.png");
                        if default_fallback.is_file() {
                            Some(default_fallback)
                        } else {
                            None
                        }
                    }
                }
            } else {
                None
            };
            results.push((id, tier, cover));
        }
        let _ = tx.send(results);
    });

    let st_meta = state.clone();
    glib::timeout_add_local(std::time::Duration::from_millis(120), move || {
        let Ok(results) = rx.try_recv() else {
            return glib::ControlFlow::Continue;
        };
        let mut refreshed_ids: HashSet<u64> = HashSet::new();
        for (id, tier, cover) in results {
            if let Some(t) = tier {
                st_meta.tiers.borrow_mut().insert(id, t);
            }
            if let Some(c) = cover {
                st_meta.covers.borrow_mut().insert(id, c);
            } else {
                st_meta.covers.borrow_mut().remove(&id);
            }
            st_meta.fetching.borrow_mut().remove(&id);
            refreshed_ids.insert(id);
        }
        grid::rebuild_grid(&st_meta);

        // Refresh the open detail page if its game was among the fetched ones.
        let detail_id = st_meta.current_detail.borrow().clone();
        if let Some(id) = detail_id {
            let appid = st_meta.library.borrow().get(&id).and_then(|g| g.steam_appid);
            if let Some(appid) = appid {
                if refreshed_ids.contains(&appid) {
                    detail::populate_detail(&st_meta, &id);
                }
            }
        }
        glib::ControlFlow::Break
    });
}
