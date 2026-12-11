use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

use crate::exporter::PdfEngine;

#[derive(Debug, Error)]
pub enum FrontmatterError {
    #[error("Failed to read note file: {0}")]
    Io(#[from] std::io::Error),
    #[error("YAML frontmatter syntax error: {0}")]
    Yaml(#[from] serde_yaml::Error),
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverMode {
    Auto,
    Replace,
    Prepend,
    None,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Frontmatter {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub tagline: Option<String>,
    pub author: Option<String>,
    pub translator: Option<String>,
    pub dedication: Option<String>,
    pub engine: Option<String>,
    pub template: Option<String>,
    pub font: Option<String>,
    pub toc: Option<bool>,
    pub open_after: Option<bool>,
    pub sile_passes: Option<u8>,
    pub chapters_dir: Option<String>,
    pub templates_dir: Option<String>,
    pub front_cover: Option<String>,
    pub sub_cover: Option<String>,
    pub back_cover: Option<String>,
    pub foreword: Option<String>,
    pub cover_mode: Option<String>,
    pub epub_cover: Option<String>,
    pub epub_css: Option<String>,
    pub qr_pdf: Option<String>,
    pub download_url: Option<String>,
    pub pdf_producer: Option<String>,
}

impl Frontmatter {
    /// Trích xuất khối YAML frontmatter (`--- ... ---`) ở đầu nội dung Markdown/Djot.
    pub fn parse(content: &str) -> Result<Self, FrontmatterError> {
        let trimmed = content.trim_start_matches('\u{feff}');
        let mut lines = trimmed.lines();

        let Some(first) = lines.next() else {
            return Ok(Self::default());
        };
        if first.trim() != "---" {
            return Ok(Self::default());
        }

        let mut yaml_buf = String::new();
        let mut closed = false;
        for line in lines {
            if line.trim() == "---" {
                closed = true;
                break;
            }
            yaml_buf.push_str(line);
            yaml_buf.push('\n');
        }

        if !closed || yaml_buf.trim().is_empty() {
            return Ok(Self::default());
        }
        Ok(serde_yaml::from_str(&yaml_buf)?)
    }

    /// Đọc frontmatter từ file, hoặc từ `book.md` nếu `path` là thư mục sách.
    pub fn from_path(path: &Path) -> Result<Self, FrontmatterError> {
        let file = master_file_for(path);
        if !file.is_file() {
            return Ok(Self::default());
        }
        Self::parse(&fs::read_to_string(file)?)
    }

    pub fn pdf_engine(&self) -> PdfEngine {
        match self.engine.as_deref().map(str::to_ascii_lowercase).as_deref() {
            Some("context") => PdfEngine::Context,
            _ => PdfEngine::Sile,
        }
    }

    pub fn sile_passes(&self) -> u8 {
        self.sile_passes.unwrap_or(2).max(1)
    }

    pub fn pdf_producer(&self) -> &str {
        self.pdf_producer.as_deref().unwrap_or("OpenOffice 2002")
    }

    pub fn resolved_cover_mode(&self, has_front_cover: bool) -> CoverMode {
        match self.cover_mode.as_deref().map(str::to_ascii_lowercase).as_deref() {
            Some("replace") => CoverMode::Replace,
            Some("prepend") => CoverMode::Prepend,
            Some("none") => CoverMode::None,
            _ => {
                if has_front_cover {
                    CoverMode::Replace
                } else {
                    CoverMode::None
                }
            }
        }
    }
}

/// File chứa metadata: chính nó, hoặc `<dir>/book.md` khi là thư mục sách.
pub fn master_file_for(path: &Path) -> PathBuf {
    if path.is_dir() {
        path.join("book.md")
    } else {
        path.to_path_buf()
    }
}
