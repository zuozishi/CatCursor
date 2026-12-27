//! GitHub stable releases. HTTP and hashing run off the GPUI event loop.
//! The tray keeps the transfer alive when the settings window is closed.
use reqwest::{blocking::Client, redirect::Policy};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{self, Command},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use tempfile::{NamedTempFile, TempPath};

#[cfg(test)]
mod tests;

const LATEST: &str = "https://api.github.com/repos/zuozishi/CatCursor/releases/latest";
const RELEASES: &str = "https://github.com/zuozishi/CatCursor/releases/download";
const MAX_SIZE: u64 = 128 * 1024 * 1024;
const NETWORK: &str = "连接 GitHub 失败";
const WRITE_FAILED: &str = "程序目录不可写";
const MISMATCH: &str = "文件校验失败";
type Result<T> = std::result::Result<T, &'static str>;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
}

#[derive(Clone, PartialEq)]
pub struct Update {
    pub version: Version,
    size: u64,
    hash: [u8; 32],
}

fn select(json: &[u8], current: &Version) -> Result<Option<Update>> {
    let release: Release = serde_json::from_slice(json).map_err(|_| "发布信息无效")?;
    if release.draft || release.prerelease {
        return Ok(None);
    }
    let raw = release.tag_name.strip_prefix('v').ok_or("版本号无效")?;
    let version = Version::parse(raw).map_err(|_| "版本号无效")?;
    if !version.pre.is_empty() || !version.cmp_precedence(current).is_gt() {
        return Ok(None);
    }
    let asset = release
        .assets
        .into_iter()
        .find(|a| a.name == "CatCursor.exe")
        .ok_or("缺少程序附件")?;
    if !(1..=MAX_SIZE).contains(&asset.size) {
        return Err("附件大小无效");
    }
    let hash = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("缺少 SHA-256 校验值")?;
    let hash = std::array::from_fn(|i| u8::from_str_radix(&hash[i * 2..i * 2 + 2], 16).unwrap());
    Ok(Some(Update {
        version,
        size: asset.size,
        hash,
    }))
}

