use arsip_core::{InputFile, ZipCompressionLevel, create_archive};
use laravel::http::client::Attachment;
use laravel::testing::prelude::*;

#[laravel::test]
async fn halaman_utama_dapat_dibuka(app: Application) {
    app.get("/").await.assert_ok();
}

#[laravel::test]
async fn endpoint_compress_mengembalikan_zip_dan_header_statistik(app: Application) {
    let konten_pertama = b"Halo ArsipKu dari test HTTP!".to_vec();
    let konten_kedua = vec![42u8; 512];

    let compress_res = app
        .post("/compress")
        .attach("files[]", Attachment::from_data(konten_pertama, "halo.txt"))
        .attach("files[]", Attachment::from_data(konten_kedua, "data.bin"))
        .form([("level", "normal")])
        .await;

    compress_res
        .assert_ok()
        .assert_download("rolsrar.zip")
        .assert_header("x-file-count", "2")
        .assert_header_present("x-original-size")
        .assert_header_present("x-archive-size")
        .assert_header_present("x-compression-ratio");
}

#[laravel::test]
async fn endpoint_inspect_dan_extract_berjalan(app: Application) {
    let summary = create_archive(
        &[
            InputFile {
                name: "halo.txt".to_string(),
                data: b"Halo ArsipKu dari test HTTP!".to_vec(),
            },
            InputFile {
                name: "catatan.txt".to_string(),
                data: b"Catatan kedua".to_vec(),
            },
        ],
        ZipCompressionLevel::Normal,
        None,
    )
    .unwrap();

    let inspect_res = app
        .post("/inspect")
        .attach(
            "archive",
            Attachment::from_data(summary.archive_bytes.clone(), "arsipku.zip"),
        )
        .await;

    inspect_res
        .assert_ok()
        .assert_json_path("file_count", 2)
        .assert_json_path("entries.0.name", "halo.txt")
        .assert_json_path("entries.1.name", "catatan.txt");

    let extract_res = app
        .post("/extract")
        .attach("archive", Attachment::from_data(summary.archive_bytes, "arsipku.zip"))
        .form([("entry_name", "halo.txt")])
        .await;

    extract_res.assert_ok().assert_download("halo.txt");
    assert_eq!(extract_res.text(), "Halo ArsipKu dari test HTTP!");
}

#[laravel::test]
async fn endpoint_extract_dengan_password(app: Application) {
    let summary = create_archive(
        &[InputFile {
            name: "rahasia.txt".to_string(),
            data: b"Dokumen rahasia Sistem Berkas".to_vec(),
        }],
        ZipCompressionLevel::Normal,
        Some("kunci123"),
    )
    .unwrap();

    let tanpa_sandi = app
        .post("/extract")
        .attach(
            "archive",
            Attachment::from_data(summary.archive_bytes.clone(), "arsipku.zip"),
        )
        .form([("entry_name", "rahasia.txt")])
        .await;
    tanpa_sandi.assert_status(401);

    let sandi_benar = app
        .post("/extract")
        .attach("archive", Attachment::from_data(summary.archive_bytes, "arsipku.zip"))
        .form([("entry_name", "rahasia.txt"), ("password", "kunci123")])
        .await;
    sandi_benar.assert_ok().assert_download("rahasia.txt");
    assert_eq!(sandi_benar.text(), "Dokumen rahasia Sistem Berkas");
}

#[laravel::test]
async fn tolak_berkas_rusak_di_endpoint_inspect(app: Application) {
    let res = app
        .post("/inspect")
        .attach("archive", Attachment::from_data(b"bukan zip".to_vec(), "rusak.zip"))
        .await;

    res.assert_status(422);
}
