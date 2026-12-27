use crate::pets::{Library, PackResult, Pet};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Default, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    Erbao,
    Sanbao,
    Taozi,
    Dahuang,
}

impl Theme {
    pub const ALL: [Self; 4] = [Self::Erbao, Self::Sanbao, Self::Taozi, Self::Dahuang];

    pub fn label(self) -> &'static str {
        match self {
            Self::Erbao => "二宝",
            Self::Sanbao => "三宝",
            Self::Taozi => "桃子",
            Self::Dahuang => "大黄",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub theme: Theme,
    pub size: u32,
    pub playful: bool,
    pub sound: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            theme: Theme::Erbao,
            size: 88,
            playful: true,
            sound: false,
        }
    }
}

impl Settings {
    /// Cursor sizes in logical pixels, shared by the slider and saved preferences.
    pub const MIN_SIZE: u32 = 48;
    pub const MAX_SIZE: u32 = 144;

    fn checked(mut self) -> Self {
        self.size = self.size.clamp(Self::MIN_SIZE, Self::MAX_SIZE);
        self
    }
}

#[derive(Default, Deserialize, Serialize)]
struct Saved {
    #[serde(flatten)]
    settings: Settings,
    #[serde(default)]
    pet_id: Option<String>,
    #[serde(default)]
    hidden_presets: Vec<String>,
}

struct State {
    shortcut: Option<&'static str>,
    settings: Settings,
    pet: Arc<Pet>,
    hidden: Vec<String>,
    status: (bool, Option<String>),
    dirty: Option<Instant>,
    write_error: Option<String>,
}

struct AppState {
    state: Mutex<State>,
    // Decoding packs and filesystem operations never block pointer sampling.
    library: Mutex<Library>,
    quit: AtomicBool,
    path: Option<PathBuf>,
}

#[derive(Clone)]
pub struct Shared(Arc<AppState>);

impl Shared {
    pub fn new(preview: bool) -> Self {
        let path = if preview {
            None
        } else {
            std::env::var_os("LOCALAPPDATA")
                .map(|p| PathBuf::from(p).join("CatCursor").join("settings.json"))
        };
        Self::open(path)
    }

    fn open(path: Option<PathBuf>) -> Self {
        let saved = path
            .as_ref()
            .and_then(|p| fs::read(p).ok())
            .and_then(|v| serde_json::from_slice::<Saved>(&v).ok())
            .unwrap_or_default();
        let settings = saved.settings.checked();
        let library = Library::load(
            path.as_deref().and_then(Path::parent),
            saved.hidden_presets,
            saved.pet_id.as_deref(),
            settings.theme,
        );
        let settings = Settings {
            enabled: path.is_some() && settings.enabled,
            theme: library.current().preset.unwrap_or_default(),
            ..settings
        };
        Self(Arc::new(AppState {
            state: Mutex::new(State {
                settings,
                pet: library.current().clone(),
                hidden: library.hidden.clone(),
                shortcut: None,
                status: (false, None),
                dirty: None,
                write_error: None,
            }),
            library: Mutex::new(library),
            quit: AtomicBool::new(false),
            path,
        }))
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn settings(&self) -> Settings {
        self.state().settings
    }

    pub fn snapshot(&self) -> (Settings, Arc<Pet>) {
        let state = self.state();
        (state.settings, state.pet.clone())
    }

    pub fn pets(&self) -> Vec<Arc<Pet>> {
        self.0
            .library
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .pets
            .clone()
    }

    pub fn has_hidden_presets(&self) -> bool {
        !self.state().hidden.is_empty()
    }

    fn edit_pets(&self, edit: impl FnOnce(&mut Library) -> PackResult<()>) -> PackResult<()> {
        let mut library = self.0.library.lock().unwrap_or_else(|e| e.into_inner());
        edit(&mut library)?;
        let mut state = self.state();
        state.pet = library.current().clone();
        state.hidden.clone_from(&library.hidden);
        state.settings.theme = state.pet.preset.unwrap_or_default();
        state.dirty = Some(Instant::now());
        Ok(())
    }

    pub fn select_pet(&self, id: &str) -> PackResult<()> {
        self.edit_pets(|library| {
            library.selected = library
                .pets
                .iter()
                .position(|p| p.id == id)
                .ok_or("未找到该宠物")?;
            Ok(())
        })
    }

    pub fn import_pack(&self, path: &Path) -> PackResult<()> {
        self.edit_pets(|library| library.import(path))
    }

    pub fn remove_pet(&self, id: &str) -> PackResult<()> {
        self.edit_pets(|library| library.remove(id))
    }

    pub fn restore_presets(&self) -> PackResult<()> {
        self.edit_pets(|library| {
            library.restore();
            Ok(())
        })
    }

    pub fn is_preview(&self) -> bool {
        self.0.path.is_none()
    }

    pub fn shortcut(&self) -> Option<&'static str> {
        self.state().shortcut
    }

