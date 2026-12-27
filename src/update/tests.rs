use super::*;
use serde_json::json;

fn fixture(data: &[u8]) -> Update {
    Update {
        version: Version::new(0, 7, 0),
        size: data.len() as u64,
        hash: Sha256::digest(data).into(),
    }
}

#[test]
fn only_newer_stable_releases_with_the_exact_asset_and_digest() {
    let current = Version::new(0, 6, 0);
    let mut release = json!({"tag_name":"v0.10.0","draft":false,"prerelease":false,
        "assets":[{"name":"CatCursor.exe","size":4096,"digest":format!("sha256:{}", "AB".repeat(32))}]});
    let check = |v: &serde_json::Value| select(&serde_json::to_vec(v).unwrap(), &current);
    let update = check(&release).unwrap().unwrap();
    assert_eq!(update.version, Version::new(0, 10, 0));
    assert_eq!(update.hash, [0xab; 32]);
    for tag in ["v0.5.0", "v0.6.0", "v0.6.0+build.7", "v0.10.0-rc.1"] {
        release["tag_name"] = json!(tag);
        assert!(check(&release).unwrap().is_none());
    }
    release["tag_name"] = json!("v../0.8.0");
    assert!(check(&release).is_err());
    release["tag_name"] = json!("v0.7.0");
    for key in ["draft", "prerelease"] {
        release[key] = json!(true);
        assert!(check(&release).unwrap().is_none());
        release[key] = json!(false);
    }
    release["assets"][0]["size"] = json!(MAX_SIZE + 1);
    assert!(check(&release).is_err());
    release["assets"][0]["size"] = json!(123);
    release["assets"][0]["name"] = json!("CatCursor.exe.zip");
    assert!(check(&release).is_err());
    release["assets"][0]["name"] = json!("CatCursor.exe");
    for digest in [json!(null), json!("sha256:zz"), json!("")] {
        release["assets"][0]["digest"] = digest;
        assert!(check(&release).is_err());
    }
    assert!(select(b"not json", &current).is_err());
}

#[test]
fn progress_is_monotone_and_replacement_preserves_a_backup() {
    let tmp = tempfile::tempdir().unwrap();
    let target = tmp.path().join("我的光标.exe");
    fs::write(&target, b"previous").unwrap();
    let data = vec![42; 262144];
    let update = fixture(&data);
    let mut values = Vec::new();
    let staged = stage(&data[..], &update, tmp.path(), |pct| values.push(pct)).unwrap();
    assert_eq!(values.last(), Some(&100));
    assert!(values.windows(2).all(|pair| pair[0] <= pair[1]));
    assert!(values.iter().any(|pct| (1..99).contains(pct)));
    assert_eq!(fs::read(&target).unwrap(), b"previous");
    let backup = install(&target, staged, &update, |exe| {
        assert_eq!(fs::read(exe)?, data);
        Ok(())
    })
    .unwrap();
    assert_eq!(fs::read(backup).unwrap(), b"previous");
    assert_eq!(fs::read(target).unwrap(), data);
}

#[test]
fn rejects_broken_download_and_changed_stage_and_rolls_back_on_spawn_failure() {
    let tmp = tempfile::tempdir().unwrap();
    let target = tmp.path().join("CatCursor.exe");
    fs::write(&target, b"previous").unwrap();
    let update = fixture(b"new");
    for invalid in [&b"ne"[..], b"xxx", b"newer"] {
        assert!(stage(invalid, &update, tmp.path(), |pct| assert!(pct < 100)).is_err());
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1);
    }
    assert!(stage(&b"new"[..], &update, &target, |_| {}).is_err());
    let staged = stage(&b"new"[..], &update, tmp.path(), |_| {}).unwrap();
    fs::write(&staged, b"xxx").unwrap();
    assert!(install(&target, staged, &update, |_| panic!("must not launch")).is_err());
    assert_eq!(fs::read(&target).unwrap(), b"previous");
    let staged = stage(&b"new"[..], &update, tmp.path(), |_| {}).unwrap();
    assert!(
        install(&target, staged, &update, |_| Err(std::io::Error::other(
            "blocked"
        )))
        .is_err()
    );
    assert_eq!(fs::read(&target).unwrap(), b"previous");
}

#[test]
fn replaces_a_running_windows_executable_in_an_isolated_directory() {
    // The child exercises MoveFileEx on its own running image. The parent
    // only ever launches a copy of this test executable.
    let exe = std::env::current_exe().unwrap();
    let test_name = "update::tests::replaces_a_running_windows_executable_in_an_isolated_directory";
    if exe.file_name().unwrap() == "CatCursor-replace-fixture.exe" {
        let dir = exe.parent().unwrap();
        if dir.join("started").exists() {
            return;
        }
        let mut bytes = fs::read(&exe).unwrap();
        bytes.extend_from_slice(b"test-version");
        let update = fixture(&bytes);
        let staged = stage(&bytes[..], &update, dir, |_| {}).unwrap();
        let backup = install(&exe, staged, &update, |path| {
            fs::write(dir.join("started"), b"test")?;
            let status = Command::new(path).args(["--exact", test_name]).status()?;
            assert!(status.success());
            Ok(())
        })
        .unwrap();
        assert!(backup.is_file());
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let copy = tmp.path().join("CatCursor-replace-fixture.exe");
    let len = fs::copy(exe, &copy).unwrap();
    let child = Command::new(&copy)
        .args(["--exact", test_name])
        .output()
        .unwrap();
    assert!(
        child.status.success(),
        "{} {}",
        String::from_utf8_lossy(&child.stdout),
        String::from_utf8_lossy(&child.stderr)
    );
    assert!(tmp.path().join("started").is_file());
    assert!(fs::metadata(copy).unwrap().len() > len);
}

#[test]
#[ignore = "requires github.com and a stable public release"]
fn live_release_download_to_temporary_folder_only() {
    let update = latest(&Version::new(0, 0, 0))
        .unwrap()
        .expect("stable release");
    let tmp = tempfile::tempdir().unwrap();
    let mut progress = Vec::new();
    let path = download(&update, tmp.path(), |n| progress.push(n)).unwrap();
    assert_eq!(fs::metadata(&path).unwrap().len(), update.size);
    assert_eq!(progress.last(), Some(&100));
    assert!(progress.iter().any(|n| (1..99).contains(n)));
    println!(
        "GitHub v{} · {} bytes · {} chunks · SHA-256 OK",
        update.version,
        update.size,
        progress.len() - 1
    );
}
