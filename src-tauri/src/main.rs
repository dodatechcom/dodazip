#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use std::io::Read;
use std::path::{Path, PathBuf};

use std::collections::HashMap;

use dodazip::{
    ArchiveBuilder, ArchiveReader, Codec, CompressionLevel, EccLevel, ExtractionSummary,
    secure_delete, split_archive_into_volumes, compress, decompress,
};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter};

static CANCEL_COMPRESSION: std::sync::OnceLock<Arc<AtomicBool>> = std::sync::OnceLock::new();

fn get_cancel_flag() -> Arc<AtomicBool> {
    CANCEL_COMPRESSION.get_or_init(|| Arc::new(AtomicBool::new(false))).clone()
}

#[derive(Serialize, Clone)]
struct ProgressPayload {
    percent: u32,
    stage: String,
}

#[tauri::command]
fn cancel_compression() -> Result<(), String> {
    get_cancel_flag().store(true, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
fn cancel_operation() -> Result<(), String> {
    get_cancel_flag().store(true, Ordering::Relaxed);
    Ok(())
}

fn format_name(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

fn detect_format(path: &Path) -> &'static str {
    // 1. Check DodaZip magic header directly
    if let Ok(mut f) = std::fs::File::open(path) {
        let mut magic = [0u8; 8];
        if f.read_exact(&mut magic).is_ok() && &magic == dodazip::MAGIC_BYTES {
            return "dzip";
        }
    }

    let name = format_name(path);
    if name.ends_with(".tar.gz") || name.ends_with(".tgz") { return "tar.gz"; }
    if name.ends_with(".tar.bz2") || name.ends_with(".tbz2") || name.ends_with(".tbz") { return "tar.bz2"; }
    if name.ends_with(".tar.xz") || name.ends_with(".txz") { return "tar.xz"; }
    if name.ends_with(".tar.br") || name.ends_with(".tbr") { return "tar.br"; }
    if name.ends_with(".tar.zst") || name.ends_with(".tzst") { return "tar.zst"; }
    if name.ends_with(".tar.lz4") { return "tar.lz4"; }
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        e if e.eq_ignore_ascii_case("dzip") => return "dzip",
        e if e.eq_ignore_ascii_case("zip")
            || e.eq_ignore_ascii_case("jar")
            || e.eq_ignore_ascii_case("war")
            || e.eq_ignore_ascii_case("ear")
            || e.eq_ignore_ascii_case("apk")
            || e.eq_ignore_ascii_case("aab")
            || e.eq_ignore_ascii_case("ipa")
            || e.eq_ignore_ascii_case("xpi")
            || e.eq_ignore_ascii_case("crx")
            || e.eq_ignore_ascii_case("whl")
            || e.eq_ignore_ascii_case("nupkg")
            || e.eq_ignore_ascii_case("epub")
            || e.eq_ignore_ascii_case("cbz")
            || e.eq_ignore_ascii_case("vsix")
            || e.eq_ignore_ascii_case("odt")
            || e.eq_ignore_ascii_case("ods")
            || e.eq_ignore_ascii_case("odp")
            || e.eq_ignore_ascii_case("docx")
            || e.eq_ignore_ascii_case("xlsx")
            || e.eq_ignore_ascii_case("pptx") => return "zip",
        e if e.eq_ignore_ascii_case("7z") || e.eq_ignore_ascii_case("cb7") => return "7z",
        e if e.eq_ignore_ascii_case("rar") || e.eq_ignore_ascii_case("cbr") => return "rar",
        e if e.eq_ignore_ascii_case("tar") || e.eq_ignore_ascii_case("cbt") => return "tar",
        e if e.eq_ignore_ascii_case("gz") || e.eq_ignore_ascii_case("gzip") => return "gz",
        e if e.eq_ignore_ascii_case("bz2") || e.eq_ignore_ascii_case("bzip2") => return "bz2",
        e if e.eq_ignore_ascii_case("xz") => return "xz",
        e if e.eq_ignore_ascii_case("lzma") => return "lzma",
        e if e.eq_ignore_ascii_case("br") => return "br",
        e if e.eq_ignore_ascii_case("zst") => return "zst",
        e if e.eq_ignore_ascii_case("lz4") => return "lz4",
        e if e.eq_ignore_ascii_case("lzh") || e.eq_ignore_ascii_case("lha") => return "lzh",
        e if e.eq_ignore_ascii_case("rpm") => return "rpm",
        e if e.eq_ignore_ascii_case("001") || e.eq_ignore_ascii_case("z01") => return "split001",
        e if e.eq_ignore_ascii_case("cpio") => return "cpio",
        e if e.eq_ignore_ascii_case("msi") => return "msi",
        e if e.eq_ignore_ascii_case("cab") => return "cab",
        e if e.eq_ignore_ascii_case("deb") => return "deb",
        e if e.eq_ignore_ascii_case("ar") => return "ar",
        e if e.eq_ignore_ascii_case("a") => return "ar",
        e if e.eq_ignore_ascii_case("iso") => return "iso",
        e if e.eq_ignore_ascii_case("dmg") => return "dmg",
        e if e.eq_ignore_ascii_case("squashfs") || e.eq_ignore_ascii_case("sqfs") || e.eq_ignore_ascii_case("snap") => return "squashfs",
        _ => {}
    }

    // Inspect magic bytes via `infer` for files without or with misleading extensions
    if let Ok(Some(kind)) = infer::get_from_path(path) {
        match kind.mime_type() {
            "application/zip"
            | "application/java-archive"
            | "application/vnd.android.package-archive"
            | "application/epub+zip" => return "zip",
            "application/x-7z-compressed" => return "7z",
            "application/vnd.rar" | "application/x-rar-compressed" => return "rar",
            "application/x-tar" => return "tar",
            "application/gzip" => return "gz",
            "application/x-bzip2" => return "bz2",
            "application/x-xz" => return "xz",
            "application/zstd" => return "zst",
            "application/x-lz4" => return "lz4",
            "application/x-cpio" => return "cpio",
            "application/x-msi" | "application/x-ole-storage" => return "msi",
            "application/x-iso9660-image" => return "iso",
            "application/vnd.ms-cab-compressed" => return "cab",
            _ => {}
        }
    }

    "unknown"
}

fn detect_output_format(path: &Path) -> &'static str {
    let name = format_name(path);
    if name.ends_with(".tar.gz") || name.ends_with(".tgz") { return "tar.gz"; }
    if name.ends_with(".tar.bz2") || name.ends_with(".tbz2") { return "tar.bz2"; }
    if name.ends_with(".tar.xz") || name.ends_with(".txz") { return "tar.xz"; }
    if name.ends_with(".tar.br") || name.ends_with(".tbr") { return "tar.br"; }
    if name.ends_with(".tar.zst") || name.ends_with(".tzst") { return "tar.zst"; }
    if name.ends_with(".tar.lz4") { return "tar.lz4"; }
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        e if e.eq_ignore_ascii_case("dzip") => "dzip",
        e if e.eq_ignore_ascii_case("zip") => "zip",
        e if e.eq_ignore_ascii_case("7z") => "7z",
        e if e.eq_ignore_ascii_case("tar") => "tar",
        e if e.eq_ignore_ascii_case("gz") => "gz",
        e if e.eq_ignore_ascii_case("bz2") => "bz2",
        e if e.eq_ignore_ascii_case("xz") => "xz",
        e if e.eq_ignore_ascii_case("br") => "br",
        e if e.eq_ignore_ascii_case("zst") => "zst",
        e if e.eq_ignore_ascii_case("lz4") => "lz4",
        _ => "dzip",
    }
}

#[tauri::command]
fn detect_archive_format(path: String) -> String {
    detect_format(Path::new(&path)).to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileInfo {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub is_dir: bool,
    pub is_file: bool,
    pub modified: Option<u64>,
    pub file_type: Option<String>,
    pub attributes: Option<String>,
}

#[cfg(windows)]
fn get_file_attributes_str(metadata: &std::fs::Metadata) -> String {
    use std::os::windows::fs::MetadataExt;
    let attr = metadata.file_attributes();
    let mut s = String::new();
    if metadata.is_dir() {
        s.push('D');
    }
    // FILE_ATTRIBUTE_READONLY = 0x00000001
    if (attr & 0x00000001) != 0 {
        s.push('R');
    }
    // FILE_ATTRIBUTE_HIDDEN = 0x00000002
    if (attr & 0x00000002) != 0 {
        s.push('H');
    }
    // FILE_ATTRIBUTE_SYSTEM = 0x00000004
    if (attr & 0x00000004) != 0 {
        s.push('S');
    }
    // FILE_ATTRIBUTE_ARCHIVE = 0x00000020
    if (attr & 0x00000020) != 0 {
        s.push('A');
    }
    if s.is_empty() {
        if metadata.is_file() { "A".to_string() } else { "".to_string() }
    } else {
        s
    }
}

#[cfg(not(windows))]
fn get_file_attributes_str(metadata: &std::fs::Metadata) -> String {
    if metadata.is_dir() { "D".to_string() } else { "A".to_string() }
}

fn get_file_type_str(name: &str, is_dir: bool) -> String {
    if is_dir {
        return "File folder".to_string();
    }
    let lower = name.to_lowercase();
    if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        return "GZIP Tarball Archive".to_string();
    }
    if lower.ends_with(".tar.bz2") || lower.ends_with(".tbz2") {
        return "BZIP2 Tarball Archive".to_string();
    }
    if lower.ends_with(".tar.xz") || lower.ends_with(".txz") {
        return "XZ Tarball Archive".to_string();
    }
    let ext = std::path::Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    match ext.as_str() {
        "dzip" => "DodaZip Secure Vault",
        "zip" => "ZIP Archive",
        "7z" => "7-Zip Archive",
        "rar" => "RAR Archive",
        "tar" => "TAR Archive",
        "gz" => "GZIP Compressed File",
        "bz2" => "BZIP2 Compressed File",
        "xz" => "XZ Compressed File",
        "iso" => "Disc Image (ISO)",
        "dmg" => "Apple Disk Image",
        "cab" => "Windows Cabinet File",
        "deb" => "Debian Linux Package",
        "rpm" => "Red Hat Package",
        "exe" => "Application",
        "msi" => "Windows Installer Package",
        "bat" | "cmd" => "Windows Command Script",
        "ps1" => "PowerShell Script",
        "sh" => "Shell Script",
        "jpg" | "jpeg" => "JPEG Image",
        "png" => "PNG Image",
        "gif" => "GIF Image",
        "bmp" => "Bitmap Image",
        "svg" => "SVG Vector Image",
        "webp" => "WebP Image",
        "ico" => "Icon File",
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "webm" => "Video File",
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" => "Audio File",
        "pdf" => "PDF Document",
        "doc" | "docx" => "Microsoft Word Document",
        "xls" | "xlsx" => "Microsoft Excel Worksheet",
        "ppt" | "pptx" => "Microsoft PowerPoint Presentation",
        "txt" => "Text Document",
        "md" => "Markdown Document",
        "json" => "JSON Document",
        "xml" => "XML Document",
        "csv" => "CSV Spreadsheet",
        "html" | "htm" => "HTML Document",
        "css" => "Cascading Style Sheet",
        "js" => "JavaScript File",
        "ts" | "tsx" => "TypeScript File",
        "rs" => "Rust Source File",
        "py" => "Python Source File",
        "c" | "cpp" | "h" | "hpp" => "C/C++ Source File",
        "java" => "Java Source File",
        "dll" => "Application Extension",
        "sys" => "System File",
        "log" => "Log File",
        "ini" | "cfg" | "conf" | "toml" | "yaml" | "yml" => "Configuration File",
        "" => "File",
        other => return format!("{} File", other.to_uppercase()),
    }.to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchiveEntry {
    pub path: String,
    pub size: u64,
    pub chunks: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompressionOptions {
    pub codec: String,
    pub level: String,
    pub dedup: bool,
    pub password: Option<String>,
    pub ecc_level: Option<String>,
    pub split_size: Option<u64>,
    pub respect_gitignore: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasswordStrengthResult {
    pub score: u8,
    pub crack_time: String,
    pub warning: Option<String>,
    pub suggestions: Vec<String>,
}

#[tauri::command]
fn check_password_strength(password: String) -> PasswordStrengthResult {
    if password.is_empty() {
        return PasswordStrengthResult {
            score: 0,
            crack_time: "instant".to_string(),
            warning: None,
            suggestions: vec![],
        };
    }
    let entropy = zxcvbn::zxcvbn(&password, &[]);
    let score: u8 = entropy.score().into();
    let crack_time = entropy
        .crack_times()
        .offline_slow_hashing_1e4_per_second()
        .to_string();
    let (warning, suggestions) = match entropy.feedback() {
        Some(fb) => (
            fb.warning().map(|w| w.to_string()),
            fb.suggestions().iter().map(|s| s.to_string()).collect(),
        ),
        None => (None, vec![]),
    };
    PasswordStrengthResult {
        score,
        crack_time,
        warning,
        suggestions,
    }
}

fn send_os_notification(title: &str, body: &str) {
    let title = title.to_string();
    let body = body.to_string();
    std::thread::spawn(move || {
        let _ = notify_rust::Notification::new()
            .summary(&title)
            .body(&body)
            .appname("DodaZip")
            .show();
    });
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ExtractionOptions {
    pub password: Option<String>,
    pub smart_unpack: Option<bool>,
    pub selected_files: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifyResult {
    pub valid: bool,
    pub entries: usize,
    pub total_size: u64,
    pub error: Option<String>,
}

fn get_home_dir() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"))
}

fn parse_codec(s: &str) -> Codec {
    match s.to_lowercase().as_str() {
        "store" => Codec::Store,
        "zstd" => Codec::Zstd,
        "lz4" => Codec::Lz4,
        "lzma2" => Codec::Lzma2,
        _ => Codec::Zstd,
    }
}

fn parse_level(s: &str) -> CompressionLevel {
    match s.to_lowercase().as_str() {
        "fast" => CompressionLevel::Fast,
        "balanced" => CompressionLevel::Balanced,
        "maximum" => CompressionLevel::Maximum,
        _ => CompressionLevel::Balanced,
    }
}

fn parse_ecc_level(s: &str) -> EccLevel {
    match s.to_lowercase().as_str() {
        "low" => EccLevel::Low,
        "medium" => EccLevel::Medium,
        "high" => EccLevel::High,
        _ => EccLevel::Low,
    }
}

#[tauri::command]
async fn list_directory(path: Option<String>) -> Result<Vec<FileInfo>, String> {
    let dir_path = path
        .map(PathBuf::from)
        .unwrap_or_else(get_home_dir);

    let mut entries = Vec::new();

    if let Some(parent) = dir_path.parent() {
        entries.push(FileInfo {
            path: parent.to_string_lossy().to_string(),
            name: "..".to_string(),
            size: 0,
            is_dir: true,
            is_file: false,
            modified: None,
            file_type: Some("File folder".to_string()),
            attributes: Some("D".to_string()),
        });
    }

    let read_dir = std::fs::read_dir(&dir_path)
        .map_err(|e| e.to_string())?;

    for entry in read_dir {
        let entry = entry.map_err(|e| e.to_string())?;
        let metadata = entry.metadata().map_err(|e| e.to_string())?;
        let file_name = entry.file_name().to_string_lossy().to_string();
        let is_dir = metadata.is_dir();
        let modified = metadata.modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs());
        let file_type = Some(get_file_type_str(&file_name, is_dir));
        let attributes = Some(get_file_attributes_str(&metadata));
        
        entries.push(FileInfo {
            path: entry.path().to_string_lossy().to_string(),
            name: file_name,
            size: metadata.len(),
            is_dir,
            is_file: metadata.is_file(),
            modified,
            file_type,
            attributes,
        });
    }

    entries.sort_by(|a, b| {
        if a.is_dir != b.is_dir {
            a.is_dir.cmp(&b.is_dir).reverse()
        } else {
            a.name.to_lowercase().cmp(&b.name.to_lowercase())
        }
    });

    Ok(entries)
}

fn is_already_compressed_tauri(path: &Path) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    matches!(
        ext.as_str(),
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "mp4" | "mkv" | "avi" | "mov" | "mp3" | "zip" | "7z" | "rar" | "gz" | "bz2" | "xz" | "dzip"
    )
}

fn get_optimal_zip_options_tauri<'a>(path: &Path, password: Option<&'a str>) -> zip::write::FileOptions<'a, ()> {
    let base = if is_already_compressed_tauri(path) {
        zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored)
    } else {
        zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .compression_level(Some(9))
    };
    if let Some(pwd) = password {
        base.with_aes_encryption(zip::AesMode::Aes256, pwd)
    } else {
        base
    }
}

fn add_dir_to_zip(
    zip: &mut zip::ZipWriter<std::fs::File>,
    dir: &Path,
    root: &Path,
    password: Option<&str>,
    cancel: &Arc<AtomicBool>,
) -> Result<(), String> {
    for entry in std::fs::read_dir(dir).map_err(|e| e.to_string())? {
        if cancel.load(Ordering::Relaxed) {
            return Err("Compression cancelled by user".to_string());
        }
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let name = path.strip_prefix(root).unwrap_or(&path)
            .to_string_lossy().replace('\\', "/");
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            let dir_opts = zip::write::SimpleFileOptions::default();
            zip.add_directory(&name, dir_opts)
                .map_err(|e| format!("Failed to add dir to zip: {}", e))?;
            add_dir_to_zip(zip, &path, root, password, cancel)?;
        } else {
            let file_opts = get_optimal_zip_options_tauri(&path, password);
            zip.start_file(&name, file_opts)
                .map_err(|e| format!("Failed to add file to zip: {}", e))?;
            let mut f = std::fs::File::open(&path)
                .map_err(|e| format!("Failed to open {}: {}", path.display(), e))?;
            std::io::copy(&mut f, zip)
                .map_err(|e| format!("Failed to write to zip: {}", e))?;
        }
    }
    Ok(())
}

fn compress_zip(inputs: Vec<String>, output: &Path, password: Option<&str>) -> Result<(), String> {
    let cancel = get_cancel_flag();
    let file = std::fs::File::create(output)
        .map_err(|e| format!("Failed to create zip: {}", e))?;
    let mut zip = zip::ZipWriter::new(file);

    for input in &inputs {
        if cancel.load(Ordering::Relaxed) {
            drop(zip);
            let _ = std::fs::remove_file(output);
            return Err("Compression cancelled by user".to_string());
        }
        let path = Path::new(input);
        if path.is_dir() {
            let root = path.parent().unwrap_or(path);
            let dir_name = path.strip_prefix(root).unwrap_or(path)
                .to_string_lossy().replace('\\', "/");
            let dir_name_entry = if dir_name.ends_with('/') { dir_name } else { format!("{}/", dir_name) };
            let dir_opts = zip::write::SimpleFileOptions::default();
            zip.add_directory(&dir_name_entry, dir_opts)
                .map_err(|e| format!("Failed to add dir: {}", e))?;
            if let Err(e) = add_dir_to_zip(&mut zip, path, root, password, &cancel) {
                drop(zip);
                let _ = std::fs::remove_file(output);
                return Err(e);
            }
        } else {
            let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
            let file_opts = get_optimal_zip_options_tauri(path, password);
            zip.start_file(&name, file_opts)
                .map_err(|e| format!("Failed to add file to zip: {}", e))?;
            let mut f = std::fs::File::open(path)
                .map_err(|e| format!("Failed to open {}: {}", input, e))?;
            std::io::copy(&mut f, &mut zip)
                .map_err(|e| format!("Failed to write to zip: {}", e))?;
        }
    }

    zip.finish().map_err(|e| {
        let _ = std::fs::remove_file(output);
        format!("Failed to finalize zip: {}", e)
    })?;
    Ok(())
}

fn compress_sevenz(inputs: Vec<String>, output: &Path) -> Result<(), String> {
    let cancel = get_cancel_flag();
    let mut sz = sevenz_rust::SevenZWriter::create(output)
        .map_err(|e| format!("Failed to create 7z: {}", e))?;

    for input in &inputs {
        if cancel.load(Ordering::Relaxed) {
            drop(sz);
            let _ = std::fs::remove_file(output);
            return Err("Compression cancelled by user".to_string());
        }
        let path = Path::new(input);
        if path.is_dir() {
            sz.push_source_path(path, |_| true)
                .map_err(|e| format!("Failed to add directory to 7z: {}", e))?;
        } else {
            let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
            let entry = sevenz_rust::SevenZArchiveEntry::from_path(path, name);
            let file = std::fs::File::open(path)
                .map_err(|e| format!("Failed to open {}: {}", input, e))?;
            sz.push_archive_entry(entry, Some(file))
                .map_err(|e| format!("Failed to add file to 7z: {}", e))?;
        }
    }

    sz.finish().map_err(|e| {
        let _ = std::fs::remove_file(output);
        format!("Failed to finalize 7z: {}", e)
    })?;
    Ok(())
}

