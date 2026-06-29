use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    env,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct CompressOptions {
    output_dir: Option<String>,
    output_mode: String,
    preset: String,
    metadata: String,
    concurrency: usize,
    preserve_structure: bool,
    batch_folder: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct TaskEvent {
    id: usize,
    input_path: String,
    output_path: Option<String>,
    file_name: String,
    format: String,
    original_size: Option<u64>,
    compressed_size: Option<u64>,
    savings_percent: Option<f64>,
    duration_ms: Option<u128>,
    status: String,
    message: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct StartResult {
    batch_id: String,
    total: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ToolStatus {
    pngquant: ToolAvailability,
    oxipng: ToolAvailability,
    cjpeg: ToolAvailability,
    djpeg: ToolAvailability,
    cwebp: ToolAvailability,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ToolAvailability {
    available: bool,
    source: Option<String>,
}

#[derive(Debug, Clone, Copy)]
struct Preset {
    png_quality: &'static str,
    png_speed: &'static str,
    oxipng_level: &'static str,
    jpeg_quality: &'static str,
    webp_quality: &'static str,
    webp_method: &'static str,
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            start_compression,
            check_tools,
            reveal_path,
            compressor_search_paths
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Tiny Pixel");
}

#[tauri::command]
fn check_tools(app: AppHandle) -> ToolStatus {
    let resolver = ToolResolver::new(Some(&app));
    ToolStatus {
        pngquant: tool_availability(&resolver, &["pngquant"]),
        oxipng: tool_availability(&resolver, &["oxipng"]),
        cjpeg: tool_availability(&resolver, &["cjpeg", "mozjpeg"]),
        djpeg: tool_availability(&resolver, &["djpeg"]),
        cwebp: tool_availability(&resolver, &["cwebp"]),
    }
}

#[tauri::command]
fn compressor_search_paths(app: AppHandle) -> Vec<String> {
    ToolResolver::new(Some(&app))
        .search_dirs
        .into_iter()
        .map(|path| path.to_string_lossy().to_string())
        .collect()
}

#[tauri::command]
fn reveal_path(path: String) -> Result<(), String> {
    let path = PathBuf::from(path);
    let target = if path.is_file() {
        path.parent().unwrap_or(Path::new(".")).to_path_buf()
    } else {
        path
    };

    #[cfg(target_os = "macos")]
    let mut command = {
        let mut cmd = Command::new("open");
        cmd.arg(target);
        cmd
    };

    #[cfg(target_os = "windows")]
    let mut command = {
        let mut cmd = Command::new("explorer");
        cmd.arg(target);
        cmd
    };

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut command = {
        let mut cmd = Command::new("xdg-open");
        cmd.arg(target);
        cmd
    };

    command
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Unable to open output directory: {err}"))
}

#[tauri::command]
fn start_compression(
    app: AppHandle,
    paths: Vec<String>,
    options: CompressOptions,
) -> Result<StartResult, String> {
    let roots = collect_roots(&paths);
    let files = collect_image_files(paths)?;
    if files.is_empty() {
        return Err("No supported image files were found.".to_string());
    }

    let batch_id = make_batch_id();
    let total = files.len();
    let worker_batch_id = batch_id.clone();

    let resolver = ToolResolver::new(Some(&app));

    thread::spawn(move || {
        run_batch(app, worker_batch_id, files, options, roots, resolver);
    });

    Ok(StartResult { batch_id, total })
}

fn run_batch(
    app: AppHandle,
    batch_id: String,
    files: Vec<PathBuf>,
    options: CompressOptions,
    roots: Vec<PathBuf>,
    resolver: ToolResolver,
) {
    let concurrency = options.concurrency.clamp(1, 8);
    let queue = VecDeque::from(files);
    let indexed: Vec<(usize, PathBuf)> = queue.into_iter().enumerate().collect();
    let chunks: Vec<Vec<(usize, PathBuf)>> = indexed
        .chunks((indexed.len() / concurrency).max(1))
        .map(|chunk| chunk.to_vec())
        .collect();

    let mut handles = Vec::new();
    for chunk in chunks {
        let app = app.clone();
        let options = options.clone();
        let batch_id = batch_id.clone();
        let roots = roots.clone();
        let resolver = resolver.clone();
        handles.push(thread::spawn(move || {
            for (id, path) in chunk {
                let event = compress_one(id, &path, &options, &roots, &resolver);
                let _ = app.emit("task-updated", &event);
            }
            let _ = app.emit("batch-worker-finished", &batch_id);
        }));
    }

    for handle in handles {
        let _ = handle.join();
    }

    let _ = app.emit("batch-finished", &batch_id);
}

fn compress_one(
    id: usize,
    input: &Path,
    options: &CompressOptions,
    roots: &[PathBuf],
    resolver: &ToolResolver,
) -> TaskEvent {
    let started = Instant::now();
    let original_size = fs::metadata(input).map(|m| m.len()).ok();
    let format = image_format(input).unwrap_or("unknown").to_string();

    let mut base = TaskEvent {
        id,
        input_path: input.to_string_lossy().to_string(),
        output_path: None,
        file_name: input
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string(),
        format: format.clone(),
        original_size,
        compressed_size: None,
        savings_percent: None,
        duration_ms: None,
        status: "compressing".to_string(),
        message: None,
    };

    let output = match output_path(input, options, roots) {
        Ok(path) => path,
        Err(message) => {
            base.status = "failed".to_string();
            base.message = Some(message);
            return base;
        }
    };

    if let Some(parent) = output.parent() {
        if let Err(err) = fs::create_dir_all(parent) {
            base.status = "failed".to_string();
            base.message = Some(format!("Unable to create output directory: {err}"));
            return base;
        }
    }

    let temp = temp_output_path(&output);
    let result = match format.as_str() {
        "png" => compress_png(
            input,
            &temp,
            preset(&options.preset),
            &options.metadata,
            resolver,
        ),
        "jpg" | "jpeg" => compress_jpeg(
            input,
            &temp,
            preset(&options.preset),
            &options.metadata,
            resolver,
        ),
        "webp" => compress_webp(
            input,
            &temp,
            preset(&options.preset),
            &options.metadata,
            resolver,
        ),
        _ => Err("Unsupported image format.".to_string()),
    };

    match result {
        Ok(()) => finalize_output(input, &temp, &output, started, base),
        Err(message) => {
            let _ = fs::remove_file(&temp);
            base.status = "failed".to_string();
            base.duration_ms = Some(started.elapsed().as_millis());
            base.message = Some(message);
            base
        }
    }
}

fn finalize_output(
    input: &Path,
    temp: &Path,
    output: &Path,
    started: Instant,
    mut event: TaskEvent,
) -> TaskEvent {
    let original_size = event.original_size.unwrap_or(0);
    let compressed_size = fs::metadata(temp).map(|m| m.len()).unwrap_or(0);

    if compressed_size == 0 {
        let _ = fs::remove_file(temp);
        event.status = "failed".to_string();
        event.duration_ms = Some(started.elapsed().as_millis());
        event.message = Some("Compressor produced an empty file.".to_string());
        return event;
    }

    if original_size > 0 && compressed_size >= original_size {
        let _ = fs::remove_file(temp);
        event.status = "skipped".to_string();
        event.duration_ms = Some(started.elapsed().as_millis());
        event.message = Some("Compressed file would be larger than the original.".to_string());
        return event;
    }

    if input == output {
        let backup = unique_backup_path(output);
        if let Err(err) = fs::copy(input, &backup) {
            let _ = fs::remove_file(temp);
            event.status = "failed".to_string();
            event.duration_ms = Some(started.elapsed().as_millis());
            event.message = Some(format!("Unable to create backup before overwrite: {err}"));
            return event;
        }

        if let Err(err) = fs::remove_file(output) {
            let _ = fs::remove_file(temp);
            event.status = "failed".to_string();
            event.duration_ms = Some(started.elapsed().as_millis());
            event.message = Some(format!("Unable to replace original after backup: {err}"));
            return event;
        }
    }

    if let Err(err) = fs::rename(temp, output) {
        let _ = fs::remove_file(temp);
        event.status = "failed".to_string();
        event.duration_ms = Some(started.elapsed().as_millis());
        event.message = Some(format!("Unable to move compressed file into place: {err}"));
        return event;
    }

    event.status = "success".to_string();
    event.output_path = Some(output.to_string_lossy().to_string());
    event.compressed_size = Some(compressed_size);
    event.duration_ms = Some(started.elapsed().as_millis());
    event.savings_percent = if original_size > 0 {
        Some(((original_size - compressed_size) as f64 / original_size as f64) * 100.0)
    } else {
        None
    };
    event
}

fn compress_png(
    input: &Path,
    output: &Path,
    preset: Preset,
    metadata: &str,
    resolver: &ToolResolver,
) -> Result<(), String> {
    let pngquant = resolver
        .resolve(&["pngquant"])
        .ok_or_else(|| "pngquant was not found in bundled tools or PATH.".to_string())?;

    let strip = if metadata == "remove" {
        "--strip"
    } else {
        "--skip-if-larger"
    };
    let result = Command::new(&pngquant.path)
        .arg("--force")
        .arg("--skip-if-larger")
        .arg(strip)
        .arg("--quality")
        .arg(preset.png_quality)
        .arg("--speed")
        .arg(preset.png_speed)
        .arg("--output")
        .arg(output)
        .arg(input)
        .output()
        .map_err(|err| format!("Failed to run pngquant: {err}"))?;

    if !result.status.success() {
        // pngquant exits 98 when --skip-if-larger fires (output would be larger) and
        // 99 when the result can't meet the minimum --quality. Both mean the image is
        // already as small as these settings allow, not a real failure: keep the
        // original and let oxipng still attempt lossless gains below.
        match result.status.code() {
            Some(98) | Some(99) => {
                fs::copy(input, output).map_err(|err| {
                    format!("Failed to keep original after pngquant skipped: {err}")
                })?;
            }
            _ => return Err(command_error(&pngquant.name, &result.stderr)),
        }
    }

    if let Some(oxipng) = resolver.resolve(&["oxipng"]) {
        let strip_arg = if metadata == "remove" { "safe" } else { "none" };
        let result = Command::new(&oxipng.path)
            .arg("-o")
            .arg(preset.oxipng_level)
            .arg("--strip")
            .arg(strip_arg)
            .arg(output)
            .output()
            .map_err(|err| format!("Failed to run oxipng: {err}"))?;

        if !result.status.success() {
            return Err(command_error(&oxipng.name, &result.stderr));
        }
    }

    Ok(())
}

fn compress_jpeg(
    input: &Path,
    output: &Path,
    preset: Preset,
    _metadata: &str,
    resolver: &ToolResolver,
) -> Result<(), String> {
    let encoder = resolver
        .resolve(&["cjpeg", "mozjpeg"])
        .ok_or_else(|| "cjpeg or mozjpeg was not found in bundled tools or PATH.".to_string())?;
    let decoder = resolver
        .resolve(&["djpeg"])
        .ok_or_else(|| "djpeg was not found in bundled tools or PATH.".to_string())?;
    let ppm = temp_output_path(&output.with_extension("ppm"));

    let decode = Command::new(&decoder.path)
        .arg("-pnm")
        .arg("-outfile")
        .arg(&ppm)
        .arg(input)
        .output()
        .map_err(|err| format!("Failed to run {}: {err}", decoder.name))?;

    if !decode.status.success() {
        let _ = fs::remove_file(&ppm);
        return Err(command_error(&decoder.name, &decode.stderr));
    }

    let result = Command::new(&encoder.path)
        .arg("-quality")
        .arg(preset.jpeg_quality)
        .arg("-progressive")
        .arg("-optimize")
        .arg("-outfile")
        .arg(output)
        .arg(&ppm)
        .output()
        .map_err(|err| format!("Failed to run {}: {err}", encoder.name))?;

    let _ = fs::remove_file(&ppm);

    if !result.status.success() {
        return Err(command_error(&encoder.name, &result.stderr));
    }

    Ok(())
}

fn compress_webp(
    input: &Path,
    output: &Path,
    preset: Preset,
    _metadata: &str,
    resolver: &ToolResolver,
) -> Result<(), String> {
    let cwebp = resolver
        .resolve(&["cwebp"])
        .ok_or_else(|| "cwebp was not found in bundled tools or PATH.".to_string())?;

    let result = Command::new(&cwebp.path)
        .arg("-q")
        .arg(preset.webp_quality)
        .arg("-m")
        .arg(preset.webp_method)
        .arg(input)
        .arg("-o")
        .arg(output)
        .output()
        .map_err(|err| format!("Failed to run {}: {err}", cwebp.name))?;

    if !result.status.success() {
        return Err(command_error(&cwebp.name, &result.stderr));
    }

    Ok(())
}

fn preset(name: &str) -> Preset {
    match name {
        "quality" => Preset {
            png_quality: "80-95",
            png_speed: "3",
            oxipng_level: "4",
            jpeg_quality: "85",
            webp_quality: "85",
            webp_method: "5",
        },
        "compact" => Preset {
            png_quality: "45-75",
            png_speed: "2",
            oxipng_level: "6",
            jpeg_quality: "72",
            webp_quality: "72",
            webp_method: "6",
        },
        _ => Preset {
            png_quality: "65-85",
            png_speed: "3",
            oxipng_level: "4",
            jpeg_quality: "80",
            webp_quality: "80",
            webp_method: "6",
        },
    }
}

fn sanitize_folder_name(name: &str) -> String {
    name.trim()
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            _ => c,
        })
        .collect()
}

fn with_batch_folder(base: PathBuf, options: &CompressOptions) -> PathBuf {
    match options.batch_folder.as_deref() {
        Some(name) if !name.trim().is_empty() => base.join(sanitize_folder_name(name)),
        _ => base,
    }
}

fn output_path(
    input: &Path,
    options: &CompressOptions,
    roots: &[PathBuf],
) -> Result<PathBuf, String> {
    match options.output_mode.as_str() {
        "overwrite" => Ok(input.to_path_buf()),
        "custom" => {
            let dir = options
                .output_dir
                .as_ref()
                .ok_or_else(|| "Output directory is required.".to_string())?;
            let base = with_batch_folder(PathBuf::from(dir), options);
            let output = if options.preserve_structure {
                base.join(relative_input_path(input, roots))
            } else {
                base.join(input.file_name().unwrap_or_default())
            };
            Ok(unique_path(output))
        }
        _ => {
            let parent = input.parent().unwrap_or(Path::new("."));
            let output = if options.preserve_structure {
                match matching_root(input, roots) {
                    Some(root) => with_batch_folder(root.join("tiny_compressed"), options)
                        .join(relative_input_path(input, roots)),
                    None => with_batch_folder(parent.join("tiny_compressed"), options)
                        .join(input.file_name().unwrap_or_default()),
                }
            } else {
                with_batch_folder(parent.join("tiny_compressed"), options)
                    .join(input.file_name().unwrap_or_default())
            };
            Ok(unique_path(output))
        }
    }
}

fn collect_roots(paths: &[String]) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for path in paths {
        let path = PathBuf::from(path);
        if path.is_dir() {
            roots.push(path);
        } else if path.is_file() {
            roots.push(path.parent().unwrap_or(Path::new(".")).to_path_buf());
        }
    }
    roots.sort();
    roots.dedup();
    roots
}

fn matching_root<'a>(input: &Path, roots: &'a [PathBuf]) -> Option<&'a PathBuf> {
    roots
        .iter()
        .filter(|root| input.starts_with(root))
        .max_by_key(|root| root.components().count())
}

