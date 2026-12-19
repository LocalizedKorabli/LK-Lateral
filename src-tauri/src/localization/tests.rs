use super::*;
use std::fs;

#[test]
fn legacy_and_invalid_metadata() {
    let parse = |hash| {
        serde_json::from_value::<L10nPackage>(
            serde_json::json!({"path":"test", "version":"1", "sha256":hash}),
        )
    };
    assert!(parse(serde_json::Value::Null).unwrap().sha256.is_none());
    for bad in ["", "abcd", &"g".repeat(64)] {
        assert!(parse(bad.into()).is_err());
    }
    assert_eq!(
        parse("A".repeat(64).into()).unwrap().sha256.unwrap(),
        "a".repeat(64)
    );
    let lgc: LgcMetadata =
        serde_json::from_str(r#"{"version":"1","path":"a","supported_lgc_version":"1"}"#).unwrap();
    assert!(lgc.sha256.is_none());
    assert!(check_compatibility("26.2", "26.02.0").is_ok());
    assert!(check_compatibility("3.2", "3.10").is_err());
    assert!(check_compatibility("3.10", "3.2").is_err());
}

#[test]
fn upgrade_and_restore() {
    let root = get_app_data_dir();
    let target = root.join("one");
    let src = root.join("src");
    fs::create_dir_all(&target).unwrap();
    fs::create_dir_all(&src).unwrap();
    fs::write(target.join("file"), "original").unwrap();
    fs::write(src.join("file"), "localized").unwrap();
    let install = || {
        finalize_install(
            &ProgressEmitter::new(None, "most"),
            &target,
            &src,
            "zh_CN",
            "26.12.19",
            "2",
            "3",
            "3",
            "a".repeat(64),
            Some("b".repeat(64)),
        )
        .unwrap()
    };
    install();
    let path = inst_info_path(&target);
    let mut old: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    old.as_object_mut().unwrap().remove("loc_sha256");
    old.as_object_mut().unwrap().remove("loc_mods_sha256");
    fs::write(&path, old.to_string()).unwrap();
    assert!(check_installed(&target).unwrap().loc_sha256.is_none());
    install();
    let status = check_most_status(target.to_str().unwrap(), "3");
    assert_eq!(status.loc_app_sha256, Some("a".repeat(64)));
    assert_eq!(status.loc_mods_sha256, Some("b".repeat(64)));
    assert!(!check_most_status(root.join("two").to_str().unwrap(), "3").loc_installed);
    assert!(prevent_downgrade(&target, Some("zh_CN"), "26.12.20", "1").is_err());
    assert!(prevent_downgrade(&target, Some("en_US"), "26.12.20", "1").is_ok());
    full_uninstall(&target).unwrap();
    assert_eq!(fs::read_to_string(target.join("file")).unwrap(), "original");
    install();
    fs::write(target.join("file"), "tampered").unwrap();
    assert!(check_installed(&target).is_none());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn cached_downloads_and_bad_second_package() {
    use std::io::{Read, Write};
    let root = get_app_data_dir();
    fs::create_dir_all(&root).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/file.7z?v=abc", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        for (status, conditional) in [
            ("200 OK", false),
            ("304 Not Modified", true),
            ("200 OK", false),
        ] {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = [0; 4096];
            let n = socket.read(&mut request).unwrap();
            let request = String::from_utf8_lossy(&request[..n]).to_lowercase();
            assert!(request.contains("/file.7z?v=abc"));
            assert_eq!(request.contains("if-none-match"), conditional);
            write!(
                socket,
                "HTTP/1.1 {status}\r\nETag: \"test\"\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
            if !conditional {
                socket.write_all(b"valid").unwrap();
            }
        }
    });
    let emitter = ProgressEmitter::new(None, "most");
    let hash = format!("{:x}", Sha256::digest(b"valid"));
    let fetch = || download_file_with_etag(&url, Some(&hash), None, &emitter);
    tauri::async_runtime::block_on(async {
        let first = fetch().await.unwrap();
        assert_eq!(fetch().await.unwrap().path, first.path);
        fs::write(&first.path, "broken").unwrap();
        let fresh = fetch().await.unwrap();
        server.join().unwrap();
        assert_eq!(fetch().await.unwrap().path, fresh.path);
        let target = root.join("target");
        fs::create_dir_all(&target).unwrap();
        let record = inst_info_path(&target);
        fs::create_dir_all(record.parent().unwrap()).unwrap();
        fs::write(&record, "unchanged").unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mods_url = format!("http://{}/mods", listener.local_addr().unwrap());
        let bad = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = [0; 4096];
            let _ = socket.read(&mut request).unwrap();
            write!(socket, "HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nbad").unwrap();
        });
        let app = L10nPackage {
            path: url.clone(),
            version: "1".into(),
            supported_most_version: Some("3".into()),
            sha256: Some(hash.clone()),
        };
        let mods = L10nPackage {
            path: mods_url.clone(),
            sha256: Some("0".repeat(64)),
            ..app.clone()
        };
        let item = MostMetadataItem {
            id: "zh_CN".into(),
            name: "Chinese".into(),
            l10n_app: app,
            l10n_mods: mods,
        };
        let err = install_most_packages(&emitter, &target, "zh_CN", "3", &[item], None)
            .await
            .unwrap_err();
        assert_eq!(err, "error.package_hash");
        bad.join().unwrap();
        assert!(!load_etag_cache().contains_key(&mods_url));
        assert_eq!(fs::read_to_string(record).unwrap(), "unchanged");
        assert!(!backups_base_dir(&target).exists());
        assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
        fs::write(&fresh.path, "broken").unwrap();
        assert!(fetch().await.is_err());
        assert!(!load_etag_cache().contains_key(&url));
    });
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn lgc_language_preserves_archive() {
    let root = get_app_data_dir();
    let target = root.join("lgc");
    let src = root.join("src");
    fs::create_dir_all(&target).unwrap();
    fs::create_dir_all(&src).unwrap();
    fs::write(target.join("preferences.xml"), "<localization_manager><current_localization>zh_cn</current_localization></localization_manager>").unwrap();
    fs::write(src.join("file"), "localized").unwrap();
    finalize_install(
        &ProgressEmitter::new(None, "lgc"),
        &target,
        &src,
        "zh_cn",
        "1",
        "",
        "3",
        "3",
        "a".repeat(64),
        None,
    )
    .unwrap();
    let path = target.to_str().unwrap();
    set_lgc_language(path, "de_DE").unwrap();
    let status = check_lgc_status(path, "3");
    assert_eq!(status.loc_language, "de_de");
    assert_eq!(status.loc_sha256, Some("a".repeat(64)));
    fs::remove_dir_all(root).unwrap();
}
