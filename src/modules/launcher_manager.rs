pub fn apply_locale(cmd: &mut std::process::Command) {
    if let Ok(val) = std::env::var("LANG") {
        cmd.env("LANG", val);
    }
    if let Ok(val) = std::env::var("LANGUAGE") {
        let primary = val.split(':').next().filter(|s| !s.is_empty());
        if let Some(primary) = primary {
            cmd.env("LANGUAGE", primary);
        } else {
            cmd.env_remove("LANGUAGE");
        }
    }
    if let Ok(val) = std::env::var("LC_MESSAGES") {
        cmd.env("LC_MESSAGES", val);
    }
}
