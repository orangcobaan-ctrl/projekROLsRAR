use std::io::Cursor;

use arsip_core::{
    ArsipError, InputFile, MAX_ARCHIVE_ENTRIES, MAX_UPLOAD_FILES, OutputFormat, ZipCompressionLevel, create_archive,
    create_archive_with_format, extract_entry, extract_entry_with_name, list_archive, list_archive_with_name,
    sanitize_upload_filename, validate_entry_name,
};
use oxiarc_archive::zip::ZipWriter;

#[test]
fn roundtrip_kompres_lihat_dan_ekstrak_identik() {
    let files = vec![
        InputFile {
            name: "catatan.txt".to_string(),
            data: b"Halo ArsipKu! Ini teks yang berulang-ulang untuk menguji kompresi.".repeat(20),
        },
        InputFile {
            name: "data.bin".to_string(),
            data: (0..=255u8).cycle().take(2048).collect(),
        },
    ];

    let summary = create_archive(&files, ZipCompressionLevel::Normal, None).unwrap();
    assert_eq!(summary.file_count, 2);
    assert!(summary.archive_size > 0);

    let listed = list_archive(&summary.archive_bytes).unwrap();
    assert_eq!(listed.file_count, 2);
    assert_eq!(listed.entries.len(), 2);
    assert_eq!(listed.entries[0].name, "catatan.txt");
    assert_eq!(listed.entries[1].name, "data.bin");

    for original in &files {
        let extracted = extract_entry(&summary.archive_bytes, &original.name, None).unwrap();
        assert_eq!(extracted.data, original.data);
        assert_eq!(extracted.original_size, original.data.len() as u64);
    }
}

#[test]
fn roundtrip_dengan_password() {
    let files = vec![InputFile {
        name: "rahasia.txt".to_string(),
        data: b"Konten rahasia Sistem Berkas".to_vec(),
    }];

    let summary = create_archive(&files, ZipCompressionLevel::Normal, Some("sandi123")).unwrap();
    let listed = list_archive(&summary.archive_bytes).unwrap();
    assert!(listed.entries[0].is_encrypted);

    let err_no_pw = extract_entry(&summary.archive_bytes, "rahasia.txt", None).unwrap_err();
    assert!(matches!(err_no_pw, ArsipError::PasswordRequired));

    let err_wrong_pw = extract_entry(&summary.archive_bytes, "rahasia.txt", Some("salah")).unwrap_err();
    assert!(matches!(err_wrong_pw, ArsipError::Archive(_)));

    let extracted = extract_entry(&summary.archive_bytes, "rahasia.txt", Some("sandi123")).unwrap();
    assert_eq!(extracted.data, files[0].data);
}

#[test]
fn tolak_zip_slip_dan_path_tidak_aman() {
    let unsafe_names = [
        "",
        "   ",
        "../rahasia.txt",
        "folder/../../rahasia.txt",
        "/etc/passwd",
        "\\windows\\system32",
        "folder\\file.txt",
        "C:evil.txt",
        "file\0.txt",
        "./file.txt",
    ];

    for name in unsafe_names {
        let res = validate_entry_name(name, false);
        assert!(
            matches!(res, Err(ArsipError::UnsafeEntryName(_))),
            "seharusnya menolak: {name:?}"
        );
    }

    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    writer.add_file("../evil.txt", b"bahaya").unwrap();
    let malicious_zip = writer.into_inner().unwrap().into_inner();

    let list_res = list_archive(&malicious_zip);
    assert!(matches!(list_res, Err(ArsipError::UnsafeEntryName(_))));

    let extract_res = extract_entry(&malicious_zip, "../evil.txt", None);
    assert!(matches!(extract_res, Err(ArsipError::UnsafeEntryName(_))));
}

#[test]
fn tolak_zip_bomb_terlalu_banyak_entri() {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..=MAX_ARCHIVE_ENTRIES {
        writer.add_file(&format!("f_{i}.txt"), b"x").unwrap();
    }
    let big_zip = writer.into_inner().unwrap().into_inner();

    let res = list_archive(&big_zip);
    assert!(matches!(res, Err(ArsipError::TooManyEntries { .. })));
}

#[test]
fn tolak_zip_bomb_ukuran_dekompresi_melebihi_batas() {
    let over_limit = [1024 * 1024 * 1024, 1024 * 1024 * 1024 + 1];
    let res = arsip_core::safety::validate_archive_limits(&over_limit);
    assert!(matches!(res, Err(ArsipError::DecompressedSizeExceeded { .. })));
}

