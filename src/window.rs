use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::gio;
use gtk::glib;

use crate::config::AppConfig;
use crate::modules::game_library::{GameLibrary, GROUP_COLORS};
use crate::ui::pages;

/// One entry in the sidebar: (stack name, page title, icon).
const NAV_ITEMS: &[(&str, &str, &str)] = &[
    ("games", "Games", "applications-games-symbolic"),
    ("dashboard", "Dashboard", "view-grid-symbolic"),
    ("proton", "Proton Tools", "media-playback-start-symbolic"),
    ("compatibility", "Compatibility", "emblem-ok-symbolic"),
    ("steam-session", "Steam Session", "computer-symbolic"),
    ("tools", "Tools", "applications-utilities-symbolic"),
    ("settings", "Settings", "preferences-system-symbolic"),
];

/// Register reusable CSS classes once per display (group dot/swatch colors
/// and matching border-radius for game card FlowBoxChild hover states).
fn ensure_app_css() {
    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };
    let mut css = String::from(
        "flowboxchild.game-card-child { padding: 0; border-radius: 12px; }\n\
         flowboxchild.game-card-child:hover { background: transparent; }\n\
         .game-card-box { border-radius: 12px; border: 1px solid alpha(currentColor, 0.08); transition: border-color 150ms ease, filter 150ms ease; }\n\
         flowboxchild.game-card-child:hover .game-card-box { border-color: alpha(currentColor, 0.35); filter: brightness(1.06); }\n",
    );
    for (idx, (_, hex)) in GROUP_COLORS.iter().enumerate() {
        css.push_str(&format!(
            ".gamehub-dot-{idx} {{ background-color: {hex}; border-radius: 9999px; min-width: 10px; min-height: 10px; }}\n\
             .gamehub-swatch-{idx} {{ background: {hex}; color: white; border-radius: 9999px; min-width: 30px; min-height: 30px; padding: 0; border: none; }}\n"
        ));
    }
    let provider = gtk::CssProvider::new();
    provider.load_from_string(&css);
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

fn color_index(hex: &str) -> usize {
    GROUP_COLORS
        .iter()
        .position(|(_, h)| h.eq_ignore_ascii_case(hex))
        .unwrap_or(0)
}

/// Render a crisp circular colored dot widget for a hex color like `#3584e4`.
fn colored_dot(hex: &str, size: i32) -> gtk::Box {
    gtk::Box::builder()
        .width_request(size)
        .height_request(size)
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Center)
        .css_classes([format!("gamehub-dot-{}", color_index(hex))])
        .build()
}