    pub fn set_shortcut(&self, key: Option<&'static str>) {
        self.state().shortcut = key;
    }

    // The tray, GPUI and the global shortcut can change different fields.
    // Hold the same lock through the edit so none of them reverts another.
    pub fn update(&self, edit: impl FnOnce(&mut Settings)) {
        let mut state = self.state();
        let mut settings = state.settings;
        edit(&mut settings);
        let settings = settings.checked();
        if state.settings != settings {
            state.settings = settings;
            state.dirty = Some(Instant::now());
        }
    }

    pub fn toggle(&self) {
        self.update(|s| s.enabled = !s.enabled);
    }

    pub fn status(&self) -> (bool, Option<String>) {
        let state = self.state();
        (
            state.status.0,
            state.status.1.clone().or_else(|| state.write_error.clone()),
        )
    }

    pub fn report(&self, active: bool, error: Option<String>) {
        self.state().status = (active, error);
    }

    pub fn should_quit(&self) -> bool {
        self.0.quit.load(Ordering::Acquire)
    }

    pub fn quit(&self) {
        self.0.quit.store(true, Ordering::Release);
    }

    // On the maintenance thread, independent of input sampling / GPUI painting.
    pub fn flush(&self, force: bool) {
        let Some(path) = &self.0.path else { return };
        let settings = {
            let mut state = self.state();
            if state
                .dirty
                .is_none_or(|t| !force && t.elapsed() < Duration::from_millis(300))
            {
                return;
            }
            state.dirty = None;
            Saved {
                settings: state.settings,
                pet_id: Some(state.pet.id.clone()),
                hidden_presets: state.hidden.clone(),
            }
        };
        let save = || -> std::io::Result<()> {
            fs::create_dir_all(path.parent().unwrap())?;
            let tmp = path.with_extension("json.tmp");
            fs::write(&tmp, serde_json::to_vec_pretty(&settings)?)?;
            fs::rename(tmp, path)
        };
        let err = save().err().map(|_| "无法保存设置".to_string());
        self.state().write_error = err;
    }
}

#[cfg(test)]
#[path = "settings/tests.rs"]
mod pack_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_keys_and_out_of_range_size() {
        let s: Settings = serde_json::from_str("{\"theme\":\"Taozi\",\"size\":500}").unwrap();
        assert_eq!(
            s.checked(),
            Settings {
                theme: Theme::Taozi,
                size: 144,
                ..Default::default()
            }
        );
    }

    #[test]
    fn size_edits_respect_both_slider_limits() {
        let shared = Shared::new(true);
        for (size, expected) in [(0, 48), (88, 88), (u32::MAX, 144)] {
            shared.update(|s| s.size = size);
            assert_eq!(shared.settings().size, expected);
        }
    }

    #[test]
    fn preview_does_not_touch_user_preferences() {
        let s = Shared::new(true);
        assert!(!s.settings().enabled);
        assert!(s.0.path.is_none());
        s.toggle();
        assert!(s.settings().enabled);
        s.quit();
        assert!(s.should_quit());
    }

    #[test]
    fn legacy_preferences_keep_the_theme_without_storing_the_removed_notice() {
        let settings: Settings = serde_json::from_str(
            r#"{"enabled":false,"theme":"Sanbao","size":96,"sound":true,"tray_tip_seen":false}"#,
        )
        .unwrap();
        assert_eq!(settings.theme, Theme::Sanbao);
        assert!(settings.sound && !settings.enabled);
        assert_eq!(settings.size, 96);
        assert!(
            serde_json::to_value(settings)
                .unwrap()
                .get("tray_tip_seen")
                .is_none()
        );
    }
}
