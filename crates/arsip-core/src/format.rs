use oxiarc_archive::ArchiveFormat;

// format arsip dan kompresi yang didukung
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Zip,
    Tar,
    TarGz,
    TarXz,
    TarBz2,
    TarZst,
    TarBr,
    TarLz4,
    TarSz,
    Lzh,
    Gz,
    Xz,
    Bz2,
    Zst,
    Br,
    Lz4,
    Sz,
}

impl OutputFormat {
    // ubah string format dari form menjadi OutputFormat
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "zip" => Some(Self::Zip),
            "tar" => Some(Self::Tar),
            "tar.gz" | "tgz" => Some(Self::TarGz),
            "tar.xz" | "txz" => Some(Self::TarXz),
            "tar.bz2" | "tbz2" => Some(Self::TarBz2),
            "tar.zst" => Some(Self::TarZst),
            "tar.br" => Some(Self::TarBr),
            "tar.lz4" => Some(Self::TarLz4),
            "tar.sz" => Some(Self::TarSz),
            "lzh" | "lha" => Some(Self::Lzh),
            "gz" | "gzip" => Some(Self::Gz),
            "xz" => Some(Self::Xz),
            "bz2" | "bzip2" => Some(Self::Bz2),
            "zst" | "zstd" => Some(Self::Zst),
            "br" | "brotli" => Some(Self::Br),
            "lz4" => Some(Self::Lz4),
            "sz" | "snappy" => Some(Self::Sz),
            _ => None,
        }
    }

    // ekstensi berkas keluaran
    pub fn extension(self) -> &'static str {
        match self {
            Self::Zip => "zip",
            Self::Tar => "tar",
            Self::TarGz => "tar.gz",
            Self::TarXz => "tar.xz",
            Self::TarBz2 => "tar.bz2",
            Self::TarZst => "tar.zst",
            Self::TarBr => "tar.br",
            Self::TarLz4 => "tar.lz4",
            Self::TarSz => "tar.sz",
            Self::Lzh => "lzh",
            Self::Gz => "gz",
            Self::Xz => "xz",
            Self::Bz2 => "bz2",
            Self::Zst => "zst",
            Self::Br => "br",
            Self::Lz4 => "lz4",
            Self::Sz => "sz",
        }
    }

    // jika format kompresi tunggal menerima lebih dari satu berkas, bungkus menjadi tar.*
    pub fn resolve_for_file_count(self, file_count: usize) -> Self {
        if file_count <= 1 {
            return self;
        }
        match self {
            Self::Gz => Self::TarGz,
            Self::Xz => Self::TarXz,
            Self::Bz2 => Self::TarBz2,
            Self::Zst => Self::TarZst,
            Self::Br => Self::TarBr,
            Self::Lz4 => Self::TarLz4,
            Self::Sz => Self::TarSz,
            other => other,
        }
    }
}

// deteksi format arsip dari magic bytes dan nama berkas opsional
pub fn detect_archive_format(bytes: &[u8], filename: Option<&str>) -> ArchiveFormat {
    let by_magic = ArchiveFormat::from_magic(bytes);
    if by_magic != ArchiveFormat::Unknown {
        return by_magic;
    }

    if let Some(name) = filename {
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".br") || lower.ends_with(".tar.br") {
            return ArchiveFormat::Brotli;
        }
        if lower.ends_with(".sz") || lower.ends_with(".tar.sz") {
            return ArchiveFormat::Snappy;
        }
        let by_ext = ArchiveFormat::from_path_extension(name);
        if by_ext != ArchiveFormat::Unknown {
            return by_ext;
        }
    }

    ArchiveFormat::Unknown
}
