use std::cell::RefCell;

use gio::prelude::SettingsExt;
use gio::Settings;

const SETTINGS_SCHEMA: &str = "com.parchlinux.gamehub";

pub struct AppConfig {
    settings: RefCell<Settings>,
}

impl AppConfig {
    pub fn new() -> Self {
        let settings = Settings::new(SETTINGS_SCHEMA);
        Self {
            settings: RefCell::new(settings),
        }
    }

    pub fn performance_cpu_governor(&self) -> bool {
        self.settings.borrow().boolean("performance-cpu-governor")
    }

    pub fn set_performance_cpu_governor(&self, value: bool) {
        self.settings.borrow().set_boolean("performance-cpu-governor", value).ok();
    }

    pub fn gaming_kernel_parameters(&self) -> bool {
        self.settings.borrow().boolean("gaming-kernel-parameters")
    }

    pub fn set_gaming_kernel_parameters(&self, value: bool) {
        self.settings.borrow().set_boolean("gaming-kernel-parameters", value).ok();
    }

    pub fn esync_fsync(&self) -> bool {
        self.settings.borrow().boolean("esync-fsync")
    }

    pub fn set_esync_fsync(&self, value: bool) {
        self.settings.borrow().set_boolean("esync-fsync", value).ok();
    }

    pub fn welcome_banner_dismissed(&self) -> bool {
        self.settings.borrow().boolean("welcome-banner-dismissed")
    }

    pub fn set_welcome_banner_dismissed(&self, value: bool) {
        self.settings.borrow().set_boolean("welcome-banner-dismissed", value).ok();
    }

    pub fn show_sidebar(&self) -> bool {
        self.settings.borrow().boolean("show-sidebar")
    }

    pub fn set_show_sidebar(&self, value: bool) {
        self.settings.borrow().set_boolean("show-sidebar", value).ok();
    }

    pub fn default_proton(&self) -> String {
        self.settings.borrow().string("default-proton").to_string()
    }

    pub fn set_default_proton(&self, value: &str) {
        self.settings.borrow().set_string("default-proton", value).ok();
    }

    pub fn default_gamemode(&self) -> bool {
        self.settings.borrow().boolean("default-gamemode")
    }

    pub fn set_default_gamemode(&self, value: bool) {
        self.settings.borrow().set_boolean("default-gamemode", value).ok();
    }

    pub fn default_mangohud(&self) -> bool {
        self.settings.borrow().boolean("default-mangohud")
    }

    pub fn set_default_mangohud(&self, value: bool) {
        self.settings.borrow().set_boolean("default-mangohud", value).ok();
    }

    pub fn enable_fsr(&self) -> bool {
        self.settings.borrow().boolean("enable-fsr")
    }

    pub fn set_enable_fsr(&self, value: bool) {
        self.settings.borrow().set_boolean("enable-fsr", value).ok();
    }

    pub fn enable_wayland_proton(&self) -> bool {
        self.settings.borrow().boolean("enable-wayland-proton")
    }

    pub fn set_enable_wayland_proton(&self, value: bool) {
        self.settings.borrow().set_boolean("enable-wayland-proton", value).ok();
    }

    pub fn color_scheme(&self) -> String {
        self.settings.borrow().string("color-scheme").to_string()
    }

    pub fn set_color_scheme(&self, value: &str) {
        self.settings.borrow().set_string("color-scheme", value).ok();
    }

    pub fn auto_import_games(&self) -> bool {
        self.settings.borrow().boolean("auto-import-games")
    }

    pub fn set_auto_import_games(&self, value: bool) {
        self.settings.borrow().set_boolean("auto-import-games", value).ok();
    }
}
