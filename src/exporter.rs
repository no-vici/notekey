use lopdf::{Document, Object, ObjectId};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::thread;
use thiserror::Error;

use crate::frontmatter::{master_file_for, CoverMode, Frontmatter};

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("Tool '{0}' not found on system. Please check your PATH.")]
    MissingTool(String),
    #[error("Filesystem I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Compilation failed:\n{0}")]
    CompileFailed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfEngine {
    Sile,
    Context,
}

#[derive(Debug, Clone)]
pub enum ExportFormat {
    Pdf(PdfEngine),
    Epub,
}

#[derive(Debug, Clone)]
pub struct ExportConfig {
    /// File `.md`/`.dj` hoặc thư mục sách (chứa `book.md` + `chapters/`)
    pub input_path: PathBuf,
    pub output_dir: PathBuf,
    pub template_dir: PathBuf,
    pub format: ExportFormat,
    pub metadata: Frontmatter,
    pub open_after: bool,
    pub pdf_viewer: String,
}

#[derive(Debug)]
pub enum ExportEvent {
    Started(String),
    Finished(PathBuf),
    Failed(String),
}

/// Khởi chạy tác vụ xuất file ở luồng nền để không làm đứng giao diện TUI
pub fn spawn_export(config: ExportConfig, tx: Sender<ExportEvent>) {
    thread::spawn(move || {
        let _ = tx.send(ExportEvent::Started(format!("Exporting {}...", stem_of(&config))));
        match export_with_progress(&config, Some(&tx)) {
            Ok(out_path) => {
                if config.open_after {
                    open_viewer(&config.pdf_viewer, &out_path);
                }
                let _ = tx.send(ExportEvent::Finished(out_path));
            }
            Err(err) => {
                let _ = tx.send(ExportEvent::Failed(err.to_string()));
            }
        }
    });
}

/// Xuất đồng bộ (dùng cho CLI `notekey export`)
pub fn export_sync(config: &ExportConfig) -> Result<PathBuf, ExportError> {
    let out = export_with_progress(config, None)?;
    if config.open_after {
        open_viewer(&config.pdf_viewer, &out);
    }
    Ok(out)
}

fn export_with_progress(
    config: &ExportConfig,
    tx: Option<&Sender<ExportEvent>>,
) -> Result<PathBuf, ExportError> {
    let stem = stem_of(config);
    fs::create_dir_all(&config.output_dir)?;

    let (source, temp_merged) = prepare_source_file(config, &stem)?;
    let result = match config.format {
        ExportFormat::Pdf(PdfEngine::Sile) => export_sile(config, &source, &stem, tx),
        ExportFormat::Pdf(PdfEngine::Context) => export_context(config, &source, &stem),
        ExportFormat::Epub => export_epub(config, &source, &stem),
    };
    if let Some(tmp) = temp_merged {
        let _ = fs::remove_file(tmp);
    }
    result
}

fn open_viewer(viewer: &str, path: &Path) {
    let _ = Command::new(viewer)
        .arg(path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn stem_of(config: &ExportConfig) -> String {
    let p = &config.input_path;
    let name = if p.is_dir() {
        p.file_name()
    } else if p.file_stem().and_then(|s| s.to_str()) == Some("book") {
        // book.md -> dùng tên thư mục sách
        p.parent().and_then(|d| d.file_name()).or(p.file_stem())
    } else {
        p.file_stem()
    };
    name.and_then(|s| s.to_str()).unwrap_or("output").to_string()
}

fn send(tx: Option<&Sender<ExportEvent>>, msg: String) {
    if let Some(tx) = tx {
        let _ = tx.send(ExportEvent::Started(msg));
    }
}

fn check_binary(bin: &str) -> Result<(), ExportError> {
    Command::new("which")
        .arg(bin)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| ExportError::MissingTool(bin.to_string()))
        .and_then(|s| {
            if s.success() {
                Ok(())
            } else {
                Err(ExportError::MissingTool(bin.to_string()))
            }
        })
}

/// Thư mục gốc để giải quyết đường dẫn tài nguyên (bìa, QR, CSS…)
fn base_dir(config: &ExportConfig) -> PathBuf {
    let master = master_file_for(&config.input_path);
    master
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf()
}

fn resolve_asset(config: &ExportConfig, rel: Option<&str>) -> Option<PathBuf> {
    let rel = rel.filter(|s| !s.trim().is_empty())?;
    fs::canonicalize(base_dir(config).join(rel)).ok()
}

// ---------------------------------------------------------------------------
// Gộp chương (sách nhiều chương)
// ---------------------------------------------------------------------------

/// So sánh tự nhiên (giống `ls -1v`): "2_a" < "10_a"
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut ai, mut bi) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(ca), Some(cb)) if ca.is_ascii_digit() && cb.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(c) = ai.peek().copied().filter(char::is_ascii_digit) {
                    na.push(c);
                    ai.next();
                }
                let mut nb = String::new();
                while let Some(c) = bi.peek().copied().filter(char::is_ascii_digit) {
                    nb.push(c);
                    bi.next();
                }
                let ta = na.trim_start_matches('0');
                let tb = nb.trim_start_matches('0');
                let ord = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(ca), Some(cb)) => {
                let ord = ca.cmp(&cb);
                if ord != Ordering::Equal {
                    return ord;
                }
                ai.next();
                bi.next();
            }
        }
    }
}

