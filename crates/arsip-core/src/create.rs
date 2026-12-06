use std::io::Cursor;

use oxiarc_archive::gzip::compress_with_filename as gzip_compress_with_filename;
use oxiarc_archive::lzh::{LzhCompressionLevel, LzhWriter};
use oxiarc_archive::tar::TarWriter;
use oxiarc_archive::zip::{ZipCompressionLevel, ZipWriter};
use oxiarc_archive::{Lz4Writer, brotli, bzip2, gzip, snappy, xz, zstd};
use serde::Serialize;

use crate::error::ArsipError;
use crate::format::OutputFormat;
use crate::safety::{ensure_unique_names, validate_entry_name, validate_upload_limits};

// berkas masukan untuk dikompresi
#[derive(Debug, Clone)]
pub struct InputFile {
    pub name: String,
    pub data: Vec<u8>,
}

// ringkasan hasil pembuatan arsip
#[derive(Debug, Clone, Serialize)]
pub struct CreateSummary {
    pub archive_bytes: Vec<u8>,
    pub original_size: u64,
    pub archive_size: u64,
    pub file_count: usize,
    pub ratio_percent: f64,
    pub filename: String,
}

// fungsi untuk membuat arsip ZIP dari daftar berkas
pub fn create_archive(
    files: &[InputFile],
    level: ZipCompressionLevel,
    password: Option<&str>,
) -> Result<CreateSummary, ArsipError> {
    let numeric_level = match level {
        ZipCompressionLevel::Store => 0,
        ZipCompressionLevel::Fast => 1,
        ZipCompressionLevel::Normal => 6,
        ZipCompressionLevel::Best => 9,
        _ => 6,
    };
    create_archive_with_format(files, OutputFormat::Zip, numeric_level, password)
}

// fungsi untuk membuat arsip berbagai format dengan tingkat kompresi 0-9
pub fn create_archive_with_format(
    files: &[InputFile],
    format: OutputFormat,
    level: u8,
    password: Option<&str>,
) -> Result<CreateSummary, ArsipError> {
    create_archive_with_options(files, format, level, password, None)
}

// fungsi untuk membuat arsip berbagai format dengan nama keluaran opsional
pub fn create_archive_with_options(
    files: &[InputFile],
    format: OutputFormat,
    level: u8,
    password: Option<&str>,
    output_name: Option<&str>,
) -> Result<CreateSummary, ArsipError> {
    let sizes: Vec<u64> = files.iter().map(|f| f.data.len() as u64).collect();
    let original_size = validate_upload_limits(&sizes)?;

    let mut validated_names = Vec::with_capacity(files.len());
    for file in files {
        let name = validate_entry_name(&file.name, false)?;
        validated_names.push(name);
    }
    ensure_unique_names(validated_names.iter().map(String::as_str))?;

    let resolved = format.resolve_for_file_count(files.len());
    let clamped_level = level.min(9);

    let archive_bytes = match resolved {
        OutputFormat::Zip => build_zip(files, &validated_names, clamped_level, password)?,
        OutputFormat::Tar => build_tar(files, &validated_names)?,
        OutputFormat::TarGz => {
            let tar = build_tar(files, &validated_names)?;
            compress_single(&tar, OutputFormat::Gz, None, clamped_level)?
        }
        OutputFormat::TarXz => {
            let tar = build_tar(files, &validated_names)?;
            compress_single(&tar, OutputFormat::Xz, None, clamped_level)?
        }
        OutputFormat::TarBz2 => {
            let tar = build_tar(files, &validated_names)?;
            compress_single(&tar, OutputFormat::Bz2, None, clamped_level)?
        }
        OutputFormat::TarZst => {
            let tar = build_tar(files, &validated_names)?;
            compress_single(&tar, OutputFormat::Zst, None, clamped_level)?
        }
        OutputFormat::TarBr => {
            let tar = build_tar(files, &validated_names)?;
            compress_single(&tar, OutputFormat::Br, None, clamped_level)?
        }
        OutputFormat::TarLz4 => {
            let tar = build_tar(files, &validated_names)?;
            compress_single(&tar, OutputFormat::Lz4, None, clamped_level)?
        }
        OutputFormat::TarSz => {
            let tar = build_tar(files, &validated_names)?;
            compress_single(&tar, OutputFormat::Sz, None, clamped_level)?
        }
        OutputFormat::Lzh => build_lzh(files, &validated_names, clamped_level)?,
        single => compress_single(&files[0].data, single, Some(validated_names[0].as_str()), clamped_level)?,
    };

    let filename = build_output_filename(resolved, &validated_names[0], files.len(), output_name);
    let archive_size = archive_bytes.len() as u64;
    let ratio_percent = compute_ratio(original_size, archive_size);

    Ok(CreateSummary {
        archive_bytes,
        original_size,
        archive_size,
        file_count: files.len(),
        ratio_percent,
        filename,
    })
}

