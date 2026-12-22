use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::ffi::OsStr;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
use winreg::enums::{HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
#[cfg(windows)]
use winreg::RegKey;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub(crate) fn open_external_url(url: &str) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://localhost:")) {
        return Err("不允许打开该 URL".to_string());
    }

    #[cfg(windows)]
    {
        return open_external_url_windows(url);
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|error| error.to_string())?;
        return Ok(());
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|error| error.to_string())?;
        return Ok(());
    }

    #[cfg(not(any(windows, unix)))]
    {
        let _ = url;
        Err("当前系统不支持打开外部链接".to_string())
    }
}

#[cfg(windows)]
fn hidden_command<S: AsRef<OsStr>>(program: S) -> Command {
    let mut command = Command::new(program);
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

#[cfg(windows)]
fn open_external_url_windows(url: &str) -> Result<(), String> {
    if windows_https_handler_available() {
        if launch_with_system_handler(url).is_ok() {
            return Ok(());
        }
    }

    if let Some(browser) = first_existing_browser() {
        Command::new(&browser)
            .arg(url)
            .spawn()
            .map_err(|error| format!("无法启动浏览器 {}: {error}", browser.display()))?;
        return Ok(());
    }

    Err("无法打开网页：系统默认浏览器不可用，也没有找到 Edge 或 Chrome。".to_string())
}

#[cfg(windows)]
fn launch_with_system_handler(url: &str) -> Result<(), String> {
    let status = hidden_command("rundll32.exe")
        .args(["url.dll,FileProtocolHandler", url])
        .status()
        .map_err(|error| error.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("无法打开网页，Windows 返回 {status}"))
    }
}

#[cfg(windows)]
fn windows_https_handler_available() -> bool {
    windows_https_handler_executable()
        .map(|path| path.is_file())
        .unwrap_or(false)
}

#[cfg(windows)]
fn windows_https_handler_executable() -> Option<PathBuf> {
    let command = user_choice_open_command("https")
        .or_else(|| class_open_command("https"))
        .or_else(|| user_choice_open_command("http"))
        .or_else(|| class_open_command("http"))?;
    parse_windows_command_executable(&command)
}

#[cfg(windows)]
fn user_choice_open_command(scheme: &str) -> Option<String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let prog_id = hkcu
        .open_subkey(format!(
            r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\{scheme}\UserChoice"
        ))
        .ok()?
        .get_value::<String, _>("ProgId")
        .ok()?;
    class_open_command(&prog_id)
}

#[cfg(windows)]
fn class_open_command(class_name: &str) -> Option<String> {
    RegKey::predef(HKEY_CLASSES_ROOT)
        .open_subkey(format!(r"{class_name}\shell\open\command"))
        .ok()?
        .get_value::<String, _>("")
        .ok()
}

#[cfg(windows)]
fn first_existing_browser() -> Option<PathBuf> {
    windows_browser_candidates()
        .into_iter()
        .find(|path| path.is_file())
}

#[cfg(windows)]
fn windows_browser_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    for name in ["msedge.exe", "chrome.exe", "firefox.exe"] {
        if let Some(path) = app_paths_executable(name) {
            candidates.push(path);
        }
    }

    let program_files = env_path("ProgramFiles");
    let program_files_x86 = env_path("ProgramFiles(x86)");
    let local_app_data = env_path("LOCALAPPDATA");

    push_join(
        &mut candidates,
        program_files_x86.as_deref(),
        r"Microsoft\Edge\Application\msedge.exe",
    );
    push_join(
        &mut candidates,
        program_files.as_deref(),
        r"Microsoft\Edge\Application\msedge.exe",
    );
    push_join(
        &mut candidates,
        program_files.as_deref(),
        r"Google\Chrome\Application\chrome.exe",
    );
    push_join(
        &mut candidates,
        program_files_x86.as_deref(),
        r"Google\Chrome\Application\chrome.exe",
    );
    push_join(
        &mut candidates,
        local_app_data.as_deref(),
        r"Google\Chrome\Application\chrome.exe",
    );
    push_join(
        &mut candidates,
        program_files.as_deref(),
        r"Mozilla Firefox\firefox.exe",
    );
    push_join(
        &mut candidates,
        program_files_x86.as_deref(),
        r"Mozilla Firefox\firefox.exe",
    );
    candidates
}

#[cfg(windows)]
fn app_paths_executable(name: &str) -> Option<PathBuf> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let value = hklm
        .open_subkey(format!(
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{name}"
        ))
        .ok()?
        .get_value::<String, _>("")
        .ok()?;
    let path = PathBuf::from(value.trim().trim_matches('"'));
    path.is_file().then_some(path)
}

#[cfg(windows)]
fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from)
}

#[cfg(windows)]
fn push_join(candidates: &mut Vec<PathBuf>, root: Option<&Path>, relative: &str) {
    if let Some(root) = root {
        candidates.push(root.join(relative));
    }
}

pub(crate) fn parse_windows_command_executable(command: &str) -> Option<PathBuf> {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return None;
    }

    let executable = if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next().unwrap_or("").trim()
    } else if let Some(index) = trimmed.to_ascii_lowercase().find(".exe") {
        trimmed[..index + 4].trim()
    } else {
        trimmed.split_whitespace().next().unwrap_or("").trim()
    };

    if executable.is_empty() {
        None
    } else {
        Some(PathBuf::from(executable))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_http_urls() {
        assert!(open_external_url("file:///C:/Windows/notepad.exe").is_err());
        assert!(open_external_url("javascript:alert(1)").is_err());
    }

    #[test]
    fn parses_quoted_and_unquoted_windows_open_commands() {
        assert_eq!(
            parse_windows_command_executable(
                r#""C:\Program Files\Mozilla Firefox\firefox.exe" -osint -url "%1""#
            )
            .as_deref(),
            Some(Path::new(r"C:\Program Files\Mozilla Firefox\firefox.exe"))
        );
        assert_eq!(
            parse_windows_command_executable(
                r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe %1"
            )
            .as_deref(),
            Some(Path::new(
                r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"
            ))
        );
        assert_eq!(parse_windows_command_executable("   "), None);
    }

    #[cfg(windows)]
    #[test]
    fn finds_an_installed_windows_browser_when_default_handler_is_missing() {
        if windows_https_handler_available() {
            return;
        }
        let browser = first_existing_browser().expect("expected Edge or Chrome to be installed");
        assert!(browser.is_file());
    }
}