pub fn collect_chapter_files(dir: &Path) -> Result<Vec<PathBuf>, ExportError> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|s| s.to_str())
                    .map(|ext| matches!(ext.to_ascii_lowercase().as_str(), "md" | "dj" | "markdown"))
                    .unwrap_or(false)
        })
        .collect();
    files.sort_by(|a, b| {
        let na = a.file_name().and_then(|s| s.to_str()).unwrap_or("");
        let nb = b.file_name().and_then(|s| s.to_str()).unwrap_or("");
        natural_cmp(na, nb)
    });
    Ok(files)
}

fn strip_yaml_frontmatter(content: &str) -> &str {
    let trimmed = content.trim_start_matches('\u{feff}').trim_start();
    let Some(rest) = trimmed.strip_prefix("---") else {
        return content;
    };
    match rest.find("\n---") {
        Some(end) => {
            let after = &rest[end + 4..];
            // bỏ phần còn lại của dòng đóng `---`
            let after = after.find('\n').map(|i| &after[i + 1..]).unwrap_or("");
            after.trim_start_matches(['\r', '\n'])
        }
        None => content,
    }
}

/// Trả về (file nguồn để biên dịch, file tạm cần xóa nếu có)
fn prepare_source_file(
    config: &ExportConfig,
    stem: &str,
) -> Result<(PathBuf, Option<PathBuf>), ExportError> {
    let master = master_file_for(&config.input_path);

    let chapters_dir = if config.input_path.is_dir() {
        let ch = config.input_path.join("chapters");
        Some(if ch.is_dir() { ch } else { config.input_path.clone() })
    } else {
        config
            .metadata
            .chapters_dir
            .as_deref()
            .map(|rel| base_dir(config).join(rel))
            .filter(|d| d.is_dir())
    };

    let Some(chapters_dir) = chapters_dir else {
        let raw = fs::read_to_string(&config.input_path)?;
        let stripped = strip_yaml_frontmatter(&raw);
        if stripped.len() != raw.len() {
            let ext = config
                .input_path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("md");
            let temp_path = config.output_dir.join(format!("{}_body.{}", stem, ext));
            fs::write(&temp_path, stripped)?;
            return Ok((temp_path.clone(), Some(temp_path)));
        }
        return Ok((config.input_path.clone(), None));
    };

    let chapters = collect_chapter_files(&chapters_dir)?;
    if chapters.is_empty() {
        return Err(ExportError::CompileFailed(format!(
            "No chapter files found in '{}'",
            chapters_dir.display()
        )));
    }

    let mut combined = String::new();
    if master.is_file() {
        let raw = fs::read_to_string(&master)?;
        let body = strip_yaml_frontmatter(&raw).trim();
        if !body.is_empty() {
            combined.push_str(body);
            combined.push_str("\n\n");
        }
    }
    let master_canon = fs::canonicalize(&master).ok();
    for ch in chapters {
        if fs::canonicalize(&ch).ok() == master_canon {
            continue;
        }
        let raw = fs::read_to_string(&ch)?;
        let body = strip_yaml_frontmatter(&raw).trim();
        if !body.is_empty() {
            combined.push_str(body);
            combined.push_str("\n\n");
        }
    }

    let merged = config.output_dir.join(format!("{}_merged.md", stem));
    fs::write(&merged, combined)?;
    Ok((merged.clone(), Some(merged)))
}