async fn compress_dzip(app_handle: AppHandle, inputs: Vec<String>, output: &Path, options: CompressionOptions) -> Result<(), String> {
    let cancel = get_cancel_flag();
    cancel.store(false, Ordering::Relaxed);

    let _ = app_handle.emit("compress_progress", ProgressPayload {
        percent: 0,
        stage: "Initializing archive...".to_string(),
    });
    let _ = app_handle.emit("compress_progress_pct", 0u32);
    
    let app_handle_prog = app_handle.clone();
    let mut builder = ArchiveBuilder::new()
        .with_codec(parse_codec(&options.codec))
        .with_level(parse_level(&options.level))
        .with_deduplication(options.dedup)
        .with_password(options.password)
        .with_cancellation(cancel.clone())
        .with_progress(move |pct, stage| {
            let _ = app_handle_prog.emit("compress_progress", ProgressPayload {
                percent: pct,
                stage: stage.to_string(),
            });
            let _ = app_handle_prog.emit("compress_progress_pct", pct);
        });

    if let Some(ecc) = options.ecc_level {
        builder = builder.with_ecc(Some(parse_ecc_level(&ecc)));
    }

    let total = inputs.len();
    for (i, input) in inputs.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            let _ = std::fs::remove_file(output);
            return Err("Compression cancelled by user".to_string());
        }

        let input_path = PathBuf::from(input);
        let metadata = std::fs::metadata(&input_path)
            .map_err(|e| format!("Failed to read input {}: {}", input, e))?;

        let file_name = input_path.file_name().unwrap_or_default().to_string_lossy();
        let pct = (i * 50 / total.max(1)) as u32;
        let _ = app_handle.emit("compress_progress", ProgressPayload {
            percent: pct,
            stage: format!("Packing {} ({}/{})...", file_name, i + 1, total),
        });

        if metadata.is_file() {
            builder.add_file(&input_path, None)
                .map_err(|e| {
                    if cancel.load(Ordering::Relaxed) {
                        let _ = std::fs::remove_file(output);
                        "Compression cancelled by user".to_string()
                    } else {
                        e.to_string()
                    }
                })?;
        } else if metadata.is_dir() {
            let base = input_path.parent();
            builder.add_directory(&input_path, base)
                .map_err(|e| {
                    if cancel.load(Ordering::Relaxed) {
                        let _ = std::fs::remove_file(output);
                        "Compression cancelled by user".to_string()
                    } else {
                        e.to_string()
                    }
                })?;
        }
    }

    if cancel.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(output);
        return Err("Compression cancelled by user".to_string());
    }

    let file = std::fs::File::create(output)
        .map_err(|e| format!("Failed to create output: {}", e))?;
    
    let mut writer = std::io::BufWriter::new(file);
    if let Err(e) = builder.build(&mut writer) {
        drop(writer);
        let _ = std::fs::remove_file(output);
        if cancel.load(Ordering::Relaxed) {
            return Err("Compression cancelled by user".to_string());
        }
        return Err(e.to_string());
    }
    use std::io::Write;
    if let Err(e) = writer.flush() {
        drop(writer);
        let _ = std::fs::remove_file(output);
        return Err(format!("Failed to flush archive: {}", e));
    }
    
    let _ = app_handle.emit("compress_progress", ProgressPayload {
        percent: 100,
        stage: "Complete!".to_string(),
    });
    let _ = app_handle.emit("compress_progress_pct", 100u32);
    Ok(())
}

fn list_dzip_entries(path: &Path, password: Option<&str>) -> Result<Vec<ArchiveEntry>, String> {
    let file = std::fs::File::open(path)
        .map_err(|e| format!("Failed to open archive: {}", e))?;
    let mut reader = std::io::BufReader::new(file);
    let archive = ArchiveReader::new(&mut reader, password).map_err(|e| e.to_string())?;
    Ok(archive.entries().iter().map(|e| ArchiveEntry {
        path: e.path.clone(),
        size: e.file_size,
        chunks: e.chunk_refs.len(),
    }).collect())
}

fn decode_zip_entry_name(raw: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(raw) {
        return s.to_string();
    }
    let (decoded, _, _) = encoding_rs::WINDOWS_1252.decode(raw);
    decoded.into_owned()
}

fn list_zip_entries(path: &Path) -> Result<Vec<ArchiveEntry>, String> {
    let file = std::fs::File::open(path)
        .map_err(|e| format!("Failed to open archive: {}", e))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| format!("Failed to read ZIP archive: {}", e))?;
    let mut entries = Vec::with_capacity(archive.len());
    for i in 0..archive.len() {
        let entry = archive.by_index(i)
            .map_err(|e| format!("Failed to read ZIP entry: {}", e))?;
        let name = decode_zip_entry_name(entry.name_raw());
        let size = entry.size();
        let is_dir = entry.is_dir();
        if !is_dir {
            entries.push(ArchiveEntry { path: name, size, chunks: 0 });
        }
    }
    Ok(entries)
}

fn list_sevenz_entries(path: &Path, password: Option<&str>) -> Result<Vec<ArchiveEntry>, String> {
    let sz_password = match password {
        Some(pw) => sevenz_rust::Password::from(pw),
        None => sevenz_rust::Password::empty(),
    };
    let archive = sevenz_rust::SevenZReader::open(path, sz_password)
        .map_err(|e| format!("Failed to read 7z archive: {}", e))?;
    Ok(archive.archive().files.iter().filter_map(|e| {
        if e.is_directory() { return None; }
        Some(ArchiveEntry { path: e.name.clone(), size: e.size, chunks: 0 })
    }).collect())
}

fn list_rar_entries(path: &Path, password: Option<&str>) -> Result<Vec<ArchiveEntry>, String> {
    let archive = match password {
        Some(pw) => unrar::Archive::with_password(path, pw).open_for_listing()
            .map_err(|e| format!("Failed to open RAR archive: {}", e))?,
        None => unrar::Archive::new(path).open_for_listing()
            .map_err(|e| format!("Failed to open RAR archive: {}", e))?,
    };
    let mut entries = Vec::new();
    for entry in archive {
        let entry = entry.map_err(|e| format!("Failed to read RAR entry: {}", e))?;
        let name = entry.filename.to_string_lossy().to_string();
        let size = entry.unpacked_size;
        if !entry.is_directory() {
            entries.push(ArchiveEntry { path: name, size, chunks: 0 });
        }
    }
    Ok(entries)
}

fn open_tar_list(path: &Path) -> Result<tar::Archive<Box<dyn Read>>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    Ok(tar::Archive::new(Box::new(file)))
}

fn open_targz_list(path: &Path) -> Result<tar::Archive<Box<dyn Read>>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let decoder = flate2::read::GzDecoder::new(file);
    Ok(tar::Archive::new(Box::new(decoder)))
}

fn open_tarbz2_list(path: &Path) -> Result<tar::Archive<Box<dyn Read>>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let decoder = bzip2::read::BzDecoder::new(file);
    Ok(tar::Archive::new(Box::new(decoder)))
}

fn open_tarxz_list(path: &Path) -> Result<tar::Archive<Box<dyn Read>>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let decoder = xz2::read::XzDecoder::new(file);
    Ok(tar::Archive::new(Box::new(decoder)))
}

fn open_tarbr_list(path: &Path) -> Result<tar::Archive<Box<dyn Read>>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let decoder = brotli::Decompressor::new(file, 4096);
    Ok(tar::Archive::new(Box::new(decoder)))
}

fn open_tarzst_list(path: &Path) -> Result<tar::Archive<Box<dyn Read>>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let decoder = zstd::stream::read::Decoder::new(file).map_err(|e| e.to_string())?;
    Ok(tar::Archive::new(Box::new(decoder)))
}

fn open_tarlz4_list(path: &Path) -> Result<tar::Archive<Box<dyn Read>>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let decoder = lz4_flex::frame::FrameDecoder::new(file);
    Ok(tar::Archive::new(Box::new(decoder)))
}

fn list_tar_archive(mut archive: tar::Archive<Box<dyn Read>>) -> Result<Vec<ArchiveEntry>, String> {
    let mut entries = Vec::new();
    for entry in archive.entries().map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path().map_err(|e| e.to_string())?.to_string_lossy().to_string();
        let size = entry.size();
        if path.ends_with('/') { continue; }
        entries.push(ArchiveEntry { path, size, chunks: 0 });
    }
    Ok(entries)
}

fn emit_extract_progress(app_handle: Option<&AppHandle>, percent: u32, stage: String) {
    if let Some(app) = app_handle {
        let _ = app.emit("extract_progress", ProgressPayload { percent, stage });
        let _ = app.emit("extract_progress_pct", percent);
    }
}

fn extract_tar_archive<R: Read>(
    app_handle: Option<&AppHandle>,
    reader: R,
    output_dir: &Path,
    selected_files: Option<&[String]>,
    cancel: &Arc<AtomicBool>,
) -> Result<(), String> {
    let mut archive = tar::Archive::new(reader);
    let mut processed: usize = 0;
    for entry_res in archive.entries().map_err(|e| e.to_string())? {
        if cancel.load(Ordering::Relaxed) {
            return Err("Extraction cancelled by user".to_string());
        }
        processed += 1;
        if processed == 1 || processed % 250 == 0 {
            let pct = std::cmp::min(95, ((processed / 250) * 2 + 5) as u32);
            emit_extract_progress(app_handle, pct, format!("Extracting TAR entries ({} files)...", processed));
        }
        let mut entry = entry_res.map_err(|e| e.to_string())?;
        let path = entry.path().map_err(|e| e.to_string())?.to_string_lossy().to_string();
        let raw_norm = path.replace('\\', "/");
        if let Some(selected) = selected_files {
            let matched = selected.iter().any(|sel| {
                let sel_norm = sel.replace('\\', "/").trim_end_matches('/').to_string();
                raw_norm == sel_norm || raw_norm.starts_with(&format!("{}/", sel_norm))
            });
            if !matched {
                continue;
            }
        }
        let safe_rel = match dodazip::sanitize_relative_path(&raw_norm) {
            Some(p) => p,
            None => continue,
        };
        let target_path = output_dir.join(&safe_rel);
        if entry.header().entry_type().is_dir() {
            std::fs::create_dir_all(&target_path).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = target_path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out_file = std::fs::File::create(&target_path).map_err(|e| e.to_string())?;
            let mut limited = (&mut entry).take(50 * 1024 * 1024 * 1024);
            std::io::copy(&mut limited, &mut out_file).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn open_gz_decompress(path: &Path) -> Result<impl Read, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    Ok(flate2::read::GzDecoder::new(file))
}

fn list_gz_entries(path: &Path) -> Result<Vec<ArchiveEntry>, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let base = name.strip_suffix(".gz").unwrap_or(&name).to_string();
    let mut decoder = open_gz_decompress(path)?;
    let size = std::io::copy(&mut decoder, &mut std::io::sink()).map_err(|e| e.to_string())?;
    Ok(vec![ArchiveEntry { path: base, size, chunks: 0 }])
}

fn extract_gz(archive_path: &Path, output_dir: &Path) -> Result<(), String> {
    let name = archive_path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let out_name = name.strip_suffix(".gz").unwrap_or(&name);
    let out_path = output_dir.join(out_name);
    let mut decoder = open_gz_decompress(archive_path)?;
    let mut out_file = std::fs::File::create(&out_path)
        .map_err(|e| format!("Failed to create {}: {}", out_path.display(), e))?;
    std::io::copy(&mut decoder, &mut out_file)
        .map_err(|e| format!("Failed to decompress gz: {}", e))?;
    Ok(())
}

fn list_bz2_entries(path: &Path) -> Result<Vec<ArchiveEntry>, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let base = name.strip_suffix(".bz2").unwrap_or(&name).to_string();
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut decoder = bzip2::read::BzDecoder::new(file);
    let size = std::io::copy(&mut decoder, &mut std::io::sink()).map_err(|e| e.to_string())?;
    Ok(vec![ArchiveEntry { path: base, size, chunks: 0 }])
}

fn extract_bz2(archive_path: &Path, output_dir: &Path) -> Result<(), String> {
    let name = archive_path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let out_name = name.strip_suffix(".bz2").unwrap_or(&name);
    let out_path = output_dir.join(out_name);
    let file = std::fs::File::open(archive_path).map_err(|e| e.to_string())?;
    let mut decoder = bzip2::read::BzDecoder::new(file);
    let mut out_file = std::fs::File::create(&out_path)
        .map_err(|e| format!("Failed to create {}: {}", out_path.display(), e))?;
    std::io::copy(&mut decoder, &mut out_file)
        .map_err(|e| format!("Failed to decompress bz2: {}", e))?;
    Ok(())
}

fn list_xz_entries(path: &Path) -> Result<Vec<ArchiveEntry>, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let base = name.strip_suffix(".xz").unwrap_or(&name).to_string();
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut decoder = xz2::read::XzDecoder::new(file);
    let size = std::io::copy(&mut decoder, &mut std::io::sink()).map_err(|e| e.to_string())?;
    Ok(vec![ArchiveEntry { path: base, size, chunks: 0 }])
}

fn extract_xz(archive_path: &Path, output_dir: &Path) -> Result<(), String> {
    let name = archive_path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let out_name = name.strip_suffix(".xz").unwrap_or(&name);
    let out_path = output_dir.join(out_name);
    let file = std::fs::File::open(archive_path).map_err(|e| e.to_string())?;
    let mut decoder = xz2::read::XzDecoder::new(file);
    let mut out_file = std::fs::File::create(&out_path)
        .map_err(|e| format!("Failed to create {}: {}", out_path.display(), e))?;
    std::io::copy(&mut decoder, &mut out_file)
        .map_err(|e| format!("Failed to decompress xz: {}", e))?;
    Ok(())
}

fn open_br_decompress(path: &Path) -> Result<impl Read, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    Ok(brotli::Decompressor::new(file, 4096))
}

fn list_br_entries(path: &Path) -> Result<Vec<ArchiveEntry>, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let base = name.strip_suffix(".br").unwrap_or(&name).to_string();
    let mut decoder = open_br_decompress(path)?;
    let size = std::io::copy(&mut decoder, &mut std::io::sink()).map_err(|e| e.to_string())?;
    Ok(vec![ArchiveEntry { path: base, size, chunks: 0 }])
}

fn extract_br(archive_path: &Path, output_dir: &Path) -> Result<(), String> {
    let name = archive_path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let out_name = name.strip_suffix(".br").unwrap_or(&name);
    let out_path = output_dir.join(out_name);
    let mut decoder = open_br_decompress(archive_path)?;
    let mut out_file = std::fs::File::create(&out_path)
        .map_err(|e| format!("Failed to create {}: {}", out_path.display(), e))?;
    std::io::copy(&mut decoder, &mut out_file)
        .map_err(|e| format!("Failed to decompress br: {}", e))?;
    Ok(())
}

fn list_zst_entries(path: &Path) -> Result<Vec<ArchiveEntry>, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let base = name.strip_suffix(".zst").unwrap_or(&name).to_string();
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut decoder = zstd::stream::read::Decoder::new(file).map_err(|e| e.to_string())?;
    let size = std::io::copy(&mut decoder, &mut std::io::sink()).map_err(|e| e.to_string())?;
    Ok(vec![ArchiveEntry { path: base, size, chunks: 0 }])
}

fn extract_zst(archive_path: &Path, output_dir: &Path) -> Result<(), String> {
    let name = archive_path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let out_name = name.strip_suffix(".zst").unwrap_or(&name);
    let out_path = output_dir.join(out_name);
    let file = std::fs::File::open(archive_path).map_err(|e| e.to_string())?;
    let mut decoder = zstd::stream::read::Decoder::new(file).map_err(|e| e.to_string())?;
    let mut out_file = std::fs::File::create(&out_path)
        .map_err(|e| format!("Failed to create {}: {}", out_path.display(), e))?;
    std::io::copy(&mut decoder, &mut out_file)
        .map_err(|e| format!("Failed to decompress zst: {}", e))?;
    Ok(())
}

fn list_lz4_entries(path: &Path) -> Result<Vec<ArchiveEntry>, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let base = name.strip_suffix(".lz4").unwrap_or(&name).to_string();
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut decoder = lz4_flex::frame::FrameDecoder::new(file);
    let size = std::io::copy(&mut decoder, &mut std::io::sink()).map_err(|e| e.to_string())?;
    Ok(vec![ArchiveEntry { path: base, size, chunks: 0 }])
}

fn extract_lz4(archive_path: &Path, output_dir: &Path) -> Result<(), String> {
    let name = archive_path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let out_name = name.strip_suffix(".lz4").unwrap_or(&name);
    let out_path = output_dir.join(out_name);
    let file = std::fs::File::open(archive_path).map_err(|e| e.to_string())?;
    let mut decoder = lz4_flex::frame::FrameDecoder::new(file);
    let mut out_file = std::fs::File::create(&out_path)
        .map_err(|e| format!("Failed to create {}: {}", out_path.display(), e))?;
    std::io::copy(&mut decoder, &mut out_file)
        .map_err(|e| format!("Failed to decompress lz4: {}", e))?;
    Ok(())
}

fn list_cpio_entries(path: &Path) -> Result<Vec<ArchiveEntry>, String> {
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut entries = Vec::new();
    loop {
        let reader = cpio::NewcReader::new(&mut file).map_err(|e| e.to_string())?;
        let entry = reader.entry();
        if entry.is_trailer() {
            break;
        }
        let name = entry.name().to_string();
        let size = entry.file_size() as u64;
        if size > 0 || !name.ends_with('/') {
            entries.push(ArchiveEntry { path: name, size, chunks: 0 });
        }
        reader.finish().map_err(|e| e.to_string())?;
    }
    Ok(entries)
}

fn extract_cpio(archive_path: &Path, output_dir: &Path, selected_files: Option<&[String]>, cancel: &Arc<AtomicBool>) -> Result<(), String> {
    let mut file = std::fs::File::open(archive_path).map_err(|e| e.to_string())?;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Extraction cancelled by user".to_string());
        }
        let mut reader = cpio::NewcReader::new(&mut file).map_err(|e| e.to_string())?;
        let entry = reader.entry();
        if entry.is_trailer() {
            break;
        }
        let raw_name = entry.name().replace('\\', "/");
        let file_size = entry.file_size();
        let is_dir = (entry.mode() & 0o170000) == 0o040000;
        let matched = if let Some(selected) = selected_files {
            selected.iter().any(|sel| {
                let sel_norm = sel.replace('\\', "/").trim_end_matches('/').to_string();
                raw_name == sel_norm || raw_name.starts_with(&format!("{}/", sel_norm))
            })
        } else {
            true
        };
        if matched {
            if let Some(safe_rel) = dodazip::sanitize_relative_path(&raw_name) {
                let out_path = output_dir.join(&safe_rel);
                if is_dir {
                    std::fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
                } else if file_size > 0 || !raw_name.ends_with('/') {
                    if let Some(parent) = out_path.parent() {
                        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                    }
                    let mut out_file = std::fs::File::create(&out_path).map_err(|e| e.to_string())?;
                    std::io::copy(&mut reader, &mut out_file).map_err(|e| e.to_string())?;
                }
            }
        }
        reader.finish().map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn list_msi_entries(path: &Path) -> Result<Vec<ArchiveEntry>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let comp = cfb::CompoundFile::open(file).map_err(|e| format!("Failed to open OLE/MSI container: {}", e))?;
    let mut entries = Vec::new();
    for entry in comp.walk() {
        if entry.is_stream() {
            let p = entry.path().to_string_lossy().trim_start_matches('/').to_string();
            if !p.is_empty() {
                entries.push(ArchiveEntry {
                    path: p,
                    size: entry.len(),
                    chunks: 0,
                });
            }
        }
    }
    Ok(entries)
}

