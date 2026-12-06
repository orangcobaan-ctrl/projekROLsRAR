use std::io::Cursor;

use oxiarc_archive::gzip::GzipReader;
use oxiarc_archive::{
    ArchiveFormat, CabReader, IsoReader, LzhReader, SevenZReader, TarReader, ZipReader, brotli, bzip2, lz4, snappy, xz,
    zstd,
};
use serde::Serialize;

use crate::create::compute_ratio;
use crate::error::ArsipError;
use crate::format::detect_archive_format;
use crate::safety::{
    MAX_DECOMPRESSED_BYTES, MAX_UPLOAD_BYTES, sanitize_upload_filename, validate_archive_limits, validate_entry_name,
    validate_zip_signature,
};

// informasi satu entri di dalam arsip
#[derive(Debug, Clone, Serialize)]
pub struct ArchiveEntry {
    pub name: String,
    pub size: u64,
    pub compressed_size: u64,
    pub is_dir: bool,
    pub is_encrypted: bool,
    pub ratio_percent: f64,
}

// ringkasan isi arsip
#[derive(Debug, Clone, Serialize)]
pub struct ArchiveSummary {
    pub format: String,
    pub entries: Vec<ArchiveEntry>,
    pub total_uncompressed_size: u64,
    pub archive_size: u64,
    pub file_count: usize,
    pub ratio_percent: f64,
}

// fungsi untuk membaca daftar isi arsip ZIP atau format lain
pub fn list_archive(archive_bytes: &[u8]) -> Result<ArchiveSummary, ArsipError> {
    list_archive_with_name(archive_bytes, None)
}

// fungsi untuk membaca daftar isi arsip dengan deteksi format otomatis
pub fn list_archive_with_name(archive_bytes: &[u8], filename: Option<&str>) -> Result<ArchiveSummary, ArsipError> {
    let archive_size = archive_bytes.len() as u64;
    if archive_size == 0 {
        return Err(ArsipError::EmptyInput);
    }
    if archive_size > MAX_UPLOAD_BYTES {
        return Err(ArsipError::TotalSizeExceeded {
            size: archive_size,
            max: MAX_UPLOAD_BYTES,
        });
    }

    let format = detect_archive_format(archive_bytes, filename);
    match format {
        ArchiveFormat::Zip => list_zip(archive_bytes, archive_size),
        ArchiveFormat::Tar => list_tar(archive_bytes, archive_size, "TAR"),
        ArchiveFormat::Lzh => list_lzh(archive_bytes, archive_size),
        ArchiveFormat::SevenZip => list_7z(archive_bytes, archive_size),
        ArchiveFormat::Cab => list_cab(archive_bytes, archive_size),
        ArchiveFormat::Iso9660 => list_iso(archive_bytes, archive_size),
        ArchiveFormat::Gzip
        | ArchiveFormat::Xz
        | ArchiveFormat::Bzip2
        | ArchiveFormat::Zstd
        | ArchiveFormat::Brotli
        | ArchiveFormat::Lz4
        | ArchiveFormat::Snappy => list_compressed_stream(archive_bytes, archive_size, format, filename),
        _ => Err(ArsipError::Archive("format berkas bukan arsip yang valid".to_string())),
    }
}