/// Open the "New Group" or "Edit Group" dialog with a name entry and selectable colored dot swatches.
fn show_group_dialog(
    parent: &gtk::Window,
    library: Rc<RefCell<GameLibrary>>,
    existing: Option<crate::modules::game_library::GameGroup>,
    on_saved: Rc<dyn Fn()>,
) {
    let is_edit = existing.is_some();
    let title = if is_edit { "Edit Group" } else { "New Group" };
    let dialog = adw::Dialog::builder()
        .title(title)
        .content_width(380)
        .build();

    let toolbar = adw::ToolbarView::new();
    let header = adw::HeaderBar::builder()
        .title_widget(&adw::WindowTitle::new(title, ""))
        .build();

    let cancel_btn = gtk::Button::with_label("Cancel");
    let dlg_cancel = dialog.clone();
    cancel_btn.connect_clicked(move |_| dlg_cancel.force_close());

    let create_btn = gtk::Button::builder()
        .label(if is_edit { "Save" } else { "Create" })
        .css_classes(["suggested-action"])
        .sensitive(is_edit)
        .build();

    header.pack_start(&cancel_btn);
    header.pack_end(&create_btn);
    toolbar.add_top_bar(&header);

    let body = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(18)
        .margin_top(16)
        .margin_bottom(20)
        .margin_start(16)
        .margin_end(16)
        .build();

    let name_group = adw::PreferencesGroup::new();
    let name_row = adw::EntryRow::builder()
        .title("Group Name")
        .text(existing.as_ref().map(|g| g.name.as_str()).unwrap_or(""))
        .activates_default(true)
        .build();
    name_group.add(&name_row);
    body.append(&name_group);

    let color_section = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(10)
        .build();
    let color_label = gtk::Label::builder()
        .label("Color")
        .css_classes(["heading"])
        .halign(gtk::Align::Start)
        .build();
    color_section.append(&color_label);

    let initial_color = existing
        .as_ref()
        .map(|g| g.color.clone())
        .unwrap_or_else(|| GROUP_COLORS[0].1.to_string());
    let selected_color = Rc::new(RefCell::new(initial_color.clone()));
    let swatches_box = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(10)
        .halign(gtk::Align::Center)
        .build();

    let check_icons: Rc<RefCell<Vec<(String, gtk::Image)>>> = Rc::new(RefCell::new(Vec::new()));
    for (idx, (label, hex)) in GROUP_COLORS.iter().enumerate() {
        let btn = gtk::Button::builder()
            .width_request(30)
            .height_request(30)
            .tooltip_text(*label)
            .css_classes(["circular", &format!("gamehub-swatch-{}", idx)])
            .build();

        let check = gtk::Image::builder()
            .icon_name("object-select-symbolic")
            .pixel_size(14)
            .visible(hex.eq_ignore_ascii_case(&initial_color))
            .build();
        btn.set_child(Some(&check));
        check_icons.borrow_mut().push((hex.to_string(), check));

        let hex_owned = hex.to_string();
        let selected_cb = selected_color.clone();
        let checks_cb = check_icons.clone();
        btn.connect_clicked(move |_| {
            *selected_cb.borrow_mut() = hex_owned.clone();
            for (c_hex, icon) in checks_cb.borrow().iter() {
                icon.set_visible(c_hex == &hex_owned);
            }
        });
        swatches_box.append(&btn);
    }
    color_section.append(&swatches_box);
    body.append(&color_section);

    toolbar.set_content(Some(&body));
    dialog.set_child(Some(&toolbar));

    let create_sens = create_btn.clone();
    name_row.connect_changed(move |entry| {
        create_sens.set_sensitive(!entry.text().trim().is_empty());
    });

    let dlg_create = dialog.clone();
    let name_entry = name_row.clone();
    let existing_id = existing.map(|g| g.id);
    create_btn.connect_clicked(move |_| {
        let name = name_entry.text().trim().to_string();
        if name.is_empty() {
            return;
        }
        let color = selected_color.borrow().clone();
        if let Some(ref gid) = existing_id {
            library.borrow_mut().update_group(gid, name, color);
        } else {
            library.borrow_mut().add_group(name, color);
        }
        (on_saved)();
        dlg_create.force_close();
    });

    dialog.present(Some(parent));
    name_row.grab_focus();
}