fn relative_input_path(input: &Path, roots: &[PathBuf]) -> PathBuf {
    if let Some(root) = matching_root(input, roots) {
        if let Ok(relative) = input.strip_prefix(root) {
            return relative.to_path_buf();
        }
    }

    PathBuf::from(input.file_name().unwrap_or_default())
}

fn unique_path(path: PathBuf) -> PathBuf {
    if !path.exists() {
        return path;
    }

    let parent = path.parent().unwrap_or(Path::new("."));
    let stem = path.file_stem().and_then(OsStr::to_str).unwrap_or("image");
    let ext = path.extension().and_then(OsStr::to_str).unwrap_or("");

    for index in 1..1000 {
        let name = if ext.is_empty() {
            format!("{stem}-{index}")
        } else {
            format!("{stem}-{index}.{ext}")
        };
        let candidate = parent.join(name);
        if !candidate.exists() {
            return candidate;
        }
    }

    path
}

fn unique_backup_path(path: &Path) -> PathBuf {
    let parent = path.parent().unwrap_or(Path::new("."));
    let file_name = path.file_name().and_then(OsStr::to_str).unwrap_or("image");

    for index in 0..1000 {
        let suffix = if index == 0 {
            "bak".to_string()
        } else {
            format!("bak-{index}")
        };
        let candidate = parent.join(format!("{file_name}.{suffix}"));
        if !candidate.exists() {
            return candidate;
        }
    }

    parent.join(format!("{file_name}.bak"))
}

