//! Bot が使う外部ツール (yt-dlp と ffmpeg) を tools フォルダに用意して、ときどき更新する。
//!
//! - yt-dlp: <https://github.com/yt-dlp/yt-dlp> のリリース (Windows / Linux / macOS)
//! - ffmpeg: <https://github.com/FFmpeg-Builds/FFmpeg-Builds> のリリース (Windows / Linux。macOS 用はないので、PATH の ffmpeg を使う)
//!
//! config.yml の設定:
//! ```yaml
//! Tools:
//!   AutoUpdate: true        # false にすると、ダウンロードも更新もしない
//!   YtDlp:
//!     Path: ''              # 自分で用意した yt-dlp を使うときに指定する
//!     UpdateIntervalDays: 7
//!   FFmpeg:
//!     Path: ''              # 自分で用意した ffmpeg (ファイル、またはフォルダ) を使うときに指定する
//!     UpdateIntervalDays: 30
//! ```
//!
//! ダウンロードしたファイルは、GitHub が返す SHA-256 と一致することを確認してから使う。

use crate::utils::config::Config;
use crate::utils::util::{executable, find_on_path, run_process, ProcessResult};
use anyhow::{anyhow, bail, Context, Result};
use futures::StreamExt;
use regex::Regex;
use serde_json::Value as Json;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::AsyncWriteExt;

const FOLDER: &str = "tools";
const YT_DLP_RELEASE: &str = "https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest";
const FFMPEG_RELEASE: &str = "https://api.github.com/repos/FFmpeg-Builds/FFmpeg-Builds/releases/latest";
const DOWNLOAD_PREFIX: &str = "https://github.com/";
const USER_AGENT: &str = "PandaEntus";
const DAY_MILLIS: i64 = 24 * 60 * 60 * 1000;
/// yt-dlp の更新確認に失敗したとき、次に確認し直すまでの間隔
const YT_DLP_RETRY_MILLIS: i64 = 60 * 60 * 1000;
/// 展開するファイルの大きさの上限 (壊れたアーカイブでディスクを使い切らないようにする)
const MAX_EXTRACT_SIZE: u64 = 1024 * 1024 * 1024;

pub(crate) struct Asset {
    pub(crate) name: String,
    pub(crate) url: String,
    pub(crate) sha256: Option<String>,
    updated_at: String,
}

pub struct Tools {
    config: Arc<Config>,
    data: Arc<Config>,
    client: reqwest::Client,
    yt_dlp_lock: tokio::sync::Mutex<()>,
    yt_dlp_failed_at: parking_lot::Mutex<i64>,
    update_lock: tokio::sync::Mutex<()>,
}

fn now_millis() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn is_musl() -> bool {
    if !cfg!(target_os = "linux") {
        return false;
    }
    std::fs::read_dir("/lib")
        .map(|d| d.flatten().any(|e| e.file_name().to_string_lossy().starts_with("ld-musl-")))
        .unwrap_or(false)
}

fn os_arch() -> (&'static str, &'static str) {
    (std::env::consts::OS, std::env::consts::ARCH)
}

fn yt_dlp_asset_name() -> Option<&'static str> {
    let (os, arch) = os_arch();
    let x64 = arch == "x86_64";
    let arm64 = arch == "aarch64";
    let x86 = arch == "x86";
    match os {
        "windows" if x64 => Some("yt-dlp.exe"),
        "windows" if arm64 => Some("yt-dlp_arm64.exe"),
        "windows" if x86 => Some("yt-dlp_x86.exe"),
        "linux" if is_musl() && x64 => Some("yt-dlp_musllinux"),
        "linux" if is_musl() && arm64 => Some("yt-dlp_musllinux_aarch64"),
        "linux" if x64 => Some("yt-dlp_linux"),
        "linux" if arm64 => Some("yt-dlp_linux_aarch64"),
        // Intel / Apple Silicon の両方で動く (Universal)
        "macos" => Some("yt-dlp_macos"),
        _ => None,
    }
}

fn encode_userinfo(value: &str) -> String {
    percent_encoding::utf8_percent_encode(value, percent_encoding::NON_ALPHANUMERIC).to_string()
}

impl Tools {
    pub fn new(config: Arc<Config>, data: Arc<Config>) -> Tools {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .user_agent(USER_AGENT)
            .build()
            .expect("http client");
        Tools {
            config,
            data,
            client,
            yt_dlp_lock: tokio::sync::Mutex::new(()),
            yt_dlp_failed_at: parking_lot::Mutex::new(0),
            update_lock: tokio::sync::Mutex::new(()),
        }
    }