// ---------------------------------------------------------------------------
// SILE (2-pass) + hậu kỳ pdftk
// ---------------------------------------------------------------------------

/// Chọn thư mục template theo thứ tự ưu tiên:
/// 1. `templates_dir` trong frontmatter (tính từ thư mục dự án)
/// 2. `<thư mục dự án>/templates/` nếu tồn tại
/// 3. `config.template_dir` (từ `--templates` hoặc `~/.config/notekey/templates/`)
fn effective_template_dir(config: &ExportConfig) -> PathBuf {
    let base = base_dir(config);
    if let Some(rel) = config.metadata.templates_dir.as_deref() {
        let candidate = base.join(rel);
        if candidate.is_dir() {
            return candidate;
        }
    }
    let local = base.join("templates");
    if local.is_dir() {
        return local;
    }
    config.template_dir.clone()
}

fn sile_template(config: &ExportConfig, tpl_dir: &Path) -> Option<PathBuf> {
    let candidates = [
        config.metadata.template.clone(),
        Some("book.sil".to_string()),
        Some("default.sil".to_string()),
    ];
    candidates
        .into_iter()
        .flatten()
        .filter(|n| n.ends_with(".sil"))
        .map(|n| tpl_dir.join(n))
        .find(|p| p.exists())
        .and_then(|p| fs::canonicalize(p).ok())
}

fn export_sile(
    config: &ExportConfig,
    source: &Path,
    stem: &str,
    tx: Option<&Sender<ExportEvent>>,
) -> Result<PathBuf, ExportError> {
    check_binary("sile")?;

    let abs_input = fs::canonicalize(source)?;
    let abs_out_dir = fs::canonicalize(&config.output_dir)?;
    let raw_pdf = abs_out_dir.join(format!("{}_raw.pdf", stem));
    let final_pdf = abs_out_dir.join(format!("{}.pdf", stem));
    let tpl_dir = effective_template_dir(config);
    let template = sile_template(config, &tpl_dir);
    let meta = &config.metadata;
    let passes = meta.sile_passes();

    let has_front = resolve_asset(config, meta.front_cover.as_deref()).is_some();
    let cover_mode_str = meta.cover_mode.clone().unwrap_or_else(|| "auto".to_string());
    let toc_str = meta.toc.map(|b| if b { "1" } else { "0" }.to_string());

    let env_pairs: Vec<(&str, Option<String>)> = vec![
        ("NOTEKEY_TITLE", meta.title.clone().or_else(|| Some(stem.to_string()))),
        ("NOTEKEY_SUBTITLE", meta.subtitle.clone()),
        ("NOTEKEY_TAGLINE", meta.tagline.clone()),
        ("NOTEKEY_AUTHOR", meta.author.clone()),
        ("NOTEKEY_TRANSLATOR", meta.translator.clone()),
        ("NOTEKEY_DEDICATION", meta.dedication.clone()),
        ("NOTEKEY_FONT", meta.font.clone()),
        ("NOTEKEY_TOC", toc_str),
        ("NOTEKEY_DOWNLOAD_URL", meta.download_url.clone()),
        ("NOTEKEY_COVER_MODE", Some(cover_mode_str)),
        ("NOTEKEY_HAS_FRONT_COVER", Some(if has_front { "1" } else { "0" }.to_string())),
        (
            "NOTEKEY_FOREWORD",
            resolve_asset(config, meta.foreword.as_deref()).map(|p| p.display().to_string()),
        ),
        (
            "NOTEKEY_QR_PDF",
            resolve_asset(config, meta.qr_pdf.as_deref()).map(|p| p.display().to_string()),
        ),
    ];

    let smart_passes = meta.sile_passes.is_none();
    let max_passes = if smart_passes { 3 } else { passes };
    let project_dir = base_dir(config);
    let toc_candidates = [
        abs_out_dir.join(format!("{}_raw.toc", stem)),
        abs_out_dir.join(format!("{}.toc", stem)),
        project_dir.join(format!("{}_raw.toc", stem)),
        project_dir.join(format!("{}.toc", stem)),
        project_dir.join("book.toc"),
    ];
    let mut prev_toc: Option<Vec<u8>> = None;

    for pass in 1..=max_passes {
        send(tx, format!("SILE: pass {}/{} for '{}'...", pass, max_passes, stem));
        let mut cmd = Command::new("sile");
        for (k, v) in &env_pairs {
            if let Some(v) = v {
                cmd.env(k, v);
            }
        }
        match &template {
            // Template là master document, tự \include nội dung qua NOTEKEY_SOURCE.
            // Đặt cwd = base_dir để ảnh tương đối (graphics/...) hoạt động,
            // và truyền SILE_PATH trỏ tới tpl_dir để tìm thấy book-styles.yml.
            Some(tpl) => {
                let project_dir = base_dir(config);
                cmd.current_dir(&project_dir);
                let sile_path = match std::env::var("SILE_PATH") {
                    Ok(existing) if !existing.is_empty() => {
                        format!("{}:{}:{}", tpl_dir.display(), project_dir.display(), existing)
                    }
                    _ => format!("{}:{}", tpl_dir.display(), project_dir.display()),
                };
                cmd.env("SILE_PATH", sile_path);
                cmd.env("NOTEKEY_SOURCE", &abs_input);
                cmd.arg(tpl);
            }
            None => {
                cmd.arg(&abs_input);
            }
        }
        cmd.arg("-o").arg(&raw_pdf);
        run_command(cmd, &format!("SILE (pass {})", pass))?;

        if smart_passes {
            let current_toc = toc_candidates
                .iter()
                .find_map(|p| fs::read(p).ok());
            match (&prev_toc, &current_toc) {
                // Nếu frontmatter bật toc: true, luôn chạy ít nhất 2 lượt để SILE nạp .toc
                (None, None) if meta.toc == Some(true) && pass == 1 => {}
                // Không có file .toc nào được tạo -> không cần chạy thêm lượt
                (_, None) => break,
                // File .toc không đổi so với lượt trước -> đã hội tụ
                (Some(prev), Some(curr)) if prev == curr => break,
                _ => prev_toc = current_toc,
            }
        }
    }

    send(tx, "Post-processing PDF in pure Rust (lopdf)...".to_string());
    post_process_pdf_rust(config, &raw_pdf, &final_pdf)?;
    Ok(final_pdf)
}