fn extract_msi(archive_path: &Path, output_dir: &Path, selected_files: Option<&[String]>, cancel: &Arc<AtomicBool>) -> Result<(), String> {
    let file = std::fs::File::open(archive_path).map_err(|e| e.to_string())?;
    let mut comp = cfb::CompoundFile::open(file).map_err(|e| format!("Failed to open OLE/MSI container: {}", e))?;
    let stream_paths: Vec<PathBuf> = comp.walk()
        .filter(|e| e.is_stream())
        .map(|e| e.path().to_path_buf())
        .collect();
    for sp in stream_paths {
        if cancel.load(Ordering::Relaxed) {
            return Err("Extraction cancelled by user".to_string());
        }
        let raw_name = sp.to_string_lossy().trim_start_matches('/').replace('\\', "/");
        if raw_name.is_empty() { continue; }
        if let Some(selected) = selected_files {
            let matched = selected.iter().any(|sel| {
                let sel_norm = sel.replace('\\', "/").trim_end_matches('/').to_string();
                raw_name == sel_norm || raw_name.starts_with(&format!("{}/", sel_norm))
            });
            if !matched { continue; }
        }
        let safe_rel = match dodazip::sanitize_relative_path(&raw_name) {
            Some(p) => p,
            None => continue,
        };
        let out_path = output_dir.join(&safe_rel);
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut stream = comp.open_stream(&sp).map_err(|e| e.to_string())?;
        let mut out_file = std::fs::File::create(&out_path).map_err(|e| e.to_string())?;
        std::io::copy(&mut stream, &mut out_file).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn list_lzma_entries(path: &Path) -> Result<Vec<ArchiveEntry>, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let base = name.strip_suffix(".lzma").unwrap_or(&name).to_string();
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut reader = std::io::BufReader::new(file);
    let mut sink = std::io::sink();
    lzma_rs::lzma_decompress(&mut reader, &mut sink).map_err(|e| format!("Failed to read LZMA: {}", e))?;
    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    Ok(vec![ArchiveEntry { path: base, size, chunks: 0 }])
}

fn extract_lzma(archive_path: &Path, output_dir: &Path) -> Result<(), String> {
    let name = archive_path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let out_name = name.strip_suffix(".lzma").unwrap_or(&name);
    let out_path = output_dir.join(out_name);
    let file = std::fs::File::open(archive_path).map_err(|e| e.to_string())?;
    let mut reader = std::io::BufReader::new(file);
    let mut out_file = std::fs::File::create(&out_path)
        .map_err(|e| format!("Failed to create {}: {}", out_path.display(), e))?;
    lzma_rs::lzma_decompress(&mut reader, &mut out_file)
        .map_err(|e| format!("Failed to decompress LZMA: {}", e))?;
    Ok(())
}

fn list_lzh_entries(path: &Path) -> Result<Vec<ArchiveEntry>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut reader = delharc::LhaDecodeReader::new(file).map_err(|e| format!("Failed to read LZH archive: {}", e))?;
    let mut entries = Vec::new();
    loop {
        let header = reader.header();
        let name = header.parse_pathname().to_string_lossy().replace('\\', "/");
        let size = header.original_size;
        if !header.is_directory() && !name.is_empty() {
            entries.push(ArchiveEntry { path: name, size, chunks: 0 });
        }
        if !reader.next_file().map_err(|e| e.to_string())? {
            break;
        }
    }
    Ok(entries)
}

fn extract_lzh(archive_path: &Path, output_dir: &Path, selected_files: Option<&[String]>, cancel: &Arc<AtomicBool>) -> Result<(), String> {
    let file = std::fs::File::open(archive_path).map_err(|e| e.to_string())?;
    let mut reader = delharc::LhaDecodeReader::new(file).map_err(|e| format!("Failed to read LZH archive: {}", e))?;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Extraction cancelled by user".to_string());
        }
        let header = reader.header();
        let raw_name = header.parse_pathname().to_string_lossy().replace('\\', "/");
        let is_dir = header.is_directory();
        let matched = if let Some(selected) = selected_files {
            selected.iter().any(|sel| {
                let sel_norm = sel.replace('\\', "/").trim_end_matches('/').to_string();
                raw_name == sel_norm || raw_name.starts_with(&format!("{}/", sel_norm))
            })
        } else {
            true
        };
        if matched && !raw_name.is_empty() {
            if let Some(safe_rel) = dodazip::sanitize_relative_path(&raw_name) {
                let out_path = output_dir.join(&safe_rel);
                if is_dir {
                    std::fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
                } else {
                    if let Some(parent) = out_path.parent() {
                        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                    }
                    let mut out_file = std::fs::File::create(&out_path).map_err(|e| e.to_string())?;
                    std::io::copy(&mut reader, &mut out_file).map_err(|e| e.to_string())?;
                }
            }
        }
        if !reader.next_file().map_err(|e| e.to_string())? {
            break;
        }
    }
    Ok(())
}

fn open_rpm_cpio_stream(path: &Path) -> Result<Box<dyn Read>, String> {
    use std::io::{Seek, SeekFrom};
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut lead = [0u8; 96];
    file.read_exact(&mut lead).map_err(|e| format!("Invalid RPM file: {}", e))?;
    if &lead[0..4] != b"\xed\xab\xee\xdb" {
        return Err("Not a valid RPM package (missing RPM magic)".to_string());
    }
    // Skip signature & header sections to find the compressed cpio payload
    let mut pos: u64 = 96;
    for _ in 0..2 {
        file.seek(SeekFrom::Start(pos)).map_err(|e| e.to_string())?;
        let mut hdr = [0u8; 16];
        file.read_exact(&mut hdr).map_err(|e| format!("Invalid RPM header: {}", e))?;
        if &hdr[0..4] != b"\x8e\xad\xe8\x01" {
            break;
        }
        let nindex = u32::from_be_bytes(hdr[8..12].try_into().unwrap()) as u64;
        let hsize = u32::from_be_bytes(hdr[12..16].try_into().unwrap()) as u64;
        pos += 16 + nindex * 16 + hsize;
        // Align to 8-byte boundary for signature header
        let rem = pos % 8;
        if rem != 0 {
            pos += 8 - rem;
        }
    }
    file.seek(SeekFrom::Start(pos)).map_err(|e| e.to_string())?;
    let mut magic = [0u8; 6];
    file.read_exact(&mut magic).map_err(|e| format!("Missing RPM payload: {}", e))?;
    file.seek(SeekFrom::Start(pos)).map_err(|e| e.to_string())?;

    if &magic[0..2] == b"\x1f\x8b" {
        Ok(Box::new(flate2::read::GzDecoder::new(file)))
    } else if &magic[0..6] == b"\xfd7zXZ\x00" {
        Ok(Box::new(xz2::read::XzDecoder::new(file)))
    } else if &magic[0..4] == b"\x28\xb5\x2f\xfd" {
        let dec = zstd::stream::read::Decoder::new(file).map_err(|e| e.to_string())?;
        Ok(Box::new(dec))
    } else if &magic[0..3] == b"BZh" {
        Ok(Box::new(bzip2::read::BzDecoder::new(file)))
    } else {
        Err("Unsupported RPM payload compression format".to_string())
    }
}

fn list_rpm_entries(path: &Path) -> Result<Vec<ArchiveEntry>, String> {
    let mut stream = open_rpm_cpio_stream(path)?;
    let mut entries = Vec::new();
    loop {
        let reader = cpio::NewcReader::new(&mut stream).map_err(|e| e.to_string())?;
        let entry = reader.entry();
        if entry.is_trailer() { break; }
        let name = entry.name().trim_start_matches("./").to_string();
        let size = entry.file_size() as u64;
        if size > 0 || (!name.ends_with('/') && !name.is_empty()) {
            entries.push(ArchiveEntry { path: name, size, chunks: 0 });
        }
        reader.finish().map_err(|e| e.to_string())?;
    }
    Ok(entries)
}

fn extract_rpm(path: &Path, output_dir: &Path, selected_files: Option<&[String]>, cancel: &Arc<AtomicBool>) -> Result<(), String> {
    let mut stream = open_rpm_cpio_stream(path)?;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Extraction cancelled by user".to_string());
        }
        let mut reader = cpio::NewcReader::new(&mut stream).map_err(|e| e.to_string())?;
        let entry = reader.entry();
        if entry.is_trailer() { break; }
        let raw_name = entry.name().trim_start_matches("./").replace('\\', "/");
        let file_size = entry.file_size();
        let is_dir = (entry.mode() & 0o170000) == 0o040000;
        let matched = if let Some(selected) = selected_files {
            selected.iter().any(|sel| {
                let sel_norm = sel.replace('\\', "/").trim_end_matches('/').to_string();
                raw_name == sel_norm || raw_name.starts_with(&format!("{}/", sel_norm))
            })
        } else {
            true
        };
        if matched && !raw_name.is_empty() {
            if let Some(safe_rel) = dodazip::sanitize_relative_path(&raw_name) {
                let out_path = output_dir.join(&safe_rel);
                if is_dir {
                    std::fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
                } else if file_size > 0 {
                    if let Some(parent) = out_path.parent() {
                        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                    }
                    let mut out_file = std::fs::File::create(&out_path).map_err(|e| e.to_string())?;
                    std::io::copy(&mut reader, &mut out_file).map_err(|e| e.to_string())?;
                }
            }
        }
        reader.finish().map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn join_split_to_temp(first_vol: &Path) -> Result<PathBuf, String> {
    let temp_dir = std::env::temp_dir().join("dodazip_joined_tmp");
    let _ = std::fs::create_dir_all(&temp_dir);
    let stem = first_vol
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let out_file = temp_dir.join(if stem.is_empty() { "joined.dzip".to_string() } else { stem });
    dodazip::archive::join_volumes(first_vol, &out_file).map_err(|e| e.to_string())?;
    Ok(out_file)
}

fn sanitize_relative_path(p: &str) -> PathBuf {
    dodazip::sanitize_relative_path(p).unwrap_or_default()
}

fn list_cab_entries(path: &Path) -> Result<Vec<ArchiveEntry>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let cabinet = cab::Cabinet::new(file).map_err(|e| e.to_string())?;
    let mut entries = Vec::new();
    for folder in cabinet.folder_entries() {
        for file in folder.file_entries() {
            entries.push(ArchiveEntry {
                path: file.name().replace('\\', "/"),
                size: file.uncompressed_size() as u64,
                chunks: 1,
            });
        }
    }
    Ok(entries)
}

fn extract_cab(
    path: &Path,
    output_dir: &Path,
    selected_files: Option<&[String]>,
    cancel: &Arc<AtomicBool>,
) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut cabinet = cab::Cabinet::new(file).map_err(|e| e.to_string())?;
    let mut file_names = Vec::new();
    for folder in cabinet.folder_entries() {
        for file in folder.file_entries() {
            file_names.push(file.name().to_string());
        }
    }
    for file_name in file_names {
        if cancel.load(Ordering::Relaxed) {
            return Err("Extraction cancelled by user".to_string());
        }
        let raw_norm = file_name.replace('\\', "/");
        if let Some(selected) = selected_files {
            let matched = selected.iter().any(|sel| {
                let sel_norm = sel.replace('\\', "/").trim_end_matches('/').to_string();
                raw_norm == sel_norm || raw_norm.starts_with(&format!("{}/", sel_norm))
            });
            if !matched {
                continue;
            }
        }
        let safe_rel = sanitize_relative_path(&raw_norm);
        if safe_rel.as_os_str().is_empty() {
            continue;
        }
        let target_path = output_dir.join(&safe_rel);
        if let Some(parent) = target_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut reader = cabinet.read_file(&file_name).map_err(|e| e.to_string())?;
        let mut writer = std::fs::File::create(&target_path).map_err(|e| e.to_string())?;
        let mut limited = (&mut reader).take(50 * 1024 * 1024 * 1024);
        std::io::copy(&mut limited, &mut writer).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn list_squashfs_entries(path: &Path) -> Result<Vec<ArchiveEntry>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let fs = backhand::FilesystemReader::from_reader(std::io::BufReader::new(file))
        .map_err(|e| format!("Failed to read SquashFS image: {}", e))?;
    let mut entries = Vec::new();
    for node in fs.files() {
        let p = node.fullpath.to_string_lossy().trim_start_matches('/').to_string();
        if p.is_empty() { continue; }
        match &node.inner {
            backhand::InnerNode::File(f) => {
                entries.push(ArchiveEntry {
                    path: p,
                    size: f.file_len() as u64,
                    chunks: 0,
                });
            }
            _ => {}
        }
    }
    Ok(entries)
}

fn extract_squashfs(path: &Path, output_dir: &Path, selected_files: Option<&[String]>, cancel: &Arc<AtomicBool>) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let fs = backhand::FilesystemReader::from_reader(std::io::BufReader::new(file))
        .map_err(|e| format!("Failed to read SquashFS image: {}", e))?;
    for node in fs.files() {
        if cancel.load(Ordering::Relaxed) {
            return Err("Extraction cancelled by user".to_string());
        }
        let raw_name = node.fullpath.to_string_lossy().trim_start_matches('/').replace('\\', "/");
        if raw_name.is_empty() { continue; }
        if let Some(selected) = selected_files {
            let matched = selected.iter().any(|sel| {
                let sel_norm = sel.replace('\\', "/").trim_end_matches('/').to_string();
                raw_name == sel_norm || raw_name.starts_with(&format!("{}/", sel_norm))
            });
            if !matched { continue; }
        }
        let safe_rel = match dodazip::sanitize_relative_path(&raw_name) {
            Some(p) => p,
            None => continue,
        };
        let out_path = output_dir.join(&safe_rel);
        match &node.inner {
            backhand::InnerNode::Dir(_) => {
                std::fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
            }
            backhand::InnerNode::File(f) => {
                if let Some(parent) = out_path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let mut reader = fs.file(f).reader();
                let mut out_file = std::fs::File::create(&out_path).map_err(|e| e.to_string())?;
                std::io::copy(&mut reader, &mut out_file).map_err(|e| e.to_string())?;
            }
            _ => {}
        }
    }
    Ok(())
}

fn list_ar_entries(path: &Path) -> Result<Vec<ArchiveEntry>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut archive = ar::Archive::new(file);
    let mut entries = Vec::new();
    while let Some(entry_result) = archive.next_entry() {
        let entry = entry_result.map_err(|e| e.to_string())?;
        let raw_name = String::from_utf8_lossy(entry.header().identifier());
        let name = raw_name.trim().trim_end_matches('/').to_string();
        if !name.is_empty() {
            entries.push(ArchiveEntry {
                path: name,
                size: entry.header().size(),
                chunks: 1,
            });
        }
    }
    Ok(entries)
}

fn extract_ar(
    path: &Path,
    output_dir: &Path,
    selected_files: Option<&[String]>,
    cancel: &Arc<AtomicBool>,
) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut archive = ar::Archive::new(file);
    while let Some(entry_result) = archive.next_entry() {
        if cancel.load(Ordering::Relaxed) {
            return Err("Extraction cancelled by user".to_string());
        }
        let mut entry = entry_result.map_err(|e| e.to_string())?;
        let raw_name = String::from_utf8_lossy(entry.header().identifier());
        let name = raw_name.trim().trim_end_matches('/').to_string();
        if name.is_empty() {
            continue;
        }
        let raw_norm = name.replace('\\', "/");
        if let Some(selected) = selected_files {
            let matched = selected.iter().any(|sel| {
                let sel_norm = sel.replace('\\', "/").trim_end_matches('/').to_string();
                raw_norm == sel_norm || raw_norm.starts_with(&format!("{}/", sel_norm))
            });
            if !matched {
                continue;
            }
        }
        let safe_rel = sanitize_relative_path(&raw_norm);
        if safe_rel.as_os_str().is_empty() {
            continue;
        }
        let target_path = output_dir.join(&safe_rel);
        if let Some(parent) = target_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut writer = std::fs::File::create(&target_path).map_err(|e| e.to_string())?;
        let mut limited = (&mut entry).take(50 * 1024 * 1024 * 1024);
        std::io::copy(&mut limited, &mut writer).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn walk_iso_dir<T: iso9660::ISO9660Reader>(
    dir: &iso9660::ISODirectory<T>,
    prefix: &str,
    entries: &mut Vec<ArchiveEntry>,
) -> Result<(), String> {
    for entry in dir.contents() {
        let entry = entry.map_err(|e| format!("{:?}", e))?;
        let name = entry.identifier();
        if name == "." || name == ".." {
            continue;
        }
        let full_path = if prefix.is_empty() {
            name.to_string()
        } else {
            format!("{}/{}", prefix, name)
        };
        match entry {
            iso9660::DirectoryEntry::Directory(sub_dir) => {
                walk_iso_dir(&sub_dir, &full_path, entries)?;
            }
            iso9660::DirectoryEntry::File(f) => {
                entries.push(ArchiveEntry {
                    path: full_path,
                    size: f.size() as u64,
                    chunks: 1,
                });
            }
        }
    }
    Ok(())
}

fn list_iso_entries(path: &Path) -> Result<Vec<ArchiveEntry>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let iso = iso9660::ISO9660::new(file).map_err(|e| format!("{:?}", e))?;
    let mut entries = Vec::new();
    walk_iso_dir(&iso.root, "", &mut entries)?;
    Ok(entries)
}

