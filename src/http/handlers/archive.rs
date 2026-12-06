use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

use arsip_core::{
    ArsipError, InputFile, LimitMode, MAX_UPLOAD_FILES, OutputFormat, create_archive_with_options,
    extract_entry_with_name, list_archive_with_name, sanitize_upload_filename,
};
use laravel::http::{Download, StatusCode, UploadedFile};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;
use tokio::sync::Semaphore;

static ARCHIVE_SEMAPHORE: OnceLock<Arc<Semaphore>> = OnceLock::new();

// batas proses kompresi dan ekstraksi bersamaan
fn archive_semaphore() -> Arc<Semaphore> {
    ARCHIVE_SEMAPHORE.get_or_init(|| Arc::new(Semaphore::new(4))).clone()
}

// masukan untuk endpoint kompresi
#[laravel::input]
#[validate(anyone)]
pub struct CompressInput {
    #[validate(required)]
    pub files: Vec<UploadedFile>,
    pub format: Option<String>,
    pub level: Option<String>,
    pub password: Option<String>,
    pub output_name: Option<String>,
    pub limit_mode: Option<String>,
}

// masukan untuk endpoint inspeksi arsip
#[laravel::input]
#[validate(anyone)]
pub struct InspectInput {
    #[validate(required, max_kilobytes(52428800))]
    pub archive: UploadedFile,
    pub limit_mode: Option<String>,
}

// masukan untuk endpoint ekstraksi satu entri
#[laravel::input]
#[validate(anyone)]
pub struct ExtractInput {
    #[validate(required, max_kilobytes(52428800))]
    pub archive: UploadedFile,
    #[validate(required)]
    pub entry_name: String,
    pub password: Option<String>,
    pub limit_mode: Option<String>,
}

// halaman utama kompresi dan ekstraksi
pub async fn index() -> Page {
    inertia::render(
        "Archive/Index",
        props! {
            maxUploadMb => 1024u64,
            maxUploadFiles => MAX_UPLOAD_FILES,
            maxEntries => arsip_core::MAX_ARCHIVE_ENTRIES,
            maxDecompressedMb => 2048u64,
        },
    )
}

// handler untuk mengompresi berkas dan mengunduh arsip
pub async fn compress(Valid(form): Valid<CompressInput>) -> laravel::Result<Response> {
    if form.files.is_empty() {
        return Ok(error_json(
            StatusCode::UNPROCESSABLE_ENTITY,
            &ArsipError::EmptyInput.to_string(),
        ));
    }
    if form.files.len() > MAX_UPLOAD_FILES {
        return Ok(error_json(
            StatusCode::UNPROCESSABLE_ENTITY,
            &ArsipError::TooManyFiles {
                count: form.files.len(),
                max: MAX_UPLOAD_FILES,
            }
            .to_string(),
        ));
    }

    let max_bytes = LimitMode::parse(form.limit_mode.as_deref()).max_upload_bytes();
    let mut total_size: u64 = 0;
    for file in &form.files {
        total_size = total_size.saturating_add(file.size());
        if total_size > max_bytes {
            return Ok(error_json(
                StatusCode::PAYLOAD_TOO_LARGE,
                &ArsipError::TotalSizeExceeded {
                    size: total_size,
                    max: max_bytes,
                }
                .to_string(),
            ));
        }
    }

    let mut used_names = HashSet::new();
    let mut input_files = Vec::with_capacity(form.files.len());
    for (idx, file) in form.files.into_iter().enumerate() {
        let raw_name = file.client_name();
        let base = sanitize_upload_filename(raw_name).unwrap_or_else(|_| format!("berkas_{}", idx + 1));
        let unique_name = deduplicate_name(&base, &mut used_names);
        let data = file.bytes().await?;
        input_files.push(InputFile {
            name: unique_name,
            data,
        });
    }

    let format = form
        .format
        .as_deref()
        .and_then(OutputFormat::parse)
        .unwrap_or(OutputFormat::Zip);
    let level = parse_compression_level(form.level.as_deref());
    let password = form.password;
    let output_name = form.output_name;
    let _permit = archive_semaphore()
        .acquire_owned()
        .await
        .map_err(|e| laravel::Error::msg(format!("gagal antre kompresi: {e}")))?;

    let result = tokio::task::spawn_blocking(move || {
        create_archive_with_options(
            &input_files,
            format,
            level,
            password.as_deref(),
            output_name.as_deref(),
        )
    })
    .await
    .map_err(|e| laravel::Error::msg(format!("tugas kompresi terhenti: {e}")))?;

    match result {
        Ok(summary) => {
            let response = Download::new(summary.filename.clone(), summary.archive_bytes)
                .with_header("x-archive-filename", summary.filename)
                .with_header("x-original-size", summary.original_size.to_string())
                .with_header("x-archive-size", summary.archive_size.to_string())
                .with_header("x-compression-ratio", summary.ratio_percent.to_string())
                .with_header("x-file-count", summary.file_count.to_string())
                .into_response();
            Ok(response)
        }
        Err(err) => Ok(map_arsip_error(err)),
    }
}

