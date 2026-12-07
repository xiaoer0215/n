use std::{env, ffi::OsStr, path::{Path, PathBuf}, process::Command};

fn program(id: &str) -> Option<&'static str> {
    Some(match id {
        "claude_code" => "claude",
        "codex" => "codex",
        "gemini_cli" => "gemini",
        "opencode" => "opencode",
        "openclaw" => "openclaw",
        "pi" => "pi",
        "kimi_code" => "kimi",
        "grok_build" => "grok",
        "copilot_cli" => "copilot",
        "minimax_code" => "mcode",
        "deepseek_harness" => "dsh",
        "codebuddy" => "codebuddy",
        "zcode" => "zcode",
        _ => return None,
    })
}

fn executable(path: &Path) -> bool {
    let Ok(meta) = path.metadata() else { return false };
    if !meta.is_file() { return false }
    #[cfg(unix)] {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))] { true }
}

fn resolve(id: &str, path: &OsStr) -> Option<PathBuf> {
    let name = program(id)?;
    #[cfg(windows)]
    let names = [format!("{name}.exe"), format!("{name}.cmd")];
    #[cfg(not(windows))]
    let names = [name.to_owned()];
    env::split_paths(path).filter(|dir| dir.is_absolute())
        .flat_map(|dir| names.clone().into_iter().map(move |n| dir.join(n)))
        .find(|p| {
            #[cfg(windows)]
            if p.extension().is_some_and(|ext| ext == "cmd")
                && p.to_string_lossy().chars().any(|c| "%!^&|<>\r\n\"".contains(c)) { return false }
            executable(p)
        })
}

pub fn available(id: &str) -> bool {
    env::var_os("PATH").and_then(|p| resolve(id, &p)).is_some()
}

pub fn launch(id: &str) -> Result<(), String> {
    let cli = env::var_os("PATH").and_then(|p| resolve(id, &p))
        .ok_or("CLI unavailable")?;
    let tui = id == "openclaw";
    #[cfg(target_os = "windows")] {
        use std::os::windows::process::CommandExt;
        let system = env::var_os("SystemRoot").map(PathBuf::from)
            .filter(|d| d.is_absolute()).ok_or("Windows system directory unavailable")?;
        let shell = system.join("System32/WindowsPowerShell/v1.0/powershell.exe");
        let script = if tui { "& $env:AI_HELPER_LAUNCH_TARGET tui" } else { "& $env:AI_HELPER_LAUNCH_TARGET" };
        let mut cmd = Command::new(shell);
        cmd.creation_flags(0x00000010).args(["-NoLogo", "-NoProfile", "-NoExit", "-Command", script])
            .env("AI_HELPER_LAUNCH_TARGET", cli);
        cmd.spawn().map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")] {
        // "do script" without a target creates a fresh Terminal window.
        let script = r#"on run argv
            set line to quoted form of (item 1 of argv) & (item 2 of argv)
            tell application "Terminal"
                do script line
                activate
            end tell
        end run"#;
        let status = Command::new("/usr/bin/osascript").args(["-e", script])
            .arg(cli).arg(if tui { " tui" } else { "" })
            .status().map_err(|e| e.to_string())?;
        if !status.success() { return Err("Terminal launch failed".into()); }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))] {
        let term = ["/usr/bin/x-terminal-emulator", "/usr/bin/xterm", "/usr/bin/gnome-terminal"]
            .into_iter().find(|p| executable(Path::new(p))).ok_or("Terminal unavailable")?;
        let mut cmd = Command::new(term);
        cmd.arg(if term.ends_with("gnome-terminal") { "--" } else { "-e" }).arg(cli);
        if tui { cmd.arg("tui"); }
        cmd.spawn().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn allowlist_excludes_desktop_commands_and_arguments() {
        assert_eq!(program("copilot_cli"), Some("copilot"));
        assert_eq!(program("minimax_code"), Some("mcode"));
        assert_eq!(program("claude_desktop"), None);
        assert_eq!(program("copilot --version"), None);
        assert_eq!(program("grok_build;ls"), None);
        assert_eq!(resolve("copilot_cli", OsStr::new(".")), None);
    }
    #[test]
    fn only_resolves_platform_executable_in_explicit_path() {
        let root = env::temp_dir().join(format!("ai-helper-launch-fixture-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let file = root.join(if cfg!(windows) { "grok.cmd" } else { "grok" });
        std::fs::write(&file, b"").unwrap();
        #[cfg(unix)] {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        assert_eq!(resolve("grok_build", root.as_os_str()), Some(file.clone()));
        assert_eq!(resolve("copilot_cli", root.as_os_str()), None);
        std::fs::remove_file(&file).unwrap();
        std::fs::remove_dir(&root).unwrap();
    }
}