fn extract_iso_dir<T: iso9660::ISO9660Reader>(
    dir: &iso9660::ISODirectory<T>,
    target_dir: &Path,
) -> Result<(), String> {
    for entry in dir.contents() {
        let entry = entry.map_err(|e| format!("{:?}", e))?;
        let name = entry.identifier();
        if name == "." || name == ".." {
            continue;
        }
        let safe_name = sanitize_relative_path(name);
        if safe_name.as_os_str().is_empty() {
            continue;
        }
        let target_path = target_dir.join(&safe_name);
        match entry {
            iso9660::DirectoryEntry::Directory(sub_dir) => {
                std::fs::create_dir_all(&target_path).map_err(|e| e.to_string())?;
                extract_iso_dir(&sub_dir, &target_path)?;
            }
            iso9660::DirectoryEntry::File(f) => {
                if let Some(parent) = target_path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let mut reader = f.read();
                let mut writer = std::fs::File::create(&target_path).map_err(|e| e.to_string())?;
                std::io::copy(&mut reader, &mut writer).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

fn extract_iso(path: &Path, output_dir: &Path) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let iso = iso9660::ISO9660::new(file).map_err(|e| format!("{:?}", e))?;
    extract_iso_dir(&iso.root, output_dir)
}

fn list_dmg_entries(path: &Path) -> Result<Vec<ArchiveEntry>, String> {
    // Try opening filesystem first (standard macOS disk images with HFS+ or APFS)
    if let Ok(mut pipeline) = dpp::DmgPipeline::open(path) {
        if let Ok(mut fs) = pipeline.open_filesystem() {
            if let Ok(walk_entries) = fs.walk() {
                let mut entries = Vec::new();
                for entry in walk_entries {
                    if entry.entry.kind == dpp::FsEntryKind::File {
                        let clean_path = entry.path.trim_start_matches('/').to_string();
                        if !clean_path.is_empty() {
                            entries.push(ArchiveEntry {
                                path: clean_path,
                                size: entry.entry.size,
                                chunks: 1,
                            });
                        }
                    }
                }
                if !entries.is_empty() {
                    return Ok(entries);
                }
            }
        }
    }

    // Fallback: list raw partitions using udif
    let archive = udif::DmgArchive::open(path).map_err(|e| e.to_string())?;
    let mut entries = Vec::new();
    for p in archive.partitions() {
        let name = if p.name.is_empty() {
            format!("partition_{}.img", p.id)
        } else {
            format!("{}.img", p.name.replace('/', "_"))
        };
        entries.push(ArchiveEntry {
            path: name,
            size: p.size,
            chunks: 1,
        });
    }
    Ok(entries)
}

fn extract_dmg(path: &Path, output_dir: &Path) -> Result<(), String> {
    // Try extracting filesystem files first
    if let Ok(mut pipeline) = dpp::DmgPipeline::open(path) {
        if let Ok(mut fs) = pipeline.open_filesystem() {
            let stats = fs.extract_all(output_dir).map_err(|e| e.to_string())?;
            if stats.files > 0 || stats.dirs > 0 {
                return Ok(());
            }
        }
    }

    // Fallback: extract partitions to output_dir
    let mut archive = udif::DmgArchive::open(path).map_err(|e| e.to_string())?;
    let partitions = archive.partitions();
    for p in partitions {
        let name = if p.name.is_empty() {
            format!("partition_{}.img", p.id)
        } else {
            format!("{}.img", p.name.replace('/', "_"))
        };
        let safe_name = sanitize_relative_path(&name);
        if safe_name.as_os_str().is_empty() {
            continue;
        }
        let target_path = output_dir.join(&safe_name);
        if let Some(parent) = target_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut file = std::fs::File::create(&target_path).map_err(|e| e.to_string())?;
        archive.extract_partition_to(p.id, &mut file)
            .map_err(|e| format!("Failed to extract partition {}: {}", p.name, e))?;
    }
    Ok(())
}

#[tauri::command]
async fn list_archive(
    archive_path: String,
    password: Option<String>,
) -> Result<Vec<ArchiveEntry>, String> {
    let path = PathBuf::from(&archive_path);
    match detect_format(&path) {
        "dzip" => list_dzip_entries(&path, password.as_deref()),
        "zip" => list_zip_entries(&path),
        "7z" => list_sevenz_entries(&path, password.as_deref()),
        "rar" => list_rar_entries(&path, password.as_deref()),
        "tar" => open_tar_list(&path).and_then(list_tar_archive),
        "tar.gz" => open_targz_list(&path).and_then(list_tar_archive),
        "tar.bz2" => open_tarbz2_list(&path).and_then(list_tar_archive),
        "tar.xz" => open_tarxz_list(&path).and_then(list_tar_archive),
        "tar.br" => open_tarbr_list(&path).and_then(list_tar_archive),
        "tar.zst" => open_tarzst_list(&path).and_then(list_tar_archive),
        "tar.lz4" => open_tarlz4_list(&path).and_then(list_tar_archive),
        "gz" => list_gz_entries(&path),
        "bz2" => list_bz2_entries(&path),
        "xz" => list_xz_entries(&path),
        "br" => list_br_entries(&path),
        "zst" => list_zst_entries(&path),
        "lz4" => list_lz4_entries(&path),
        "cpio" => list_cpio_entries(&path),
        "msi" => list_msi_entries(&path),
        "lzma" => list_lzma_entries(&path),
        "lzh" => list_lzh_entries(&path),
        "rpm" => list_rpm_entries(&path),
        "split001" => {
            let joined = join_split_to_temp(&path)?;
            let res = match detect_format(&joined) {
                "dzip" => list_dzip_entries(&joined, password.as_deref()),
                "zip" => list_zip_entries(&joined),
                "7z" => list_sevenz_entries(&joined, password.as_deref()),
                "rar" => list_rar_entries(&joined, password.as_deref()),
                "tar" => open_tar_list(&joined).and_then(list_tar_archive),
                _ => Ok(vec![ArchiveEntry {
                    path: joined.file_name().unwrap_or_default().to_string_lossy().to_string(),
                    size: std::fs::metadata(&joined).map(|m| m.len()).unwrap_or(0),
                    chunks: 0,
                }]),
            };
            let _ = std::fs::remove_file(&joined);
            res
        }
        "cab" => list_cab_entries(&path),
        "deb" | "ar" => list_ar_entries(&path),
        "iso" => list_iso_entries(&path),
        "dmg" => list_dmg_entries(&path),
        "squashfs" => list_squashfs_entries(&path),
        _ => Err(format!("Unsupported archive format: {}", detect_format(&path))),
    }
}

fn compress_tar(inputs: Vec<String>, output: &Path) -> Result<(), String> {
    let cancel = get_cancel_flag();
    let file = std::fs::File::create(output).map_err(|e| e.to_string())?;
    let mut builder = tar::Builder::new(file);
    for input in &inputs {
        if cancel.load(Ordering::Relaxed) {
            drop(builder);
            let _ = std::fs::remove_file(output);
            return Err("Compression cancelled by user".to_string());
        }
        let path = Path::new(input);
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        if path.is_dir() {
            builder.append_dir_all(&name, path).map_err(|e| e.to_string())?;
        } else {
            builder.append_path_with_name(path, &name).map_err(|e| e.to_string())?;
        }
    }
    builder.finish().map_err(|e| e.to_string())?;
    Ok(())
}

fn compress_targz(inputs: Vec<String>, output: &Path) -> Result<(), String> {
    let cancel = get_cancel_flag();
    let file = std::fs::File::create(output).map_err(|e| e.to_string())?;
    let encoder = flate2::write::GzEncoder::new(file, flate2::Compression::default());
    let mut builder = tar::Builder::new(encoder);
    for input in &inputs {
        if cancel.load(Ordering::Relaxed) {
            drop(builder);
            let _ = std::fs::remove_file(output);
            return Err("Compression cancelled by user".to_string());
        }
        let path = Path::new(input);
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        if path.is_dir() {
            builder.append_dir_all(&name, path).map_err(|e| e.to_string())?;
        } else {
            builder.append_path_with_name(path, &name).map_err(|e| e.to_string())?;
        }
    }
    let encoder = builder.into_inner().map_err(|e| e.to_string())?;
    encoder.finish().map_err(|e| e.to_string())?;
    Ok(())
}

fn compress_tarbz2(inputs: Vec<String>, output: &Path) -> Result<(), String> {
    let cancel = get_cancel_flag();
    let file = std::fs::File::create(output).map_err(|e| e.to_string())?;
    let encoder = bzip2::write::BzEncoder::new(file, bzip2::Compression::default());
    let mut builder = tar::Builder::new(encoder);
    for input in &inputs {
        if cancel.load(Ordering::Relaxed) {
            drop(builder);
            let _ = std::fs::remove_file(output);
            return Err("Compression cancelled by user".to_string());
        }
        let path = Path::new(input);
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        if path.is_dir() {
            builder.append_dir_all(&name, path).map_err(|e| e.to_string())?;
        } else {
            builder.append_path_with_name(path, &name).map_err(|e| e.to_string())?;
        }
    }
    let encoder = builder.into_inner().map_err(|e| e.to_string())?;
    encoder.finish().map_err(|e| e.to_string())?;
    Ok(())
}

fn compress_tarxz(inputs: Vec<String>, output: &Path) -> Result<(), String> {
    let cancel = get_cancel_flag();
    let file = std::fs::File::create(output).map_err(|e| e.to_string())?;
    let encoder = xz2::write::XzEncoder::new(file, 6);
    let mut builder = tar::Builder::new(encoder);
    for input in &inputs {
        if cancel.load(Ordering::Relaxed) {
            drop(builder);
            let _ = std::fs::remove_file(output);
            return Err("Compression cancelled by user".to_string());
        }
        let path = Path::new(input);
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        if path.is_dir() {
            builder.append_dir_all(&name, path).map_err(|e| e.to_string())?;
        } else {
            builder.append_path_with_name(path, &name).map_err(|e| e.to_string())?;
        }
    }
    let encoder = builder.into_inner().map_err(|e| e.to_string())?;
    encoder.finish().map_err(|e| e.to_string())?;
    Ok(())
}

fn compress_tarbr(inputs: Vec<String>, output: &Path) -> Result<(), String> {
    let cancel = get_cancel_flag();
    let file = std::fs::File::create(output).map_err(|e| e.to_string())?;
    let encoder = brotli::CompressorWriter::new(file, 4096, 9, 22);
    let mut builder = tar::Builder::new(encoder);
    for input in &inputs {
        if cancel.load(Ordering::Relaxed) {
            drop(builder);
            let _ = std::fs::remove_file(output);
            return Err("Compression cancelled by user".to_string());
        }
        let path = Path::new(input);
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        if path.is_dir() {
            builder.append_dir_all(&name, path).map_err(|e| e.to_string())?;
        } else {
            builder.append_path_with_name(path, &name).map_err(|e| e.to_string())?;
        }
    }
    let mut encoder = builder.into_inner().map_err(|e| e.to_string())?;
    std::io::Write::flush(&mut encoder).map_err(|e| e.to_string())?;
    let _ = encoder.into_inner();
    Ok(())
}

fn compress_gz(inputs: Vec<String>, output: &Path) -> Result<(), String> {
    if inputs.len() > 1 {
        return Err("Multiple files require .tar.gz instead of .gz".to_string());
    }
    let file = std::fs::File::create(output).map_err(|e| e.to_string())?;
    let mut encoder = flate2::write::GzEncoder::new(file, flate2::Compression::default());
    let path = Path::new(&inputs[0]);
    let mut input_file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    std::io::copy(&mut input_file, &mut encoder).map_err(|e| e.to_string())?;
    encoder.finish().map_err(|e| e.to_string())?;
    Ok(())
}

fn compress_bz2(inputs: Vec<String>, output: &Path) -> Result<(), String> {
    if inputs.len() > 1 {
        return Err("Multiple files require .tar.bz2 instead of .bz2".to_string());
    }
    let file = std::fs::File::create(output).map_err(|e| e.to_string())?;
    let mut encoder = bzip2::write::BzEncoder::new(file, bzip2::Compression::default());
    let path = Path::new(&inputs[0]);
    let mut input_file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    std::io::copy(&mut input_file, &mut encoder).map_err(|e| e.to_string())?;
    encoder.finish().map_err(|e| e.to_string())?;
    Ok(())
}

fn compress_xz(inputs: Vec<String>, output: &Path) -> Result<(), String> {
    if inputs.len() > 1 {
        return Err("Multiple files require .tar.xz instead of .xz".to_string());
    }
    let file = std::fs::File::create(output).map_err(|e| e.to_string())?;
    let mut encoder = xz2::write::XzEncoder::new(file, 6);
    let path = Path::new(&inputs[0]);
    let mut input_file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    std::io::copy(&mut input_file, &mut encoder).map_err(|e| e.to_string())?;
    encoder.finish().map_err(|e| e.to_string())?;
    Ok(())
}

fn compress_br(inputs: Vec<String>, output: &Path) -> Result<(), String> {
    if inputs.len() > 1 {
        return Err("Multiple files require .tar.br instead of .br".to_string());
    }
    let file = std::fs::File::create(output).map_err(|e| e.to_string())?;
    let mut encoder = brotli::CompressorWriter::new(file, 4096, 9, 22);
    let path = Path::new(&inputs[0]);
    let mut input_file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    std::io::copy(&mut input_file, &mut encoder).map_err(|e| e.to_string())?;
    std::io::Write::flush(&mut encoder).map_err(|e| e.to_string())?;
    let _ = encoder.into_inner();
    Ok(())
}

fn compress_tarzst(inputs: Vec<String>, output: &Path) -> Result<(), String> {
    let cancel = get_cancel_flag();
    let file = std::fs::File::create(output).map_err(|e| e.to_string())?;
    let encoder = zstd::stream::write::Encoder::new(file, 6).map_err(|e| e.to_string())?;
    let mut builder = tar::Builder::new(encoder);
    for input in &inputs {
        if cancel.load(Ordering::Relaxed) {
            drop(builder);
            let _ = std::fs::remove_file(output);
            return Err("Compression cancelled by user".to_string());
        }
        let path = Path::new(input);
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        if path.is_dir() {
            builder.append_dir_all(&name, path).map_err(|e| e.to_string())?;
        } else {
            builder.append_path_with_name(path, &name).map_err(|e| e.to_string())?;
        }
    }
    let encoder = builder.into_inner().map_err(|e| e.to_string())?;
    encoder.finish().map_err(|e| e.to_string())?;
    Ok(())
}

fn compress_zst(inputs: Vec<String>, output: &Path) -> Result<(), String> {
    if inputs.len() > 1 {
        return Err("Multiple files require .tar.zst instead of .zst".to_string());
    }
    let file = std::fs::File::create(output).map_err(|e| e.to_string())?;
    let mut encoder = zstd::stream::write::Encoder::new(file, 6).map_err(|e| e.to_string())?;
    let path = Path::new(&inputs[0]);
    let mut input_file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    std::io::copy(&mut input_file, &mut encoder).map_err(|e| e.to_string())?;
    encoder.finish().map_err(|e| e.to_string())?;
    Ok(())
}

fn compress_tarlz4(inputs: Vec<String>, output: &Path) -> Result<(), String> {
    let cancel = get_cancel_flag();
    let file = std::fs::File::create(output).map_err(|e| e.to_string())?;
    let encoder = lz4_flex::frame::FrameEncoder::new(file);
    let mut builder = tar::Builder::new(encoder);
    for input in &inputs {
        if cancel.load(Ordering::Relaxed) {
            drop(builder);
            let _ = std::fs::remove_file(output);
            return Err("Compression cancelled by user".to_string());
        }
        let path = Path::new(input);
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        if path.is_dir() {
            builder.append_dir_all(&name, path).map_err(|e| e.to_string())?;
        } else {
            builder.append_path_with_name(path, &name).map_err(|e| e.to_string())?;
        }
    }
    let encoder = builder.into_inner().map_err(|e| e.to_string())?;
    encoder.finish().map_err(|e| e.to_string())?;
    Ok(())
}

fn compress_lz4(inputs: Vec<String>, output: &Path) -> Result<(), String> {
    if inputs.len() > 1 {
        return Err("Multiple files require .tar.lz4 instead of .lz4".to_string());
    }
    let file = std::fs::File::create(output).map_err(|e| e.to_string())?;
    let mut encoder = lz4_flex::frame::FrameEncoder::new(file);
    let path = Path::new(&inputs[0]);
    let mut input_file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    std::io::copy(&mut input_file, &mut encoder).map_err(|e| e.to_string())?;
    encoder.finish().map_err(|e| e.to_string())?;
    Ok(())
}

fn extract_dzip(
    app_handle: Option<&AppHandle>,
    archive_path: &Path,
    output_dir: &Path,
    password: Option<&str>,
    selected_files: Option<&[String]>,
    cancel: &Arc<AtomicBool>,
) -> Result<ExtractionSummary, String> {
    let file = std::fs::File::open(archive_path)
        .map_err(|e| format!("Failed to open archive: {}", e))?;
    let mut reader = std::io::BufReader::new(file);
    let mut archive = ArchiveReader::new(&mut reader, password)
        .map_err(|e| e.to_string())?
        .with_cancellation(cancel.clone());

    if let Some(app) = app_handle {
        let app_clone = app.clone();
        archive.extract_selected_with_progress(output_dir, selected_files, move |pct, stage| {
            let _ = app_clone.emit("extract_progress", ProgressPayload {
                percent: pct,
                stage: stage.to_string(),
            });
            let _ = app_clone.emit("extract_progress_pct", pct);
        }).map_err(|e| e.to_string())
    } else {
        archive.extract_selected_with_progress(output_dir, selected_files, |_, _| {}).map_err(|e| e.to_string())
    }
}

fn extract_zip(
    app_handle: Option<&AppHandle>,
    archive_path: &Path,
    output_dir: &Path,
    password: Option<&str>,
    selected_files: Option<&[String]>,
    cancel: &Arc<AtomicBool>,
) -> Result<(), String> {
    let file = std::fs::File::open(archive_path)
        .map_err(|e| format!("Failed to open archive: {}", e))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| format!("Failed to read ZIP archive: {}", e))?;
    let total = archive.len().max(1);
    let mut last_pct: u32 = 0;
    for i in 0..archive.len() {
        if cancel.load(Ordering::Relaxed) {
            return Err("Extraction cancelled by user".to_string());
        }
        let pct = (((i + 1) * 99) / total) as u32;
        if pct > last_pct || i == 0 {
            last_pct = pct;
            emit_extract_progress(
                app_handle,
                pct,
                format!("Extracting ZIP ({} / {} entries)...", i + 1, total),
            );
        }
        let mut entry = match password {
            Some(pw) => archive.by_index_decrypt(i, pw.as_bytes())
                .map_err(|e| match e {
                    zip::result::ZipError::InvalidPassword => "Incorrect password. Please verify and try again.".to_string(),
                    other => format!("Failed to read ZIP entry: {}", other),
                })?,
            None => archive.by_index(i)
                .map_err(|e| match e {
                    zip::result::ZipError::UnsupportedArchive(msg) if msg.contains("Password required") => {
                        "Archive is encrypted - password required".to_string()
                    }
                    other => format!("Failed to read ZIP entry: {}", other),
                })?,
        };
        let raw_name = decode_zip_entry_name(entry.name_raw()).replace('\\', "/");
        if let Some(selected) = selected_files {
            let matched = selected.iter().any(|sel| {
                let sel_norm = sel.replace('\\', "/").trim_end_matches('/').to_string();
                raw_name == sel_norm || raw_name.starts_with(&format!("{}/", sel_norm))
            });
            if !matched {
                continue;
            }
        }
        if entry.is_dir() { continue; }
        let safe_rel = match dodazip::sanitize_relative_path(&raw_name) {
            Some(path) => path,
            None => continue,
        };
        let out_path = output_dir.join(&safe_rel);
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create directory: {}", e))?;
        }
        let mut out_file = std::fs::File::create(&out_path)
            .map_err(|e| format!("Failed to create output file: {}", e))?;
        let mut limited = (&mut entry).take(50 * 1024 * 1024 * 1024);
        std::io::copy(&mut limited, &mut out_file)
            .map_err(|e| {
                let err_str = e.to_string();
                if err_str.to_lowercase().contains("password") {
                    "Incorrect password. Please verify and try again.".to_string()
                } else if err_str.to_lowercase().contains("crc") || err_str.to_lowercase().contains("checksum") {
                    "Data corruption detected in ZIP archive: CRC32 checksum mismatch".to_string()
                } else {
                    format!("Failed to extract file: {}", e)
                }
            })?;
    }
    Ok(())
}

fn extract_sevenz(
    app_handle: Option<&AppHandle>,
    archive_path: &Path,
    output_dir: &Path,
    password: Option<&str>,
    selected_files: Option<&[String]>,
    cancel: &Arc<AtomicBool>,
) -> Result<(), String> {
    let sz_password = match password {
        Some(pw) => sevenz_rust::Password::from(pw),
        None => sevenz_rust::Password::empty(),
    };
    let mut archive = sevenz_rust::SevenZReader::open(archive_path, sz_password)
        .map_err(|e| {
            let err_str = e.to_string();
            if err_str.to_lowercase().contains("password") {
                if password.is_none() || password == Some("") {
                    "Archive is encrypted - password required".to_string()
                } else {
                    "Incorrect password. Please verify and try again.".to_string()
                }
            } else {
                format!("Failed to read 7z archive: {}", e)
            }
        })?;
    std::fs::create_dir_all(output_dir)
        .map_err(|e| format!("Failed to create output directory: {}", e))?;
    let total = archive.archive().files.len().max(1);
    let mut processed: usize = 0;
    let mut last_pct: u32 = 0;
    archive.for_each_entries(|entry, reader| -> Result<bool, sevenz_rust::Error> {
        if cancel.load(Ordering::Relaxed) {
            return Err(sevenz_rust::Error::io(std::io::Error::new(
                std::io::ErrorKind::Interrupted,
                "Extraction cancelled by user",
            )));
        }
        processed += 1;
        let pct = ((processed * 99) / total) as u32;
        if pct > last_pct || processed == 1 {
            last_pct = pct;
            emit_extract_progress(
                app_handle,
                pct,
                format!("Extracting 7z ({} / {} entries)...", processed, total),
            );
        }
        if entry.is_directory() { return Ok(true); }
        let raw_name = entry.name.replace('\\', "/");
        if let Some(selected) = selected_files {
            let matched = selected.iter().any(|sel| {
                let sel_norm = sel.replace('\\', "/").trim_end_matches('/').to_string();
                raw_name == sel_norm || raw_name.starts_with(&format!("{}/", sel_norm))
            });
            if !matched {
                return Ok(true);
            }
        }
        let safe_rel = match dodazip::sanitize_relative_path(&raw_name) {
            Some(p) => p,
            None => return Ok(true),
        };
        let out_path = output_dir.join(&safe_rel);
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| sevenz_rust::Error::io(e))?;
        }
        let mut out_file = std::fs::File::create(&out_path)
            .map_err(|e| sevenz_rust::Error::io(e))?;
        let mut limited = reader.take(50 * 1024 * 1024 * 1024);
        std::io::copy(&mut limited, &mut out_file)
            .map_err(|e| sevenz_rust::Error::io(e))?;
        Ok(true)
    }).map_err(|e| {
        let err_str = e.to_string();
        if err_str.to_lowercase().contains("cancelled") {
            "Extraction cancelled by user".to_string()
        } else if err_str.to_lowercase().contains("password") {
            "Incorrect password. Please verify and try again.".to_string()
        } else if err_str.to_lowercase().contains("crc") || err_str.to_lowercase().contains("checksum") {
            "Data corruption detected in 7z archive: CRC checksum mismatch".to_string()
        } else {
            format!("Failed to extract 7z archive: {}", e)
        }
    })
}

fn extract_rar(
    archive_path: &Path,
    output_dir: &Path,
    password: Option<&str>,
    selected_files: Option<&[String]>,
    cancel: &Arc<AtomicBool>,
) -> Result<(), String> {
    let mut rar_archive = match password {
        Some(pw) => unrar::Archive::with_password(archive_path, pw).open_for_processing()
            .map_err(|e| {
                let err_str = e.to_string();
                if err_str.to_lowercase().contains("password") {
                    "Incorrect password. Please verify and try again.".to_string()
                } else {
                    format!("Failed to open RAR archive: {}", e)
                }
            })?,
        None => unrar::Archive::new(archive_path).open_for_processing()
            .map_err(|e| {
                let err_str = e.to_string();
                if err_str.to_lowercase().contains("password") || err_str.to_lowercase().contains("encrypted") {
                    "Archive is encrypted - password required".to_string()
                } else {
                    format!("Failed to open RAR archive: {}", e)
                }
            })?,
    };
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Extraction cancelled by user".to_string());
        }
        let Some(header) = rar_archive.read_header()
            .map_err(|e| format!("Failed to read RAR header: {}", e))?
        else { break };
        let entry = header.entry();
        if entry.is_directory() {
            rar_archive = header.skip()
                .map_err(|e| format!("Failed to skip RAR entry: {}", e))?;
            continue;
        }
        let rel_path = entry.filename.to_string_lossy().to_string();
        let raw_norm = rel_path.replace('\\', "/");
        if let Some(selected) = selected_files {
            let matched = selected.iter().any(|sel| {
                let sel_norm = sel.replace('\\', "/").trim_end_matches('/').to_string();
                raw_norm == sel_norm || raw_norm.starts_with(&format!("{}/", sel_norm))
            });
            if !matched {
                rar_archive = header.skip()
                    .map_err(|e| format!("Failed to skip RAR entry: {}", e))?;
                continue;
            }
        }
        let safe_rel = match dodazip::sanitize_relative_path(&raw_norm) {
            Some(p) => p,
            None => {
                rar_archive = header.skip()
                    .map_err(|e| format!("Failed to skip RAR entry: {}", e))?;
                continue;
            }
        };
        let out_path = output_dir.join(&safe_rel);
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create directory: {}", e))?;
        }
        let (data, next) = header.read()
            .map_err(|e| {
                let err_str = e.to_string();
                if err_str.to_lowercase().contains("password") {
                    "Incorrect password. Please verify and try again.".to_string()
                } else if err_str.to_lowercase().contains("crc") || err_str.to_lowercase().contains("checksum") {
                    "Data corruption detected in RAR archive: CRC checksum mismatch".to_string()
                } else {
                    format!("Failed to extract RAR entry: {}", e)
                }
            })?;
        std::fs::write(&out_path, &data)
            .map_err(|e| format!("Failed to write output file: {}", e))?;
        rar_archive = next;
    }
    Ok(())
}