// dekompresi stream tunggal dengan batas keamanan ukuran
pub(crate) fn decompress_stream(bytes: &[u8], format: ArchiveFormat) -> Result<(Vec<u8>, Option<String>), ArsipError> {
    let limit = MAX_DECOMPRESSED_BYTES as usize;
    let (data, inner_name) = match format {
        ArchiveFormat::Gzip => {
            let mut reader = GzipReader::new(Cursor::new(bytes))
                .map_err(|e| ArsipError::Archive(e.to_string()))?
                .with_max_output(MAX_DECOMPRESSED_BYTES);
            let name = reader.header().filename.clone();
            let out = reader.decompress().map_err(|e| ArsipError::Archive(e.to_string()))?;
            (out, name)
        }
        ArchiveFormat::Xz => {
            let out = xz::decompress(&mut Cursor::new(bytes)).map_err(|e| ArsipError::Archive(e.to_string()))?;
            (out, None)
        }
        ArchiveFormat::Bzip2 => {
            let out = bzip2::decompress_with_limit(bytes, limit).map_err(|e| ArsipError::Archive(e.to_string()))?;
            (out, None)
        }
        ArchiveFormat::Zstd => {
            let out = zstd::decompress(bytes).map_err(|e| ArsipError::Archive(e.to_string()))?;
            (out, None)
        }
        ArchiveFormat::Brotli => {
            let out = brotli::decompress_with_limit(bytes, limit).map_err(|e| ArsipError::Archive(e.to_string()))?;
            (out, None)
        }
        ArchiveFormat::Lz4 => {
            let mut reader = lz4::Lz4Reader::new(Cursor::new(bytes)).map_err(|e| ArsipError::Archive(e.to_string()))?;
            let out = reader.decompress().map_err(|e| ArsipError::Archive(e.to_string()))?;
            (out, None)
        }
        ArchiveFormat::Snappy => {
            let out = snappy::decompress_with_limit(bytes, MAX_DECOMPRESSED_BYTES)
                .map_err(|e| ArsipError::Archive(e.to_string()))?;
            (out, None)
        }
        _ => {
            return Err(ArsipError::Archive("format stream tidak didukung".to_string()));
        }
    };

    if data.len() as u64 > MAX_DECOMPRESSED_BYTES {
        return Err(ArsipError::DecompressedSizeExceeded {
            size: data.len() as u64,
            max: MAX_DECOMPRESSED_BYTES,
        });
    }

    Ok((data, inner_name))
}

// tentukan nama entri tunggal untuk berkas kompresi non-TAR
pub(crate) fn single_entry_name(inner_name: Option<&str>, filename: Option<&str>) -> String {
    if let Some(name) = inner_name
        && let Ok(safe) = sanitize_upload_filename(name)
    {
        return safe;
    }

    if let Some(raw) = filename
        && let Ok(safe) = sanitize_upload_filename(raw)
    {
        for ext in [".gz", ".xz", ".bz2", ".zst", ".br", ".lz4", ".sz"] {
            if let Some(stripped) = safe.strip_suffix(ext)
                && !stripped.is_empty()
            {
                return stripped.to_string();
            }
        }
        return format!("{safe}.out");
    }

    "berkas_dekompresi.bin".to_string()
}

// baca isi arsip ZIP
fn list_zip(bytes: &[u8], archive_size: u64) -> Result<ArchiveSummary, ArsipError> {
    validate_zip_signature(bytes)?;
    let reader = ZipReader::new(Cursor::new(bytes)).map_err(|e| ArsipError::Archive(e.to_string()))?;

    let raw_entries = reader.entries();
    let entry_sizes: Vec<u64> = raw_entries.iter().map(|e| e.size).collect();
    let total_uncompressed_size = validate_archive_limits(&entry_sizes)?;

    let mut entries = Vec::with_capacity(raw_entries.len());
    let mut file_count = 0usize;

    for entry in raw_entries {
        let is_dir = entry.is_dir() || entry.name.ends_with('/');
        let safe_name = validate_entry_name(&entry.name, is_dir)?;
        let is_encrypted = ZipReader::<Cursor<&[u8]>>::get_aes_encryption_info(entry).is_some()
            || ZipReader::<Cursor<&[u8]>>::is_traditional_encrypted(entry);
        if !is_dir {
            file_count += 1;
        }
        entries.push(ArchiveEntry {
            name: safe_name,
            size: entry.size,
            compressed_size: entry.compressed_size,
            is_dir,
            is_encrypted,
            ratio_percent: compute_ratio(entry.size, entry.compressed_size),
        });
    }

    Ok(ArchiveSummary {
        format: "ZIP".to_string(),
        entries,
        total_uncompressed_size,
        archive_size,
        file_count,
        ratio_percent: compute_ratio(total_uncompressed_size, archive_size),
    })
}

// konversi daftar oxiarc Entry menjadi ArchiveSummary
fn build_summary_from_entries(
    format_label: &str,
    raw_entries: &[oxiarc_core::Entry],
    archive_size: u64,
) -> Result<ArchiveSummary, ArsipError> {
    let entry_sizes: Vec<u64> = raw_entries.iter().map(|e| e.size).collect();
    let total_uncompressed_size = validate_archive_limits(&entry_sizes)?;

    let mut entries = Vec::with_capacity(raw_entries.len());
    let mut file_count = 0usize;

    for entry in raw_entries {
        let is_dir = entry.is_dir() || entry.name.ends_with('/');
        let safe_name = validate_entry_name(&entry.name, is_dir)?;
        if !is_dir {
            file_count += 1;
        }
        entries.push(ArchiveEntry {
            name: safe_name,
            size: entry.size,
            compressed_size: entry.compressed_size,
            is_dir,
            is_encrypted: false,
            ratio_percent: compute_ratio(entry.size, entry.compressed_size),
        });
    }

    Ok(ArchiveSummary {
        format: format_label.to_string(),
        entries,
        total_uncompressed_size,
        archive_size,
        file_count,
        ratio_percent: compute_ratio(total_uncompressed_size, archive_size),
    })
}