// bangun arsip ZIP
fn build_zip(files: &[InputFile], names: &[String], level: u8, password: Option<&str>) -> Result<Vec<u8>, ArsipError> {
    let zip_level = match level {
        0 => ZipCompressionLevel::Store,
        1..=3 => ZipCompressionLevel::Fast,
        4..=6 => ZipCompressionLevel::Normal,
        _ => ZipCompressionLevel::Best,
    };

    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    writer.set_compression(zip_level);

    let active_password = password.filter(|pw| !pw.is_empty());
    for (file, name) in files.iter().zip(names.iter()) {
        if let Some(pw) = active_password {
            writer
                .add_encrypted_file(name, &file.data, pw.as_bytes())
                .map_err(|e| ArsipError::Archive(e.to_string()))?;
        } else {
            writer
                .add_file(name, &file.data)
                .map_err(|e| ArsipError::Archive(e.to_string()))?;
        }
    }

    let cursor = writer.into_inner().map_err(|e| ArsipError::Archive(e.to_string()))?;
    Ok(cursor.into_inner())
}

// bangun arsip TAR
fn build_tar(files: &[InputFile], names: &[String]) -> Result<Vec<u8>, ArsipError> {
    let mut writer = TarWriter::new(Cursor::new(Vec::new()));
    for (file, name) in files.iter().zip(names.iter()) {
        writer
            .add_file(name, &file.data)
            .map_err(|e| ArsipError::Archive(e.to_string()))?;
    }
    let cursor = writer.into_inner().map_err(|e| ArsipError::Archive(e.to_string()))?;
    Ok(cursor.into_inner())
}

// bangun arsip LZH
fn build_lzh(files: &[InputFile], names: &[String], level: u8) -> Result<Vec<u8>, ArsipError> {
    let lzh_level = match level {
        0 => LzhCompressionLevel::Store,
        _ => LzhCompressionLevel::Lh5,
    };
    let mut writer = LzhWriter::new(Cursor::new(Vec::new()));
    writer.set_compression(lzh_level);
    for (file, name) in files.iter().zip(names.iter()) {
        writer
            .add_file(name, &file.data)
            .map_err(|e| ArsipError::Archive(e.to_string()))?;
    }
    let cursor = writer.into_inner().map_err(|e| ArsipError::Archive(e.to_string()))?;
    Ok(cursor.into_inner())
}

// kompres satu stream biner dengan format tertentu
fn compress_single(
    data: &[u8],
    format: OutputFormat,
    filename: Option<&str>,
    level: u8,
) -> Result<Vec<u8>, ArsipError> {
    let nz_level = level.max(1);
    match format {
        OutputFormat::Gz => match filename {
            Some(name) => gzip_compress_with_filename(data, name, nz_level),
            None => gzip::compress(data, nz_level),
        }
        .map_err(|e| ArsipError::Archive(e.to_string())),
        OutputFormat::Xz => xz::compress(data, level).map_err(|e| ArsipError::Archive(e.to_string())),
        OutputFormat::Bz2 => bzip2::compress_with_level(data, nz_level).map_err(|e| ArsipError::Archive(e.to_string())),
        OutputFormat::Zst => zstd::compress(data).map_err(|e| ArsipError::Archive(e.to_string())),
        OutputFormat::Br => {
            let quality = u32::from(level) * 11 / 9;
            brotli::compress_with_quality(data, quality).map_err(|e| ArsipError::Archive(e.to_string()))
        }
        OutputFormat::Lz4 => {
            let mut writer = Lz4Writer::new(Vec::new());
            writer
                .write_compressed(data)
                .map_err(|e| ArsipError::Archive(e.to_string()))?;
            Ok(writer.into_inner())
        }
        OutputFormat::Sz => snappy::compress(data).map_err(|e| ArsipError::Archive(e.to_string())),
        _ => Err(ArsipError::Archive(
            "format tidak mendukung kompresi tunggal".to_string(),
        )),
    }
}

// tentukan nama berkas arsip keluaran
fn build_output_filename(
    format: OutputFormat,
    first_name: &str,
    file_count: usize,
    output_name: Option<&str>,
) -> String {
    let ext = format.extension();
    if let Some(custom) = output_name.map(str::trim).filter(|s| !s.is_empty())
        && let Ok(safe) = crate::safety::sanitize_upload_filename(custom)
    {
        let suffix = format!(".{ext}");
        let stem = safe
            .strip_suffix(&suffix)
            .unwrap_or(safe.as_str())
            .trim_end_matches('.');
        if !stem.is_empty() {
            return format!("{stem}.{ext}");
        }
    }

    if file_count == 1
        && matches!(
            format,
            OutputFormat::Gz
                | OutputFormat::Xz
                | OutputFormat::Bz2
                | OutputFormat::Zst
                | OutputFormat::Br
                | OutputFormat::Lz4
                | OutputFormat::Sz
        )
    {
        return format!("{first_name}.{ext}");
    }
    format!("rolsrar.{ext}")
}

// hitung rasio ukuran arsip terhadap ukuran awal dalam persen
pub fn compute_ratio(original_size: u64, archive_size: u64) -> f64 {
    if original_size == 0 {
        return 100.0;
    }
    ((archive_size as f64 / original_size as f64) * 1000.0).round() / 10.0
}
