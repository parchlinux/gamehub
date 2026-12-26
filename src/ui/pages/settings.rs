use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use crate::config::AppConfig;
use crate::modules::game_library::data_dir;
use crate::modules::game_runner::GameRunner;
use crate::ui::dialogs::terminal;

pub fn new() -> gtk::Box {
    let config = Rc::new(AppConfig::new());
    let toast_overlay = adw::ToastOverlay::new();

    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build();

    let clamp = adw::Clamp::builder()
        .maximum_size(800)
        .tightening_threshold(600)
        .build();

    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(24)
        .margin_top(24)
        .margin_bottom(24)
        .margin_start(12)
        .margin_end(12)
        .build();

    // --- Library -------------------------------------------------------------
    let library_group = adw::PreferencesGroup::builder()
        .title("Library")
        .build();

    let auto_import_row = adw::SwitchRow::builder()
        .title("Auto-import installed games")
        .subtitle("Automatically detect Steam, Heroic, and native Linux games on startup")
        .active(config.auto_import_games())
        .build();
    {
        let cfg = Rc::clone(&config);
        auto_import_row.connect_active_notify(move |row| {
            cfg.set_auto_import_games(row.is_active());
        });
    }
    library_group.add(&auto_import_row);
    content.append(&library_group);

    // --- Proton & Launch Defaults --------------------------------------------
    let defaults_group = adw::PreferencesGroup::builder()
        .title("Proton & Launch Defaults")
        .description("Default compatibility layer and runtime flags applied when launching games")
        .build();

    let protons = GameRunner::list_installed_protons();
    let mut proton_labels = vec!["Automatic (umu-managed)".to_string()];
    let mut proton_values = vec!["".to_string()];
    for p in &protons {
        proton_labels.push(p.version.clone());
        proton_values.push(p.version.clone());
    }
    let proton_model = gtk::StringList::new(
        &proton_labels.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
    );
    let default_proton_row = adw::ComboRow::builder()
        .title("Default Proton Version")
        .subtitle("Used for games without a specific Proton version selected")
        .model(&proton_model)
        .build();
    let saved_proton = config.default_proton();
    if let Some(idx) = proton_values.iter().position(|v| v == &saved_proton) {
        default_proton_row.set_selected(idx as u32);
    }
    {
        let cfg = Rc::clone(&config);
        default_proton_row.connect_selected_notify(move |row| {
            if let Some(val) = proton_values.get(row.selected() as usize) {
                cfg.set_default_proton(val);
            }
        });
    }
    defaults_group.add(&default_proton_row);

    let gamemode_row = adw::SwitchRow::builder()
        .title("Enable GameMode by default")
        .subtitle("Run games with gamemoderun for CPU and I/O priority boosts")
        .active(config.default_gamemode())
        .build();
    {
        let cfg = Rc::clone(&config);
        gamemode_row.connect_active_notify(move |row| {
            cfg.set_default_gamemode(row.is_active());
        });
    }
    defaults_group.add(&gamemode_row);

    let mangohud_row = adw::SwitchRow::builder()
        .title("Enable MangoHud overlay")
        .subtitle("Show FPS, frame-time, and hardware stats (MANGOHUD=1)")
        .active(config.default_mangohud())
        .build();
    {
        let cfg = Rc::clone(&config);
        mangohud_row.connect_active_notify(move |row| {
            cfg.set_default_mangohud(row.is_active());
        });
    }
    defaults_group.add(&mangohud_row);

    let fsr_row = adw::SwitchRow::builder()
        .title("Enable Proton FSR upscaling")
        .subtitle("Enable AMD FidelityFX Super Resolution for fullscreen games (WINE_FULLSCREEN_FSR=1)")
        .active(config.enable_fsr())
        .build();
    {
        let cfg = Rc::clone(&config);
        fsr_row.connect_active_notify(move |row| {
            cfg.set_enable_fsr(row.is_active());
        });
    }
    defaults_group.add(&fsr_row);

    let wayland_row = adw::SwitchRow::builder()
        .title("Prefer native Wayland in Proton")
        .subtitle("Enable experimental Wayland driver (PROTON_ENABLE_WAYLAND=1)")
        .active(config.enable_wayland_proton())
        .build();
    {
        let cfg = Rc::clone(&config);
        wayland_row.connect_active_notify(move |row| {
            cfg.set_enable_wayland_proton(row.is_active());
        });
    }
    defaults_group.add(&wayland_row);

    content.append(&defaults_group);

    // --- Appearance ----------------------------------------------------------
    let appearance_group = adw::PreferencesGroup::builder()
        .title("Appearance")
        .build();

    let theme_model = gtk::StringList::new(&["Follow System", "Dark", "Light"]);
    let theme_row = adw::ComboRow::builder()
        .title("Theme")
        .subtitle("Choose the color scheme for Parch Gamehub")
        .model(&theme_model)
        .build();
    let initial_theme = match config.color_scheme().as_str() {
        "dark" => 1,
        "light" => 2,
        _ => 0,
    };
    theme_row.set_selected(initial_theme);
    {
        let cfg = Rc::clone(&config);
        theme_row.connect_selected_notify(move |row| {
            let (key, scheme) = match row.selected() {
                1 => ("dark", adw::ColorScheme::ForceDark),
                2 => ("light", adw::ColorScheme::ForceLight),
                _ => ("default", adw::ColorScheme::Default),
            };
            cfg.set_color_scheme(key);
            adw::StyleManager::default().set_color_scheme(scheme);
        });
    }
    appearance_group.add(&theme_row);
    content.append(&appearance_group);

    // --- Gaming Optimizations ------------------------------------------------
    let tweaks_group = adw::PreferencesGroup::builder()
        .title("Gaming Optimizations")
        .description("System tweaks for better gaming performance")
        .build();

    // CPU Governor
    let governor_row = adw::ActionRow::builder()
        .title("Performance CPU Governor")
        .subtitle("Set CPU to performance mode for gaming")
        .build();
    let governor_switch = gtk::Switch::builder()
        .valign(gtk::Align::Center)
        .active(config.performance_cpu_governor())
        .build();
    {
        let governor_config = Rc::clone(&config);
        let reverting = Rc::new(std::cell::Cell::new(false));
        governor_switch.connect_state_set(move |switch, state| {
            if reverting.get() {
                return glib::Propagation::Proceed;
            }
            if let Some(window) = switch.root().and_then(|r| r.downcast_ref::<gtk::Window>().cloned()) {
                let cmd = if state {
                    "pkexec bash -c 'echo performance | tee /sys/devices/system/cpu/cpu*/cpufreq/scaling_governor'"
                } else {
                    "pkexec bash -c 'echo powersave | tee /sys/devices/system/cpu/cpu*/cpufreq/scaling_governor'"
                };
                let cfg = Rc::clone(&governor_config);
                let sw = switch.clone();
                let rev = Rc::clone(&reverting);
                terminal::show(
                    &window,
                    "CPU Governor",
                    cmd,
                    Some(Box::new(move |success| {
                        if success {
                            cfg.set_performance_cpu_governor(state);
                            sw.set_state(state);
                        } else {
                            rev.set(true);
                            sw.set_active(!state);
                            sw.set_state(!state);
                            rev.set(false);
                        }
                    })),
                );
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
    }
    governor_row.add_suffix(&governor_switch);
    governor_row.set_activatable_widget(Some(&governor_switch));
    tweaks_group.add(&governor_row);

    // Kernel Parameters
    let kernel_row = adw::ActionRow::builder()
        .title("Gaming Kernel Parameters")
        .subtitle("Apply recommended kernel parameters")
        .build();
    let kernel_switch = gtk::Switch::builder()
        .valign(gtk::Align::Center)
        .active(config.gaming_kernel_parameters())
        .build();
    {
        let kernel_config = Rc::clone(&config);
        let reverting = Rc::new(std::cell::Cell::new(false));
        kernel_switch.connect_state_set(move |switch, state| {
            if reverting.get() {
                return glib::Propagation::Proceed;
            }
            if state {
                if let Some(window) = switch.root().and_then(|r| r.downcast_ref::<gtk::Window>().cloned()) {
                    let cmd = "pkexec bash -c 'sysctl -w vm.max_map_count=2147483642 && echo vm.max_map_count=2147483642 > /etc/sysctl.d/99-gaming.conf'";
                    let cfg = Rc::clone(&kernel_config);
                    let sw = switch.clone();
                    let rev = Rc::clone(&reverting);
                    terminal::show(
                        &window,
                        "Gaming Kernel Parameters",
                        cmd,
                        Some(Box::new(move |success| {
                            if success {
                                cfg.set_gaming_kernel_parameters(true);
                                sw.set_state(true);
                            } else {
                                rev.set(true);
                                sw.set_active(false);
                                sw.set_state(false);
                                rev.set(false);
                            }
                        })),
                    );
                    return glib::Propagation::Stop;
                }
            }
            kernel_config.set_gaming_kernel_parameters(state);
            glib::Propagation::Proceed
        });
    }
    kernel_row.add_suffix(&kernel_switch);
    kernel_row.set_activatable_widget(Some(&kernel_switch));
    tweaks_group.add(&kernel_row);

    // Esync/Fsync
    let esync_row = adw::ActionRow::builder()
        .title("Enable Esync/Fsync")
        .subtitle("Improve game performance with sync optimizations")
        .build();
    let esync_switch = gtk::Switch::builder()
        .valign(gtk::Align::Center)
        .active(config.esync_fsync())
        .build();
    {
        let esync_config = Rc::clone(&config);
        let reverting = Rc::new(std::cell::Cell::new(false));
        esync_switch.connect_state_set(move |switch, state| {
            if reverting.get() {
                return glib::Propagation::Proceed;
            }
            if state {
                if let Some(window) = switch.root().and_then(|r| r.downcast_ref::<gtk::Window>().cloned()) {
                    let cmd = "pkexec bash -c 'echo \"* soft nofile 524288\" > /etc/security/limits.d/99-gaming.conf && echo \"* hard nofile 524288\" >> /etc/security/limits.d/99-gaming.conf'";
                    let cfg = Rc::clone(&esync_config);
                    let sw = switch.clone();
                    let rev = Rc::clone(&reverting);
                    terminal::show(
                        &window,
                        "Esync/Fsync Limits",
                        cmd,
                        Some(Box::new(move |success| {
                            if success {
                                cfg.set_esync_fsync(true);
                                sw.set_state(true);
                            } else {
                                rev.set(true);
                                sw.set_active(false);
                                sw.set_state(false);
                                rev.set(false);
                            }
                        })),
                    );
                    return glib::Propagation::Stop;
                }
            }
            esync_config.set_esync_fsync(state);
            glib::Propagation::Proceed
        });
    }
    esync_row.add_suffix(&esync_switch);
    esync_row.set_activatable_widget(Some(&esync_switch));
    tweaks_group.add(&esync_row);

    content.append(&tweaks_group);

    // --- Storage & Maintenance -----------------------------------------------
    let storage_group = adw::PreferencesGroup::builder()
        .title("Storage & Cache")
        .build();

    let open_data_row = adw::ActionRow::builder()
        .title("Open Gamehub Data Folder")
        .subtitle(data_dir().to_string_lossy().to_string())
        .subtitle_lines(0)
        .activatable(true)
        .build();
    open_data_row.add_prefix(&gtk::Image::from_icon_name("folder-open-symbolic"));
    open_data_row.connect_activated(|_| {
        let dir = data_dir();
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
    });
    storage_group.add(&open_data_row);

    let clear_cache_row = adw::ActionRow::builder()
        .title("Clear Cover and Metadata Cache")
        .subtitle("Removes cached Steam cover images and ProtonDB responses")
        .activatable(true)
        .build();
    clear_cache_row.add_prefix(&gtk::Image::from_icon_name("user-trash-symbolic"));
    let clear_btn = gtk::Button::builder()
        .label("Clear")
        .css_classes(["flat"])
        .valign(gtk::Align::Center)
        .build();
    let toast_clear = toast_overlay.clone();
    let do_clear = move || {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        let compat_cache = PathBuf::from(&home).join(".cache/parch-gamehub-compat");
        let _ = std::fs::remove_dir_all(&compat_cache);
        toast_clear.add_toast(adw::Toast::new("Cache cleared"));
    };
    let dc1 = do_clear.clone();
    clear_btn.connect_clicked(move |_| dc1());
    clear_cache_row.connect_activated(move |_| do_clear());
    clear_cache_row.add_suffix(&clear_btn);
    storage_group.add(&clear_cache_row);

    content.append(&storage_group);

    // --- About ---------------------------------------------------------------
    let about_group = adw::PreferencesGroup::builder()
        .title("About")
        .build();

    let app_row = adw::ActionRow::builder()
        .title("Parch Linux Gamehub")
        .subtitle(format!("Version {}", env!("CARGO_PKG_VERSION")))
        .build();
    app_row.add_prefix(&gtk::Image::from_icon_name("applications-games-symbolic"));
    about_group.add(&app_row);

    let credits_row = adw::ActionRow::builder()
        .title("Credits")
        .subtitle("Built for Parch Linux")
        .activatable(true)
        .build();
    credits_row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    credits_row.connect_activated(|_| {
        let _ = std::process::Command::new("xdg-open")
            .arg("https://parchlinux.com")
            .spawn();
    });
    about_group.add(&credits_row);

    content.append(&about_group);

    clamp.set_child(Some(&content));
    scroll.set_child(Some(&clamp));
    toast_overlay.set_child(Some(&scroll));

    let container = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .build();
    container.append(&toast_overlay);
    container
}