fn temp_output_path(output: &Path) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let file_name = output
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("compressed.img");
    output.with_file_name(format!(".{file_name}.{stamp}.tmp"))
}

fn collect_image_files(paths: Vec<String>) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for path in paths {
        let path = PathBuf::from(path);
        if path.is_file() && image_format(&path).is_some() {
            files.push(path);
        } else if path.is_dir() {
            collect_dir(&path, &mut files)?;
        }
    }
    files.sort();
    files.dedup();
    Ok(files)
}

fn collect_dir(dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|err| format!("Unable to read directory: {err}"))? {
        let entry = entry.map_err(|err| format!("Unable to read directory entry: {err}"))?;
        let path = entry.path();
        if path.is_dir() {
            collect_dir(&path, files)?;
        } else if path.is_file() && image_format(&path).is_some() {
            files.push(path);
        }
    }
    Ok(())
}

fn image_format(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some("png"),
        "jpg" => Some("jpg"),
        "jpeg" => Some("jpeg"),
        "webp" => Some("webp"),
        _ => None,
    }
}

#[derive(Debug, Clone)]
struct ToolResolver {
    search_dirs: Vec<PathBuf>,
}

#[derive(Debug, Clone)]
struct ResolvedTool {
    name: String,
    path: PathBuf,
    source: String,
}