// baca isi arsip TAR
fn list_tar(bytes: &[u8], archive_size: u64, label: &str) -> Result<ArchiveSummary, ArsipError> {
    let reader = TarReader::new(Cursor::new(bytes)).map_err(|e| ArsipError::Archive(e.to_string()))?;
    build_summary_from_entries(label, reader.entries(), archive_size)
}

// baca isi arsip LZH
fn list_lzh(bytes: &[u8], archive_size: u64) -> Result<ArchiveSummary, ArsipError> {
    let reader = LzhReader::new(Cursor::new(bytes)).map_err(|e| ArsipError::Archive(e.to_string()))?;
    let entries = reader.entries();
    build_summary_from_entries("LZH", &entries, archive_size)
}

// baca isi arsip 7z
fn list_7z(bytes: &[u8], archive_size: u64) -> Result<ArchiveSummary, ArsipError> {
    let reader = SevenZReader::new(Cursor::new(bytes)).map_err(|e| ArsipError::Archive(e.to_string()))?;
    let entries = reader.entries();
    build_summary_from_entries("7Z", &entries, archive_size)
}

// baca isi arsip CAB
fn list_cab(bytes: &[u8], archive_size: u64) -> Result<ArchiveSummary, ArsipError> {
    let reader = CabReader::new(Cursor::new(bytes)).map_err(|e| ArsipError::Archive(e.to_string()))?;
    build_summary_from_entries("CAB", reader.entries(), archive_size)
}

// baca isi arsip ISO 9660
fn list_iso(bytes: &[u8], archive_size: u64) -> Result<ArchiveSummary, ArsipError> {
    let reader = IsoReader::new(Cursor::new(bytes)).map_err(|e| ArsipError::Archive(e.to_string()))?;
    let raw_entries = reader.entries();
    let entry_sizes: Vec<u64> = raw_entries.iter().map(|e| e.size).collect();
    let total_uncompressed_size = validate_archive_limits(&entry_sizes)?;

    let mut entries = Vec::with_capacity(raw_entries.len());
    let mut file_count = 0usize;

    for entry in raw_entries {
        let safe_name = validate_entry_name(&entry.name, entry.is_dir)?;
        if !entry.is_dir {
            file_count += 1;
        }
        entries.push(ArchiveEntry {
            name: safe_name,
            size: entry.size,
            compressed_size: entry.size,
            is_dir: entry.is_dir,
            is_encrypted: false,
            ratio_percent: 100.0,
        });
    }

    Ok(ArchiveSummary {
        format: "ISO 9660".to_string(),
        entries,
        total_uncompressed_size,
        archive_size,
        file_count,
        ratio_percent: compute_ratio(total_uncompressed_size, archive_size),
    })
}

// baca isi stream terkompresi atau tar.*
fn list_compressed_stream(
    bytes: &[u8],
    archive_size: u64,
    format: ArchiveFormat,
    filename: Option<&str>,
) -> Result<ArchiveSummary, ArsipError> {
    let (decompressed, inner_name) = decompress_stream(bytes, format)?;
    let label = format.extension().to_ascii_uppercase();

    if ArchiveFormat::from_magic(&decompressed) == ArchiveFormat::Tar {
        return list_tar(&decompressed, archive_size, &format!("TAR.{label}"));
    }

    let entry_name = single_entry_name(inner_name.as_deref(), filename);
    let safe_name = validate_entry_name(&entry_name, false)?;
    let size = decompressed.len() as u64;
    let ratio_percent = compute_ratio(size, archive_size);

    Ok(ArchiveSummary {
        format: label,
        entries: vec![ArchiveEntry {
            name: safe_name,
            size,
            compressed_size: archive_size,
            is_dir: false,
            is_encrypted: false,
            ratio_percent,
        }],
        total_uncompressed_size: size,
        archive_size,
        file_count: 1,
        ratio_percent,
    })
}
