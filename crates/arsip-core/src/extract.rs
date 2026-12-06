use std::io::Cursor;

use oxiarc_archive::{ArchiveFormat, CabReader, IsoReader, LzhReader, SevenZReader, TarReader, ZipReader};

use crate::error::ArsipError;
use crate::format::detect_archive_format;
use crate::list::{decompress_stream, single_entry_name};
use crate::safety::{
    MAX_DECOMPRESSED_BYTES, MAX_UPLOAD_BYTES, validate_archive_limits, validate_entry_name, validate_zip_signature,
};

// hasil ekstraksi satu entri berkas
#[derive(Debug, Clone)]
pub struct ExtractedFile {
    pub name: String,
    pub data: Vec<u8>,
    pub original_size: u64,
    pub archive_size: u64,
}

// fungsi untuk mengekstrak satu entri berkas dari arsip ZIP
pub fn extract_entry(
    archive_bytes: &[u8],
    entry_name: &str,
    password: Option<&str>,
) -> Result<ExtractedFile, ArsipError> {
    extract_entry_with_name(archive_bytes, None, entry_name, password)
}

// fungsi untuk mengekstrak satu entri dari berbagai format arsip
pub fn extract_entry_with_name(
    archive_bytes: &[u8],
    filename: Option<&str>,
    entry_name: &str,
    password: Option<&str>,
) -> Result<ExtractedFile, ArsipError> {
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

    let safe_target = validate_entry_name(entry_name, false)?;
    let format = detect_archive_format(archive_bytes, filename);

    let data = match format {
        ArchiveFormat::Zip => extract_from_zip(archive_bytes, &safe_target, password)?,
        ArchiveFormat::Tar => extract_from_tar(archive_bytes, &safe_target)?,
        ArchiveFormat::Lzh => extract_from_lzh(archive_bytes, &safe_target)?,
        ArchiveFormat::SevenZip => extract_from_7z(archive_bytes, &safe_target)?,
        ArchiveFormat::Cab => extract_from_cab(archive_bytes, &safe_target)?,
        ArchiveFormat::Iso9660 => extract_from_iso(archive_bytes, &safe_target)?,
        ArchiveFormat::Gzip
        | ArchiveFormat::Xz
        | ArchiveFormat::Bzip2
        | ArchiveFormat::Zstd
        | ArchiveFormat::Brotli
        | ArchiveFormat::Lz4
        | ArchiveFormat::Snappy => {
            let (decompressed, inner_name) = decompress_stream(archive_bytes, format)?;
            if ArchiveFormat::from_magic(&decompressed) == ArchiveFormat::Tar {
                extract_from_tar(&decompressed, &safe_target)?
            } else {
                let expected = single_entry_name(inner_name.as_deref(), filename);
                if safe_target != expected {
                    return Err(ArsipError::EntryNotFound(safe_target));
                }
                decompressed
            }
        }
        _ => {
            return Err(ArsipError::Archive("format berkas bukan arsip yang valid".to_string()));
        }
    };

    if data.len() as u64 > MAX_DECOMPRESSED_BYTES {
        return Err(ArsipError::DecompressedSizeExceeded {
            size: data.len() as u64,
            max: MAX_DECOMPRESSED_BYTES,
        });
    }

    Ok(ExtractedFile {
        name: safe_target,
        original_size: data.len() as u64,
        data,
        archive_size,
    })
}

// ekstrak entri dari ZIP
fn extract_from_zip(bytes: &[u8], safe_target: &str, password: Option<&str>) -> Result<Vec<u8>, ArsipError> {
    validate_zip_signature(bytes)?;
    let mut reader = ZipReader::new(Cursor::new(bytes)).map_err(|e| ArsipError::Archive(e.to_string()))?;

    let target = find_target_entry(reader.entries(), safe_target)?;
    let is_encrypted = ZipReader::<Cursor<&[u8]>>::get_aes_encryption_info(&target).is_some()
        || ZipReader::<Cursor<&[u8]>>::is_traditional_encrypted(&target);

    if is_encrypted {
        let pw = password.filter(|p| !p.is_empty()).ok_or(ArsipError::PasswordRequired)?;
        reader
            .extract_encrypted(&target, pw.as_bytes())
            .map_err(|e| ArsipError::Archive(e.to_string()))
    } else {
        reader.extract(&target).map_err(|e| ArsipError::Archive(e.to_string()))
    }
}

// ekstrak entri dari TAR
fn extract_from_tar(bytes: &[u8], safe_target: &str) -> Result<Vec<u8>, ArsipError> {
    let mut reader = TarReader::new(Cursor::new(bytes)).map_err(|e| ArsipError::Archive(e.to_string()))?;
    let target = find_target_entry(reader.entries(), safe_target)?;
    reader
        .extract_to_vec(&target)
        .map_err(|e| ArsipError::Archive(e.to_string()))
}

