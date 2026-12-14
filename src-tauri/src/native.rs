//! Native folder selection without adding a dialog plugin dependency.
//!
//! The three desktop targets use the picker the platform already ships:
//! AppleScript on macOS, the Windows Forms folder browser on Windows, and
//! zenity/kdialog on Linux. Every path can still be typed into the UI, so a
//! missing helper only degrades to the path fallback.

use std::process::Command;

#[cfg(any(target_os = "macos", test))]
fn escaped_applescript(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

fn run(command: &mut Command) -> Option<String> {
    let output = command.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if path.is_empty() {
        None
    } else {
        Some(path)
    }
}

#[cfg(target_os = "macos")]
fn platform_pick(title: &str) -> Option<String> {
    let prompt = escaped_applescript(title);
    run(Command::new("osascript").args([
        "-e",
        &format!("POSIX path of (choose folder with prompt \"{prompt}\")"),
    ]))
}

#[cfg(target_os = "windows")]
fn platform_pick(title: &str) -> Option<String> {
    let prompt = title.replace('\'', "''");
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; \
         $dialog = New-Object System.Windows.Forms.FolderBrowserDialog; \
         $dialog.Description = '{prompt}'; \
         if ($dialog.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ $dialog.SelectedPath }}"
    );
    run(Command::new("powershell").args(["-NoProfile", "-Command", &script]))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn platform_pick(title: &str) -> Option<String> {
    if let Some(path) =
        run(Command::new("zenity").args(["--file-selection", "--directory", "--title", title]))
    {
        return Some(path);
    }
    run(Command::new("kdialog").args(["--getexistingdirectory", ".", "--title", title]))
}

/// Open the OS folder picker. `Ok(None)` means the manager cancelled.
#[tauri::command]
pub fn pick_directory(title: Option<String>) -> Result<Option<String>, String> {
    let title = title.unwrap_or_else(|| "Choose a folder".to_string());
    Ok(platform_pick(&title))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applescript_prompt_is_escaped() {
        assert_eq!(
            escaped_applescript("Choose \"world\" folder"),
            "Choose \\\"world\\\" folder"
        );
    }
}