fn extract_tar(app_handle: Option<&AppHandle>, path: &Path, output_dir: &Path, selected_files: Option<&[String]>, cancel: &Arc<AtomicBool>) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    extract_tar_archive(app_handle, file, output_dir, selected_files, cancel)
}

fn extract_targz(app_handle: Option<&AppHandle>, path: &Path, output_dir: &Path, selected_files: Option<&[String]>, cancel: &Arc<AtomicBool>) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let decoder = flate2::read::GzDecoder::new(file);
    extract_tar_archive(app_handle, decoder, output_dir, selected_files, cancel)
}

fn extract_tarbz2(app_handle: Option<&AppHandle>, path: &Path, output_dir: &Path, selected_files: Option<&[String]>, cancel: &Arc<AtomicBool>) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let decoder = bzip2::read::BzDecoder::new(file);
    extract_tar_archive(app_handle, decoder, output_dir, selected_files, cancel)
}

fn extract_tarxz(app_handle: Option<&AppHandle>, path: &Path, output_dir: &Path, selected_files: Option<&[String]>, cancel: &Arc<AtomicBool>) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let decoder = xz2::read::XzDecoder::new(file);
    extract_tar_archive(app_handle, decoder, output_dir, selected_files, cancel)
}

fn extract_tarbr(app_handle: Option<&AppHandle>, path: &Path, output_dir: &Path, selected_files: Option<&[String]>, cancel: &Arc<AtomicBool>) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let decoder = brotli::Decompressor::new(file, 4096);
    extract_tar_archive(app_handle, decoder, output_dir, selected_files, cancel)
}

fn extract_tarzst(app_handle: Option<&AppHandle>, path: &Path, output_dir: &Path, selected_files: Option<&[String]>, cancel: &Arc<AtomicBool>) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let decoder = zstd::stream::read::Decoder::new(file).map_err(|e| e.to_string())?;
    extract_tar_archive(app_handle, decoder, output_dir, selected_files, cancel)
}

fn extract_tarlz4(app_handle: Option<&AppHandle>, path: &Path, output_dir: &Path, selected_files: Option<&[String]>, cancel: &Arc<AtomicBool>) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let decoder = lz4_flex::frame::FrameDecoder::new(file);
    extract_tar_archive(app_handle, decoder, output_dir, selected_files, cancel)
}

fn get_available_disk_space(target_path: &Path) -> Option<u64> {
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let abs_path = if target_path.is_absolute() {
        target_path.to_path_buf()
    } else {
        std::env::current_dir().map(|cwd| cwd.join(target_path)).unwrap_or_else(|_| target_path.to_path_buf())
    };

    let mut best_match: Option<(usize, u64)> = None;
    for disk in &disks {
        let mount_point = disk.mount_point();
        if abs_path.starts_with(mount_point) {
            let len = mount_point.as_os_str().len();
            if best_match.as_ref().map_or(true, |(best_len, _)| len > *best_len) {
                best_match = Some((len, disk.available_space()));
            }
        }
    }
    best_match.map(|(_, space)| space)
}

#[tauri::command]
async fn extract_archive(
    app_handle: AppHandle,
    archive_path: String,
    output_dir: String,
    options: ExtractionOptions,
) -> Result<ExtractionSummary, String> {
    let cancel = get_cancel_flag();
    cancel.store(false, Ordering::Relaxed);
    let cancel_clone = cancel.clone();

    let _ = app_handle.emit("extract_progress", ProgressPayload {
        percent: 0,
        stage: "Preparing extraction engine...".to_string(),
    });
    let _ = app_handle.emit("extract_progress_pct", 0u32);
    let archive_path = PathBuf::from(&archive_path);
    let mut output_path = PathBuf::from(&output_dir);

    // Inspect archive entries for Smart Unpack and disk capacity pre-checks
    if let Ok(entries) = list_archive(archive_path.to_string_lossy().to_string(), options.password.clone()).await {
        // Smart Unpack: If enabled and archive contains multiple root items, unpack into a dedicated subfolder
        if options.smart_unpack.unwrap_or(false) {
            let mut roots = std::collections::HashSet::new();
            for entry in &entries {
                let p = entry.path.trim_start_matches('/');
                if let Some(first_seg) = p.split('/').next() {
                    if !first_seg.is_empty() {
                        roots.insert(first_seg.to_string());
                    }
                }
            }
            if roots.len() > 1 || (roots.len() == 1 && entries.iter().any(|e| !e.path.contains('/'))) {
                let stem = archive_path.file_stem().unwrap_or_default().to_string_lossy();
                let clean_stem = stem.trim_end_matches(".tar");
                if !clean_stem.is_empty() {
                    output_path = output_path.join(clean_stem);
                }
            }
        }

        // Available disk space validation
        let required_bytes: u64 = if let Some(selected) = &options.selected_files {
            entries.iter().filter(|e| selected.contains(&e.path)).map(|e| e.size).sum()
        } else {
            entries.iter().map(|e| e.size).sum()
        };

        if required_bytes > 0 {
            if let Some(available_bytes) = get_available_disk_space(&output_path) {
                if required_bytes > available_bytes {
                    return Err(format!(
                        "Insufficient disk space on destination: requires {:.2} MB, but only {:.2} MB available.",
                        required_bytes as f64 / (1024.0 * 1024.0),
                        available_bytes as f64 / (1024.0 * 1024.0)
                    ));
                }
            }
        }
    }

    let pw = options.password.clone();
    let app = app_handle.clone();
    let arc_p = archive_path.clone();
    let out_p = output_path.clone();
    let sel = options.selected_files.clone();

    let result = tokio::task::spawn_blocking(move || {
        direct_extract_with_handle(Some(&app), &arc_p, &out_p, pw.as_deref(), sel.as_deref(), &cancel_clone)
    }).await.map_err(|e| format!("Extraction task error: {}", e))?;

    if let Ok(ref summary) = result {
        let msg = if summary.failed == 0 {
            "Extraction complete!".to_string()
        } else {
            format!("Recovery complete: {}/{} files salvaged", summary.succeeded, summary.total)
        };
        let _ = app_handle.emit("extract_progress", ProgressPayload {
            percent: 100,
            stage: msg.clone(),
        });
        let _ = app_handle.emit("extract_progress_pct", 100u32);
        let arc_name = archive_path.file_name().unwrap_or_default().to_string_lossy();
        send_os_notification("DodaZip Extraction Complete", &format!("{} — {}", arc_name, msg));
    }
    result
}

#[allow(dead_code)]
fn direct_extract(archive_path: &Path, output_path: &Path, password: Option<&str>) -> Result<ExtractionSummary, String> {
    let cancel = get_cancel_flag();
    direct_extract_with_handle(None, archive_path, output_path, password, None, &cancel)
}

fn direct_extract_with_handle(
    app_handle: Option<&AppHandle>,
    archive_path: &Path,
    output_path: &Path,
    password: Option<&str>,
    selected_files: Option<&[String]>,
    cancel: &Arc<AtomicBool>,
) -> Result<ExtractionSummary, String> {
    std::fs::create_dir_all(output_path)
        .map_err(|e| format!("Failed to create output directory: {}", e))?;

    match detect_format(archive_path) {
        "dzip" => extract_dzip(app_handle, archive_path, output_path, password, selected_files, cancel),
        "zip" => extract_zip(app_handle, archive_path, output_path, password, selected_files, cancel).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "7z" => extract_sevenz(app_handle, archive_path, output_path, password, selected_files, cancel).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "rar" => extract_rar(archive_path, output_path, password, selected_files, cancel).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "tar" => extract_tar(app_handle, archive_path, output_path, selected_files, cancel).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "tar.gz" => extract_targz(app_handle, archive_path, output_path, selected_files, cancel).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "tar.bz2" => extract_tarbz2(app_handle, archive_path, output_path, selected_files, cancel).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "tar.xz" => extract_tarxz(app_handle, archive_path, output_path, selected_files, cancel).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "tar.br" => extract_tarbr(app_handle, archive_path, output_path, selected_files, cancel).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "tar.zst" => extract_tarzst(app_handle, archive_path, output_path, selected_files, cancel).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "tar.lz4" => extract_tarlz4(app_handle, archive_path, output_path, selected_files, cancel).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "gz" => extract_gz(archive_path, output_path).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "bz2" => extract_bz2(archive_path, output_path).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "xz" => extract_xz(archive_path, output_path).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "br" => extract_br(archive_path, output_path).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "zst" => extract_zst(archive_path, output_path).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "lz4" => extract_lz4(archive_path, output_path).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "cpio" => extract_cpio(archive_path, output_path, selected_files, cancel).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "msi" => extract_msi(archive_path, output_path, selected_files, cancel).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "lzma" => extract_lzma(archive_path, output_path).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "lzh" => extract_lzh(archive_path, output_path, selected_files, cancel).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "rpm" => extract_rpm(archive_path, output_path, selected_files, cancel).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "split001" => {
            let joined = join_split_to_temp(archive_path)?;
            let out_res = match detect_format(&joined) {
                "dzip" => extract_dzip(app_handle, &joined, output_path, password, selected_files, cancel),
                "zip" => extract_zip(app_handle, &joined, output_path, password, selected_files, cancel).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
                "7z" => extract_sevenz(app_handle, &joined, output_path, password, selected_files, cancel).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
                "rar" => extract_rar(&joined, output_path, password, selected_files, cancel).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
                _ => {
                    let dst = output_path.join(joined.file_name().unwrap_or_default());
                    std::fs::copy(&joined, &dst).map_err(|e| e.to_string())?;
                    Ok(ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] })
                }
            };
            let _ = std::fs::remove_file(&joined);
            out_res
        }
        "cab" => extract_cab(archive_path, output_path, selected_files, cancel).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "deb" | "ar" => extract_ar(archive_path, output_path, selected_files, cancel).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "iso" => extract_iso(archive_path, output_path).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "dmg" => extract_dmg(archive_path, output_path).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        "squashfs" => extract_squashfs(archive_path, output_path, selected_files, cancel).map(|_| ExtractionSummary { total: 1, succeeded: 1, failed: 0, damaged_files: vec![] }),
        _ => extract_dzip(app_handle, archive_path, output_path, password, selected_files, cancel),
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RepairArchiveResult {
    pub success: bool,
    pub original_path: String,
    pub repaired_path: String,
    pub total_files: usize,
    pub recovered_files: usize,
    pub damaged_files: Vec<String>,
    pub message: String,
}

#[tauri::command]
async fn repair_archive(
    archive_path: String,
    password: Option<String>,
) -> Result<RepairArchiveResult, String> {
    let path = PathBuf::from(&archive_path);
    if !path.exists() {
        return Err("Archive file not found".into());
    }

    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let repaired_name = format!("{}_repaired.dzip", stem);
    let repaired_path = parent.join(&repaired_name);

    let pw = password.clone();
    let p_clone = path.clone();
    let rep_clone = repaired_path.clone();

    tokio::task::spawn_blocking(move || {
        let file = std::fs::File::open(&p_clone)
            .map_err(|e| format!("Failed to open archive: {}", e))?;
        let mut reader = std::io::BufReader::new(file);
        let mut archive = ArchiveReader::new(&mut reader, pw.as_deref())
            .map_err(|e| e.to_string())?;

        let rep_file = std::fs::File::create(&rep_clone)
            .map_err(|e| format!("Failed to create repaired archive: {}", e))?;
        let mut writer = std::io::BufWriter::new(rep_file);

        let res = (|| -> Result<dodazip::archive::RepairSummary, String> {
            let summary = archive.repair_and_rebuild(&mut writer)
                .map_err(|e| format!("Self-healing parity repair failed: {}", e))?;
            use std::io::Write;
            writer.flush().map_err(|e| format!("Failed to flush repaired file: {}", e))?;
            Ok(summary)
        })();

        let summary = match res {
            Ok(s) => s,
            Err(e) => {
                drop(writer);
                let _ = std::fs::remove_file(&rep_clone);
                return Err(e);
            }
        };

        let message = if summary.unrecoverable_files.is_empty() {
            format!("All {} file(s) successfully verified and repaired using Reed-Solomon parity.", summary.repaired_files)
        } else {
            format!("Salvaged {} of {} file(s). {} file(s) suffered damage beyond parity capacity.", summary.repaired_files, summary.total_files, summary.unrecoverable_files.len())
        };

        Ok(RepairArchiveResult {
            success: summary.repaired_files > 0,
            original_path: p_clone.to_string_lossy().to_string(),
            repaired_path: rep_clone.to_string_lossy().to_string(),
            total_files: summary.total_files,
            recovered_files: summary.repaired_files,
            damaged_files: summary.unrecoverable_files,
            message,
        })
    }).await.map_err(|e| format!("Repair task error: {}", e))?
}

fn expand_inputs_with_ignore(inputs: Vec<String>) -> Vec<String> {
    let mut expanded = Vec::new();
    for input in inputs {
        let p = PathBuf::from(&input);
        if p.is_dir() {
            for entry in ignore::WalkBuilder::new(&p)
                .hidden(false)
                .git_ignore(true)
                .git_global(false)
                .git_exclude(true)
                .build()
                .filter_map(|e| e.ok())
            {
                if entry.file_type().map_or(false, |ft| ft.is_file()) {
                    expanded.push(entry.path().to_string_lossy().to_string());
                }
            }
        } else {
            expanded.push(input);
        }
    }
    expanded
}

#[tauri::command]
async fn compress_files(
    app_handle: AppHandle,
    inputs: Vec<String>,
    output: String,
    options: CompressionOptions,
) -> Result<String, String> {
    let cancel = get_cancel_flag();
    cancel.store(false, Ordering::Relaxed);

    let effective_inputs = if options.respect_gitignore.unwrap_or(false) {
        expand_inputs_with_ignore(inputs)
    } else {
        inputs
    };

    let output_path = PathBuf::from(&output);
    let split_size = options.split_size;
    let fmt = detect_output_format(&output_path);

    if fmt != "dzip" && fmt != "zip" && options.password.is_some() {
        return Err(format!("Password protection is not supported for '{}' format. Use .dzip or .zip.", fmt));
    }
    if fmt != "dzip" && options.ecc_level.is_some() {
        return Err("Error correction (ECC) is only supported for .dzip format.".to_string());
    }

    if fmt == "dzip" {
        compress_dzip(app_handle, effective_inputs, &output_path, options).await?;
    } else {
        let out_clone = output_path.clone();
        let inputs_clone = effective_inputs.clone();
        let password_clone = options.password.clone();
        tokio::task::spawn_blocking(move || {
            match fmt {
                "zip" => compress_zip(inputs_clone, &out_clone, password_clone.as_deref()),
                "7z" => compress_sevenz(inputs_clone, &out_clone),
                "tar" => compress_tar(inputs_clone, &out_clone),
                "tar.gz" => compress_targz(inputs_clone, &out_clone),
                "tar.bz2" => compress_tarbz2(inputs_clone, &out_clone),
                "tar.xz" => compress_tarxz(inputs_clone, &out_clone),
                "tar.br" => compress_tarbr(inputs_clone, &out_clone),
                "tar.zst" => compress_tarzst(inputs_clone, &out_clone),
                "tar.lz4" => compress_tarlz4(inputs_clone, &out_clone),
                "gz" => compress_gz(inputs_clone, &out_clone),
                "bz2" => compress_bz2(inputs_clone, &out_clone),
                "xz" => compress_xz(inputs_clone, &out_clone),
                "br" => compress_br(inputs_clone, &out_clone),
                "zst" => compress_zst(inputs_clone, &out_clone),
                "lz4" => compress_lz4(inputs_clone, &out_clone),
                _ => compress_zip(inputs_clone, &out_clone, password_clone.as_deref()),
            }
        }).await.map_err(|e| format!("Compression task panicked: {}", e))??;
    }

    let out_name = output_path.file_name().unwrap_or_default().to_string_lossy().to_string();
    send_os_notification("DodaZip Compression Complete", &format!("Created {}", out_name));

    let final_path = if let Some(bytes) = split_size {
        if bytes >= 1024 && output_path.exists() {
            if let Err(e) = dodazip::archive::split_archive_into_volumes(&output_path, bytes) {
                eprintln!("Failed to split archive into volumes: {}", e);
                return Err(format!("Archive created but failed to split into volumes: {}", e));
            }
            format!("{}.001", output)
        } else {
            output
        }
    } else {
        output
    };

    Ok(final_path)
}

