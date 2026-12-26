use std::path::PathBuf;
use std::process::Command;

use adw::prelude::*;

use crate::modules::pacman::PacmanManager;
use crate::ui::dialogs::terminal;

fn status_badge(label: &str) -> gtk::Box {
    let box_ = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(6)
        .valign(gtk::Align::Center)
        .build();
    let icon = gtk::Image::from_icon_name("emblem-ok-symbolic");
    icon.add_css_class("success");
    let text = gtk::Label::builder()
        .label(label)
        .css_classes(["success", "caption", "heading"])
        .build();
    box_.append(&icon);
    box_.append(&text);
    box_
}

fn autostart_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join(".config/autostart/steam-bigpicture.desktop")
}

fn steam_user_exists() -> bool {
    Command::new("id")
        .arg("steam")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn new() -> gtk::Box {
    let pacman = PacmanManager::new();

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

    // Steam Gaming Session section
    let session_group = adw::PreferencesGroup::builder()
        .title("Create Gaming Session")
        .description("Set up a dedicated Steam gaming session on Parch Linux")
        .build();

    // Install Steam
    let steam_installed = pacman.is_installed("steam");
    let steam_row = adw::ActionRow::builder()
        .title(if steam_installed { "Steam" } else { "Install Steam" })
        .subtitle(if steam_installed {
            "Steam is installed"
        } else {
            "Installs Steam and Steam Native Runtime"
        })
        .build();
    let steam_badge = status_badge("Installed");
    steam_badge.set_visible(steam_installed);
    let install_steam_btn = gtk::Button::builder()
        .label("Install")
        .css_classes(["suggested-action"])
        .valign(gtk::Align::Center)
        .visible(!steam_installed)
        .build();
    {
        let row_cb = steam_row.clone();
        let btn_cb = install_steam_btn.clone();
        let badge_cb = steam_badge.clone();
        install_steam_btn.connect_clicked(move |btn| {
            if let Some(root) = btn.root() {
                if let Some(window) = root.downcast_ref::<gtk::Window>() {
                    let row_done = row_cb.clone();
                    let btn_done = btn_cb.clone();
                    let badge_done = badge_cb.clone();
                    terminal::show(
                        window,
                        "Install Steam",
                        "pkexec pacman -S --noconfirm steam steam-native-runtime",
                        Some(Box::new(move |_| {
                            if PacmanManager::new().is_installed("steam") {
                                row_done.set_title("Steam");
                                row_done.set_subtitle("Steam is installed");
                                btn_done.set_visible(false);
                                badge_done.set_visible(true);
                            }
                        })),
                    );
                }
            }
        });
    }
    steam_row.add_suffix(&steam_badge);
    steam_row.add_suffix(&install_steam_btn);
    session_group.add(&steam_row);

    // Install Gamescope
    let gamescope_installed = pacman.is_installed("gamescope");
    let gamescope_row = adw::ActionRow::builder()
        .title(if gamescope_installed { "Gamescope" } else { "Install Gamescope" })
        .subtitle(if gamescope_installed {
            "Gamescope is installed"
        } else {
            "Micro-compositor for gamescope session (gaming-focused Wayland compositor)"
        })
        .build();
    let gamescope_badge = status_badge("Installed");
    gamescope_badge.set_visible(gamescope_installed);
    let install_gamescope_btn = gtk::Button::builder()
        .label("Install")
        .css_classes(["suggested-action"])
        .valign(gtk::Align::Center)
        .visible(!gamescope_installed)
        .build();
    {
        let row_cb = gamescope_row.clone();
        let btn_cb = install_gamescope_btn.clone();
        let badge_cb = gamescope_badge.clone();
        install_gamescope_btn.connect_clicked(move |btn| {
            if let Some(root) = btn.root() {
                if let Some(window) = root.downcast_ref::<gtk::Window>() {
                    let row_done = row_cb.clone();
                    let btn_done = btn_cb.clone();
                    let badge_done = badge_cb.clone();
                    terminal::show(
                        window,
                        "Install Gamescope",
                        "pkexec pacman -S --noconfirm gamescope",
                        Some(Box::new(move |_| {
                            if PacmanManager::new().is_installed("gamescope") {
                                row_done.set_title("Gamescope");
                                row_done.set_subtitle("Gamescope is installed");
                                btn_done.set_visible(false);
                                badge_done.set_visible(true);
                            }
                        })),
                    );
                }
            }
        });
    }
    gamescope_row.add_suffix(&gamescope_badge);
    gamescope_row.add_suffix(&install_gamescope_btn);
    session_group.add(&gamescope_row);

    // Create dedicated gaming user
    let user_exists = steam_user_exists();
    let user_row = adw::ActionRow::builder()
        .title(if user_exists { "Gaming User (steam)" } else { "Create Gaming User (steam)" })
        .subtitle(if user_exists {
            "User 'steam' already exists"
        } else {
            "Creates a dedicated 'steam' user with auto-login for gaming mode"
        })
        .build();
    let user_badge = status_badge("Created");
    user_badge.set_visible(user_exists);
    let create_user_btn = gtk::Button::builder()
        .label("Create")
        .css_classes(["suggested-action"])
        .valign(gtk::Align::Center)
        .visible(!user_exists)
        .build();
    {
        let row_cb = user_row.clone();
        let btn_cb = create_user_btn.clone();
        let badge_cb = user_badge.clone();
        create_user_btn.connect_clicked(move |btn| {
            if let Some(root) = btn.root() {
                if let Some(window) = root.downcast_ref::<gtk::Window>() {
                    let row_done = row_cb.clone();
                    let btn_done = btn_cb.clone();
                    let badge_done = badge_cb.clone();
                    let cmd = "if ! id steam &>/dev/null; then \
                               pkexec useradd -m -G wheel -s /bin/bash steam && \
                               echo 'Created user: steam' && \
                               echo 'Set a password with: sudo passwd steam'; \
                               else echo 'User steam already exists'; fi";
                    terminal::show(
                        window,
                        "Create Gaming User",
                        cmd,
                        Some(Box::new(move |_| {
                            if steam_user_exists() {
                                row_done.set_title("Gaming User (steam)");
                                row_done.set_subtitle("User 'steam' already exists");
                                btn_done.set_visible(false);
                                badge_done.set_visible(true);
                            }
                        })),
                    );
                }
            }
        });
    }
    user_row.add_suffix(&user_badge);
    user_row.add_suffix(&create_user_btn);
    session_group.add(&user_row);

    // Steam auto-start (Big Picture)
    let autostart_enabled = autostart_path().is_file();
    let autostart_row = adw::ActionRow::builder()
        .title("Steam Auto-Start (Big Picture Mode)")
        .subtitle(if autostart_enabled {
            "Auto-start is enabled for Steam Big Picture"
        } else {
            "Creates an autostart entry so Steam launches in Big Picture on login"
        })
        .build();
    let autostart_badge = status_badge("Enabled");
    autostart_badge.set_visible(autostart_enabled);
    let autostart_btn = gtk::Button::builder()
        .label("Enable")
        .css_classes(["suggested-action"])
        .valign(gtk::Align::Center)
        .visible(!autostart_enabled)
        .build();
    {
        let row_cb = autostart_row.clone();
        let btn_cb = autostart_btn.clone();
        let badge_cb = autostart_badge.clone();
        autostart_btn.connect_clicked(move |btn| {
            if let Some(root) = btn.root() {
                if let Some(window) = root.downcast_ref::<gtk::Window>() {
                    let row_done = row_cb.clone();
                    let btn_done = btn_cb.clone();
                    let badge_done = badge_cb.clone();
                    let cmd = r#"mkdir -p ~/.config/autostart && cat > ~/.config/autostart/steam-bigpicture.desktop << 'EOF'
[Desktop Entry]
Type=Application
Name=Steam Big Picture
Exec=/usr/bin/steam -silent -bigpicture
X-GNOME-Autostart-enabled=true
EOF
echo 'Steam autostart configured'"#;
                    terminal::show(
                        window,
                        "Enable Steam Auto-Start",
                        cmd,
                        Some(Box::new(move |_| {
                            if autostart_path().is_file() {
                                row_done.set_subtitle("Auto-start is enabled for Steam Big Picture");
                                btn_done.set_visible(false);
                                badge_done.set_visible(true);
                            }
                        })),
                    );
                }
            }
        });
    }
    autostart_row.add_suffix(&autostart_badge);
    autostart_row.add_suffix(&autostart_btn);
    session_group.add(&autostart_row);

    // Gaming optimizations
    let opt_installed = pacman.is_installed("gamemode")
        && pacman.is_installed("mangohud")
        && pacman.is_installed("goverlay");
    let optimize_row = adw::ActionRow::builder()
        .title("Gaming Optimizations")
        .subtitle(if opt_installed {
            "GameMode, MangoHud, and GOverlay are installed"
        } else {
            "Install GameMode, MangoHud, and performance tweaks"
        })
        .build();
    let opt_badge = status_badge("Installed");
    opt_badge.set_visible(opt_installed);
    let optimize_btn = gtk::Button::builder()
        .label("Optimize")
        .css_classes(["suggested-action"])
        .valign(gtk::Align::Center)
        .visible(!opt_installed)
        .build();
    {
        let row_cb = optimize_row.clone();
        let btn_cb = optimize_btn.clone();
        let badge_cb = opt_badge.clone();
        optimize_btn.connect_clicked(move |btn| {
            if let Some(root) = btn.root() {
                if let Some(window) = root.downcast_ref::<gtk::Window>() {
                    let row_done = row_cb.clone();
                    let btn_done = btn_cb.clone();
                    let badge_done = badge_cb.clone();
                    terminal::show(
                        window,
                        "Gaming Optimizations",
                        "pkexec pacman -S --noconfirm mangohud gamemode lib32-gamemode goverlay",
                        Some(Box::new(move |_| {
                            let pm = PacmanManager::new();
                            if pm.is_installed("gamemode")
                                && pm.is_installed("mangohud")
                                && pm.is_installed("goverlay")
                            {
                                row_done.set_subtitle("GameMode, MangoHud, and GOverlay are installed");
                                btn_done.set_visible(false);
                                badge_done.set_visible(true);
                            }
                        })),
                    );
                }
            }
        });
    }
    optimize_row.add_suffix(&opt_badge);
    optimize_row.add_suffix(&optimize_btn);
    session_group.add(&optimize_row);

    content.append(&session_group);

    // info section
    let info_group = adw::PreferencesGroup::builder()
        .title("About Gaming Session")
        .description("A dedicated Steam gaming session creates an optimized environment for gaming on Parch Linux")
        .build();

    let info_row = adw::ActionRow::builder()
        .title("What this does")
        .subtitle(
            "Creates a dedicated 'steam' user, installs gaming packages, \
             configures auto-login and Steam Big Picture auto-start, \
             and applies performance tweaks for the best gaming experience."
        )
        .subtitle_lines(0)
        .build();
    info_group.add(&info_row);

    let gpu_row = adw::ActionRow::builder()
        .title("GPU Drivers")
        .subtitle("Make sure your GPU drivers are installed (mesa, nvidia-dkms, or amdgpu)")
        .subtitle_lines(0)
        .build();
    info_group.add(&gpu_row);

    content.append(&info_group);

    clamp.set_child(Some(&content));
    scroll.set_child(Some(&clamp));

    let container = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .build();
    container.append(&scroll);
    container
}