/// Rebuild the sidebar `groups_list` from `GameLibrary`.
fn rebuild_groups_list(
    groups_list: &gtk::ListBox,
    library: &Rc<RefCell<GameLibrary>>,
    on_edit_saved: &Rc<dyn Fn()>,
) {
    while let Some(child) = groups_list.first_child() {
        groups_list.remove(&child);
    }

    let groups_snapshot = library.borrow().groups().to_vec();
    if groups_snapshot.is_empty() {
        let empty_row = gtk::ListBoxRow::builder()
            .activatable(false)
            .selectable(false)
            .build();
        let label = gtk::Label::builder()
            .label("No groups yet")
            .css_classes(["dim-label", "caption"])
            .halign(gtk::Align::Start)
            .margin_top(6)
            .margin_bottom(6)
            .margin_start(14)
            .margin_end(10)
            .build();
        empty_row.set_child(Some(&label));
        groups_list.append(&empty_row);
        return;
    }

    for group in groups_snapshot {
        let row = gtk::ListBoxRow::builder().activatable(true).build();
        row.set_widget_name(&group.id);
        let box_ = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(10)
            .margin_top(6)
            .margin_bottom(6)
            .margin_start(12)
            .margin_end(6)
            .build();
        box_.append(&colored_dot(&group.color, 10));
        let title = gtk::Label::builder()
            .label(&group.name)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .halign(gtk::Align::Start)
            .hexpand(true)
            .build();
        box_.append(&title);

        let count = library.borrow().group_game_count(&group.id);
        let count_label = gtk::Label::builder()
            .label(count.to_string())
            .css_classes(["dim-label", "caption"])
            .valign(gtk::Align::Center)
            .build();
        box_.append(&count_label);

        let edit_btn = gtk::Button::builder()
            .icon_name("document-edit-symbolic")
            .css_classes(["flat", "circular"])
            .tooltip_text("Rename or recolor group")
            .valign(gtk::Align::Center)
            .build();
        {
            let lib_edit = library.clone();
            let grp_edit = group.clone();
            let on_saved = on_edit_saved.clone();
            edit_btn.connect_clicked(move |btn| {
                if let Some(window) = btn.root().and_downcast_ref::<gtk::Window>() {
                    show_group_dialog(window, lib_edit.clone(), Some(grp_edit.clone()), on_saved.clone());
                }
            });
        }
        box_.append(&edit_btn);

        row.set_child(Some(&box_));
        groups_list.append(&row);
    }
}

/// Toggle button placed in the sidebar header (far top-left when expanded).
/// Hidden automatically on small screens (`<= 640px`).
fn sidebar_toggle_button(
    desktop_split: &adw::OverlaySplitView,
    mobile_split: &adw::NavigationSplitView,
) -> gtk::ToggleButton {
    let btn = gtk::ToggleButton::builder()
        .icon_name("sidebar-show-symbolic")
        .tooltip_text("Toggle Sidebar (Ctrl+/)")
        .build();
    desktop_split
        .bind_property("show-sidebar", &btn, "active")
        .bidirectional()
        .sync_create()
        .build();
    mobile_split
        .bind_property("collapsed", &btn, "visible")
        .invert_boolean()
        .sync_create()
        .build();
    btn
}

/// Toggle button placed in each content page's header bar so it only appears
/// at the top-left when the desktop sidebar is collapsed/hidden.
fn content_sidebar_toggle_button(
    desktop_split: &adw::OverlaySplitView,
    mobile_split: &adw::NavigationSplitView,
) -> gtk::ToggleButton {
    let btn = gtk::ToggleButton::builder()
        .icon_name("sidebar-show-symbolic")
        .tooltip_text("Toggle Sidebar (Ctrl+/)")
        .build();
    desktop_split
        .bind_property("show-sidebar", &btn, "active")
        .bidirectional()
        .sync_create()
        .build();
    let update_vis = {
        let btn = btn.clone();
        let desktop_split = desktop_split.clone();
        let mobile_split = mobile_split.clone();
        move || {
            btn.set_visible(!mobile_split.is_collapsed() && !desktop_split.shows_sidebar());
        }
    };
    update_vis();
    let uv1 = update_vis.clone();
    desktop_split.connect_show_sidebar_notify(move |_| uv1());
    let uv2 = update_vis;
    mobile_split.connect_collapsed_notify(move |_| uv2());
    btn
}

/// Wrap a page widget in its own header bar so every page in the content
/// stack looks like a full standalone view.
fn page_container(
    title: &str,
    widget: &impl IsA<gtk::Widget>,
    desktop_split: &adw::OverlaySplitView,
    mobile_split: &adw::NavigationSplitView,
) -> adw::ToolbarView {
    let toolbar = adw::ToolbarView::new();
    let header = adw::HeaderBar::builder()
        .title_widget(&adw::WindowTitle::new(title, ""))
        .build();
    header.pack_start(&content_sidebar_toggle_button(desktop_split, mobile_split));
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(widget));
    toolbar
}

