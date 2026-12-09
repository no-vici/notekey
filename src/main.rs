mod app;
mod clipboard;
mod editor;
mod exporter;
mod frontmatter;
mod ui;

use anyhow::{bail, Result};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::exporter::{export_sync, ExportConfig, ExportFormat, PdfEngine};
use crate::frontmatter::Frontmatter;

fn default_template_dir() -> PathBuf {
    if let Ok(home) = env::var("HOME") {
        let cfg = PathBuf::from(home).join(".config/notekey/templates");
        if cfg.exists() {
            return cfg;
        }
    }
    PathBuf::from("templates")
}

pub fn default_pdf_viewer() -> String {
    env::var("NOTEKEY_PDF_VIEWER").unwrap_or_else(|_| "foliokey".to_string())
}

fn run_export_cli(args: &[String]) -> Result<()> {
    let Some(file_arg) = args.first() else {
        bail!("Cách dùng: notekey export <file.md | thư-mục-sách> [--engine sile|context] [--format pdf|epub] [--out <dir>] [--open]");
    };

    let input_path = PathBuf::from(file_arg);
    if !input_path.exists() {
        bail!("Không tìm thấy '{}'", input_path.display());
    }
    let fm = Frontmatter::from_path(&input_path)?;

    let mut engine = fm.pdf_engine();
    let mut is_epub = false;
    let mut open_after = fm.open_after.unwrap_or(false);
    let mut out_dir: Option<PathBuf> = None;
    let mut tpl_dir: Option<PathBuf> = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--engine" => {
                i += 1;
                engine = match args.get(i).map(String::as_str) {
                    Some("context") => PdfEngine::Context,
                    Some("sile") => PdfEngine::Sile,
                    other => bail!("Engine không hợp lệ: {:?} (hỗ trợ: sile, context)", other),
                };
            }
            "--format" => {
                i += 1;
                is_epub = match args.get(i).map(String::as_str) {
                    Some("epub") => true,
                    Some("pdf") => false,
                    other => bail!("Định dạng không hợp lệ: {:?} (hỗ trợ: pdf, epub)", other),
                };
            }
            "--out" => {
                i += 1;
                out_dir = args.get(i).map(PathBuf::from);
            }
            "--templates" => {
                i += 1;
                tpl_dir = args.get(i).map(PathBuf::from);
            }
            "--open" => open_after = true,
            other => bail!("Tham số không hợp lệ: '{}'", other),
        }
        i += 1;
    }

    let config = ExportConfig {
        input_path,
        output_dir: out_dir.unwrap_or_else(|| PathBuf::from("./dist")),
        template_dir: tpl_dir.unwrap_or_else(default_template_dir),
        format: if is_epub { ExportFormat::Epub } else { ExportFormat::Pdf(engine) },
        metadata: fm,
        open_after,
        pdf_viewer: default_pdf_viewer(),
    };

    let out = export_sync(&config)?;
    println!("Xuất thành công: {}", out.display());
    Ok(())
}

fn run_init_book(args: &[String]) -> Result<()> {
    let Some(slug) = args.first() else {
        bail!("Cách dùng: notekey init-book <tên-thư-mục> [--title \"Tiêu đề\"] [--author \"Tác giả\"]");
    };
    let mut title = slug.clone();
    let mut author = String::new();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--title" | "-t" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    title = v.clone();
                }
            }
            "--author" | "-a" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    author = v.clone();
                }
            }
            other => bail!("Tham số không hợp lệ: '{}'", other),
        }
        i += 1;
    }

    let book_dir = Path::new(slug);
    if book_dir.exists() {
        bail!("Thư mục '{}' đã tồn tại!", book_dir.display());
    }
    let chapters = book_dir.join("chapters");
    let graphics = book_dir.join("graphics");
    fs::create_dir_all(&chapters)?;
    fs::create_dir_all(&graphics)?;
    fs::create_dir_all(book_dir.join("templates"))?;
    fs::create_dir_all(book_dir.join("dist"))?;

    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let book_md = format!(
        r#"---
title: "{title}"
subtitle: ""
tagline: ""
author: "{author}"
translator: ""
dedication: ""
engine: sile
template: book.sil
sile_passes: 2
chapters_dir: "chapters"
front_cover: "graphics/front_cover.pdf"
back_cover: ""
epub_cover: "graphics/front_cover.png"
qr_pdf: ""
download_url: ""
pdf_producer: "OpenOffice 2002"
open_after: true
---
"#,
        title = esc(&title),
        author = esc(&author)
    );
    fs::write(book_dir.join("book.md"), book_md)?;
    fs::write(
        chapters.join("01_khoi-dau.md"),
        "# Khởi đầu\n\nViết nội dung chương một tại đây...\n",
    )?;
    fs::write(
        chapters.join("02_tiep-noi.md"),
        "# Tiếp nối\n\nViết nội dung chương hai tại đây...\n",
    )?;
    fs::write(
        graphics.join("README.txt"),
        "Thư mục tài nguyên hình ảnh\n\n\
         - Bìa PDF khổ A5:        graphics/front_cover.pdf\n\
         - Bìa EPUB (PNG/JPG):    graphics/front_cover.png\n\
         - Mã QR tải sách (tùy):  graphics/qr_code.pdf\n",
    )?;

    let d = book_dir.display();
    println!("Đã khởi tạo dự án sách tại: {}/", d);
    println!("  ├── book.md      (metadata & cấu hình xuất bản)");
    println!("  ├── chapters/    (01_khoi-dau.md, 02_tiep-noi.md, ...)");
    println!("  ├── graphics/    (front_cover.pdf, front_cover.png, ...)");
    println!("  └── dist/        (PDF & EPUB thành phẩm)");
    println!("\nViết:     notekey {}", d);
    println!("Xuất PDF: notekey export {} --out {}/dist", d, d);
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();

    match args.first().map(String::as_str) {
        Some("export") => return run_export_cli(&args[1..]),
        Some("init-book") => return run_init_book(&args[1..]),
        Some("--help") | Some("-h") => {
            println!("notekey - Minimalist Vim-modal Markdown Editor & Typesetting Orchestrator");
            println!("  notekey [path]                      Mở giao diện TUI");
            println!("  notekey export <file|dir> [opts]    Xuất PDF/EPUB (--engine, --format, --out, --open)");
            println!("  notekey init-book <name> [opts]     Tạo dự án sách (--title, --author)");
            return Ok(());
        }
        _ => {}
    }

    let root = args.first().map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    app::run_tui(root, default_template_dir())
}