    /// 起動時と、その後は 1 日ごとに、更新が必要かどうかを確認する。
    pub fn start(self: &Arc<Self>) {
        if !self.config.contains("Tools.AutoUpdate") {
            self.config.set("Tools.AutoUpdate", true);
        }
        let this = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(10)).await;
            loop {
                if let Err(e) = this.check_updates().await {
                    tracing::warn!("[Tools] 更新の確認に失敗しました: {e:#}");
                }
                tokio::time::sleep(Duration::from_secs(24 * 60 * 60)).await;
            }
        });
    }

    fn managed_file(&self, name: &str) -> PathBuf {
        Path::new(FOLDER).join(executable(name))
    }

    /// 使用する yt-dlp のパス。見つからなければ None
    pub fn yt_dlp(&self) -> Option<PathBuf> {
        if let Some(configured) = self.config.get_nonempty("Tools.YtDlp.Path") {
            let p = PathBuf::from(configured);
            return p.is_file().then_some(p);
        }
        let managed = self.managed_file("yt-dlp");
        if managed.is_file() {
            return std::fs::canonicalize(&managed).ok().or(Some(managed));
        }
        find_on_path("yt-dlp")
    }

    /// 使用する ffmpeg の場所 (ファイル、またはフォルダ)。None のときは、yt-dlp が PATH から探す。
    pub fn ffmpeg_location(&self) -> Option<PathBuf> {
        if let Some(configured) = self.config.get_nonempty("Tools.FFmpeg.Path") {
            let p = PathBuf::from(configured);
            return p.exists().then_some(p);
        }
        if self.managed_file("ffmpeg").is_file() {
            return std::fs::canonicalize(FOLDER).ok();
        }
        None
    }

    /// YouTube.Proxy (あれば) の URL
    pub fn proxy_url(&self) -> Option<String> {
        let host = self.config.get_nonempty("YouTube.Proxy.Host")?;
        let port = self.config.get_i64("YouTube.Proxy.Port", 0);
        if port <= 0 {
            return None;
        }
        let credentials = match self.config.get_nonempty("YouTube.Proxy.User") {
            Some(user) => {
                let password = self.config.get_string_or("YouTube.Proxy.Password", "");
                format!("{}:{}@", encode_userinfo(&user), encode_userinfo(&password))
            }
            None => String::new(),
        };
        Some(format!("http://{credentials}{host}:{port}"))
    }

    /// yt-dlp に毎回付ける共通の引数 (プロキシ、ffmpeg の場所)
    pub fn yt_dlp_common_args(&self) -> Vec<String> {
        // --ignore-config: サーバーに置かれた設定ファイルの影響を受けないようにする
        let mut args = vec!["--ignore-config".to_string(), "--no-playlist".to_string(), "--encoding".to_string(), "utf-8".to_string()];
        if let Some(proxy) = self.proxy_url() {
            args.push("--proxy".into());
            args.push(proxy);
        }
        if let Some(ffmpeg) = self.ffmpeg_location() {
            args.push("--ffmpeg-location".into());
            args.push(ffmpeg.to_string_lossy().into_owned());
        }
        if let Some(cookies) = self.config.get_nonempty("YouTube.Cookies") {
            args.push("--cookies".into());
            args.push(cookies);
        }
        args
    }

    /// yt-dlp を実行する。yt-dlp がない、または起動できなかったときは None。
    ///
    /// URL などユーザーが入力した値は、オプションとして解釈されないように、必ず "--" の後ろに置くこと。
    pub async fn run_yt_dlp(&self, args: &[String], timeout: Duration) -> Option<ProcessResult> {
        self.prepare_yt_dlp().await;
        let Some(yt_dlp) = self.yt_dlp() else {
            tracing::warn!("[Tools] yt-dlp が見つかりません。");
            return None;
        };
        let mut command = vec![yt_dlp.to_string_lossy().into_owned()];
        command.extend(self.yt_dlp_common_args());
        command.extend(args.iter().cloned());
        run_process(&command, timeout).await
    }

    /// yt-dlp を実行する前に呼ぶ。前回の確認から 1 日経っていれば、新しいバージョンがあるか確認し、あれば更新してから戻る。
    /// 更新に失敗しても、手元の yt-dlp があればそれを使えるように、エラーは返さない。
    pub async fn prepare_yt_dlp(&self) {
        if !self.config.get_bool("Tools.AutoUpdate", true) {
            return;
        }
        if self.config.get_nonempty("Tools.YtDlp.Path").is_some() {
            return;
        }
        if now_millis() - *self.yt_dlp_failed_at.lock() < YT_DLP_RETRY_MILLIS && self.managed_file("yt-dlp").is_file() {
            return;
        }
        let _guard = self.yt_dlp_lock.lock().await;
        if let Err(e) = self.update_yt_dlp().await {
            *self.yt_dlp_failed_at.lock() = now_millis();
            tracing::warn!("[Tools] yt-dlp の更新に失敗しました: {e:#}");
        }
    }

    async fn check_updates(&self) -> Result<()> {
        let _guard = self.update_lock.lock().await;
        if !self.config.get_bool("Tools.AutoUpdate", true) {
            return Ok(());
        }
        if self.config.get_nonempty("Tools.YtDlp.Path").is_none() {
            let _g = self.yt_dlp_lock.lock().await;
            if let Err(e) = self.update_yt_dlp().await {
                *self.yt_dlp_failed_at.lock() = now_millis();
                tracing::warn!("[Tools] yt-dlp の更新に失敗しました: {e:#}");
            }
        }
        if self.config.get_nonempty("Tools.FFmpeg.Path").is_none() {
            if let Err(e) = self.update_ffmpeg().await {
                tracing::warn!("[Tools] ffmpeg の更新に失敗しました: {e:#}");
            }
        }
        Ok(())
    }

    fn is_due(&self, checked_at_key: &str, interval_key: &str, default_days: i64) -> bool {
        let days = self.config.get_i64(interval_key, default_days).max(1);
        let checked_at = self.data.get_i64(checked_at_key, 0);
        now_millis() - checked_at >= days * DAY_MILLIS
    }

    fn save_state(&self, version_key: &str, version: &str, checked_at_key: &str) {
        self.data.set(version_key, version);
        self.data.set(checked_at_key, now_millis());
        self.data.save_if_dirty();
    }

    async fn update_yt_dlp(&self) -> Result<()> {
        let Some(asset_name) = yt_dlp_asset_name() else {
            tracing::info!("[Tools] この環境 ({} / {}) 用の yt-dlp はないため、PATH にある yt-dlp を使います。", std::env::consts::OS, std::env::consts::ARCH);
            return Ok(());
        };
        // 別の OS / CPU 用の yt-dlp が残っている場合は、すぐに入れ替える
        let target = self.managed_file("yt-dlp");
        let same_asset = asset_name == self.data.get_string_or("Tools.YtDlp.Asset", "");
        if target.is_file() && same_asset && !self.is_due("Tools.YtDlp.CheckedAt", "Tools.YtDlp.UpdateIntervalDays", 1) {
            return Ok(());
        }
        let release = self.get_release(YT_DLP_RELEASE).await?;
        let version = release["tag_name"].as_str().unwrap_or("").to_string();
        let asset = Self::assets(&release).into_iter().find(|a| a.name == asset_name).ok_or_else(|| anyhow!("リリースに {asset_name} がありません。"))?;
        if target.is_file() && same_asset && version == self.data.get_string_or("Tools.YtDlp.Version", "") {
            self.save_state("Tools.YtDlp.Version", &version, "Tools.YtDlp.CheckedAt");
            return Ok(());
        }
        tracing::info!("[Tools] yt-dlp {version} ({asset_name}) をダウンロードしています...");
        std::fs::create_dir_all(FOLDER)?;
        let temp = Path::new(FOLDER).join("yt-dlp.download");
        let result = async {
            self.download(&asset, &temp).await?;
            install(&temp, &target)
        }
        .await;
        let _ = std::fs::remove_file(&temp);
        result?;
        self.data.set("Tools.YtDlp.Asset", asset_name);
        self.save_state("Tools.YtDlp.Version", &version, "Tools.YtDlp.CheckedAt");
        tracing::info!("[Tools] yt-dlp を {version} ({asset_name}) に更新しました。");
        Ok(())
    }

    async fn update_ffmpeg(&self) -> Result<()> {
        let (os, arch) = os_arch();
        let platform = match (os, arch) {
            ("windows", "x86_64") => "win64",
            ("windows", "aarch64") => "winarm64",
            ("linux", "x86_64") => "linux64",
            ("linux", "aarch64") => "linuxarm64",
            // macOS 用のビルドはない
            _ => return Ok(()),
        };
        let ffmpeg = self.managed_file("ffmpeg");
        let ffprobe = self.managed_file("ffprobe");
        let installed = ffmpeg.is_file() && ffprobe.is_file();
        if installed && !self.is_due("Tools.FFmpeg.CheckedAt", "Tools.FFmpeg.UpdateIntervalDays", 30) {
            return Ok(());
        }
        let release = self.get_release(FFMPEG_RELEASE).await?;
        let asset = select_ffmpeg_asset(Self::assets(&release), platform).ok_or_else(|| anyhow!("リリースに {platform} 用の ffmpeg がありません。"))?;
        // 同じ名前のまま毎日ビルドし直されるので、更新日時も含めて比べる
        let version = format!("{}@{}", asset.name, asset.updated_at);
        if installed && version == self.data.get_string_or("Tools.FFmpeg.Version", "") {
            self.save_state("Tools.FFmpeg.Version", &version, "Tools.FFmpeg.CheckedAt");
            return Ok(());
        }
        tracing::info!("[Tools] ffmpeg ({}) をダウンロードしています...", asset.name);
        std::fs::create_dir_all(FOLDER)?;
        let archive = Path::new(FOLDER).join("ffmpeg.download");
        let new_ffmpeg = Path::new(FOLDER).join("ffmpeg.new");
        let new_ffprobe = Path::new(FOLDER).join("ffprobe.new");
        let result: Result<()> = async {
            self.download(&asset, &archive).await?;
            // アーカイブの中の bin/ffmpeg と bin/ffprobe だけを取り出す
            let mut wanted: HashMap<String, PathBuf> = HashMap::new();
            wanted.insert(format!("bin/{}", executable("ffmpeg")), new_ffmpeg.clone());
            wanted.insert(format!("bin/{}", executable("ffprobe")), new_ffprobe.clone());
            let archive_path = archive.clone();
            let is_zip = asset.name.ends_with(".zip");
            let wanted_clone = wanted.clone();
            let extracted = tokio::task::spawn_blocking(move || if is_zip { extract_zip(&archive_path, &wanted_clone) } else { extract_tar_xz(&archive_path, &wanted_clone) }).await??;
            if extracted != wanted.len() {
                bail!("アーカイブに ffmpeg / ffprobe が入っていません。");
            }
            install(&new_ffmpeg, &ffmpeg)?;
            install(&new_ffprobe, &ffprobe)?;
            Ok(())
        }
        .await;
        let _ = std::fs::remove_file(&archive);
        let _ = std::fs::remove_file(&new_ffmpeg);
        let _ = std::fs::remove_file(&new_ffprobe);
        result?;
        self.save_state("Tools.FFmpeg.Version", &version, "Tools.FFmpeg.CheckedAt");
        tracing::info!("[Tools] ffmpeg を {} に更新しました。", asset.name);
        Ok(())
    }

    async fn get_release(&self, url: &str) -> Result<Json> {
        let response = self
            .client
            .get(url)
            .timeout(Duration::from_secs(30))
            .header("Accept", "application/vnd.github+json")
            .send()
            .await?;
        if !response.status().is_success() {
            bail!("GitHub API が HTTP {} を返しました。", response.status().as_u16());
        }
        Ok(response.json().await?)
    }

    pub(crate) fn assets(release: &Json) -> Vec<Asset> {
        release["assets"]
            .as_array()
            .map(|assets| {
                assets
                    .iter()
                    .filter_map(|a| {
                        let name = a["name"].as_str()?.to_string();
                        let url = a["browser_download_url"].as_str()?.to_string();
                        let sha256 = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(str::to_string);
                        Some(Asset { name, url, sha256, updated_at: a["updated_at"].as_str().unwrap_or("").to_string() })
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// asset を output に保存する。SHA-256 が一致しなければエラー。
    async fn download(&self, asset: &Asset, output: &Path) -> Result<()> {
        download_asset(&self.client, asset, output, DOWNLOAD_PREFIX).await
    }
}

/// asset を output に保存する。`prefix` で始まらないダウンロード元と、SHA-256 が一致しないファイルはエラー。
pub(crate) async fn download_asset(client: &reqwest::Client, asset: &Asset, output: &Path, prefix: &str) -> Result<()> {
    if !asset.url.starts_with(prefix) {
        bail!("想定していないダウンロード元です: {}", asset.url);
    }
    let expected = asset.sha256.clone().ok_or_else(|| anyhow!("{} の SHA-256 を取得できませんでした。", asset.name))?;
    let response = client.get(&asset.url).timeout(Duration::from_secs(30 * 60)).send().await?;
    if !response.status().is_success() {
        bail!("ダウンロードに失敗しました。(HTTP {})", response.status().as_u16());
    }
    let mut file = tokio::fs::File::create(output).await?;
    let mut hasher = Sha256::new();
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        hasher.update(&chunk);
        file.write_all(&chunk).await?;
    }
    file.flush().await?;
    drop(file);
    let actual = hex::encode(hasher.finalize());
    if !actual.eq_ignore_ascii_case(&expected) {
        let _ = tokio::fs::remove_file(output).await;
        bail!("{} の SHA-256 が一致しません。", asset.name);
    }
    Ok(())
}

/// source を実行できる状態にして、target に置き換える。
fn install(source: &Path, target: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(source, std::fs::Permissions::from_mode(0o755))?;
    }
    std::fs::rename(source, target).with_context(|| format!("{} を置き換えられませんでした", target.display()))
}

/// 安定版 (ffmpeg-n9.0-latest-... など) のうち一番新しいものを選ぶ。なければ master のビルドを選ぶ。
fn select_ffmpeg_asset(assets: Vec<Asset>, platform: &str) -> Option<Asset> {
    let re = Regex::new(r"^ffmpeg-n(\d+)\.(\d+)-latest-(.+)-gpl-\d+\.\d+\.(zip|tar\.xz)$").unwrap();
    let mut best: Option<(u32, u32, usize)> = None;
    for (i, asset) in assets.iter().enumerate() {
        let Some(caps) = re.captures(&asset.name) else { continue };
        if &caps[3] != platform {
            continue;
        }
        let (Ok(major), Ok(minor)) = (caps[1].parse::<u32>(), caps[2].parse::<u32>()) else { continue };
        if best.map(|(a, b, _)| (major, minor) > (a, b)).unwrap_or(true) {
            best = Some((major, minor, i));
        }
    }
    if let Some((_, _, i)) = best {
        return assets.into_iter().nth(i);
    }
    let zip = format!("ffmpeg-master-latest-{platform}-gpl.zip");
    let xz = format!("ffmpeg-master-latest-{platform}-gpl.tar.xz");
    assets.into_iter().find(|a| a.name == zip || a.name == xz)
}

fn match_entry<'a>(entry_name: &str, wanted: &'a HashMap<String, PathBuf>) -> Option<&'a PathBuf> {
    let name = entry_name.replace('\\', "/");
    wanted.iter().find(|(key, _)| name == **key || name.ends_with(&format!("/{key}"))).map(|(_, v)| v)
}

