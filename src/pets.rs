//! A pack is a bounded JSON document with embedded PNG frames. No extraction,
//! network references, fonts, scripts or filenames from the manifest.
use crate::{Theme, art, motion::Pose};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use image::{ImageFormat, ImageReader, RgbaImage};
use serde::Deserialize;
use std::{
    fs::{self, File},
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
};
use tiny_skia::{IntSize, Pixmap};

const BUNDLED: [&[u8]; Theme::ALL.len()] = [
    include_bytes!("../assets/pets/erbao.catpet"),
    include_bytes!("../assets/pets/sanbao.catpet"),
    include_bytes!("../assets/pets/taozi.catpet"),
    include_bytes!("../assets/pets/dahuang.catpet"),
];
const MAX_FILE: u64 = 8 * 1024 * 1024;
const MAX_PIXELS: usize = 2 * 1024 * 1024;
const MAX_CUSTOM: usize = 24;
const MAX_LIBRARY_PIXELS: usize = 16 * 1024 * 1024;
pub type PackResult<T> = Result<T, &'static str>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: u32,
    id: String,
    name: String,
    preset: Option<Theme>,
    #[serde(default)]
    frames: Vec<String>,
}

pub struct Pet {
    pub id: String,
    pub name: String,
    pub(crate) preset: Option<Theme>,
    pub(crate) frames: Vec<Pixmap>,
    pixels: usize,
}

fn read(path: &Path) -> PackResult<Vec<u8>> {
    if !path.is_file() {
        return Err("请选择宠物资源包文件");
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MAX_FILE + 1).read_to_end(&mut bytes))
        .map_err(|_| "无法读取资源包")?;
    if bytes.len() as u64 > MAX_FILE {
        return Err("资源包不能超过 8 MB");
    }
    Ok(bytes)
}

impl Pet {
    fn decode(bytes: &[u8]) -> PackResult<Arc<Self>> {
        let m: Manifest = serde_json::from_slice(bytes).map_err(|_| "资源包格式错误")?;
        if m.format != 1 {
            return Err("不支持此资源包版本");
        }
        if !(1..=48).contains(&m.id.len())
            || !m
                .id
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
            || m.id.starts_with('-')
            || m.name.trim() != m.name
            || m.name.is_empty()
            || m.name.chars().count() > 16
            || m.name.chars().any(|c| {
                c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
            })
        {
            return Err("宠物标识或名字无效");
        }

        let mut pixels = 0;
        let mut frames = Vec::new();
        match m.preset {
            Some(theme)
                if !m.frames.is_empty()
                    || theme.label() != m.name
                    || format!("{theme:?}").to_lowercase() != m.id =>
            {
                return Err("预设信息不匹配");
            }
            None if !(1..=32).contains(&m.frames.len()) => return Err("需要 1 至 32 帧 PNG"),
            _ => {}
        }
        for encoded in m.frames {
            let data = STANDARD.decode(encoded).map_err(|_| "图片编码错误")?;
            let mut reader = ImageReader::with_format(Cursor::new(data), ImageFormat::Png);
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(512);
            limits.max_image_height = Some(512);
            limits.max_alloc = Some(8 * 1024 * 1024);
            reader.limits(limits);
            let image = reader
                .decode()
                .map_err(|_| "PNG 损坏或尺寸超过 512 像素")?
                .into_rgba8();
            pixels += image.len() / 4;
            if pixels > MAX_PIXELS {
                return Err("总像素过多，请减少帧数或缩小图片");
            }
            if image.pixels().all(|p| p.0[3] == 0) {
                return Err("图片不能完全透明");
            }
            let size = IntSize::from_wh(image.width(), image.height()).ok_or("图片尺寸无效")?;
            let mut rgba = image.into_raw();
            for pixel in rgba.as_chunks_mut::<4>().0 {
                let alpha = u16::from(pixel[3]);
                for channel in &mut pixel[..3] {
                    *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
                }
            }
            frames.push(Pixmap::from_vec(rgba, size).ok_or("图片解码失败")?);
        }
        Ok(Arc::new(Self {
            id: m.id,
            name: m.name,
            preset: m.preset,
            frames,
            pixels,
        }))
    }

    pub fn is_preset(&self) -> bool {
        self.preset.is_some()
    }

    pub fn play_sound(&self) {
        crate::play_sound(self.preset);
    }

    pub fn avatar(&self, side: u32) -> RgbaImage {
        match self.preset {
            Some(theme) => art::avatar(theme, side),
            None => art::photo_avatar(&self.frames[0], side),
        }
    }

    pub fn inspect(&self, pose: Pose, side: u32, guides: bool) -> RgbaImage {
        match self.preset {
            Some(theme) => art::inspect(theme, pose, side, guides),
            None => art::photo_preview(&self.frames, pose, side, guides),
        }
    }