fn resolve_back_cover_pdf(
    config: &ExportConfig,
    abs_out_dir: &Path,
    stem: &str,
) -> Result<Option<PathBuf>, ExportError> {
    let Some(back) = resolve_asset(config, config.metadata.back_cover.as_deref()) else {
        return Ok(None);
    };
    let is_sil = back
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("sil"))
        .unwrap_or(false);
    if !is_sil {
        return Ok(Some(back));
    }
    check_binary("sile")?;
    let out_pdf = abs_out_dir.join(format!("{}_back_cover.pdf", stem));
    let raw_sil = fs::read_to_string(&back)?;
    let target_sil = if raw_sil.contains("\\begin{document}") || raw_sil.contains("\\begin[") {
        back.clone()
    } else {
        let abs_back = fs::canonicalize(&back)?;
        let wrapper = abs_out_dir.join(format!("{}_back_cover_wrap.sil", stem));
        let content = format!(
            "\\begin[papersize=a5, class=resilient.book, layout=division:12, offset=10mm]{{document}}\n\
             \\font[size=11.5pt, family=\"Gentium Book Plus\"]\n\
             \\use[module=packages.image]\n\
             \\include[src={}]\n\
             \\end{{document}}\n",
            abs_back.display()
        );
        fs::write(&wrapper, content)?;
        wrapper
    };
    let mut cmd = Command::new("sile");
    cmd.current_dir(base_dir(config))
        .arg(&target_sil)
        .arg("-o")
        .arg(&out_pdf);
    run_command(cmd, "SILE (back_cover.sil)")?;
    Ok(Some(out_pdf))
}