fn build_nav_row(name: &str, title: &str, icon: &str) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::builder().activatable(true).build();
    row.set_widget_name(name);
    let box_ = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(12)
        .margin_top(6)
        .margin_bottom(6)
        .margin_start(10)
        .margin_end(10)
        .build();
    let image = gtk::Image::from_icon_name(icon);
    image.set_pixel_size(16);
    box_.append(&image);
    box_.append(&gtk::Label::new(Some(title)));
    row.set_child(Some(&box_));
    row
}

fn sidebar_page() -> (
    gtk::Widget,
    gtk::ListBox,
    gtk::ListBox,
    gtk::ListBox,
    gtk::Button,
    adw::HeaderBar,
) {
    let list = gtk::ListBox::builder()
        .css_classes(["navigation-sidebar"])
        .selection_mode(gtk::SelectionMode::Single)
        .build();

    let settings_list = gtk::ListBox::builder()
        .css_classes(["navigation-sidebar"])
        .selection_mode(gtk::SelectionMode::Single)
        .build();

    for (name, title, icon) in NAV_ITEMS {
        let row = build_nav_row(name, title, icon);
        if *name == "settings" {
            settings_list.append(&row);
        } else {
            list.append(&row);
        }
    }
    list.select_row(list.first_child().and_downcast::<gtk::ListBoxRow>().as_ref());

    let groups_sep = gtk::Separator::builder()
        .orientation(gtk::Orientation::Horizontal)
        .margin_start(12)
        .margin_end(12)
        .margin_top(8)
        .margin_bottom(6)
        .build();

    let groups_header = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .margin_start(14)
        .margin_end(8)
        .margin_bottom(2)
        .build();
    let groups_caption = gtk::Label::builder()
        .label("GROUPS")
        .css_classes(["dim-label", "caption", "heading"])
        .halign(gtk::Align::Start)
        .hexpand(true)
        .valign(gtk::Align::Center)
        .build();
    let add_group_btn = gtk::Button::builder()
        .icon_name("list-add-symbolic")
        .css_classes(["flat", "circular"])
        .tooltip_text("New Group")
        .valign(gtk::Align::Center)
        .build();
    groups_header.append(&groups_caption);
    groups_header.append(&add_group_btn);

    let groups_list = gtk::ListBox::builder()
        .css_classes(["navigation-sidebar"])
        .selection_mode(gtk::SelectionMode::Single)
        .build();

    let scroll_inner = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .build();
    scroll_inner.append(&list);
    scroll_inner.append(&groups_sep);
    scroll_inner.append(&groups_header);
    scroll_inner.append(&groups_list);

    let scrolled = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .vexpand(true)
        .child(&scroll_inner)
        .build();

    let settings_sep = gtk::Separator::builder()
        .orientation(gtk::Orientation::Horizontal)
        .margin_start(12)
        .margin_end(12)
        .margin_top(6)
        .margin_bottom(4)
        .build();

    let sidebar_body = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .vexpand(true)
        .build();
    sidebar_body.append(&scrolled);
    sidebar_body.append(&settings_sep);
    sidebar_body.append(&settings_list);

    let toolbar = adw::ToolbarView::new();
    let header = adw::HeaderBar::builder()
        .title_widget(&adw::WindowTitle::new("Parch Gamehub", "Linux Gaming Hub"))
        .build();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&sidebar_body));

    (
        toolbar.upcast(),
        list,
        groups_list,
        settings_list,
        add_group_btn,
        header,
    )
}