fn client() -> Result<Client> {
    Client::builder()
        .user_agent(concat!("CatCursor/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .connect_timeout(Duration::from_secs(12))
        .timeout(Duration::from_secs(300))
        .redirect(Policy::custom(|attempt| {
            let url = attempt.url();
            if attempt.previous().len() < 5
                && url.scheme() == "https"
                && matches!(
                    url.host_str(),
                    Some(
                        "github.com"
                            | "release-assets.githubusercontent.com"
                            | "objects.githubusercontent.com"
                            | "api.github.com"
                    )
                )
            {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .map_err(|_| NETWORK)
}

fn latest(current: &Version) -> Result<Option<Update>> {
    let response = client()?
        .get(LATEST)
        .timeout(Duration::from_secs(20))
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|_| NETWORK)?;
    match response.status().as_u16() {
        200 => {}
        403 | 429 => return Err("请求过多，请稍后重试"),
        404 => return Err("未找到正式发布"),
        _ => return Err(NETWORK),
    }
    let mut json = Vec::new();
    response
        .take(1024 * 1024)
        .read_to_end(&mut json)
        .map_err(|_| NETWORK)?;
    select(&json, current)
}

fn copy_verified(
    mut source: impl Read,
    mut file: impl Write,
    update: &Update,
    mut progress: impl FnMut(u8),
) -> Result<()> {
    let mut hash = Sha256::new();
    let mut total = 0_u64;
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = source.read(&mut buffer).map_err(|_| "下载中断")?;
        if count == 0 {
            break;
        }
        total += count as u64;
        if total > update.size {
            return Err(MISMATCH);
        }
        file.write_all(&buffer[..count]).map_err(|_| WRITE_FAILED)?;
        hash.update(&buffer[..count]);
        progress((total * 100 / update.size).min(99) as u8);
    }
    if total != update.size || hash.finalize()[..] != update.hash {
        return Err(MISMATCH);
    }
    Ok(())
}

fn stage(
    source: impl Read,
    update: &Update,
    dir: &Path,
    mut progress: impl FnMut(u8),
) -> Result<TempPath> {
    // Stage on the target volume. A partial or rejected download is dropped.
    let mut file = NamedTempFile::new_in(dir).map_err(|_| WRITE_FAILED)?;
    copy_verified(source, &mut file, update, &mut progress)?;
    file.as_file().sync_all().map_err(|_| WRITE_FAILED)?;
    progress(100);
    Ok(file.into_temp_path())
}

fn download(update: &Update, dir: &Path, progress: impl FnMut(u8)) -> Result<TempPath> {
    // Construct the URL from the fixed repository and a parsed version.
    let url = format!("{RELEASES}/v{}/CatCursor.exe", update.version);
    let response = client()?.get(url).send().map_err(|_| NETWORK)?;
    if response.status().as_u16() != 200 {
        return Err("下载失败");
    }
    if response
        .content_length()
        .is_some_and(|length| length != update.size)
    {
        return Err(MISMATCH);
    }
    stage(response, update, dir, progress)
}

fn install(
    target: &Path,
    file: TempPath,
    update: &Update,
    launch: impl FnOnce(&Path) -> std::io::Result<()>,
) -> Result<PathBuf> {
    // The user may have left the downloaded file staged for some time.
    let input = fs::File::open(&file).map_err(|_| MISMATCH)?;
    copy_verified(input, std::io::sink(), update, |_| {})?;
    let dir = target.parent().ok_or(WRITE_FAILED)?;
    let backup_dir = tempfile::Builder::new()
        .prefix("CatCursor-backup-")
        .tempdir_in(dir)
        .map_err(|_| WRITE_FAILED)?;
    let backup = backup_dir
        .path()
        .join(target.file_name().ok_or(WRITE_FAILED)?);
    // Windows allows moving a running image on the same volume. Never
    // overwrite an existing backup or run a downloaded command script.
    fs::rename(target, &backup).map_err(|_| "程序被占用或目录不可写")?;
    let _saved_dir = backup_dir.keep();
    if file.persist_noclobber(target).is_err() {
        fs::rename(&backup, target).map_err(|_| "请从备份目录恢复程序")?;
        return Err("替换失败，已恢复旧版");
    }
    if launch(target).is_err() {
        fs::rename(&backup, target).map_err(|_| "请从备份目录恢复程序")?;
        return Err("启动失败，已恢复旧版");
    }
    Ok(backup)
}

#[derive(Clone, Default, PartialEq)]
pub enum Status {
    #[default]
    Idle,
    Checking,
    Current,
    Available(Update),
    Downloading(u8),
    Ready(Update),
    Failed(&'static str),
}

#[derive(Default)]
struct Job {
    status: Status,
    staged: Option<TempPath>,
}

#[derive(Clone, Default)]
pub struct Updater(Arc<Mutex<Job>>);

impl Updater {
    pub fn status(&self) -> Status {
        self.0.lock().unwrap().status.clone()
    }

    pub fn check(&self) {
        let mut job = self.0.lock().unwrap();
        if !matches!(
            job.status,
            Status::Idle | Status::Failed(_) | Status::Current
        ) {
            return;
        }
        job.status = Status::Checking;
        let this = self.clone();
        thread::spawn(move || {
            let current = Version::parse(env!("CARGO_PKG_VERSION")).unwrap();
            let status = match latest(&current) {
                Ok(Some(update)) => Status::Available(update),
                Ok(None) => Status::Current,
                Err(message) => Status::Failed(message),
            };
            this.0.lock().unwrap().status = status;
        });
    }

    pub fn start_download(&self) {
        let mut job = self.0.lock().unwrap();
        let Status::Available(update) = job.status.clone() else {
            return;
        };
        job.status = Status::Downloading(0);
        let this = self.clone();
        thread::spawn(move || {
            let result = std::env::current_exe()
                .map_err(|_| WRITE_FAILED)
                .and_then(|path| {
                    download(&update, path.parent().ok_or(WRITE_FAILED)?, |pct| {
                        this.0.lock().unwrap().status = Status::Downloading(pct);
                    })
                });
            let mut job = this.0.lock().unwrap();
            match result {
                Ok(file) => {
                    job.staged = Some(file);
                    job.status = Status::Ready(update);
                }
                Err(message) => job.status = Status::Failed(message),
            }
        });
    }

    pub fn restart(&self) -> bool {
        let mut job = self.0.lock().unwrap();
        let Status::Ready(update) = job.status.clone() else {
            return false;
        };
        let Some(file) = job.staged.take() else {
            return false;
        };
        let result = std::env::current_exe()
            .map_err(|_| WRITE_FAILED)
            .and_then(|path| {
                install(&path, file, &update, |exe| {
                    Command::new(exe)
                        .arg("--after-update")
                        .arg(process::id().to_string())
                        .spawn()
                        .map(|_| ())
                })
            });
        if let Err(message) = result {
            job.status = Status::Failed(message);
            return false;
        }
        true
    }
}