fn post_process_pdf_rust(
    config: &ExportConfig,
    raw_pdf: &Path,
    final_pdf: &Path,
) -> Result<(), ExportError> {
    let front = resolve_asset(config, config.metadata.front_cover.as_deref());
    let sub = resolve_asset(config, config.metadata.sub_cover.as_deref());
    let stem = final_pdf
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("book");
    let out_dir = final_pdf.parent().unwrap_or_else(|| Path::new("."));
    let back = resolve_back_cover_pdf(config, out_dir, stem)?;
    let mode = config.metadata.resolved_cover_mode(front.is_some());

    let main_doc = Document::load(raw_pdf)
        .map_err(|e| ExportError::CompileFailed(format!("Failed to read source PDF: {}", e)))?;
    let total_main_pages = main_doc.get_pages().len() as u32;

    let mut parts: Vec<(PathBuf, Option<Vec<u32>>)> = Vec::new();
    match mode {
        CoverMode::None => parts.push((raw_pdf.to_path_buf(), None)),
        CoverMode::Prepend => {
            if let Some(f) = &front {
                parts.push((f.clone(), None));
            }
            if let Some(s) = &sub {
                parts.push((s.clone(), None));
            }
            parts.push((raw_pdf.to_path_buf(), None));
        }
        CoverMode::Replace => {
            if let Some(f) = &front {
                parts.push((f.clone(), None));
            }
            if let Some(s) = &sub {
                if total_main_pages >= 2 {
                    parts.push((raw_pdf.to_path_buf(), Some(vec![2])));
                }
                parts.push((s.clone(), None));
                if total_main_pages >= 4 {
                    parts.push((raw_pdf.to_path_buf(), Some((4..=total_main_pages).collect())));
                }
            } else if total_main_pages >= 2 {
                parts.push((raw_pdf.to_path_buf(), Some((2..=total_main_pages).collect())));
            }
        }
        CoverMode::Auto => unreachable!(),
    }

    if let Some(b) = &back {
        parts.push((b.clone(), None));
    }

    let mut final_doc = if parts.len() == 1 && parts[0].1.is_none() {
        main_doc
    } else {
        merge_pdf_parts(&parts)?
    };

    set_pdf_producer(&mut final_doc, config.metadata.pdf_producer());
    final_doc
        .save(final_pdf)
        .map_err(|e| ExportError::CompileFailed(format!("Failed to save output PDF: {}", e)))?;

    let _ = fs::remove_file(raw_pdf);
    Ok(())
}

fn set_pdf_producer(doc: &mut Document, producer: &str) {
    if let Ok(info_id) = doc.trailer.get(b"Info").and_then(|obj| obj.as_reference()) {
        if let Ok(Object::Dictionary(ref mut dict)) = doc.get_object_mut(info_id) {
            dict.set("Producer", Object::string_literal(producer));
        }
    }
}

fn merge_pdf_parts(parts: &[(PathBuf, Option<Vec<u32>>)]) -> Result<Document, ExportError> {
    let mut max_id = 1u32;
    let mut documents_pages: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut documents_objects: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut first_catalog: Option<Object> = None;
    let mut first_info: Option<Object> = None;

    for (path, page_filter) in parts {
        let mut doc = Document::load(path)
            .map_err(|e| ExportError::CompileFailed(format!("Failed to read PDF '{}': {}", path.display(), e)))?;
        if let Some(keep) = page_filter {
            let all_pages: Vec<u32> = doc.get_pages().keys().copied().collect();
            let to_delete: Vec<u32> = all_pages.into_iter().filter(|p| !keep.contains(p)).collect();
            if !to_delete.is_empty() {
                doc.delete_pages(&to_delete);
            }
        }
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;

        if first_catalog.is_none() {
            first_catalog = doc.trailer.get(b"Root").ok().cloned();
        }
        if first_info.is_none() {
            first_info = doc.trailer.get(b"Info").ok().cloned();
        }

        for (_, object_id) in doc.get_pages() {
            if let Ok(mut obj) = doc.get_object(object_id).cloned() {
                if let Ok(dict) = obj.as_dict_mut() {
                    if !dict.has(b"MediaBox") {
                        let mut cur_parent = dict.get(b"Parent").ok().and_then(|o| o.as_reference().ok());
                        while let Some(pid) = cur_parent {
                            if let Ok(Object::Dictionary(pdict)) = doc.get_object(pid) {
                                if let Ok(mb) = pdict.get(b"MediaBox") {
                                    dict.set("MediaBox", mb.clone());
                                    break;
                                }
                                cur_parent = pdict.get(b"Parent").ok().and_then(|o| o.as_reference().ok());
                            } else {
                                break;
                            }
                        }
                    }
                }
                documents_pages.insert(object_id, obj);
            }
        }
        documents_objects.extend(doc.objects);
    }

    let mut merged = Document::with_version("1.5");
    merged.objects = documents_objects;

    let pages_id = merged.new_object_id();
    let mut kids: Vec<Object> = Vec::with_capacity(documents_pages.len());
    for (page_id, mut page_obj) in documents_pages {
        if let Ok(dict) = page_obj.as_dict_mut() {
            dict.set("Parent", pages_id);
        }
        merged.objects.insert(page_id, page_obj);
        kids.push(Object::Reference(page_id));
    }

    let mut pages_dict = lopdf::Dictionary::new();
    pages_dict.set("Type", "Pages");
    pages_dict.set("Count", kids.len() as i64);
    pages_dict.set("Kids", kids);
    merged.objects.insert(pages_id, Object::Dictionary(pages_dict));

    let catalog_id = if let Some(Object::Reference(id)) = first_catalog {
        if let Ok(Object::Dictionary(ref mut cat)) = merged.get_object_mut(id) {
            cat.set("Pages", pages_id);
        }
        id
    } else {
        let id = merged.new_object_id();
        let mut cat = lopdf::Dictionary::new();
        cat.set("Type", "Catalog");
        cat.set("Pages", pages_id);
        merged.objects.insert(id, Object::Dictionary(cat));
        id
    };

    merged.trailer.set("Root", catalog_id);
    if let Some(info) = first_info {
        merged.trailer.set("Info", info);
    }
    merged.max_id = merged.objects.keys().map(|id| id.0).max().unwrap_or(1);
    Ok(merged)
}