pub fn create(app: &adw::Application) -> adw::ApplicationWindow {
    ensure_app_css();
    let content_stack = gtk::Stack::builder()
        .transition_type(gtk::StackTransitionType::Crossfade)
        .transition_duration(150)
        .hhomogeneous(false)
        .vexpand(true)
        .build();

    let config = Rc::new(AppConfig::new());
    let library = Rc::new(RefCell::new(GameLibrary::load()));
    let (sidebar, sidebar_list, groups_list, settings_list, add_group_btn, sidebar_header) =
        sidebar_page();

    type GroupChangedSlot = Rc<RefCell<Option<Rc<dyn Fn()>>>>;
    let on_groups_changed_slot: GroupChangedSlot = Rc::new(RefCell::new(None));
    let on_groups_changed: Rc<dyn Fn()> = {
        let gl = groups_list.clone();
        let lib = library.clone();
        let slot = on_groups_changed_slot.clone();
        Rc::new(move || {
            if let Some(cb) = slot.borrow().as_ref() {
                rebuild_groups_list(&gl, &lib, cb);
            }
        })
    };
    *on_groups_changed_slot.borrow_mut() = Some(on_groups_changed.clone());
    (on_groups_changed)();

    // Desktop view: collapsible sidebar on big screens (> 720px)
    let desktop_split = adw::OverlaySplitView::builder()
        .sidebar(&sidebar)
        .content(&content_stack)
        .show_sidebar(config.show_sidebar())
        .collapsed(false)
        .build();

    // Mobile view: NavigationSplitView on small screens (<= 640px)
    let mobile_sidebar_page = adw::NavigationPage::builder()
        .child(&gtk::Box::new(gtk::Orientation::Vertical, 0))
        .title("Sidebar")
        .build();
    let mobile_content_page = adw::NavigationPage::builder()
        .child(&gtk::Box::new(gtk::Orientation::Vertical, 0))
        .title("Gamehub")
        .build();
    let mobile_split = adw::NavigationSplitView::builder()
        .sidebar(&mobile_sidebar_page)
        .content(&mobile_content_page)
        .build();

    let root_stack = adw::ViewStack::builder().hhomogeneous(false).build();
    root_stack.add_named(&desktop_split, Some("desktop"));
    root_stack.add_named(&mobile_split, Some("mobile"));
    root_stack.set_visible_child_name("desktop");

    // Move sidebar & content cleanly between desktop and mobile layouts at 640px
    {
        let config = config.clone();
        let sidebar = sidebar.clone();
        let content_stack = content_stack.clone();
        let desktop_split = desktop_split.clone();
        let mobile_sidebar_page = mobile_sidebar_page.clone();
        let mobile_content_page = mobile_content_page.clone();
        let root_stack = root_stack.clone();
        mobile_split.connect_collapsed_notify(move |split| {
            if split.is_collapsed() {
                desktop_split.set_collapsed(true);
                desktop_split.set_sidebar(gtk::Widget::NONE);
                desktop_split.set_content(gtk::Widget::NONE);
                mobile_sidebar_page.set_child(Some(&sidebar));
                mobile_content_page.set_child(Some(&content_stack));
                split.set_show_content(true);
                root_stack.set_visible_child_name("mobile");
            } else {
                mobile_sidebar_page.set_child(gtk::Widget::NONE);
                mobile_content_page.set_child(gtk::Widget::NONE);
                desktop_split.set_collapsed(false);
                desktop_split.set_sidebar(Some(&sidebar));
                desktop_split.set_content(Some(&content_stack));
                desktop_split.set_show_sidebar(config.show_sidebar());
                root_stack.set_visible_child_name("desktop");
            }
        });
    }

    {
        let config = config.clone();
        let mobile_split = mobile_split.clone();
        desktop_split.connect_show_sidebar_notify(move |split| {
            if !mobile_split.is_collapsed() {
                config.set_show_sidebar(split.shows_sidebar());
            }
        });
    }

    // The Games page manages its own header bars (library + pushed detail),
    // every other page gets a generic one.
    let (games, games_flowbox, games_add_content, games_handle) = pages::games::new(
        &content_sidebar_toggle_button(&desktop_split, &mobile_split),
        library.clone(),
        on_groups_changed.clone(),
    );
    content_stack.add_named(&games, Some("games"));

    // Place the sidebar toggle button at the far top-left corner of the sidebar header.
    sidebar_header.pack_start(&sidebar_toggle_button(&desktop_split, &mobile_split));

    let dashboard = pages::dashboard::new(Some(content_stack.clone()));
    content_stack.add_named(
        &page_container("Dashboard", &dashboard, &desktop_split, &mobile_split),
        Some("dashboard"),
    );
    let proton = pages::proton::new();
    content_stack.add_named(
        &page_container("Proton Tools", &proton, &desktop_split, &mobile_split),
        Some("proton"),
    );
    let compat = pages::compat::new();
    content_stack.add_named(
        &page_container("Compatibility", &compat, &desktop_split, &mobile_split),
        Some("compatibility"),
    );
    let steam_session = pages::steam_session::new();
    content_stack.add_named(
        &page_container("Steam Session", &steam_session, &desktop_split, &mobile_split),
        Some("steam-session"),
    );
    let tools = pages::tools::new();
    content_stack.add_named(
        &page_container("Tools", &tools, &desktop_split, &mobile_split),
        Some("tools"),
    );
    let settings = pages::settings::new();
    content_stack.add_named(
        &page_container("Settings", &settings, &desktop_split, &mobile_split),
        Some("settings"),
    );

    // --- Add Group button ------------------------------------------------------
    {
        let lib = library.clone();
        let on_changed = on_groups_changed.clone();
        let gh = games_handle.clone();
        let on_created: Rc<dyn Fn()> = Rc::new(move || {
            (on_changed)();
            gh.refresh_groups();
        });
        add_group_btn.connect_clicked(move |btn| {
            if let Some(window) = btn.root().and_downcast_ref::<gtk::Window>() {
                show_group_dialog(window, lib.clone(), None, on_created.clone());
            }
        });
    }

    // --- Sidebar navigation across main list, groups list, and settings list ---
    {
        let mobile_split_for_nav = mobile_split.clone();
        let stack_for_sidebar = content_stack.clone();
        let settings_unselect = settings_list.clone();
        let groups_unselect = groups_list.clone();
        let gh = games_handle.clone();
        sidebar_list.connect_row_activated(move |_, row| {
            settings_unselect.unselect_all();
            groups_unselect.unselect_all();
            let target = row.widget_name();
            if target == "games" {
                gh.set_group_filter(None);
            }
            stack_for_sidebar.set_visible_child_name(&target);
            mobile_split_for_nav.set_show_content(true);
        });
    }
    {
        let mobile_split_for_nav = mobile_split.clone();
        let stack_for_sidebar = content_stack.clone();
        let main_unselect = sidebar_list.clone();
        let settings_unselect = settings_list.clone();
        let gh = games_handle.clone();
        groups_list.connect_row_activated(move |_, row| {
            let gid = row.widget_name().to_string();
            if gid.is_empty() {
                return;
            }
            main_unselect.unselect_all();
            settings_unselect.unselect_all();
            gh.set_group_filter(Some(gid));
            stack_for_sidebar.set_visible_child_name("games");
            mobile_split_for_nav.set_show_content(true);
        });
    }
    {
        let mobile_split_for_nav = mobile_split.clone();
        let stack_for_sidebar = content_stack.clone();
        let main_unselect = sidebar_list.clone();
        let groups_unselect = groups_list.clone();
        settings_list.connect_row_activated(move |_, row| {
            main_unselect.unselect_all();
            groups_unselect.unselect_all();
            stack_for_sidebar.set_visible_child_name(&row.widget_name());
            mobile_split_for_nav.set_show_content(true);
        });
    }

    // --- Keyboard shortcuts: Ctrl+1..7 switches pages, Ctrl+/ toggles sidebar, Ctrl+W closes
    let actions = gio::SimpleActionGroup::new();
    for (idx, (name, _, _)) in NAV_ITEMS.iter().enumerate() {
        let action = gio::SimpleAction::new(&format!("goto-{}", name), None);
        let stack = content_stack.clone();
        let list = sidebar_list.clone();
        let g_list = groups_list.clone();
        let s_list = settings_list.clone();
        let mobile_cb = mobile_split.clone();
        let gh = games_handle.clone();
        let target = name.to_string();
        action.connect_activate(move |_, _| {
            g_list.unselect_all();
            if target == "games" {
                gh.set_group_filter(None);
            }
            stack.set_visible_child_name(&target);
            if target == "settings" {
                list.unselect_all();
                if let Some(row) = s_list.first_child().and_downcast::<gtk::ListBoxRow>() {
                    s_list.select_row(Some(&row));
                }
            } else {
                s_list.unselect_all();
                let mut child = list.first_child();
                while let Some(widget) = child {
                    child = widget.next_sibling();
                    if let Some(row) = widget.downcast_ref::<gtk::ListBoxRow>() {
                        if row.widget_name() == target.as_str() {
                            list.select_row(Some(row));
                        }
                    }
                }
            }
            mobile_cb.set_show_content(true);
        });
        actions.add_action(&action);
        app.set_accels_for_action(
            &format!("win.goto-{}", name),
            &[&format!("<primary>{}", idx + 1)],
        );
    }

    let toggle_sidebar_action = gio::SimpleAction::new("toggle-sidebar", None);
    let desktop_toggle = desktop_split.clone();
    let mobile_toggle = mobile_split.clone();
    toggle_sidebar_action.connect_activate(move |_, _| {
        if !mobile_toggle.is_collapsed() {
            desktop_toggle.set_show_sidebar(!desktop_toggle.shows_sidebar());
        }
    });
    actions.add_action(&toggle_sidebar_action);
    app.set_accels_for_action("win.toggle-sidebar", &["<primary>slash"]);

    let close_action = gio::SimpleAction::new("close", None);
    actions.add_action(&close_action);
    app.set_accels_for_action("win.close", &["<primary>w"]);

    let menu_button = gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .tooltip_text("Main Menu")
        .build();

    let menu = gio::Menu::new();
    menu.append(Some("About Gamehub"), Some("app.about"));
    menu.append(Some("Keyboard Shortcuts"), Some("app.shortcuts"));
    menu_button.set_menu_model(Some(&menu));

    // The menu button lives in the sidebar header so it is always reachable.
    sidebar_header.pack_end(&menu_button);

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .default_width(1000)
        .default_height(700)
        .title("Parch Linux Gamehub")
        .content(&root_stack)
        .build();

    window.insert_action_group("win", Some(&actions));

    let win_weak = window.downgrade();
    close_action.connect_activate(move |_, _| {
        if let Some(win) = win_weak.upgrade() {
            win.close();
        }
    });

    if let Ok(cond) = adw::BreakpointCondition::parse("max-width: 640px") {
        let breakpoint = adw::Breakpoint::new(cond);
        breakpoint.add_setter(&mobile_split, "collapsed", Some(&true.to_value()));
        window.add_breakpoint(breakpoint);
    }

    if let Ok(cond) = adw::BreakpointCondition::parse("max-width: 490px") {
        let breakpoint = adw::Breakpoint::new(cond);
        breakpoint.add_setter(&mobile_split, "collapsed", Some(&true.to_value()));
        breakpoint.add_setter(
            &games_flowbox,
            "min-children-per-line",
            Some(&1u32.to_value()),
        );
        breakpoint.add_setter(
            &games_flowbox,
            "max-children-per-line",
            Some(&1u32.to_value()),
        );
        breakpoint.add_setter(&games_add_content, "label", Some(&"".to_value()));
        window.add_breakpoint(breakpoint);
    }

    let app_weak = app.downgrade();
    window.connect_close_request(move |_| {
        if let Some(app) = app_weak.upgrade() {
            app.quit();
        }
        glib::Propagation::Proceed
    });

    window
}