// handler untuk melihat daftar isi arsip
pub async fn inspect(Valid(form): Valid<InspectInput>) -> laravel::Result<Response> {
    let max_bytes = LimitMode::parse(form.limit_mode.as_deref()).max_upload_bytes();
    if form.archive.size() > max_bytes {
        return Ok(error_json(
            StatusCode::PAYLOAD_TOO_LARGE,
            &ArsipError::TotalSizeExceeded {
                size: form.archive.size(),
                max: max_bytes,
            }
            .to_string(),
        ));
    }

    let client_name = form.archive.client_name().to_string();
    let archive_bytes = form.archive.bytes().await?;
    let _permit = archive_semaphore()
        .acquire_owned()
        .await
        .map_err(|e| laravel::Error::msg(format!("gagal antre inspeksi: {e}")))?;

    let result = tokio::task::spawn_blocking(move || list_archive_with_name(&archive_bytes, Some(&client_name)))
        .await
        .map_err(|e| laravel::Error::msg(format!("tugas inspeksi terhenti: {e}")))?;

    match result {
        Ok(summary) => Ok(Json(summary).into_response()),
        Err(err) => Ok(map_arsip_error(err)),
    }
}

// handler untuk mengekstrak satu entri dari arsip
pub async fn extract(Valid(form): Valid<ExtractInput>) -> laravel::Result<Response> {
    let max_bytes = LimitMode::parse(form.limit_mode.as_deref()).max_upload_bytes();
    if form.archive.size() > max_bytes {
        return Ok(error_json(
            StatusCode::PAYLOAD_TOO_LARGE,
            &ArsipError::TotalSizeExceeded {
                size: form.archive.size(),
                max: max_bytes,
            }
            .to_string(),
        ));
    }

    let client_name = form.archive.client_name().to_string();
    let archive_bytes = form.archive.bytes().await?;
    let entry_name = form.entry_name;
    let password = form.password;
    let _permit = archive_semaphore()
        .acquire_owned()
        .await
        .map_err(|e| laravel::Error::msg(format!("gagal antre ekstraksi: {e}")))?;

    let result = tokio::task::spawn_blocking(move || {
        extract_entry_with_name(&archive_bytes, Some(&client_name), &entry_name, password.as_deref())
    })
    .await
    .map_err(|e| laravel::Error::msg(format!("tugas ekstraksi terhenti: {e}")))?;

    match result {
        Ok(extracted) => {
            let download_name = sanitize_upload_filename(&extracted.name).unwrap_or_else(|_| "ekstrak.bin".to_string());
            let response = Download::new(download_name, extracted.data)
                .with_header("x-original-size", extracted.original_size.to_string())
                .with_header("x-archive-size", extracted.archive_size.to_string())
                .into_response();
            Ok(response)
        }
        Err(err) => Ok(map_arsip_error(err)),
    }
}

// ubah opsi tingkat kompresi dari form menjadi nilai 0-9
fn parse_compression_level(raw: Option<&str>) -> u8 {
    match raw.map(str::trim) {
        Some("store") => 0,
        Some("fast") => 1,
        Some("best") => 9,
        Some("normal") | None => 6,
        Some(value) => value.parse::<u8>().unwrap_or(6).min(9),
    }
}

// pastikan nama berkas unik jika ada unggahan bernama sama
fn deduplicate_name(base: &str, used: &mut HashSet<String>) -> String {
    if used.insert(base.to_string()) {
        return base.to_string();
    }

    let (stem, ext) = match base.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, Some(e)),
        _ => (base, None),
    };

    let mut counter = 2usize;
    loop {
        let candidate = match ext {
            Some(e) => format!("{stem}_{counter}.{e}"),
            None => format!("{stem}_{counter}"),
        };
        if used.insert(candidate.clone()) {
            return candidate;
        }
        counter += 1;
    }
}

// petakan error arsip-core ke respons HTTP JSON
fn map_arsip_error(err: ArsipError) -> Response {
    let status = match &err {
        ArsipError::TotalSizeExceeded { .. } => StatusCode::PAYLOAD_TOO_LARGE,
        ArsipError::EntryNotFound(_) => StatusCode::NOT_FOUND,
        ArsipError::PasswordRequired => StatusCode::UNAUTHORIZED,
        _ => StatusCode::UNPROCESSABLE_ENTITY,
    };
    error_json(status, &err.to_string())
}

// bentuk respons JSON error dengan status tertentu
fn error_json(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}