#[tauri::command]
async fn verify_archive(archive_path: String, password: Option<String>) -> Result<VerifyResult, String> {
    let path = PathBuf::from(&archive_path);
    if !path.exists() {
        return Ok(VerifyResult { valid: false, entries: 0, total_size: 0, error: Some("File not found".into()) });
    }
    match detect_format(&path) {
        "dzip" => {
            let file = std::fs::File::open(&path)
                .map_err(|e| format!("Failed to open: {}", e))?;
            let mut reader = std::io::BufReader::new(file);
            match ArchiveReader::new(&mut reader, password.as_deref()) {
                Ok(mut archive) => {
                    let entries = archive.entries().len();
                    let total_size: u64 = archive.entries().iter().map(|e| e.file_size).sum();
                    // Cryptographically test each entry against BLAKE3 hashes & ECC chunks
                    for i in 0..entries {
                        if let Err(e) = archive.read_file_by_index(i) {
                            return Ok(VerifyResult {
                                valid: false,
                                entries,
                                total_size,
                                error: Some(format!("Integrity check failed at file #{}: {}", i + 1, e)),
                            });
                        }
                    }
                    Ok(VerifyResult { valid: true, entries, total_size, error: None })
                }
                Err(e) => Ok(VerifyResult { valid: false, entries: 0, total_size: 0, error: Some(e.to_string()) })
            }
        }
        "zip" => {
            let file = match std::fs::File::open(&path) {
                Ok(f) => f,
                Err(e) => return Ok(VerifyResult { valid: false, entries: 0, total_size: 0, error: Some(e.to_string()) }),
            };
            match zip::ZipArchive::new(file) {
                Ok(mut archive) => {
                    let entries = archive.len();
                    let mut total_size: u64 = 0;
                    for i in 0..entries {
                        let mut zip_file = match password.as_deref() {
                            Some(pw) => match archive.by_index_decrypt(i, pw.as_bytes()) {
                                Ok(zf) => zf,
                                Err(e) => return Ok(VerifyResult {
                                    valid: false,
                                    entries,
                                    total_size,
                                    error: Some(format!("Failed to read/decrypt file #{}: {}", i + 1, e)),
                                }),
                            },
                            None => match archive.by_index(i) {
                                Ok(zf) => zf,
                                Err(e) => return Ok(VerifyResult {
                                    valid: false,
                                    entries,
                                    total_size,
                                    error: Some(format!("Failed to read file #{}: {}", i + 1, e)),
                                }),
                            },
                        };
                        total_size += zip_file.size();
                        let mut sink = std::io::sink();
                        if let Err(e) = std::io::copy(&mut zip_file, &mut sink) {
                            return Ok(VerifyResult {
                                valid: false,
                                entries,
                                total_size,
                                error: Some(format!("CRC/read error on file #{}: {}", i + 1, e)),
                            });
                        }
                    }
                    Ok(VerifyResult { valid: true, entries, total_size, error: None })
                }
                Err(e) => Ok(VerifyResult { valid: false, entries: 0, total_size: 0, error: Some(e.to_string()) })
            }
        }
        "7z" => {
            let sz_password = match password.as_deref() {
                Some(pw) => sevenz_rust::Password::from(pw),
                None => sevenz_rust::Password::empty(),
            };
            match sevenz_rust::SevenZReader::open(&path, sz_password) {
                Ok(mut archive) => {
                    let entries: Vec<_> = archive.archive().files.iter().filter(|f| !f.is_directory()).collect();
                    let total_size: u64 = entries.iter().map(|e| e.size).sum();
                    let entry_count = entries.len();
                    let decompress_result = archive.for_each_entries(|_entry, reader| {
                        let mut sink = std::io::sink();
                        std::io::copy(reader, &mut sink)?;
                        Ok(true)
                    });
                    if let Err(e) = decompress_result {
                        return Ok(VerifyResult {
                            valid: false,
                            entries: entry_count,
                            total_size,
                            error: Some(format!("7z decompression error: {}", e)),
                        });
                    }
                    Ok(VerifyResult { valid: true, entries: entry_count, total_size, error: None })
                }
                Err(e) => Ok(VerifyResult { valid: false, entries: 0, total_size: 0, error: Some(e.to_string()) })
            }
        }
        _ => {
            // For other formats, attempt to list entries as a basic verification
            match list_archive(archive_path, password).await {
                Ok(entries) => {
                    let total_size: u64 = entries.iter().map(|e| e.size).sum();
                    Ok(VerifyResult { valid: true, entries: entries.len(), total_size, error: None })
                }
                Err(e) => Ok(VerifyResult { valid: false, entries: 0, total_size: 0, error: Some(e) })
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchiveMetadata {
    pub format: String,
    pub file_count: usize,
    pub total_uncompressed_size: u64,
    pub archive_size: u64,
    pub compression_ratio: f64,
    pub space_saving_percent: f64,
    pub is_encrypted: bool,
    pub encryption_algorithm: Option<String>,
    pub kdf: Option<String>,
    pub metadata_encrypted: bool,
    pub authenticated: bool,
    pub has_ecc: bool,
    pub is_healthy: Option<bool>,
}

#[tauri::command]
async fn get_archive_metadata(
    archive_path: String,
    password: Option<String>,
) -> Result<ArchiveMetadata, String> {
    let path = PathBuf::from(&archive_path);
    if !path.exists() {
        return Err("Archive does not exist".into());
    }
    let archive_size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let fmt = detect_format(&path);

    match fmt {
        "dzip" => {
            let file = std::fs::File::open(&path).map_err(|e| e.to_string())?;
            let mut reader = std::io::BufReader::new(file);

            match ArchiveReader::new(&mut reader, password.as_deref()) {
                Ok(arc) => {
                    let file_count = arc.entries().len();
                    let total_uncompressed_size: u64 = arc.entries().iter().map(|e| e.file_size).sum();
                    let is_encrypted = arc.is_encrypted();
                    let has_ecc = arc.has_ecc();
                    let ratio = if archive_size > 0 {
                        total_uncompressed_size as f64 / archive_size as f64
                    } else {
                        1.0
                    };
                    let space_saving_percent = if total_uncompressed_size > 0 {
                        (1.0 - (archive_size as f64 / total_uncompressed_size as f64)) * 100.0
                    } else {
                        0.0
                    };

                    Ok(ArchiveMetadata {
                        format: "dzip".into(),
                        file_count,
                        total_uncompressed_size,
                        archive_size,
                        compression_ratio: (ratio * 100.0).round() / 100.0,
                        space_saving_percent: (space_saving_percent.max(0.0) * 10.0).round() / 10.0,
                        is_encrypted,
                        encryption_algorithm: if is_encrypted { Some("XChaCha20-Poly1305 (256-bit)".into()) } else { None },
                        kdf: if is_encrypted { Some("Argon2id".into()) } else { None },
                        metadata_encrypted: is_encrypted,
                        authenticated: true,
                        has_ecc,
                        is_healthy: None,
                    })
                }
                Err(_) => {
                    let file = std::fs::File::open(&path).map_err(|e| e.to_string())?;
                    let mut reader = std::io::BufReader::new(file);
                    match dodazip::format::ArchiveHeader::read(&mut reader) {
                        Ok(header) => {
                            let is_encrypted = (header.flags & dodazip::format::FLAG_ENCRYPTED) != 0;
                            let has_ecc = (header.flags & dodazip::format::FLAG_HAS_ECC) != 0;
                            Ok(ArchiveMetadata {
                                format: "dzip".into(),
                                file_count: 0,
                                total_uncompressed_size: archive_size,
                                archive_size,
                                compression_ratio: 1.0,
                                space_saving_percent: 0.0,
                                is_encrypted,
                                encryption_algorithm: if is_encrypted { Some("XChaCha20-Poly1305 (256-bit)".into()) } else { None },
                                kdf: if is_encrypted { Some("Argon2id".into()) } else { None },
                                metadata_encrypted: is_encrypted,
                                authenticated: false,
                                has_ecc,
                                is_healthy: None,
                            })
                        }
                        Err(e) => Err(format!("Invalid dzip header: {}", e)),
                    }
                }
            }
        }
        "zip" => {
            let file = std::fs::File::open(&path).map_err(|e| e.to_string())?;
            let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
            let file_count = zip.len();
            let mut total_uncompressed_size: u64 = 0;
            let mut is_encrypted = false;
            for i in 0..zip.len() {
                if let Ok(entry) = zip.by_index(i) {
                    if !entry.is_dir() {
                        total_uncompressed_size += entry.size();
                    }
                    if entry.encrypted() {
                        is_encrypted = true;
                    }
                }
            }
            let ratio = if archive_size > 0 { total_uncompressed_size as f64 / archive_size as f64 } else { 1.0 };
            let space_saving_percent = if total_uncompressed_size > 0 {
                (1.0 - (archive_size as f64 / total_uncompressed_size as f64)) * 100.0
            } else {
                0.0
            };
            Ok(ArchiveMetadata {
                format: "zip".into(),
                file_count,
                total_uncompressed_size,
                archive_size,
                compression_ratio: (ratio * 100.0).round() / 100.0,
                space_saving_percent: (space_saving_percent.max(0.0) * 10.0).round() / 10.0,
                is_encrypted,
                encryption_algorithm: if is_encrypted { Some("AES-256 / ZipCrypto".into()) } else { None },
                kdf: if is_encrypted { Some("PBKDF2".into()) } else { None },
                metadata_encrypted: false,
                authenticated: false,
                has_ecc: false,
                is_healthy: None,
            })
        }
        "7z" => {
            let pwd = match password {
                Some(ref p) => sevenz_rust::Password::from(p.as_str()),
                None => sevenz_rust::Password::empty(),
            };
            let sevenz = sevenz_rust::SevenZReader::open(&path, pwd)
                .map_err(|e| e.to_string())?;
            let files = &sevenz.archive().files;
            let file_count = files.iter().filter(|f| !f.is_directory()).count();
            let total_uncompressed_size: u64 = files.iter().filter(|f| !f.is_directory()).map(|f| f.size).sum();
            let ratio = if archive_size > 0 { total_uncompressed_size as f64 / archive_size as f64 } else { 1.0 };
            let space_saving_percent = if total_uncompressed_size > 0 {
                (1.0 - (archive_size as f64 / total_uncompressed_size as f64)) * 100.0
            } else {
                0.0
            };
            Ok(ArchiveMetadata {
                format: "7z".into(),
                file_count,
                total_uncompressed_size,
                archive_size,
                compression_ratio: (ratio * 100.0).round() / 100.0,
                space_saving_percent: (space_saving_percent.max(0.0) * 10.0).round() / 10.0,
                is_encrypted: false,
                encryption_algorithm: None,
                kdf: None,
                metadata_encrypted: false,
                authenticated: false,
                has_ecc: false,
                is_healthy: None,
            })
        }
        _ => {
            let entries = list_archive(archive_path, password).await.unwrap_or_default();
            let file_count = entries.len();
            let total_uncompressed_size: u64 = entries.iter().map(|e| e.size).sum();
            let ratio = if archive_size > 0 { total_uncompressed_size as f64 / archive_size as f64 } else { 1.0 };
            let space_saving_percent = if total_uncompressed_size > 0 {
                (1.0 - (archive_size as f64 / total_uncompressed_size as f64)) * 100.0
            } else {
                0.0
            };
            Ok(ArchiveMetadata {
                format: fmt.into(),
                file_count,
                total_uncompressed_size,
                archive_size,
                compression_ratio: (ratio * 100.0).round() / 100.0,
                space_saving_percent: (space_saving_percent.max(0.0) * 10.0).round() / 10.0,
                is_encrypted: false,
                encryption_algorithm: None,
                kdf: None,
                metadata_encrypted: false,
                authenticated: false,
                has_ecc: false,
                is_healthy: None,
            })
        }
    }
}

#[tauri::command]
async fn rename_file(old_path: String, new_path: String) -> Result<(), String> {
    std::fs::rename(&old_path, &new_path)
        .map_err(|e| format!("Failed to rename: {}", e))
}

struct TempDirGuard(PathBuf);
impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[tauri::command]
async fn convert_archive(
    app_handle: AppHandle,
    source: String,
    dest: String,
    password: Option<String>,
) -> Result<(), String> {
    let _ = app_handle.emit("compress_progress", 0u32);
    let _src_path = PathBuf::from(&source);
    let _dst_path = PathBuf::from(&dest);

    // Create unique random temp directory for extraction
    use rand::Rng;
    let rand_id: u64 = rand::thread_rng().gen();
    let tmp_dir = std::env::temp_dir().join(format!("dzip_convert_{}_{:x}", std::process::id(), rand_id));
    std::fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;
    let _guard = TempDirGuard(tmp_dir.clone());

    // Extract source to temp directory
    let extract_opts = ExtractionOptions { password: password.clone(), smart_unpack: Some(false), selected_files: None };
    extract_archive(app_handle.clone(), source, tmp_dir.to_string_lossy().to_string(), extract_opts).await?;

    // Collect extracted files
    let mut inputs = Vec::new();
    for entry in std::fs::read_dir(&tmp_dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        inputs.push(entry.path().to_string_lossy().to_string());
    }

    if inputs.is_empty() {
        return Err("Source archive contained no extractable files".into());
    }

    // Compress to destination format, preserving password
    let compress_opts = CompressionOptions {
        codec: "zstd".into(),
        level: "balanced".into(),
        dedup: true,
        password,
        ecc_level: None,
        split_size: None,
        respect_gitignore: None,
    };
    compress_files(app_handle.clone(), inputs, dest, compress_opts).await?;

    let _ = app_handle.emit("compress_progress", 100u32);
    Ok(())
}

fn validate_safe_delete_path(path: &str) -> Result<PathBuf, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Cannot delete empty path".to_string());
    }
    if trimmed == "." || trimmed == ".." {
        return Err("Cannot delete relative path navigator".to_string());
    }
    let p = PathBuf::from(trimmed);
    if let Ok(canonical) = p.canonicalize() {
        if canonical.parent().is_none() {
            return Err("Cannot delete root directory".to_string());
        }
    } else if p.parent().is_none() {
        return Err("Cannot delete root directory".to_string());
    }
    Ok(p)
}

#[tauri::command]
async fn delete_file(path: String, permanent: Option<bool>) -> Result<(), String> {
    let p = validate_safe_delete_path(&path)?;
    if permanent.unwrap_or(false) {
        if p.is_dir() {
            std::fs::remove_dir_all(&p).map_err(|e| format!("Failed to delete directory: {}", e))
        } else {
            std::fs::remove_file(&p).map_err(|e| format!("Failed to delete file: {}", e))
        }
    } else {
        // Safe cross-platform move to Recycle Bin / Trash with fallback to hard delete
        match trash::delete(&p) {
            Ok(()) => Ok(()),
            Err(_) => {
                if p.is_dir() {
                    std::fs::remove_dir_all(&p).map_err(|e| format!("Failed to delete directory: {}", e))
                } else {
                    std::fs::remove_file(&p).map_err(|e| format!("Failed to delete file: {}", e))
                }
            }
        }
    }
}

#[tauri::command]
async fn move_to_trash(path: String) -> Result<(), String> {
    let p = validate_safe_delete_path(&path)?;
    trash::delete(&p).map_err(|e| format!("Failed to move to trash: {}", e))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecureDeleteOptions {
    pub secure: bool,
}

#[tauri::command]
async fn delete_file_secure(path: String, options: SecureDeleteOptions) -> Result<(), String> {
    let p = validate_safe_delete_path(&path)?;
    if p.is_dir() {
        return Err("Secure delete is only supported for files, not directories".to_string());
    }
    if options.secure {
        secure_delete(&p).map_err(|e| e.to_string())
    } else {
        std::fs::remove_file(&p).map_err(|e| format!("Failed to delete file: {}", e))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub hash: String,
    pub files: Vec<String>,
    pub size: u64,
}

#[tauri::command]
async fn find_duplicate_files(paths: Vec<String>) -> Result<Vec<DuplicateGroup>, String> {
    let mut hash_map: HashMap<String, Vec<(String, u64)>> = HashMap::new();

    for dir in &paths {
        let dir_path = PathBuf::from(dir);
        if !dir_path.is_dir() {
            continue;
        }
        for entry in walkdir::WalkDir::new(&dir_path).into_iter().filter_map(|e| e.ok()) {
            if !entry.file_type().is_file() {
                continue;
            }
            let file_path = entry.path().to_string_lossy().to_string();
            let Ok(meta) = entry.metadata() else { continue; };
            let file_size = meta.len();
            if file_size == 0 {
                continue;
            }
            let Ok(mut file) = std::fs::File::open(entry.path()) else { continue; };
            let mut hasher = blake3::Hasher::new();
            let mut buf = [0u8; 65536];
            let mut read_failed = false;
            loop {
                match file.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => { hasher.update(&buf[..n]); }
                    Err(_) => {
                        read_failed = true;
                        break;
                    }
                }
            }
            if read_failed { continue; }
            let hash = hasher.finalize().to_hex().to_string();
            hash_map.entry(hash).or_default().push((file_path, file_size));
        }
    }

    let duplicates: Vec<DuplicateGroup> = hash_map
        .into_iter()
        .filter(|(_, files)| files.len() > 1)
        .map(|(hash, files)| {
            let size = files[0].1;
            let paths: Vec<String> = files.into_iter().map(|(p, _)| p).collect();
            DuplicateGroup { hash, files: paths, size }
        })
        .collect();

    Ok(duplicates)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileChecksums {
    pub path: String,
    pub size: u64,
    pub crc32: String,
    pub md5: String,
    pub sha256: String,
    pub sha512: String,
    pub blake3: String,
}

#[tauri::command]
async fn calculate_file_checksums(path: String) -> Result<FileChecksums, String> {
    tokio::task::spawn_blocking(move || {
        use std::io::Read;
        use md5::Digest as _;

        let p = Path::new(&path);
        let mut file = std::fs::File::open(p)
            .map_err(|e| format!("Failed to open file {}: {}", path, e))?;
        let size = file.metadata().map_err(|e| e.to_string())?.len();

        let mut crc_hasher = crc32fast::Hasher::new();
        let mut md5_hasher = md5::Md5::new();
        let mut sha256_hasher = sha2::Sha256::new();
        let mut sha512_hasher = sha2::Sha512::new();
        let mut blake3_hasher = blake3::Hasher::new();

        let mut buffer = [0u8; 65536];
        loop {
            let bytes_read = file.read(&mut buffer)
                .map_err(|e| format!("Read error: {}", e))?;
            if bytes_read == 0 { break; }
            let slice = &buffer[..bytes_read];
            crc_hasher.update(slice);
            md5_hasher.update(slice);
            sha256_hasher.update(slice);
            sha512_hasher.update(slice);
            blake3_hasher.update(slice);
        }

        Ok(FileChecksums {
            path,
            size,
            crc32: format!("{:08X}", crc_hasher.finalize()),
            md5: format!("{:x}", md5_hasher.finalize()),
            sha256: format!("{:x}", sha256_hasher.finalize()),
            sha512: format!("{:x}", sha512_hasher.finalize()),
            blake3: blake3_hasher.finalize().to_hex().to_string(),
        })
    }).await.map_err(|e| format!("Checksum calculation error: {}", e))?
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SplitOptions {
    pub max_bytes: u64,
}

#[tauri::command]
async fn split_archive(path: String, options: SplitOptions) -> Result<Vec<String>, String> {
    let archive_path = PathBuf::from(&path);
    let volumes = split_archive_into_volumes(&archive_path, options.max_bytes)
        .map_err(|e| e.to_string())?;
    Ok(volumes.into_iter().map(|p| p.to_string_lossy().to_string()).collect())
}

#[tauri::command]
async fn join_archive(first_volume: String, output: Option<String>) -> Result<String, String> {
    let vol1 = PathBuf::from(&first_volume);
    let parent = vol1.parent().unwrap_or_else(|| Path::new("."));
    let first_name = vol1.file_name().unwrap_or_default().to_string_lossy();
    let default_name = first_name.strip_suffix(".001").unwrap_or(&first_name);
    let out_path = output.map(PathBuf::from).unwrap_or_else(|| parent.join(default_name));
    let res = dodazip::archive::join_volumes(&vol1, &out_path)
        .map_err(|e| e.to_string())?;
    Ok(res.to_string_lossy().to_string())
}

#[tauri::command]
fn start_drag(window: tauri::WebviewWindow, paths: Vec<String>, _icon: Option<String>) -> Result<(), String> {
    let valid_paths: Vec<PathBuf> = paths
        .into_iter()
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .collect();
    if valid_paths.is_empty() {
        return Ok(());
    }
    let icon_bytes = include_bytes!("../icons/32x32.png").to_vec();
    let item = drag::DragItem::Files(valid_paths);
    let img = drag::Image::Raw(icon_bytes);
    drag::start_drag(&window, item, img, |_, _| {}, drag::Options::default())
        .map_err(|e| format!("Native drag failed: {}", e))?;
    Ok(())
}

#[tauri::command]
fn start_archive_drag(
    window: tauri::WebviewWindow,
    archive_path: String,
    entry_paths: Vec<String>,
    password: Option<String>,
) -> Result<(), String> {
    if entry_paths.is_empty() {
        return Ok(());
    }
    let arc_path = PathBuf::from(&archive_path);
    let drag_root = std::env::temp_dir().join("dodazip_drag");
    let _ = std::fs::remove_dir_all(&drag_root);
    std::fs::create_dir_all(&drag_root).map_err(|e| e.to_string())?;

    let cancel = get_cancel_flag();
    cancel.store(false, Ordering::Relaxed);
    direct_extract_with_handle(None, &arc_path, &drag_root, password.as_deref(), Some(&entry_paths), &cancel)?;

    let mut real_paths = Vec::new();
    for ep in &entry_paths {
        if let Some(safe_rel) = dodazip::sanitize_relative_path(ep) {
            let p = drag_root.join(&safe_rel);
            if p.exists() {
                real_paths.push(p);
            }
        }
    }
    if real_paths.is_empty() {
        if let Ok(rd) = std::fs::read_dir(&drag_root) {
            for ent in rd.flatten() {
                real_paths.push(ent.path());
            }
        }
    }
    if real_paths.is_empty() {
        return Ok(());
    }
    let icon_bytes = include_bytes!("../icons/32x32.png").to_vec();
    let item = drag::DragItem::Files(real_paths);
    let img = drag::Image::Raw(icon_bytes);
    drag::start_drag(&window, item, img, |_, _| {}, drag::Options::default())
        .map_err(|e| format!("Native archive drag failed: {}", e))?;
    Ok(())
}

#[tauri::command]
fn get_launch_file() -> Option<String> {
    std::env::args().skip(1).find(|p| {
        !p.starts_with("--") && std::path::Path::new(p).exists()
    })
}

#[tauri::command]
fn get_launch_files() -> Vec<String> {
    std::env::args()
        .skip(1)
        .filter(|p| !p.starts_with("--"))
        .filter(|p| std::path::Path::new(p).exists())
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchAction {
    pub mode: String, // "normal" | "open" | "extract_here" | "extract_to" | "compress"
    pub files: Vec<String>,
    pub output_dir: Option<String>,
}

static LAUNCH_ACTION_CONSUMED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[tauri::command]
fn get_launch_action() -> LaunchAction {
    if LAUNCH_ACTION_CONSUMED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return LaunchAction {
            mode: "normal".to_string(),
            files: Vec::new(),
            output_dir: None,
        };
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut files = Vec::new();
    let mut is_extract_here = false;
    let mut is_extract_to = false;

    for arg in &args {
        if arg == "--extract-here" {
            is_extract_here = true;
        } else if arg == "--extract-to" {
            is_extract_to = true;
        } else if !arg.starts_with("--") && std::path::Path::new(arg).exists() {
            files.push(arg.clone());
        }
    }

    if is_extract_here && !files.is_empty() {
        let target = Path::new(&files[0]);
        let parent = target.parent().unwrap_or(Path::new(".")).to_string_lossy().to_string();
        return LaunchAction {
            mode: "extract_here".to_string(),
            files,
            output_dir: Some(parent),
        };
    } else if is_extract_to && !files.is_empty() {
        let target = Path::new(&files[0]);
        let parent = target.parent().unwrap_or(Path::new("."));
        let stem = target.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let clean_stem = stem.trim_end_matches(".tar");
        let dest = parent.join(clean_stem).to_string_lossy().to_string();
        return LaunchAction {
            mode: "extract_to".to_string(),
            files,
            output_dir: Some(dest),
        };
    } else if !files.is_empty() {
        let first = &files[0];
        let lower = first.to_lowercase();
        let is_arc = lower.ends_with(".dzip")
            || lower.ends_with(".zip")
            || lower.ends_with(".7z")
            || lower.ends_with(".rar")
            || lower.ends_with(".tar")
            || lower.ends_with(".tar.gz")
            || lower.ends_with(".tgz")
            || lower.ends_with(".tar.bz2")
            || lower.ends_with(".tbz2")
            || lower.ends_with(".tar.xz")
            || lower.ends_with(".txz")
            || lower.ends_with(".gz")
            || lower.ends_with(".bz2")
            || lower.ends_with(".xz")
            || lower.ends_with(".iso")
            || lower.ends_with(".dmg")
            || lower.ends_with(".cab")
            || lower.ends_with(".deb")
            || lower.ends_with(".ar");

        if files.len() == 1 && is_arc {
            return LaunchAction {
                mode: "open".to_string(),
                files,
                output_dir: None,
            };
        } else {
            return LaunchAction {
                mode: "compress".to_string(),
                files,
                output_dir: None,
            };
        }
    }

    LaunchAction {
        mode: "normal".to_string(),
        files: Vec::new(),
        output_dir: None,
    }
}

#[tauri::command]
fn close_app(app: AppHandle) {
    app.exit(0);
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkResult {
    pub cpu_brand: String,
    pub cpu_cores: usize,
    pub data_size_mb: usize,
    pub compress_speed_mbs: f64,
    pub decompress_speed_mbs: f64,
    pub compress_ratio: f64,
    pub hash_speed_mbs: f64,
    pub rating_score: u64,
}

fn get_cpu_info() -> (String, usize) {
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let output = std::process::Command::new("reg")
            .args(&[
                "query",
                "HKLM\\HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0",
                "/v",
                "ProcessorNameString",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output();

        if let Ok(out) = output {
            let stdout = String::from_utf8_lossy(&out.stdout);
            for line in stdout.lines() {
                if line.contains("ProcessorNameString") {
                    if let Some(pos) = line.find("REG_SZ") {
                        let name = line[pos + 6..].trim().to_string();
                        if !name.is_empty() {
                            return (name, cores);
                        }
                    }
                }
            }
        }

        if let Ok(ident) = std::env::var("PROCESSOR_IDENTIFIER") {
            return (ident, cores);
        }
    }

    ("Host Processor".to_string(), cores)
}

fn generate_benchmark_data(size_bytes: usize) -> Vec<u8> {
    let mut result = Vec::with_capacity(size_bytes);
    let patterns: [&[u8]; 6] = [
        b"The quick brown fox jumps over the lazy dog 1234567890. ",
        b"DodaZip ultra-high performance compression engine with BLAKE3 and Zstandard. ",
        b"{\"status\":\"success\",\"code\":200,\"payload\":\"benchmark_data_payload_string\"}, ",
        b"<html><head><title>Benchmark Test</title></head><body><h1>DodaZip</h1></body></html>",
        b"0123456789ABCDEF\x00\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0A\x0B\x0C\x0D\x0E\x0F",
        b"Pack my box with five dozen liquor jugs! How vexingly quick daft zebras jump! ",
    ];

    let mut i = 0;
    while result.len() < size_bytes {
        let pattern = patterns[i % patterns.len()];
        let repeat = ((i * 13) % 7) + 2;
        for _ in 0..repeat {
            if result.len() + pattern.len() <= size_bytes {
                result.extend_from_slice(pattern);
            } else {
                let remaining = size_bytes - result.len();
                result.extend_from_slice(&pattern[..remaining]);
                break;
            }
        }
        i += 1;
    }
    result
}

#[tauri::command]
async fn run_benchmark(data_size_mb: Option<usize>) -> Result<BenchmarkResult, String> {
    use rayon::prelude::*;
    use std::time::Instant;

    let size_mb = data_size_mb.unwrap_or(32).clamp(8, 256);
    let size_bytes = size_mb * 1024 * 1024;
    let (cpu_brand, cpu_cores) = get_cpu_info();

    tokio::task::spawn_blocking(move || {
        let test_data = generate_benchmark_data(size_bytes);

        // 1. BLAKE3 Hashing Benchmark (chunked across cores)
        let hash_start = Instant::now();
        let chunk_size = 1024 * 1024;
        let hash_chunks: Vec<&[u8]> = test_data.chunks(chunk_size).collect();
        let _chunk_hashes: Vec<blake3::Hash> = hash_chunks
            .par_iter()
            .map(|chunk| blake3::hash(chunk))
            .collect();
        let hash_dur = hash_start.elapsed().as_secs_f64().max(0.0001);
        let hash_speed_mbs = (size_mb as f64) / hash_dur;

        // 2. Multi-threaded Zstd Compression Benchmark (Balanced Level)
        let comp_start = Instant::now();
        let comp_chunks: Vec<Vec<u8>> = hash_chunks
            .par_iter()
            .map(|chunk| {
                compress(chunk, Codec::Zstd, CompressionLevel::Balanced)
                    .unwrap_or_else(|_| chunk.to_vec())
            })
            .collect();
        let comp_dur = comp_start.elapsed().as_secs_f64().max(0.0001);
        let compress_speed_mbs = (size_mb as f64) / comp_dur;

        let total_comp_bytes: usize = comp_chunks.iter().map(|c| c.len()).sum();
        let compress_ratio = if total_comp_bytes > 0 {
            (size_bytes as f64) / (total_comp_bytes as f64)
        } else {
            1.0
        };

        // 3. Multi-threaded Zstd Decompression Benchmark
        let decomp_start = Instant::now();
        let _decomp_chunks: Vec<Vec<u8>> = comp_chunks
            .par_iter()
            .zip(&hash_chunks)
            .map(|(comp, orig)| {
                decompress(comp, orig.len(), Codec::Zstd)
                    .unwrap_or_else(|_| comp.clone())
            })
            .collect();
        let decomp_dur = decomp_start.elapsed().as_secs_f64().max(0.0001);
        let decompress_speed_mbs = (size_mb as f64) / decomp_dur;

        // Combined score
        let rating_score = ((compress_speed_mbs * 15.0) + (decompress_speed_mbs * 8.0) + (hash_speed_mbs * 2.0)) as u64;

        BenchmarkResult {
            cpu_brand,
            cpu_cores,
            data_size_mb: size_mb,
            compress_speed_mbs: (compress_speed_mbs * 10.0).round() / 10.0,
            decompress_speed_mbs: (decompress_speed_mbs * 10.0).round() / 10.0,
            compress_ratio: (compress_ratio * 100.0).round() / 100.0,
            hash_speed_mbs: (hash_speed_mbs * 10.0).round() / 10.0,
            rating_score,
        }
    })
    .await
    .map_err(|e| e.to_string())
}

#[cfg(windows)]
fn register_ext_verbs_winreg(
    hkcu: &winreg::RegKey,
    ext: &str,
    icon_str: &str,
    open_cmd: &str,
    extract_here_cmd: &str,
    extract_to_cmd: &str,
) {
    let sfa = format!("Software\\Classes\\SystemFileAssociations\\.{}\\shell", ext);
    if let Ok((sfa_key, _)) = hkcu.create_subkey(&sfa) {
        let _ = sfa_key.delete_subkey_all("DodaZip.Open");
        let _ = sfa_key.delete_subkey_all("DodaZip.ExtractHere");
        let _ = sfa_key.delete_subkey_all("DodaZip.ExtractTo");

        if let Ok((k, _)) = sfa_key.create_subkey("DodaZipOpen") {
            let _ = k.set_value("", &"Open in DodaZip");
            let _ = k.set_value("Icon", &icon_str);
            if let Ok((cmd_k, _)) = k.create_subkey("command") {
                let _ = cmd_k.set_value("", &open_cmd);
            }
        }
        if let Ok((k, _)) = sfa_key.create_subkey("DodaZipExtractHere") {
            let _ = k.set_value("", &"Extract Here");
            let _ = k.set_value("Icon", &icon_str);
            if let Ok((cmd_k, _)) = k.create_subkey("command") {
                let _ = cmd_k.set_value("", &extract_here_cmd);
            }
        }
        if let Ok((k, _)) = sfa_key.create_subkey("DodaZipExtractTo") {
            let _ = k.set_value("", &"Extract to subfolder");
            let _ = k.set_value("Icon", &icon_str);
            if let Ok((cmd_k, _)) = k.create_subkey("command") {
                let _ = cmd_k.set_value("", &extract_to_cmd);
            }
        }
    }
}

#[cfg(windows)]
#[allow(dead_code)]
fn register_windows_association() {
    use winreg::enums::*;
    use winreg::RegKey;

    if let Ok(exe_path) = std::env::current_exe() {
        let exe_str = exe_path.to_string_lossy().to_string();
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);

        // Fast-path: skip registry writes if already registered for this exact executable & version
        let marker = format!("{}|v0.2.2-42ext", exe_str);
        if let Ok(app_key) = hkcu.open_subkey("Software\\DodaTech\\DodaZip") {
            if let Ok(existing) = app_key.get_value::<String, _>("RegisteredExe") {
                if existing == marker {
                    return;
                }
            }
        }

        let local_app_data = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| "C:\\".into());
        let icon_dir = std::path::PathBuf::from(local_app_data).join("DodaZip");
        let _ = std::fs::create_dir_all(&icon_dir);
        let dzip_icon_path = icon_dir.join("dzip_file.ico");
        let _ = std::fs::write(&dzip_icon_path, include_bytes!("../icons/dzip_file.ico"));
        let dzip_icon_str = dzip_icon_path.to_string_lossy().to_string();

        let app_icon_path = icon_dir.join("icon.ico");
        let _ = std::fs::write(&app_icon_path, include_bytes!("../icons/icon.ico"));
        let app_icon_str = format!("\"{}\"", app_icon_path.to_string_lossy());

        let open_cmd = format!("\"{}\" \"%1\"", exe_str);
        let extract_here_cmd = format!("\"{}\" --extract-here \"%1\"", exe_str);
        let extract_to_cmd = format!("\"{}\" --extract-to \"%1\"", exe_str);

        // 1. DodaZip.Vault registration (.dzip)
        if let Ok((ext_k, _)) = hkcu.create_subkey("Software\\Classes\\.dzip") {
            let _ = ext_k.set_value("", &"DodaZip.Vault");
            let _ = ext_k.set_value("PerceivedType", &"compressed");
        }
        if let Ok((prog_k, _)) = hkcu.create_subkey("Software\\Classes\\DodaZip.Vault") {
            let _ = prog_k.set_value("", &"DodaZip Vault Archive");
            if let Ok((ico_k, _)) = prog_k.create_subkey("DefaultIcon") {
                let _ = ico_k.set_value("", &format!("\"{}\"", dzip_icon_str));
            }
            if let Ok((open_k, _)) = prog_k.create_subkey("shell\\open") {
                let _ = open_k.set_value("", &"Open in DodaZip");
                if let Ok((cmd_k, _)) = open_k.create_subkey("command") {
                    let _ = cmd_k.set_value("", &open_cmd);
                }
            }
            if let Ok(shell_k) = prog_k.open_subkey_with_flags("shell", KEY_ALL_ACCESS) {
                let _ = shell_k.delete_subkey_all("extract_here");
                let _ = shell_k.delete_subkey_all("extract_to");
            }
        }
        if let Ok((ow_k, _)) = hkcu.create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\.dzip\\OpenWithProgids") {
            let empty_reg = winreg::RegValue { bytes: vec![], vtype: REG_NONE };
            let _ = ow_k.set_raw_value("DodaZip.Vault", &empty_reg);
        }

        // 2. Register Windows Explorer SystemFileAssociations for all archive types
        for &ext in SUPPORTED_ASSOCIATIONS {
            register_ext_verbs_winreg(&hkcu, ext, &app_icon_str, &open_cmd, &extract_here_cmd, &extract_to_cmd);
        }

        // 3. Add to Archive context menu on files and folders
        for &base in &["Software\\Classes\\*\\shell\\DodaZipCompress", "Software\\Classes\\Directory\\shell\\DodaZipCompress"] {
            if let Ok((k, _)) = hkcu.create_subkey(base) {
                let _ = k.set_value("", &"Add to Archive with DodaZip");
                let _ = k.set_value("Icon", &app_icon_str);
                if let Ok((cmd_k, _)) = k.create_subkey("command") {
                    let _ = cmd_k.set_value("", &open_cmd);
                }
            }
        }

        if let Ok((app_key, _)) = hkcu.create_subkey("Software\\DodaTech\\DodaZip") {
            let _ = app_key.set_value("RegisteredExe", &marker);
        }
    }
}

#[tauri::command]
async fn open_in_browser(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        return Err("Invalid URL protocol. Only http and https are allowed.".into());
    }
    if trimmed.chars().any(|c| c.is_control() || c == ' ' || c == '"' || c == '\'' || c == '`' || c == '^' || c == '&' || c == '|' || c == '<' || c == '>') {
        return Err("URL contains invalid or dangerous characters.".into());
    }

    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;

        let wide_url: Vec<u16> = OsStr::new(trimmed).encode_wide().chain(std::iter::once(0)).collect();
        let wide_open: Vec<u16> = OsStr::new("open").encode_wide().chain(std::iter::once(0)).collect();

        extern "system" {
            fn ShellExecuteW(
                hwnd: *mut std::ffi::c_void,
                lpOperation: *const u16,
                lpFile: *const u16,
                lpParameters: *const u16,
                lpDirectory: *const u16,
                nShowCmd: i32,
            ) -> *mut std::ffi::c_void;
        }

        let ret = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                wide_open.as_ptr(),
                wide_url.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1, // SW_SHOWNORMAL
            )
        };
        if (ret as usize) <= 32 {
            return Err(format!("Failed to open URL in browser (code: {})", ret as usize));
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("xdg-open")
            .arg(trimmed)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[tauri::command]
async fn pick_archive_file(app: AppHandle, default_path: Option<String>) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let mut builder = app.dialog().file()
        .add_filter(
            "Supported Archives (*.zip, *.dzip, *.7z, *.rar, *.tar.*, *.zst, *.lz4, *.br, *.cpio, *.msi, *.iso, *.cab, *.deb, *.dmg, *.jar, *.apk, *.epub)",
            &[
                "zip", "dzip", "7z", "rar", "tar", "gz", "bz2", "xz", "br", "zst", "lz4",
                "tgz", "tbz2", "txz", "tbr", "tzst", "cab", "deb", "ar", "iso", "dmg",
                "cpio", "msi", "jar", "war", "ear", "apk", "aab", "ipa", "xpi", "crx",
                "whl", "nupkg", "epub", "cbz", "cbr", "cb7", "cbt", "vsix"
            ]
        )
        .add_filter("All Files (*.*)", &["*"]);

    if let Some(dp) = default_path {
        builder = builder.set_directory(PathBuf::from(dp));
    }

    let file_opt = builder.blocking_pick_file();
    Ok(file_opt.map(|f| f.to_string()))
}

const SUPPORTED_ASSOCIATIONS: &[&str] = &[
    "dzip", "zip", "7z", "rar", "tar", "tgz", "tbz2", "tbz", "txz", "tbr", "tzst",
    "gz", "bz2", "xz", "lzma", "br", "zst", "lz4", "iso", "cab", "deb", "rpm", "ar", "dmg",
    "squashfs", "sqfs", "snap",
    "cpio", "lzh", "lha", "msi", "001", "z01", "jar", "apk", "epub", "xpi", "whl", "nupkg", "cbz", "cbr", "vsix"
];

#[tauri::command]
async fn get_file_associations() -> Result<HashMap<String, bool>, String> {
    let mut map = HashMap::new();
    #[cfg(windows)]
    {
        use winreg::enums::*;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        for &ext in SUPPORTED_ASSOCIATIONS {
            let mut associated = false;
            if let Ok(ext_k) = hkcu.open_subkey(format!("Software\\Classes\\.{}", ext)) {
                if let Ok(val) = ext_k.get_value::<String, _>("") {
                    if val.contains("DodaZip") {
                        associated = true;
                    }
                }
            }
            if !associated {
                if let Ok(ow_k) = hkcu.open_subkey(format!(
                    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\.{}\\OpenWithProgids",
                    ext
                )) {
                    for (name, _) in ow_k.enum_values().flatten() {
                        if name.contains("DodaZip") {
                            associated = true;
                            break;
                        }
                    }
                }
            }
            if ext == "dzip" && !associated {
                associated = true;
            }
            map.insert(ext.to_string(), associated);
        }
    }
    #[cfg(not(windows))]
    {
        for &ext in SUPPORTED_ASSOCIATIONS {
            map.insert(ext.to_string(), ext == "dzip" || ext == "zip");
        }
    }
    Ok(map)
}

#[tauri::command]
async fn set_file_associations(associations: HashMap<String, bool>) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use winreg::enums::*;
        use winreg::RegKey;
        const CREATE_NO_WINDOW: u32 = 0x08000000;

        let exe_path = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe_str = exe_path.to_string_lossy().to_string();
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);

        let local_app_data = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| "C:\\".into());
        let icon_dir = std::path::PathBuf::from(local_app_data).join("DodaZip");
        let _ = std::fs::create_dir_all(&icon_dir);
        let dzip_icon_path = icon_dir.join("dzip_file.ico");
        let _ = std::fs::write(&dzip_icon_path, include_bytes!("../icons/dzip_file.ico"));
        let dzip_icon_str = dzip_icon_path.to_string_lossy().to_string();

        for (ext, enabled) in associations {
            if !SUPPORTED_ASSOCIATIONS.contains(&ext.as_str()) {
                continue;
            }
            let prog_id = if ext == "dzip" {
                "DodaZip.Vault".to_string()
            } else {
                format!("DodaZip.{}", ext)
            };

            if enabled {
                let friendly_name = if ext == "dzip" {
                    "DodaZip Secure Vault Archive".to_string()
                } else {
                    format!("DodaZip Archive (.{})", ext)
                };
                let icon_str = if ext == "dzip" {
                    format!("\"{}\"", dzip_icon_str)
                } else {
                    format!("\"{}\",0", exe_str)
                };
                let cmd_str = format!("\"{}\" \"%1\"", exe_str);
                let extract_here_cmd = format!("\"{}\" --extract-here \"%1\"", exe_str);
                let extract_to_cmd = format!("\"{}\" --extract-to \"%1\"", exe_str);

                if let Ok((ext_k, _)) = hkcu.create_subkey(format!("Software\\Classes\\.{}", ext)) {
                    let _ = ext_k.set_value("", &prog_id);
                    let _ = ext_k.set_value("PerceivedType", &"compressed");
                }
                if let Ok((prog_k, _)) = hkcu.create_subkey(format!("Software\\Classes\\{}", prog_id)) {
                    let _ = prog_k.set_value("", &friendly_name);
                    if let Ok((ico_k, _)) = prog_k.create_subkey("DefaultIcon") {
                        let _ = ico_k.set_value("", &icon_str);
                    }
                    if let Ok((open_k, _)) = prog_k.create_subkey("shell\\open") {
                        let _ = open_k.set_value("", &"Open in DodaZip");
                        if let Ok((cmd_k, _)) = open_k.create_subkey("command") {
                            let _ = cmd_k.set_value("", &cmd_str);
                        }
                    }
                    if let Ok(shell_k) = prog_k.open_subkey_with_flags("shell", KEY_ALL_ACCESS) {
                        let _ = shell_k.delete_subkey_all("extract_here");
                        let _ = shell_k.delete_subkey_all("extract_to");
                    }
                }

                register_ext_verbs_winreg(&hkcu, &ext, &icon_str, &cmd_str, &extract_here_cmd, &extract_to_cmd);

                if let Ok((ow_k, _)) = hkcu.create_subkey(format!(
                    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\.{}\\OpenWithProgids",
                    ext
                )) {
                    let empty_reg = winreg::RegValue { bytes: vec![], vtype: REG_NONE };
                    let _ = ow_k.set_raw_value(&prog_id, &empty_reg);
                }
            } else {
                if let Ok(sfa_k) = hkcu.open_subkey_with_flags(
                    format!("Software\\Classes\\SystemFileAssociations\\.{}\\shell", ext),
                    KEY_ALL_ACCESS,
                ) {
                    for sub in ["DodaZipOpen", "DodaZipExtractHere", "DodaZipExtractTo", "DodaZip.Open", "DodaZip.ExtractHere", "DodaZip.ExtractTo"] {
                        let _ = sfa_k.delete_subkey_all(sub);
                    }
                }
                if let Ok(ext_k) = hkcu.open_subkey_with_flags(format!("Software\\Classes\\.{}", ext), KEY_ALL_ACCESS) {
                    if let Ok(val) = ext_k.get_value::<String, _>("") {
                        if val.contains("DodaZip") {
                            let _ = ext_k.delete_value("");
                        }
                    }
                }
                if let Ok(ow_k) = hkcu.open_subkey_with_flags(
                    format!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\.{}\\OpenWithProgids", ext),
                    KEY_ALL_ACCESS,
                ) {
                    let _ = ow_k.delete_value(&prog_id);
                }
                if let Ok(classes_k) = hkcu.open_subkey_with_flags("Software\\Classes", KEY_ALL_ACCESS) {
                    let _ = classes_k.delete_subkey_all(&prog_id);
                }
            }
        }
        let _ = std::process::Command::new("ie4uinit.exe")
            .arg("-show")
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
    Ok(())
}