impl ToolResolver {
    fn new(app: Option<&AppHandle>) -> Self {
        let mut search_dirs = Vec::new();

        if let Ok(current_dir) = env::current_dir() {
            search_dirs.push(
                current_dir
                    .join("src-tauri")
                    .join("bin")
                    .join(platform_dir()),
            );
            search_dirs.push(current_dir.join("src-tauri").join("bin"));
        }

        if let Ok(exe) = env::current_exe() {
            if let Some(dir) = exe.parent() {
                search_dirs.push(dir.join("bin").join(platform_dir()));
                search_dirs.push(dir.join("bin"));
            }
        }

        if let Some(app) = app {
            if let Ok(resource_dir) = app.path().resource_dir() {
                search_dirs.push(resource_dir.join("bin").join(platform_dir()));
                search_dirs.push(resource_dir.join("bin"));
            }
        }

        search_dirs.dedup();
        Self { search_dirs }
    }

    fn resolve(&self, names: &[&str]) -> Option<ResolvedTool> {
        for dir in &self.search_dirs {
            for name in names {
                let candidate = dir.join(executable_name(name));
                if candidate.is_file() && command_responds(&candidate) {
                    return Some(ResolvedTool {
                        name: (*name).to_string(),
                        path: candidate,
                        source: "bundled".to_string(),
                    });
                }
            }
        }

        for name in names {
            if command_responds(Path::new(name)) {
                return Some(ResolvedTool {
                    name: (*name).to_string(),
                    path: PathBuf::from(name),
                    source: "PATH".to_string(),
                });
            }
        }

        None
    }
}

fn tool_availability(resolver: &ToolResolver, names: &[&str]) -> ToolAvailability {
    match resolver.resolve(names) {
        Some(tool) => ToolAvailability {
            available: true,
            source: Some(tool.source),
        },
        None => ToolAvailability {
            available: false,
            source: None,
        },
    }
}

fn command_responds(path: &Path) -> bool {
    Command::new(path)
        .arg("--version")
        .output()
        .map(|output| {
            output.status.success() || !output.stderr.is_empty() || !output.stdout.is_empty()
        })
        .unwrap_or(false)
}

fn executable_name(name: &str) -> String {
    if cfg!(target_os = "windows") {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

fn platform_dir() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

fn command_error(name: &str, stderr: &[u8]) -> String {
    let detail = String::from_utf8_lossy(stderr).trim().to_string();
    if detail.is_empty() {
        format!("{name} failed without an error message.")
    } else {
        format!("{name} failed: {detail}")
    }
}

fn make_batch_id() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .to_string()
}