#[test]
fn tolak_batas_unggah_dan_file_rusak() {
    let empty: Vec<InputFile> = Vec::new();
    assert!(matches!(
        create_archive(&empty, ZipCompressionLevel::Normal, None),
        Err(ArsipError::EmptyInput)
    ));

    let too_many: Vec<InputFile> = (0..=MAX_UPLOAD_FILES)
        .map(|i| InputFile {
            name: format!("file_{i}.txt"),
            data: b"ok".to_vec(),
        })
        .collect();
    assert!(matches!(
        create_archive(&too_many, ZipCompressionLevel::Normal, None),
        Err(ArsipError::TooManyFiles { .. })
    ));

    let corrupt = b"bukan file zip yang valid";
    assert!(matches!(list_archive(corrupt), Err(ArsipError::Archive(_))));
    assert!(matches!(
        extract_entry(corrupt, "a.txt", None),
        Err(ArsipError::Archive(_))
    ));

    let valid = create_archive(
        &[InputFile {
            name: "a.txt".to_string(),
            data: b"halo dunia".to_vec(),
        }],
        ZipCompressionLevel::Normal,
        None,
    )
    .unwrap();
    let truncated = &valid.archive_bytes[..valid.archive_bytes.len() / 2];
    assert!(list_archive(truncated).is_err());
}

#[test]
fn sanitasi_nama_berkas_pengguna() {
    assert_eq!(sanitize_upload_filename("dokumen.pdf").unwrap(), "dokumen.pdf");
    assert_eq!(
        sanitize_upload_filename("/home/user/dokumen.pdf").unwrap(),
        "dokumen.pdf"
    );
    assert_eq!(
        sanitize_upload_filename("C:\\Users\\Budi\\laporan.docx").unwrap(),
        "laporan.docx"
    );
    assert!(sanitize_upload_filename("..").is_err());
    assert!(sanitize_upload_filename("").is_err());
}

#[test]
fn roundtrip_semua_format_arsip_dan_level() {
    let files = vec![
        InputFile {
            name: "alpha.txt".to_string(),
            data: b"Data teks berulang untuk menguji semua format OxiArc.".repeat(30),
        },
        InputFile {
            name: "beta.bin".to_string(),
            data: (0..=255u8).cycle().take(1024).collect(),
        },
    ];

    let multi_formats = [
        OutputFormat::Zip,
        OutputFormat::Tar,
        OutputFormat::TarGz,
        OutputFormat::TarXz,
        OutputFormat::TarBz2,
        OutputFormat::TarZst,
        OutputFormat::TarBr,
        OutputFormat::TarLz4,
        OutputFormat::TarSz,
        OutputFormat::Lzh,
    ];

    for fmt in multi_formats {
        let created = create_archive_with_format(&files, fmt, 6, None).unwrap();
        let listed = list_archive_with_name(&created.archive_bytes, Some(&created.filename)).unwrap();
        assert_eq!(listed.file_count, 2, "gagal file_count di {fmt:?}");

        let extracted =
            extract_entry_with_name(&created.archive_bytes, Some(&created.filename), "alpha.txt", None).unwrap();
        assert_eq!(extracted.data, files[0].data, "gagal ekstrak di {fmt:?}");
    }

    let single = vec![files[0].clone()];
    let single_formats = [
        OutputFormat::Gz,
        OutputFormat::Xz,
        OutputFormat::Bz2,
        OutputFormat::Zst,
        OutputFormat::Br,
        OutputFormat::Lz4,
        OutputFormat::Sz,
    ];

    for fmt in single_formats {
        let created = create_archive_with_format(&single, fmt, 9, None).unwrap();
        let listed = list_archive_with_name(&created.archive_bytes, Some(&created.filename)).unwrap();
        assert_eq!(listed.file_count, 1, "gagal single file_count di {fmt:?}");
        let entry_name = listed.entries[0].name.clone();
        let extracted =
            extract_entry_with_name(&created.archive_bytes, Some(&created.filename), &entry_name, None).unwrap();
        assert_eq!(extracted.data, single[0].data, "gagal single ekstrak di {fmt:?}");
    }
}

#[test]
fn level_kompresi_mempengaruhi_ukuran_zip() {
    let files = vec![InputFile {
        name: "teks.txt".to_string(),
        data: b"AAAAABBBBBCCCCCDDDDDEEEEEFFFFF".repeat(200),
    }];

    let store = create_archive_with_format(&files, OutputFormat::Zip, 0, None).unwrap();
    let best = create_archive_with_format(&files, OutputFormat::Zip, 9, None).unwrap();
    assert!(best.archive_size < store.archive_size);
}
