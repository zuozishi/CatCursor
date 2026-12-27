use super::*;
use crate::{
    Engine,
    motion::{Action, Input, Pose},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use image::{ImageFormat, Rgba, RgbaImage};
use serde_json::json;
use std::io::Cursor;

#[test]
#[ignore = "requires Python 3 and Pillow"]
fn skill_roundtrip_imports_a_real_frame_sequence() {
    let tmp = tempfile::tempdir().unwrap();
    let script = ".agents/skills/catcursor-pet-pack/scripts/pack.py";
    let first = tmp.path().join("01.png");
    let second = tmp.path().join("02.png");
    let output = tmp.path().join("毛球.catpet");
    fs::write(
        &first,
        STANDARD.decode(frame(100, [220, 5, 7, 255])).unwrap(),
    )
    .unwrap();
    fs::write(
        &second,
        STANDARD.decode(frame(100, [7, 5, 223, 255])).unwrap(),
    )
    .unwrap();
    let run = |args: &[&str]| {
        std::process::Command::new("python")
            .args(["-X", "utf8", script])
            .args(args)
            .status()
            .unwrap()
            .success()
    };
    assert!(run(&[
        "--name",
        "毛球",
        "--output",
        output.to_str().unwrap(),
        first.to_str().unwrap(),
        second.to_str().unwrap()
    ]));
    assert!(run(&["--verify", output.to_str().unwrap()]));
    let s = Shared::open(Some(tmp.path().join("settings.json")));
    s.import_pack(&output).unwrap();
    let pet = s.snapshot().1;
    assert_eq!(pet.name, "毛球");
    assert_eq!(pet.frames.len(), 2);
    for (phase, pixel) in [(0., [220, 5, 7, 255]), (0.55, [7, 5, 223, 255])] {
        let preview = pet.inspect(Pose::new(Action::Walk, 2, phase), 200, false);
        assert_eq!(preview.get_pixel(89, 95).0, pixel);
    }
    s.remove_pet(&pet.id).unwrap();
    assert!(output.exists() && first.exists() && second.exists());
}

fn frame(side: u32, pixel: [u8; 4]) -> String {
    let mut png = Cursor::new(Vec::new());
    RgbaImage::from_pixel(side, side, Rgba(pixel))
        .write_to(&mut png, ImageFormat::Png)
        .unwrap();
    STANDARD.encode(png.into_inner())
}

fn pack(red: u8) -> Vec<u8> {
    serde_json::to_vec(&json!({"format":1,"name":"团子","id":"tuan-zi",
        "frames":[frame(40,[red,1,2,255]),frame(40,[3,4,200,128])]}))
    .unwrap()
}

#[test]
fn migrate_old_preferences_import_switch_reopen_remove_and_reimport() {
    let tmp = tempfile::tempdir().unwrap();
    let prefs = tmp.path().join("settings.json");
    let source = tmp.path().join("团子.catpet");
    fs::write(
        &prefs,
        br#"{"theme":"Sanbao","size":98,"enabled":false,"sound":true}"#,
    )
    .unwrap();
    fs::write(&source, pack(240)).unwrap();
    let s = Shared::open(Some(prefs.clone()));
    assert_eq!(s.snapshot().1.name, "三宝");
    assert_eq!(s.pets().len(), 4);
    assert_eq!(s.settings().size, 98);
    assert!(s.settings().sound && !s.settings().enabled);
    s.import_pack(&source).unwrap();
    assert!(s.import_pack(&source).is_err());
    assert_eq!(s.pets().len(), 5);
    assert_eq!(s.snapshot().1.name, "团子");
    s.select_pet("dahuang").unwrap();
    assert_eq!(s.settings().theme, Theme::Dahuang);
    s.select_pet("tuan-zi").unwrap();
    s.flush(true);
    let s = Shared::open(Some(prefs.clone()));
    let (settings, pet) = s.snapshot();
    assert_eq!(pet.name, "团子");
    assert!(!settings.enabled);
    let mut engine = Engine::default();
    let old = engine
        .tick_pet(0., Input::default(), settings, pet.clone())
        .pixels
        .clone();
    assert!(old.as_chunks::<4>().0.contains(&[240, 1, 2, 255]));
    let a = pet.inspect(Pose::new(Action::Walk, 2, 0.), 120, false);
    let b = pet.inspect(Pose::new(Action::Walk, 2, 0.55), 120, false);
    assert_ne!(a, b);
    assert_eq!(pet.avatar(24).width(), 24);
    s.remove_pet("tuan-zi").unwrap();
    assert_eq!(fs::read(&source).unwrap(), pack(240));
    assert!(!tmp.path().join("pets/pack-tuan-zi.catpet").exists());
    assert!(s.snapshot().1.is_preset());
    fs::write(&source, pack(90)).unwrap();
    s.import_pack(&source).unwrap();
    let new = engine.tick_pet(0., Input::default(), settings, s.snapshot().1);
    assert_ne!(new.pixels, old);
    assert!(new.pixels.as_chunks::<4>().0.contains(&[90, 1, 2, 255]));
    s.remove_pet("tuan-zi").unwrap();
    s.flush(true);
    let after = Shared::open(Some(prefs));
    assert_eq!(after.pets().len(), 4);
    assert!(after.snapshot().1.is_preset());
}

#[test]
fn hidden_presets_persist_and_can_be_imported_or_restored() {
    let tmp = tempfile::tempdir().unwrap();
    let prefs = tmp.path().join("settings.json");
    let s = Shared::open(Some(prefs.clone()));
    for id in ["erbao", "taozi", "sanbao"] {
        s.remove_pet(id).unwrap();
    }
    assert!(s.remove_pet("dahuang").is_err());
    s.flush(true);
    let s = Shared::open(Some(prefs));
    assert_eq!(s.pets().len(), 1);
    assert_eq!(s.snapshot().1.name, "大黄");
    s.import_pack(Path::new("assets/pets/erbao.catpet"))
        .unwrap();
    assert_eq!(s.snapshot().1.name, "二宝");
    s.restore_presets().unwrap();
    s.restore_presets().unwrap();
    assert_eq!(s.pets().len(), 4);
    assert!(!s.has_hidden_presets());
}

#[test]
fn bad_manifests_do_not_change_the_cursor_or_write_to_disk() {
    let tmp = tempfile::tempdir().unwrap();
    let s = Shared::open(Some(tmp.path().join("settings.json")));
    let source = tmp.path().join("invalid.catpet");
    for (key, value) in [
        ("format", json!(2)),
        ("id", json!("../escape")),
        ("id", json!("erbao")),
        ("name", json!("大黄")),
        ("name", json!("\n")),
        ("url", json!("file:foo")),
        ("frames", json!(["!!!"])),
        ("frames", json!(["Zm9v"])),
        ("frames", json!([])),
        ("frames", json!([frame(513, [1; 4])])),
        ("frames", json!([frame(8, [0; 4])])),
        ("frames", json!(vec![frame(1, [255; 4]); 33])),
        ("frames", json!(vec![frame(512, [255; 4]); 9])),
    ] {
        let mut doc: serde_json::Value = serde_json::from_slice(&pack(220)).unwrap();
        doc[key] = value;
        fs::write(&source, doc.to_string()).unwrap();
        assert!(s.import_pack(&source).is_err(), "{key}");
    }
    fs::File::create(&source).unwrap().set_len(8388609).unwrap();
    assert!(s.import_pack(&source).is_err());
    assert_eq!(s.pets().len(), 4);
    assert_eq!(s.snapshot().1.name, "二宝");
    assert!(!tmp.path().join("pets").exists());
}

#[test]
fn damaged_pack_does_not_reset_other_preferences() {
    let tmp = tempfile::tempdir().unwrap();
    let prefs = tmp.path().join("settings.json");
    let s = Shared::open(Some(prefs.clone()));
    let source = tmp.path().join("test.catpet");
    fs::write(&source, pack(100)).unwrap();
    s.import_pack(&source).unwrap();
    s.update(|settings| {
        settings.enabled = false;
        settings.size = 102;
    });
    s.flush(true);
    fs::write(tmp.path().join("pets/pack-tuan-zi.catpet"), b"truncated").unwrap();
    let s = Shared::open(Some(prefs));
    assert!(s.snapshot().1.is_preset());
    assert_eq!(s.settings().size, 102);
    assert!(!s.settings().enabled);
}

#[test]
fn action_pack_routes_both_preview_and_pointer_without_leaking_other_tracks() {
    let tmp = tempfile::tempdir().unwrap();
    let data = json!({"format": 2,"name":"花卷","id":"huajuan",
        "frames": [frame(32,[251,1,3,255]),frame(32,[252,1,3,255]),
                   frame(32,[1,251,3,255]),frame(32,[1,252,3,255]),
                   frame(32,[1,3,251,255]),frame(32,[1,3,252,255])],
        "actions":[{"action":"idle","count":2},{"action":"walk","count":2},
                   {"action":"sleep","count":2}]});
    let path = tmp.path().join("action.catpet");
    let prefs = tmp.path().join("settings.json");
    fs::write(&path, data.to_string()).unwrap();
    let store = Shared::open(Some(prefs.clone()));
    store.import_pack(&path).unwrap();
    store.flush(true);
    let store = Shared::open(Some(prefs));
    let pet = store.snapshot().1;
    assert_eq!(pet.name, "花卷");
    assert_eq!(pet.avatar(120).get_pixel(60, 60).0, [251, 1, 3, 255]);
    for (action, expected) in [
        (Action::Idle, [252, 1, 3, 255]),
        (Action::Stretch, [252, 1, 3, 255]),
        (Action::Walk, [1, 252, 3, 255]),
        (Action::Run, [1, 252, 3, 255]),
        (Action::Sleep, [1, 3, 252, 255]),
        (Action::LieDown, [1, 3, 252, 255]),
    ] {
        let pose = Pose::new(action, 0, 0.65);
        let preview = pet.inspect(pose, 200, false);
        assert_eq!(preview.get_pixel(89, 95).0, expected);
        let cursor = crate::art::photo_cursor(pet.frames_for(action), pose, 200);
        assert!(cursor.pixels.as_chunks::<4>().0.contains(&expected));
    }
    // Reject untrusted or ambiguous layouts before decoding any pixels.
    for bad in [
        json!([]),
        json!([{"action":"idle","count":6}]),
        json!([{"action":"idle","count":4},{"action":"idle","count":2}]),
        json!([{"action":"idle","count":4},{"action":"roll","count":3}]),
        json!([{"action":"run","count":2},{"action":"idle","count":4}]),
        json!([{"action":"idle","count":4},{"action":"dance","count":2}]),
        json!([{"action":"idle","count":1},{"action":"run","count":5}]),
        json!([{"action":"idle","count":2},{"action":"sleep","count":u64::MAX}]),
    ] {
        let mut doc = data.clone();
        doc["actions"] = bad;
        fs::write(&path, doc.to_string()).unwrap();
        assert!(Shared::new(true).import_pack(&path).is_err());
    }
    let mut doc = data;
    doc["format"] = json!(1);
    fs::write(&path, doc.to_string()).unwrap();
    assert!(Shared::new(true).import_pack(&path).is_err());
}
