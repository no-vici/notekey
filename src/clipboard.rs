use anyhow::{bail, Result};
use std::env;
use std::process::Command;

/// Đọc clipboard hệ thống (Wayland / X11), ưu tiên HTML từ trình duyệt và chuyển sang Markdown sạch.
pub fn paste_web_as_markdown() -> Result<String> {
    if let Ok(html) = read_clipboard_mime("text/html") {
        let trimmed = html.trim();
        if !trimmed.is_empty() {
            let md = htmd::convert(trimmed)
                .map_err(|e| anyhow::anyhow!("HTML to Markdown conversion error: {}", e))?;
            return Ok(clean_markdown(&md));
        }
    }

    if let Ok(plain) = read_clipboard_mime("text/plain") {
        if !plain.is_empty() {
            return Ok(plain.replace("\r\n", "\n"));
        }
    }

    bail!("Clipboard is empty or wl-paste / xclip not found")
}

fn read_clipboard_mime(mime: &str) -> Result<String> {
    if cfg!(target_os = "macos") {
        let output = Command::new("pbpaste").output()?;
        if !output.status.success() {
            bail!("Failed to read macOS clipboard");
        }
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }

    let is_wayland = env::var("WAYLAND_DISPLAY").is_ok();
    let output = if is_wayland {
        Command::new("wl-paste")
            .arg("--no-newline")
            .arg("--type")
            .arg(mime)
            .output()
    } else {
        Command::new("xclip")
            .arg("-o")
            .arg("-selection")
            .arg("clipboard")
            .arg("-t")
            .arg(mime)
            .output()
    }?;

    if !output.status.success() {
        bail!("Failed to read format {}", mime);
    }

    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn clean_markdown(raw: &str) -> String {
    let normalized = raw.replace("\r\n", "\n");
    let mut result = Vec::new();
    let mut blank_streak = 0;

    for line in normalized.lines() {
        let trimmed_end = line.trim_end();
        if trimmed_end.is_empty() {
            blank_streak += 1;
            if blank_streak <= 1 {
                result.push(String::new());
            }
        } else {
            blank_streak = 0;
            result.push(trimmed_end.to_string());
        }
    }

    result.join("\n").trim().to_string()
}