#[tauri::command]
async fn pick_folder_dialog(app: AppHandle, default_path: Option<String>) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let mut builder = app.dialog().file();

    if let Some(dp) = default_path {
        builder = builder.set_directory(PathBuf::from(dp));
    }

    let folder_opt = builder.blocking_pick_folder();
    Ok(folder_opt.map(|f| f.to_string()))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemDrive {
    pub letter: String,
    pub path: String,
    pub label: String,
    pub drive_type: String,
}

#[derive(serde::Serialize)]
pub struct UserDirectories {
    pub home: String,
    pub desktop: String,
    pub documents: String,
    pub downloads: String,
    pub pictures: String,
    pub music: String,
    pub videos: String,
}

#[tauri::command]
fn get_user_directories() -> UserDirectories {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("C:\\Users\\Default"));
    let desktop = dirs::desktop_dir().unwrap_or_else(|| home.join("Desktop"));
    let documents = dirs::document_dir().unwrap_or_else(|| home.join("Documents"));
    let downloads = dirs::download_dir().unwrap_or_else(|| home.join("Downloads"));
    let pictures = dirs::picture_dir().unwrap_or_else(|| home.join("Pictures"));
    let music = dirs::audio_dir().unwrap_or_else(|| home.join("Music"));
    let videos = dirs::video_dir().unwrap_or_else(|| home.join("Videos"));

    UserDirectories {
        home: home.to_string_lossy().to_string(),
        desktop: desktop.to_string_lossy().to_string(),
        documents: documents.to_string_lossy().to_string(),
        downloads: downloads.to_string_lossy().to_string(),
        pictures: pictures.to_string_lossy().to_string(),
        music: music.to_string_lossy().to_string(),
        videos: videos.to_string_lossy().to_string(),
    }
}

