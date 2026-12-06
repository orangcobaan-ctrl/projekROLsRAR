use thiserror::Error;

// daftar error operasi arsip
#[derive(Debug, Error)]
pub enum ArsipError {
    #[error("tidak ada berkas yang diunggah")]
    EmptyInput,

    #[error("jumlah berkas ({count}) melebihi batas maksimal {max}")]
    TooManyFiles { count: usize, max: usize },

    #[error("total ukuran berkas ({size} byte) melebihi batas maksimal {max} byte")]
    TotalSizeExceeded { size: u64, max: u64 },

    #[error("jumlah entri arsip ({count}) melebihi batas maksimal {max}")]
    TooManyEntries { count: usize, max: usize },

    #[error("total ukuran hasil dekompresi ({size} byte) melebihi batas maksimal {max} byte")]
    DecompressedSizeExceeded { size: u64, max: u64 },

    #[error("nama entri tidak aman: {0}")]
    UnsafeEntryName(String),

    #[error("nama entri duplikat: {0}")]
    DuplicateEntryName(String),

    #[error("entri tidak ditemukan dalam arsip: {0}")]
    EntryNotFound(String),

    #[error("entri berupa direktori dan tidak dapat diekstrak: {0}")]
    EntryIsDirectory(String),

    #[error("arsip terenkripsi dan membutuhkan kata sandi")]
    PasswordRequired,

    #[error("operasi arsip gagal: {0}")]
    Archive(String),

    #[error("kesalahan I/O: {0}")]
    Io(#[from] std::io::Error),
}