// ---------------------------------------------------------------------------
// ConTeXt & EPUB
// ---------------------------------------------------------------------------

fn export_context(config: &ExportConfig, source: &Path, stem: &str) -> Result<PathBuf, ExportError> {
    check_binary("pandoc")?;
    check_binary("context")?;

    let abs_out_dir = fs::canonicalize(&config.output_dir)?;
    let temp_tex = abs_out_dir.join(format!("{}_raw.tex", stem));
    let raw_pdf = abs_out_dir.join(format!("{}_raw.pdf", stem));
    let out_pdf = abs_out_dir.join(format!("{}.pdf", stem));
    let template = effective_template_dir(config).join("default.tex");
    let meta = &config.metadata;

    let mut pandoc = Command::new("pandoc");
    pandoc
        .arg(source)
        .arg("-t")
        .arg("context")
        .arg("-s")
        .arg("--no-highlight")
        .arg("-o")
        .arg(&temp_tex);
    for (key, val) in [
        ("title", meta.title.as_deref()),
        ("subtitle", meta.subtitle.as_deref()),
        ("tagline", meta.tagline.as_deref()),
        ("author", meta.author.as_deref()),
        ("translator", meta.translator.as_deref()),
        ("dedication", meta.dedication.as_deref()),
        ("font", meta.font.as_deref()),
    ] {
        if let Some(v) = val {
            pandoc.arg("--metadata").arg(format!("{}={}", key, v));
        }
    }
    if meta.toc == Some(true) {
        pandoc.arg("--variable").arg("toc=true");
    }
    if template.exists() {
        pandoc.arg("--template").arg(&template);
    }
    run_command(pandoc, "Pandoc -> ConTeXt")?;

    let mut ctx = Command::new("context");
    ctx.current_dir(&abs_out_dir).arg("--batchmode");
    if meta.toc == Some(false) {
        ctx.arg("--once");
    }
    ctx.arg(&temp_tex);
    run_command(ctx, "ConTeXt")?;

    post_process_pdf_rust(config, &raw_pdf, &out_pdf)?;
    Ok(out_pdf)
}

