//! Bot 自身のアップデート。GitHub の Pre-release から、この環境用の実行ファイルを取得して置き換える。
//! `!update` と、毎日の自動アップデート ([`super::auto_updater`]) から使う。

use crate::tools::external_tools::{download_asset, Asset, Tools};
use crate::utils::version::BUILD_NUMBER;
use anyhow::{anyhow, bail, Context, Result};
use std::path::PathBuf;
use std::time::Duration;

pub const RELEASES_URL: &str = "https://github.com/SimplyRin/PandaEntus/releases";
const RELEASES_API: &str = "https://api.github.com/repos/SimplyRin/PandaEntus/releases?per_page=10";
const DOWNLOAD_PREFIX: &str = "https://github.com/SimplyRin/PandaEntus/";

/// GitHub Actions でビルドしたものではない (ビルド番号がない) ので、アップデートできない
pub fn is_dev_build() -> bool {
    BUILD_NUMBER.is_empty()
}

/// この環境用の実行ファイルの、リリースでの名前 (例: `pandaentus-linux-x86_64`)
pub fn asset_name() -> String {
    let extension = if cfg!(windows) { ".exe" } else { "" };
    format!("pandaentus-{}-{}{extension}", std::env::consts::OS, std::env::consts::ARCH)
}

pub struct Release {
    /// タグの番号 (v123 の 123)
    pub number: String,
    pub url: String,
    asset: Option<Asset>,
}

impl Release {
    /// この環境用の実行ファイルが添付されているか
    pub fn has_asset(&self) -> bool {
        self.asset.is_some()
    }
}

/// 使用中のバージョンとの比較
#[derive(Debug, PartialEq, Eq)]
pub enum Status {
    /// 同じ
    Same,
    /// リリースの方が古い (古いものに戻さない)
    Older,
    /// 更新できる
    Newer,
}

pub fn compare(latest: &str) -> Status {
    compare_with(BUILD_NUMBER, latest)
}

fn compare_with(current: &str, latest: &str) -> Status {
    if latest.eq_ignore_ascii_case(current) {
        return Status::Same;
    }
    match (current.parse::<u64>(), latest.parse::<u64>()) {
        (Ok(current), Ok(latest)) if latest < current => Status::Older,
        _ => Status::Newer,
    }
}

/// Pre-release も含めた、最新のリリース (draft は対象外)
pub async fn latest_release(client: &reqwest::Client) -> Result<Release> {
    let response = client.get(RELEASES_API).timeout(Duration::from_secs(30)).header("Accept", "application/vnd.github+json").send().await?;
    if !response.status().is_success() {
        bail!("GitHub API が HTTP {} を返しました。", response.status().as_u16());
    }
    let releases: Vec<serde_json::Value> = response.json().await?;
    // 作成日時の新しい順に返るので、draft でない最初のものが最新
    let release = releases.into_iter().find(|r| r["draft"].as_bool() != Some(true)).ok_or_else(|| anyhow!("リリースがありません。"))?;
    let name = asset_name();
    Ok(Release {
        number: release["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string(),
        url: release["html_url"].as_str().unwrap_or(RELEASES_URL).to_string(),
        asset: Tools::assets(&release).into_iter().find(|a| a.name == name),
    })
}

/// 新しい実行ファイルをダウンロードして、実行中のファイルと置き換える。
/// 置き換えられたときは None。Windows では実行中のファイルを置き換えられないので、`pandaentus.exe.new` に保存して、そのパスを返す
/// (start.bat が、次の起動のときに置き換える)。
pub async fn install(client: &reqwest::Client, release: &Release) -> Result<Option<PathBuf>> {
    let asset = release.asset.as_ref().ok_or_else(|| anyhow!("リリース (v{}) に {} が添付されていません。", release.number, asset_name()))?;
    let exe = std::env::current_exe().context("実行中のファイルを特定できません")?;
    let name = exe.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // 実行ファイルと同じフォルダに保存する (同じドライブの中なら、置き換えが一度で済む)
    let download = exe.with_file_name(format!("{name}.download"));
    let result = async {
        download_asset(client, asset, &download, DOWNLOAD_PREFIX).await?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&download, std::fs::Permissions::from_mode(0o755))?;
        }
        match std::fs::rename(&download, &exe) {
            Ok(()) => Ok(None),
            Err(_) => {
                let pending = exe.with_file_name(format!("{name}.new"));
                std::fs::rename(&download, &pending).with_context(|| format!("{} に保存できませんでした", pending.display()))?;
                Ok(Some(pending))
            }
        }
    }
    .await;
    if result.is_err() {
        let _ = std::fs::remove_file(&download);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_versions() {
        assert_eq!(compare_with("230", "230"), Status::Same);
        assert_eq!(compare_with("230", "231"), Status::Newer);
        assert_eq!(compare_with("230", "229"), Status::Older);
        assert_eq!(compare_with("9", "10"), Status::Newer);
        assert_eq!(compare_with("abc", "10"), Status::Newer);
    }

    #[test]
    fn asset_name_has_platform() {
        assert!(asset_name().starts_with(&format!("pandaentus-{}-", std::env::consts::OS)));
    }
}
