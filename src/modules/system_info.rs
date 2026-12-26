use std::process::Command;
use crate::modules::pacman::PacmanManager;

pub struct SystemInfo;

#[derive(Debug, Clone, Default)]
pub struct SystemStatus {
    pub kernel: String,
    pub gpu: String,
    pub driver: String,
    pub vulkan_supported: bool,
    pub chaotic_aur_installed: bool,
    pub kernel_manager_installed: bool,
    pub pastor_installed: bool,
    pub mirrorman_installed: bool,
}

impl SystemInfo {
    pub fn new() -> Self {
        Self
    }

    pub fn get_kernel_info(&self) -> String {
        Command::new("uname")
            .arg("-r")
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_else(|| "Linux (unknown)".to_string())
    }

    pub fn get_gpu_info(&self) -> String {
        Command::new("lspci")
            .output()
            .ok()
            .and_then(|o| {
                let stdout = String::from_utf8_lossy(&o.stdout);
                stdout
                    .lines()
                    .find(|line| line.contains("VGA") || line.contains("3D"))
                    .and_then(|line| line.split_once(':').map(|(_, s)| s.trim().to_string()))
            })
            .unwrap_or_else(|| "No GPU detected".to_string())
    }

    pub fn get_driver_info(&self) -> String {
        Command::new("glxinfo")
            .output()
            .ok()
            .and_then(|o| {
                let stdout = String::from_utf8_lossy(&o.stdout);
                stdout
                    .lines()
                    .find(|line| line.contains("OpenGL renderer string"))
                    .and_then(|line| line.split_once(':').map(|(_, s)| s.trim().to_string()))
            })
            .unwrap_or_else(|| "Error detecting driver (install mesa-utils?)".to_string())
    }

    pub fn check_vulkan(&self) -> bool {
        Command::new("vulkaninfo")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    pub fn check_chaotic_aur(&self) -> bool {
        PacmanManager::new().check_chaotic_aur()
    }

    pub fn check_kernel_manager(&self) -> bool {
        Command::new("which")
            .arg("parch-kernel-manager")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    pub fn check_pastor(&self) -> bool {
        Command::new("which")
            .arg("pastor")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    pub fn check_mirrorman(&self) -> bool {
        Command::new("which")
            .arg("mirrorman")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    pub fn gather_all(&self) -> SystemStatus {
        SystemStatus {
            kernel: self.get_kernel_info(),
            gpu: self.get_gpu_info(),
            driver: self.get_driver_info(),
            vulkan_supported: self.check_vulkan(),
            chaotic_aur_installed: self.check_chaotic_aur(),
            kernel_manager_installed: self.check_kernel_manager(),
            pastor_installed: self.check_pastor(),
            mirrorman_installed: self.check_mirrorman(),
        }
    }
}
