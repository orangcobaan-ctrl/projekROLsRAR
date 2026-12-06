use std::collections::HashSet;

use crate::error::ArsipError;

// batas keamanan unggahan dan dekompresi
pub const MAX_UPLOAD_FILES: usize = 20;
pub const MAX_UPLOAD_BYTES: u64 = 50 * 1024 * 1024 * 1024;
pub const MAX_ARCHIVE_ENTRIES: usize = 500;
pub const MAX_DECOMPRESSED_BYTES: u64 = 100 * 1024 * 1024 * 1024;

// mode batas ukuran unggahan
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitMode {
    Demo,
    Half,
    Full,
}

impl LimitMode {
    // ubah string mode dari form menjadi LimitMode
    pub fn parse(raw: Option<&str>) -> Self {
        match raw.map(str::trim) {
            Some("half") => Self::Half,
            Some("full") => Self::Full,
            _ => Self::Demo,
        }
    }

    // batas maksimal unggahan dalam byte sesuai mode
    pub fn max_upload_bytes(self) -> u64 {
        match self {
            Self::Demo => 20 * 1024 * 1024,
            Self::Half => 2 * 1024 * 1024 * 1024,
            Self::Full => 50 * 1024 * 1024 * 1024,
        }
    }
}

// validasi nama entri di dalam arsip
pub fn validate_entry_name(raw: &str, allow_trailing_slash: bool) -> Result<String, ArsipError> {
    if raw.is_empty() || raw.trim().is_empty() || raw.contains('\0') {
        return Err(ArsipError::UnsafeEntryName(raw.to_string()));
    }

    if raw.starts_with('/') || raw.starts_with('\\') || raw.contains('\\') {
        return Err(ArsipError::UnsafeEntryName(raw.to_string()));
    }

    if raw.as_bytes().get(1) == Some(&b':') {
        return Err(ArsipError::UnsafeEntryName(raw.to_string()));
    }

    let trimmed = if allow_trailing_slash {
        raw.trim_end_matches('/')
    } else {
        if raw.ends_with('/') {
            return Err(ArsipError::UnsafeEntryName(raw.to_string()));
        }
        raw
    };

    if trimmed.is_empty() {
        return Err(ArsipError::UnsafeEntryName(raw.to_string()));
    }

    for segment in trimmed.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(ArsipError::UnsafeEntryName(raw.to_string()));
        }
    }

    Ok(raw.to_string())
}

// membersihkan nama berkas unggahan dari pengguna
pub fn sanitize_upload_filename(raw: &str) -> Result<String, ArsipError> {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("").trim();

    if base.is_empty() || base == "." || base == ".." || base.contains('\0') {
        return Err(ArsipError::UnsafeEntryName(raw.to_string()));
    }

    Ok(base.to_string())
}

// validasi batas jumlah dan ukuran berkas unggahan
pub fn validate_upload_limits(sizes: &[u64]) -> Result<u64, ArsipError> {
    if sizes.is_empty() {
        return Err(ArsipError::EmptyInput);
    }

    if sizes.len() > MAX_UPLOAD_FILES {
        return Err(ArsipError::TooManyFiles {
            count: sizes.len(),
            max: MAX_UPLOAD_FILES,
        });
    }

    let mut total: u64 = 0;
    for &size in sizes {
        total = total.checked_add(size).ok_or(ArsipError::TotalSizeExceeded {
            size: u64::MAX,
            max: MAX_UPLOAD_BYTES,
        })?;
        if total > MAX_UPLOAD_BYTES {
            return Err(ArsipError::TotalSizeExceeded {
                size: total,
                max: MAX_UPLOAD_BYTES,
            });
        }
    }

    Ok(total)
}

// validasi batas jumlah entri dan ukuran dekompresi arsip
pub fn validate_archive_limits(entry_sizes: &[u64]) -> Result<u64, ArsipError> {
    if entry_sizes.len() > MAX_ARCHIVE_ENTRIES {
        return Err(ArsipError::TooManyEntries {
            count: entry_sizes.len(),
            max: MAX_ARCHIVE_ENTRIES,
        });
    }

    let mut total: u64 = 0;
    for &size in entry_sizes {
        total = total.checked_add(size).ok_or(ArsipError::DecompressedSizeExceeded {
            size: u64::MAX,
            max: MAX_DECOMPRESSED_BYTES,
        })?;
        if total > MAX_DECOMPRESSED_BYTES {
            return Err(ArsipError::DecompressedSizeExceeded {
                size: total,
                max: MAX_DECOMPRESSED_BYTES,
            });
        }
    }

    Ok(total)
}

// validasi tanda tangan dasar berkas ZIP
pub fn validate_zip_signature(bytes: &[u8]) -> Result<(), ArsipError> {
    if bytes.len() < 22 {
        return Err(ArsipError::Archive(
            "berkas terlalu kecil untuk menjadi arsip ZIP yang valid".to_string(),
        ));
    }

    let has_pk_header = bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06");
    let has_eocd = bytes.windows(4).any(|w| w == b"PK\x05\x06");
    if !has_pk_header || !has_eocd {
        return Err(ArsipError::Archive(
            "format berkas bukan arsip ZIP yang valid".to_string(),
        ));
    }

    Ok(())
}

// pastikan tidak ada nama entri ganda
pub fn ensure_unique_names<'a, I>(names: I) -> Result<(), ArsipError>
where
    I: IntoIterator<Item = &'a str>,
{
    let mut seen = HashSet::new();
    for name in names {
        if !seen.insert(name) {
            return Err(ArsipError::DuplicateEntryName(name.to_string()));
        }
    }
    Ok(())
}