#[tauri::command]
fn get_system_drives() -> Vec<SystemDrive> {
    #[cfg(windows)]
    {
        extern "system" {
            fn SetErrorMode(uMode: u32) -> u32;
            fn GetLogicalDrives() -> u32;
            fn GetDriveTypeW(lpRootPathName: *const u16) -> u32;
            fn GetVolumeInformationW(
                lpRootPathName: *const u16,
                lpVolumeNameBuffer: *mut u16,
                nVolumeNameSize: u32,
                lpVolumeSerialNumber: *mut u32,
                lpMaximumComponentLength: *mut u32,
                lpFileSystemFlags: *mut u32,
                lpFileSystemNameBuffer: *mut u16,
                nFileSystemNameSize: u32,
            ) -> i32;
        }

        // Prevent Windows from hanging on hardware timeouts for empty/offline drives
        let _old_err_mode = unsafe { SetErrorMode(0x0001 | 0x8000) };

        let mut drives = Vec::new();
        let mask = unsafe { GetLogicalDrives() };

        for i in 0..26 {
            if (mask & (1 << i)) != 0 {
                let letter_char = (b'A' + i as u8) as char;
                let letter = letter_char.to_string();
                let path = format!("{}:\\", letter);
                let wide_path: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();

                let dtype = unsafe { GetDriveTypeW(wide_path.as_ptr()) };
                // 0 = Unknown, 1 = No root dir
                if dtype <= 1 {
                    continue;
                }

                let drive_type = match dtype {
                    2 => "removable",
                    3 => "fixed",
                    4 => "remote",
                    5 => "cdrom",
                    6 => "ramdisk",
                    _ => "fixed",
                };

                let mut vol_name = String::new();
                // Only query volume name for fixed or ramdisk drives.
                // Querying empty optical drives, offline network shares, or empty card readers can hang for seconds!
                if dtype == 3 || dtype == 6 {
                    let mut vol_buf = vec![0u16; 260];
                    let success = unsafe {
                        GetVolumeInformationW(
                            wide_path.as_ptr(),
                            vol_buf.as_mut_ptr(),
                            vol_buf.len() as u32,
                            std::ptr::null_mut(),
                            std::ptr::null_mut(),
                            std::ptr::null_mut(),
                            std::ptr::null_mut(),
                            0,
                        )
                    };

                    if success != 0 {
                        let len = vol_buf.iter().position(|&c| c == 0).unwrap_or(vol_buf.len());
                        vol_name = String::from_utf16_lossy(&vol_buf[..len]).trim().to_string();
                    }
                }

                let label = if !vol_name.is_empty() {
                    format!("{} ({}:)", vol_name, letter)
                } else {
                    match drive_type {
                        "removable" => format!("USB Drive ({}:)", letter),
                        "remote" => format!("Network Drive ({}:)", letter),
                        "cdrom" => format!("CD/DVD Drive ({}:)", letter),
                        _ => format!("Local Disk ({}:)", letter),
                    }
                };

                drives.push(SystemDrive {
                    letter,
                    path,
                    label,
                    drive_type: drive_type.to_string(),
                });
            }
        }

        if drives.is_empty() {
            drives.push(SystemDrive {
                letter: "C".to_string(),
                path: "C:\\".to_string(),
                label: "Local Disk (C:)".to_string(),
                drive_type: "fixed".to_string(),
            });
        }

        unsafe { SetErrorMode(_old_err_mode); }
        drives
    }

    #[cfg(not(windows))]
    {
        vec![SystemDrive {
            letter: "root".to_string(),
            path: "/".to_string(),
            label: "Root (/)".to_string(),
            drive_type: "fixed".to_string(),
        }]
    }
}

const SFX_STUB_BYTES: &[u8] = include_bytes!("../sfx_stub.exe");

#[derive(Debug, Deserialize)]
pub struct SfxOptions {
    pub files: Vec<String>,
    pub output_path: String,
    pub compression_level: Option<i32>,
}

#[derive(Debug, Serialize)]
pub struct SfxResult {
    pub success: bool,
    pub output_path: String,
    pub file_count: usize,
    pub total_uncompressed_size: u64,
    pub archive_size: u64,
}

#[tauri::command]
async fn create_sfx_archive(options: SfxOptions) -> Result<SfxResult, String> {
    if options.files.is_empty() {
        return Err("No input files selected for SFX archive".to_string());
    }

    let mut out_path = PathBuf::from(&options.output_path);
    if out_path.extension().map_or(true, |ext| !ext.eq_ignore_ascii_case("exe")) {
        out_path.set_extension("exe");
    }

    if let Some(parent) = out_path.parent() {
        if !parent.exists() {
            let _ = std::fs::create_dir_all(parent);
        }
    }

    let payload_offset = SFX_STUB_BYTES.len() as u64;
    let tmp_zip_path = out_path.with_extension("exe.zip.tmp");

    let mut file_count = 0usize;
    let mut total_uncompressed_size = 0u64;

    {
        use zip::write::SimpleFileOptions;
        let tmp_zip_file = std::fs::File::create(&tmp_zip_path)
            .map_err(|e| format!("Failed to create temp ZIP for SFX: {}", e))?;
        let mut zip_writer = zip::ZipWriter::new(tmp_zip_file);
        let (compression_method, level_num) = match options.compression_level.unwrap_or(6) {
            0 => (zip::CompressionMethod::Stored, None),
            1..=3 => (zip::CompressionMethod::Deflated, Some(1)),
            4..=6 => (zip::CompressionMethod::Deflated, Some(6)),
            _ => (zip::CompressionMethod::Deflated, Some(9)),
        };

        let dir_opts = SimpleFileOptions::default()
            .compression_method(compression_method)
            .unix_permissions(0o755);

        let file_opts = SimpleFileOptions::default()
            .compression_method(compression_method)
            .compression_level(level_num)
            .unix_permissions(0o644);

        for input in &options.files {
            let p = PathBuf::from(input);
            if !p.exists() {
                continue;
            }

            if p.is_dir() {
                let base_dir = p.parent().unwrap_or(&p);
                for entry in walkdir::WalkDir::new(&p).into_iter().filter_map(|e| e.ok()) {
                    let entry_path = entry.path();
                    let rel_path = entry_path.strip_prefix(base_dir).unwrap_or(entry_path);
                    let rel_str = rel_path.to_string_lossy().replace('\\', "/");

                    if entry.file_type().is_dir() {
                        let dir_str = if rel_str.ends_with('/') { rel_str } else { format!("{}/", rel_str) };
                        let _ = zip_writer.add_directory(dir_str, dir_opts);
                    } else if entry.file_type().is_file() {
                        let mut f = std::fs::File::open(entry_path).map_err(|e| e.to_string())?;
                        let len = entry.metadata().map(|m| m.len()).unwrap_or(0);
                        total_uncompressed_size += len;
                        file_count += 1;

                        zip_writer.start_file(rel_str, file_opts).map_err(|e| e.to_string())?;
                        std::io::copy(&mut f, &mut zip_writer).map_err(|e| e.to_string())?;
                    }
                }
            } else {
                let file_name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "file".to_string());
                let mut f = std::fs::File::open(&p).map_err(|e| e.to_string())?;
                let len = p.metadata().map(|m| m.len()).unwrap_or(0);
                total_uncompressed_size += len;
                file_count += 1;

                zip_writer.start_file(file_name, file_opts).map_err(|e| e.to_string())?;
                std::io::copy(&mut f, &mut zip_writer).map_err(|e| e.to_string())?;
            }
        }

        zip_writer.finish().map_err(|e| e.to_string())?;
    }

    use std::io::Write;
    let mut out_file = std::fs::File::create(&out_path)
        .map_err(|e| format!("Failed to create SFX file: {}", e))?;
    out_file.write_all(SFX_STUB_BYTES).map_err(|e| e.to_string())?;
    {
        let mut tmp_reader = std::fs::File::open(&tmp_zip_path)
            .map_err(|e| format!("Failed to read temp SFX payload: {}", e))?;
        std::io::copy(&mut tmp_reader, &mut out_file).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::remove_file(&tmp_zip_path);

    let trailer_offset = payload_offset.to_le_bytes();
    out_file.write_all(&trailer_offset).map_err(|e| e.to_string())?;
    out_file.write_all(b"DODAZIP\0").map_err(|e| e.to_string())?;
    out_file.flush().map_err(|e| e.to_string())?;

    let archive_size = out_file.metadata().map(|m| m.len()).unwrap_or(0);

    Ok(SfxResult {
        success: true,
        output_path: out_path.to_string_lossy().to_string(),
        file_count,
        total_uncompressed_size,
        archive_size,
    })
}

#[tauri::command]
async fn preview_archive_entry(
    archive_path: String,
    entry_path: String,
    password: Option<String>,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let arc_path = PathBuf::from(&archive_path);
        let safe_rel = dodazip::sanitize_relative_path(&entry_path)
            .ok_or_else(|| "Invalid entry path".to_string())?;
        let preview_root = std::env::temp_dir().join("dodazip_preview");
        let _ = std::fs::create_dir_all(&preview_root);

        let cancel = get_cancel_flag();
        cancel.store(false, Ordering::Relaxed);
        let sel = vec![entry_path.clone()];
        direct_extract_with_handle(None, &arc_path, &preview_root, password.as_deref(), Some(&sel), &cancel)?;

        let target = preview_root.join(&safe_rel);
        if !target.exists() {
            return Err(format!("Entry not found after extraction: {}", entry_path));
        }
        open::that(&target).map_err(|e| format!("Failed to open preview: {}", e))?;
        Ok(target.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| format!("Preview task failed: {}", e))?
}

#[tauri::command]
fn get_archive_comment(archive_path: String) -> Result<String, String> {
    let path = PathBuf::from(&archive_path);
    if detect_format(&path) != "zip" {
        return Ok(String::new());
    }
    let file = std::fs::File::open(&path).map_err(|e| e.to_string())?;
    let archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(archive.comment()).to_string())
}

#[tauri::command]
async fn set_zip_comment(archive_path: String, comment: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let path = PathBuf::from(&archive_path);
        if detect_format(&path) != "zip" {
            return Err("Archive comments are only editable on .zip archives".to_string());
        }
        let tmp_path = path.with_extension("zip.tmp");
        {
            let src_file = std::fs::File::open(&path).map_err(|e| e.to_string())?;
            let mut archive = zip::ZipArchive::new(src_file).map_err(|e| e.to_string())?;
            let dst_file = std::fs::File::create(&tmp_path).map_err(|e| e.to_string())?;
            let mut writer = zip::ZipWriter::new(dst_file);
            writer.set_comment(comment);
            for i in 0..archive.len() {
                let entry = archive.by_index_raw(i).map_err(|e| e.to_string())?;
                writer.raw_copy_file(entry).map_err(|e| e.to_string())?;
            }
            writer.finish().map_err(|e| e.to_string())?;
        }
        std::fs::rename(&tmp_path, &path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp_path);
            format!("Failed to replace archive: {}", e)
        })?;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn delete_archive_entries(archive_path: String, entries_to_delete: Vec<String>) -> Result<usize, String> {
    tokio::task::spawn_blocking(move || {
        let path = PathBuf::from(&archive_path);
        if detect_format(&path) != "zip" {
            return Err("In-place entry deletion is currently supported for .zip archives".to_string());
        }
        let norm_targets: Vec<String> = entries_to_delete
            .iter()
            .map(|s| s.replace('\\', "/").trim_end_matches('/').to_string())
            .collect();
        let tmp_path = path.with_extension("zip.tmp");
        let mut removed = 0usize;
        {
            let src_file = std::fs::File::open(&path).map_err(|e| e.to_string())?;
            let mut archive = zip::ZipArchive::new(src_file).map_err(|e| e.to_string())?;
            let dst_file = std::fs::File::create(&tmp_path).map_err(|e| e.to_string())?;
            let mut writer = zip::ZipWriter::new(dst_file);
            let comment = String::from_utf8_lossy(archive.comment()).to_string();
            if !comment.is_empty() {
                writer.set_comment(comment);
            }
            for i in 0..archive.len() {
                let entry = archive.by_index_raw(i).map_err(|e| e.to_string())?;
                let raw_name = decode_zip_entry_name(entry.name_raw()).replace('\\', "/");
                let should_delete = norm_targets.iter().any(|t| {
                    raw_name == *t || raw_name.starts_with(&format!("{}/", t))
                });
                if should_delete {
                    removed += 1;
                    continue;
                }
                writer.raw_copy_file(entry).map_err(|e| e.to_string())?;
            }
            writer.finish().map_err(|e| e.to_string())?;
        }
        std::fs::rename(&tmp_path, &path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp_path);
            format!("Failed to update archive: {}", e)
        })?;
        Ok(removed)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn add_files_to_archive(archive_path: String, files: Vec<String>) -> Result<usize, String> {
    tokio::task::spawn_blocking(move || {
        let path = PathBuf::from(&archive_path);
        if detect_format(&path) != "zip" {
            return Err("In-place file addition is currently supported for .zip archives".to_string());
        }
        let tmp_path = path.with_extension("zip.tmp");
        let mut added = 0usize;
        {
            let src_file = std::fs::File::open(&path).map_err(|e| e.to_string())?;
            let mut archive = zip::ZipArchive::new(src_file).map_err(|e| e.to_string())?;
            let dst_file = std::fs::File::create(&tmp_path).map_err(|e| e.to_string())?;
            let mut writer = zip::ZipWriter::new(dst_file);
            let comment = String::from_utf8_lossy(archive.comment()).to_string();
            if !comment.is_empty() {
                writer.set_comment(comment);
            }
            for i in 0..archive.len() {
                let entry = archive.by_index_raw(i).map_err(|e| e.to_string())?;
                writer.raw_copy_file(entry).map_err(|e| e.to_string())?;
            }
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            for f_str in &files {
                let p = PathBuf::from(f_str);
                if p.is_file() {
                    let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                    let mut f = std::fs::File::open(&p).map_err(|e| e.to_string())?;
                    writer.start_file(name, opts).map_err(|e| e.to_string())?;
                    std::io::copy(&mut f, &mut writer).map_err(|e| e.to_string())?;
                    added += 1;
                } else if p.is_dir() {
                    let base = p.parent().unwrap_or(&p);
                    for entry in walkdir::WalkDir::new(&p).into_iter().filter_map(|e| e.ok()) {
                        if entry.file_type().is_file() {
                            let rel = entry.path().strip_prefix(base).unwrap_or(entry.path());
                            let rel_str = rel.to_string_lossy().replace('\\', "/");
                            let mut f = std::fs::File::open(entry.path()).map_err(|e| e.to_string())?;
                            writer.start_file(rel_str, opts).map_err(|e| e.to_string())?;
                            std::io::copy(&mut f, &mut writer).map_err(|e| e.to_string())?;
                            added += 1;
                        }
                    }
                }
            }
            writer.finish().map_err(|e| e.to_string())?;
        }
        std::fs::rename(&tmp_path, &path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp_path);
            format!("Failed to update archive: {}", e)
        })?;
        Ok(added)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_fs::init())
        .setup(|app| {
            #[cfg(desktop)]
            {
                use tauri::Manager;
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.center();
                }
            }
            #[cfg(windows)]
            {
                std::thread::spawn(|| {
                    register_windows_association();
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_directory,
            compress_files,
            cancel_compression,
            cancel_operation,
            list_archive,
            extract_archive,
            verify_archive,
            get_launch_file,
            get_launch_files,
            get_launch_action,
            close_app,
            run_benchmark,
            rename_file,
            convert_archive,
            delete_file,
            delete_file_secure,
            move_to_trash,
            find_duplicate_files,
            calculate_file_checksums,
            check_password_strength,
            split_archive,
            join_archive,
            start_drag,
            start_archive_drag,
            open_in_browser,
            pick_archive_file,
            pick_folder_dialog,
            get_file_associations,
            set_file_associations,
            get_archive_metadata,
            detect_archive_format,
            get_system_drives,
            get_user_directories,
            create_sfx_archive,
            repair_archive,
            preview_archive_entry,
            get_archive_comment,
            set_zip_comment,
            delete_archive_entries,
            add_files_to_archive,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn main() {
    // Always launch the GUI so context-menu actions (--extract-here / --extract-to)
    // display live extraction progress, allow cancellation, and show completion status.
    run();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_detection() {
        assert_eq!(detect_format(Path::new("file.cab")), "cab");
        assert_eq!(detect_format(Path::new("package.deb")), "deb");
        assert_eq!(detect_format(Path::new("lib.a")), "ar");
        assert_eq!(detect_format(Path::new("archive.ar")), "ar");
        assert_eq!(detect_format(Path::new("image.iso")), "iso");
        assert_eq!(detect_format(Path::new("installer.dmg")), "dmg");
    }

    #[test]
    fn test_ar_roundtrip() {
        let temp_dir = std::env::temp_dir().join("dodazip_test_ar");
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();

        let ar_path = temp_dir.join("test.ar");
        let out_dir = temp_dir.join("extracted");

        let file = std::fs::File::create(&ar_path).unwrap();
        let mut builder = ar::Builder::new(file);
        let data = b"Hello from DodaZip AR/DEB test!";
        let mut header = ar::Header::new(b"sample.txt".to_vec(), data.len() as u64);
        header.set_mode(0o644);
        builder.append(&header, &data[..]).unwrap();
        drop(builder);

        let entries = list_ar_entries(&ar_path).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path, "sample.txt");
        assert_eq!(entries[0].size, data.len() as u64);

        extract_ar(&ar_path, &out_dir).unwrap();
        let extracted_content = std::fs::read(out_dir.join("sample.txt")).unwrap();
        assert_eq!(extracted_content, data);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_cab_roundtrip() {
        let temp_dir = std::env::temp_dir().join("dodazip_test_cab");
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();

        let src_file = temp_dir.join("test.txt");
        std::fs::write(&src_file, b"DodaZip CAB format test content").unwrap();

        let cab_path = temp_dir.join("test.cab");
        let out_dir = temp_dir.join("extracted");

        let mut builder = cab::CabinetBuilder::new();
        let folder = builder.add_folder(cab::CompressionType::MsZip);
        folder.add_file("test.txt");
        let file = std::fs::File::create(&cab_path).unwrap();
        let mut cabinet = builder.build(file).unwrap();
        while let Some(mut writer) = cabinet.next_file().unwrap() {
            let mut f = std::fs::File::open(&src_file).unwrap();
            std::io::copy(&mut f, &mut writer).unwrap();
        }
        cabinet.finish().unwrap();

        let entries = list_cab_entries(&cab_path).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path, "test.txt");

        extract_cab(&cab_path, &out_dir).unwrap();
        let content = std::fs::read(out_dir.join("test.txt")).unwrap();
        assert_eq!(content, b"DodaZip CAB format test content");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_iso_listing_and_extraction() {
        let iso_fixture = Path::new("C:/Users/admin/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/iso9660-0.1.1/test.iso");
        if !iso_fixture.exists() {
            return;
        }

        let temp_dir = std::env::temp_dir().join("dodazip_test_iso");
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();

        let entries = list_iso_entries(iso_fixture).unwrap();
        assert!(!entries.is_empty());
        assert!(entries.iter().any(|e| e.path.contains("GPL_3_0.TXT")));

        let out_dir = temp_dir.join("extracted");
        extract_iso(iso_fixture, &out_dir).unwrap();
        assert!(out_dir.join("GPL_3_0.TXT").exists());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_dmg_roundtrip() {
        let temp_dir = std::env::temp_dir().join("dodazip_test_dmg");
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();

        let dmg_path = temp_dir.join("test.dmg");
        let out_dir = temp_dir.join("extracted");

        let partition_data = vec![0x42u8; 4096];
        udif::DmgBuilder::new()
            .compression(udif::CompressionMethod::Raw)
            .add_partition("Apple_HFS", partition_data.clone())
            .build(&dmg_path)
            .unwrap();

        let entries = list_dmg_entries(&dmg_path).unwrap();
        assert!(!entries.is_empty());

        extract_dmg(&dmg_path, &out_dir).unwrap();

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}