// ekstrak entri dari LZH
fn extract_from_lzh(bytes: &[u8], safe_target: &str) -> Result<Vec<u8>, ArsipError> {
    let mut reader = LzhReader::new(Cursor::new(bytes)).map_err(|e| ArsipError::Archive(e.to_string()))?;
    let entries = reader.entries();
    let target = find_target_entry(&entries, safe_target)?;
    reader
        .extract_to_vec(&target)
        .map_err(|e| ArsipError::Archive(e.to_string()))
}

// ekstrak entri dari 7z
fn extract_from_7z(bytes: &[u8], safe_target: &str) -> Result<Vec<u8>, ArsipError> {
    let mut reader = SevenZReader::new(Cursor::new(bytes)).map_err(|e| ArsipError::Archive(e.to_string()))?;
    let entries = reader.entries();
    validate_entries_and_limits(&entries)?;

    let mut found_idx = None;
    for (idx, entry) in entries.iter().enumerate() {
        if entry.name == safe_target {
            if entry.is_dir() || entry.name.ends_with('/') {
                return Err(ArsipError::EntryIsDirectory(safe_target.to_string()));
            }
            if entry.size > MAX_DECOMPRESSED_BYTES {
                return Err(ArsipError::DecompressedSizeExceeded {
                    size: entry.size,
                    max: MAX_DECOMPRESSED_BYTES,
                });
            }
            found_idx = Some(idx);
            break;
        }
    }

    let idx = found_idx.ok_or_else(|| ArsipError::EntryNotFound(safe_target.to_string()))?;
    reader.extract(idx).map_err(|e| ArsipError::Archive(e.to_string()))
}

// ekstrak entri dari CAB
fn extract_from_cab(bytes: &[u8], safe_target: &str) -> Result<Vec<u8>, ArsipError> {
    let mut reader = CabReader::new(Cursor::new(bytes)).map_err(|e| ArsipError::Archive(e.to_string()))?;
    let target = find_target_entry(reader.entries(), safe_target)?;
    reader.extract(&target).map_err(|e| ArsipError::Archive(e.to_string()))
}

// ekstrak entri dari ISO 9660
fn extract_from_iso(bytes: &[u8], safe_target: &str) -> Result<Vec<u8>, ArsipError> {
    let mut reader = IsoReader::new(Cursor::new(bytes)).map_err(|e| ArsipError::Archive(e.to_string()))?;
    let raw_entries = reader.entries();
    let entry_sizes: Vec<u64> = raw_entries.iter().map(|e| e.size).collect();
    validate_archive_limits(&entry_sizes)?;

    let mut found = None;
    for entry in raw_entries {
        validate_entry_name(&entry.name, entry.is_dir)?;
        if entry.name == safe_target {
            if entry.is_dir {
                return Err(ArsipError::EntryIsDirectory(safe_target.to_string()));
            }
            if entry.size > MAX_DECOMPRESSED_BYTES {
                return Err(ArsipError::DecompressedSizeExceeded {
                    size: entry.size,
                    max: MAX_DECOMPRESSED_BYTES,
                });
            }
            found = Some(entry.clone());
            break;
        }
    }

    let target = found.ok_or_else(|| ArsipError::EntryNotFound(safe_target.to_string()))?;
    let mut out = Vec::new();
    reader
        .extract(&target, &mut out)
        .map_err(|e| ArsipError::Archive(e.to_string()))?;
    Ok(out)
}

// validasi daftar entri dan cari entri target
fn find_target_entry(entries: &[oxiarc_core::Entry], safe_target: &str) -> Result<oxiarc_core::Entry, ArsipError> {
    validate_entries_and_limits(entries)?;

    for entry in entries {
        let is_dir = entry.is_dir() || entry.name.ends_with('/');
        if entry.name == safe_target {
            if is_dir {
                return Err(ArsipError::EntryIsDirectory(safe_target.to_string()));
            }
            if entry.size > MAX_DECOMPRESSED_BYTES {
                return Err(ArsipError::DecompressedSizeExceeded {
                    size: entry.size,
                    max: MAX_DECOMPRESSED_BYTES,
                });
            }
            return Ok(entry.clone());
        }
    }

    Err(ArsipError::EntryNotFound(safe_target.to_string()))
}

// validasi batas dan keamanan nama seluruh entri
fn validate_entries_and_limits(entries: &[oxiarc_core::Entry]) -> Result<(), ArsipError> {
    let entry_sizes: Vec<u64> = entries.iter().map(|e| e.size).collect();
    validate_archive_limits(&entry_sizes)?;
    for entry in entries {
        let is_dir = entry.is_dir() || entry.name.ends_with('/');
        validate_entry_name(&entry.name, is_dir)?;
    }
    Ok(())
}