    fn filename(&self) -> String {
        format!("pack-{}.catpet", self.id)
    }
}

fn bundled() -> impl Iterator<Item = Arc<Pet>> {
    BUNDLED
        .iter()
        .map(|manifest| Pet::decode(manifest).expect("invalid bundled pet"))
}

pub(crate) struct Library {
    pub pets: Vec<Arc<Pet>>,
    pub selected: usize,
    pub hidden: Vec<String>,
    directory: Option<PathBuf>,
}

impl Library {
    pub fn load(
        root: Option<&Path>,
        mut hidden: Vec<String>,
        selected: Option<&str>,
        theme: Theme,
    ) -> Self {
        hidden.retain(|id| bundled().any(|pet| pet.id == *id));
        let pets = bundled().filter(|pet| !hidden.contains(&pet.id)).collect();
        let mut library = Self {
            pets,
            selected: 0,
            hidden,
            directory: root.map(|root| root.join("pets")),
        };
        if let Some(dir) = &library.directory
            && let Ok(entries) = fs::read_dir(dir)
        {
            let mut paths: Vec<_> = entries
                .flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|ext| ext == "catpet"))
                .collect();
            paths.sort();
            for path in paths {
                if let Ok(pet) = read(&path).and_then(|b| Pet::decode(&b))
                    && !pet.is_preset()
                    && path
                        .file_name()
                        .is_some_and(|name| name == pet.filename().as_str())
                    && library.check(&pet).is_ok()
                {
                    library.pets.push(pet);
                }
            }
        }
        if library.pets.is_empty() {
            library.restore();
        }
        library.selected = library
            .pets
            .iter()
            .position(|pet| match selected {
                Some(id) => pet.id == id,
                None => pet.preset == Some(theme),
            })
            .unwrap_or(0);
        library
    }

    pub fn current(&self) -> &Arc<Pet> {
        &self.pets[self.selected]
    }

    fn check(&self, pet: &Pet) -> PackResult<()> {
        let conflicts = |item: &Arc<Pet>| item.id == pet.id || item.name == pet.name;
        if self.pets.iter().any(conflicts) || (!pet.is_preset() && bundled().any(|p| conflicts(&p)))
        {
            return Err("同名或同标识的宠物已存在");
        }
        if !pet.is_preset()
            && (self.pets.iter().filter(|p| !p.is_preset()).count() >= MAX_CUSTOM
                || self.pets.iter().map(|p| p.pixels).sum::<usize>() + pet.pixels
                    > MAX_LIBRARY_PIXELS)
        {
            return Err("资源库已满，请先移除一些宠物");
        }
        Ok(())
    }

    pub fn import(&mut self, path: &Path) -> PackResult<()> {
        let bytes = read(path)?;
        let pet = Pet::decode(&bytes)?;
        self.check(&pet)?;
        if pet.is_preset() {
            self.hidden.retain(|id| id != &pet.id);
        } else if let Some(dir) = &self.directory {
            fs::create_dir_all(dir).map_err(|_| "无法创建宠物目录")?;
            let mut file = tempfile::NamedTempFile::new_in(dir).map_err(|_| "无法写入宠物目录")?;
            file.write_all(&bytes)
                .and_then(|_| file.as_file().sync_all())
                .map_err(|_| "无法保存资源包")?;
            file.persist_noclobber(dir.join(pet.filename()))
                .map_err(|_| "保存失败，请检查权限或重名文件")?;
        }
        self.selected = self.pets.len();
        self.pets.push(pet);
        Ok(())
    }

    pub fn remove(&mut self, id: &str) -> PackResult<()> {
        let index = self
            .pets
            .iter()
            .position(|p| p.id == id)
            .ok_or("未找到该宠物")?;
        if self.pets.len() == 1 {
            return Err("请至少保留一只宠物");
        }
        let pet = &self.pets[index];
        if pet.is_preset() {
            self.hidden.push(pet.id.clone());
        } else if let Some(dir) = &self.directory
            && let Err(e) = fs::remove_file(dir.join(pet.filename()))
            && e.kind() != std::io::ErrorKind::NotFound
        {
            return Err("无法删除本地资源包");
        }
        self.pets.remove(index);
        self.selected = match self.selected.cmp(&index) {
            std::cmp::Ordering::Equal => index.min(self.pets.len() - 1),
            std::cmp::Ordering::Greater => self.selected - 1,
            std::cmp::Ordering::Less => self.selected,
        };
        Ok(())
    }

    pub fn restore(&mut self) {
        let old = self.pets.get(self.selected).cloned();
        self.pets.retain(|pet| !pet.is_preset());
        self.pets.splice(0..0, bundled());
        self.hidden.clear();
        self.selected = old
            .and_then(|p| self.pets.iter().position(|pet| pet.id == p.id))
            .unwrap_or(0);
    }
}