fn prepare_epub_source(
    config: &ExportConfig,
    source: &Path,
    stem: &str,
) -> Result<(PathBuf, Option<PathBuf>), ExportError> {
    let content = fs::read_to_string(source)?;
    if !content.contains(".pdf)") {
        return Ok((source.to_path_buf(), None));
    }

    let base = base_dir(config);
    let mut out = String::with_capacity(content.len());
    let mut rest = content.as_str();
    let mut changed = false;
    let mut img_idx = 0usize;

    while let Some(open_idx) = rest.find("](") {
        out.push_str(&rest[..open_idx + 2]);
        rest = &rest[open_idx + 2..];
        let Some(close_idx) = rest.find(')') else {
            break;
        };
        let target = &rest[..close_idx];
        if target.to_ascii_lowercase().ends_with(".pdf") && !target.contains("://") {
            let pdf_path = base.join(target);
            let mut replacement: Option<String> = None;

            for ext in ["png", "svg", "jpg", "jpeg"] {
                let sibling = pdf_path.with_extension(ext);
                if sibling.is_file() {
                    if let Ok(rel) = sibling.strip_prefix(&base) {
                        replacement = Some(rel.display().to_string());
                    } else {
                        replacement = Some(sibling.display().to_string());
                    }
                    break;
                }
            }

            if replacement.is_none() && pdf_path.is_file() && check_binary("pdftoppm").is_ok() {
                img_idx += 1;
                let prefix = config.output_dir.join(format!("{}_img_{}", stem, img_idx));
                let mut conv = Command::new("pdftoppm");
                conv.arg("-png")
                    .arg("-r")
                    .arg("300")
                    .arg("-singlefile")
                    .arg(&pdf_path)
                    .arg(&prefix);
                if run_command(conv, "pdftoppm (PDF -> PNG)").is_ok() {
                    let png_path = prefix.with_extension("png");
                    if png_path.is_file() {
                        replacement = Some(png_path.display().to_string());
                    }
                }
            }

            if let Some(rep) = replacement {
                out.push_str(&rep);
                changed = true;
            } else {
                out.push_str(target);
            }
        } else {
            out.push_str(target);
        }
        out.push(')');
        rest = &rest[close_idx + 1..];
    }
    out.push_str(rest);

    if !changed {
        return Ok((source.to_path_buf(), None));
    }
    let temp_epub_md = config.output_dir.join(format!("{}_epub.md", stem));
    fs::write(&temp_epub_md, out)?;
    Ok((temp_epub_md.clone(), Some(temp_epub_md)))
}

fn export_epub(config: &ExportConfig, source: &Path, stem: &str) -> Result<PathBuf, ExportError> {
    check_binary("pandoc")?;

    let (epub_source, temp_epub_md) = prepare_epub_source(config, source, stem)?;
    let out_epub = config.output_dir.join(format!("{}.epub", stem));
    let default_css = effective_template_dir(config).join("epub.css");
    let meta = &config.metadata;

    let mut cmd = Command::new("pandoc");
    cmd.arg(&epub_source)
        .arg("-t")
        .arg("epub3")
        .arg("-o")
        .arg(&out_epub)
        .arg("--resource-path")
        .arg(base_dir(config))
        .arg("--metadata")
        .arg(format!("title={}", meta.title.clone().unwrap_or_else(|| stem.to_string())))
        .arg("--metadata")
        .arg("lang=vi");
    if meta.toc != Some(false) {
        cmd.arg("--toc").arg("--toc-depth=2");
    }
    if let Some(s) = &meta.subtitle {
        cmd.arg("--metadata").arg(format!("subtitle={}", s));
    }
    if let Some(a) = &meta.author {
        cmd.arg("--metadata").arg(format!("author={}", a));
    }
    if let Some(tr) = &meta.translator {
        cmd.arg("--metadata").arg(format!("contributor={}", tr));
    }
    match resolve_asset(config, meta.epub_css.as_deref()) {
        Some(css) => {
            cmd.arg("--css").arg(css);
        }
        None if default_css.exists() => {
            cmd.arg("--css").arg(&default_css);
        }
        None => {}
    }
    if let Some(cover) = resolve_asset(config, meta.epub_cover.as_deref()) {
        cmd.arg(format!("--epub-cover-image={}", cover.display()));
    }
    run_command(cmd, "Pandoc EPUB3")?;
    if let Some(tmp) = temp_epub_md {
        let _ = fs::remove_file(tmp);
    }
    Ok(out_epub)
}

fn run_command(mut cmd: Command, stage: &str) -> Result<(), ExportError> {
    let output = cmd.output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(ExportError::CompileFailed(format!("[{}]\n{}\n{}", stage, stderr, stdout)));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_sort_orders_numbers() {
        let mut v = vec!["10_z.md", "2_b.md", "01_a.md", "02_c.md"];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(v, vec!["01_a.md", "2_b.md", "02_c.md", "10_z.md"]);
    }

    #[test]
    fn strips_frontmatter() {
        let s = "---\ntitle: x\n---\n\n# Hello\n";
        assert_eq!(strip_yaml_frontmatter(s), "# Hello\n");
        assert_eq!(strip_yaml_frontmatter("# No fm"), "# No fm");
    }
}
