//! CoeFont CLOUD のメーカーページ (<https://coefont.cloud/maker/hiroyuki>) の「ひろゆき」の声で、テキストから音声 (wav) を生成する。
//!
//! メーカーページがブラウザから呼んでいる、公開 API ではない口を使っている。そのため、仕様が予告なく変わったり、
//! アクセスを制限されたりする可能性がある。通信は config.yml の YouTube.Proxy (あれば) を経由する。

use crate::utils::config::Config;
use chrono::Utc;
use chrono_tz::Asia::Tokyo;
use parking_lot::Mutex;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

const COEFONT_ID: &str = "19d55439-312d-4a1d-a27b-28f0f31bedc5";
const VARIANT: &str = "maker-tts-v2";
const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/156.0.0.0 Safari/537.36";

/// メーカーページと同じ制限 (1 文字以上、140 文字未満)
pub const MAX_LENGTH: usize = 139;
/// 1 日あたりの使用回数 (Bot 全体)
pub const DAILY_LIMIT: i64 = 5;

const DATE_KEY: &str = "CoeFont.Usage.Date";
const COUNT_KEY: &str = "CoeFont.Usage.Count";

/// 生成に失敗した理由。ユーザーに表示する
#[derive(Debug)]
pub struct GenerateError(pub String);

impl std::fmt::Display for GenerateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

pub struct CoeFont {
    client: reqwest::Client,
    data: Arc<Config>,
    lock: Mutex<()>,
}

impl CoeFont {
    pub fn new(proxy_client: reqwest::Client, data: Arc<Config>) -> CoeFont {
        CoeFont { client: proxy_client, data, lock: Mutex::new(()) }
    }

    /// text を読み上げた音声を output (wav) に保存する
    pub async fn generate(&self, text: &str, output: &Path) -> Result<(), GenerateError> {
        let location = self.request_location(text).await?;
        self.download(&location, output).await
    }

    async fn request_location(&self, text: &str) -> Result<String, GenerateError> {
        let url = format!("https://backend.coefont.cloud/coefonts/{COEFONT_ID}/try");
        let response = self
            .client
            .post(url)
            .timeout(Duration::from_secs(60))
            .header("Content-Type", "application/json")
            .header("User-Agent", USER_AGENT)
            .header("Origin", "https://coefont.cloud")
            .header("Referer", "https://coefont.cloud/")
            .body(serde_json::json!({ "variant": VARIANT, "text": text }).to_string())
            .send()
            .await
            .map_err(|_| GenerateError("CoeFont に接続できませんでした。".into()))?;
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        let json: serde_json::Value = serde_json::from_str(&body).map_err(|_| GenerateError(format!("CoeFont の応答を読み取れませんでした。(HTTP {})", status.as_u16())))?;
        if json["message"].as_str() == Some("NG word") {
            return Err(GenerateError("文章に NG ワードが含まれているため、生成できませんでした。".into()));
        }
        let location = json["location"].as_str().unwrap_or("");
        if !status.is_success() || location.is_empty() {
            tracing::warn!("[CoeFont] 生成に失敗しました: HTTP {} {}", status.as_u16(), body.chars().take(200).collect::<String>());
            return Err(GenerateError("CoeFont が混み合っているなどで、生成に失敗しました。時間をおいて試してください。".into()));
        }
        Ok(location.to_string())
    }

    async fn download(&self, location: &str, output: &Path) -> Result<(), GenerateError> {
        let response = self
            .client
            .get(location)
            .timeout(Duration::from_secs(60))
            .header("User-Agent", USER_AGENT)
            .send()
            .await
            .map_err(|_| GenerateError("生成した音声を取得できませんでした。".into()))?;
        if !response.status().is_success() {
            return Err(GenerateError(format!("生成した音声を取得できませんでした。(HTTP {})", response.status().as_u16())));
        }
        let bytes = response.bytes().await.map_err(|_| GenerateError("生成した音声を取得できませんでした。".into()))?;
        tokio::fs::write(output, &bytes).await.map_err(|_| GenerateError("生成した音声を保存できませんでした。".into()))?;
        Ok(())
    }

    fn today() -> String {
        Utc::now().with_timezone(&Tokyo).format("%Y-%m-%d").to_string()
    }

    fn used_today(&self) -> i64 {
        if self.data.get_string_or(DATE_KEY, "") != Self::today() {
            return 0;
        }
        self.data.get_i64(COUNT_KEY, 0)
    }

    fn save(&self, count: i64) {
        self.data.set(DATE_KEY, Self::today());
        self.data.set(COUNT_KEY, count);
        self.data.save_if_dirty();
    }

    /// 使用回数を 1 回分確保する。今日の上限に達していれば false
    pub fn try_acquire(&self) -> bool {
        let _guard = self.lock.lock();
        let used = self.used_today();
        if used >= DAILY_LIMIT {
            return false;
        }
        self.save(used + 1);
        true
    }

    /// 確保した使用回数を返す。生成に失敗したときに使う。
    pub fn release(&self) {
        let _guard = self.lock.lock();
        self.save((self.used_today() - 1).max(0));
    }

    /// 今日の残り回数
    pub fn remaining(&self) -> i64 {
        let _guard = self.lock.lock();
        (DAILY_LIMIT - self.used_today()).max(0)
    }
}