fn copy_limited(input: &mut impl Read, output: &Path, limit: u64) -> Result<()> {
    let mut out = std::fs::File::create(output)?;
    let copied = std::io::copy(&mut input.take(limit + 1), &mut out)?;
    if copied > limit {
        bail!("ファイルが大きすぎます: {}", output.display());
    }
    Ok(())
}

fn extract_zip(archive: &Path, wanted: &HashMap<String, PathBuf>) -> Result<usize> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(archive)?)?;
    let mut extracted = 0;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name()?.into_owned();
        if let Some(output) = match_entry(&name, wanted) {
            copy_limited(&mut entry, output, MAX_EXTRACT_SIZE)?;
            extracted += 1;
        }
    }
    Ok(extracted)
}

fn extract_tar_xz(archive: &Path, wanted: &HashMap<String, PathBuf>) -> Result<usize> {
    let decoder = xz2::read::XzDecoder::new(std::io::BufReader::new(std::fs::File::open(archive)?));
    let mut tar = tar::Archive::new(decoder);
    let mut extracted = 0;
    for entry in tar.entries()? {
        let mut entry = entry?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let name = entry.path()?.to_string_lossy().into_owned();
        if let Some(output) = match_entry(&name, wanted) {
            copy_limited(&mut entry, output, MAX_EXTRACT_SIZE)?;
            extracted += 1;
        }
    }
    Ok(extracted)
}
