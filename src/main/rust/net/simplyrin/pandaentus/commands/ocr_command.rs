use crate::classes::base_command::Command;
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::{self, BOT_USER_AGENT};
use async_trait::async_trait;
use serenity::all::*;
use std::path::PathBuf;
use std::time::Duration;

pub struct Ocr;

#[async_trait]
impl Command for Ocr {
    fn command(&self) -> &'static str {
        "!ocr"
    }
    fn description(&self) -> Option<&'static str> {
        Some("画像から文字を解析")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("ocr").description("画像から文字を解析").add_option(CreateCommandOption::new(CommandOptionType::String, "言語", "jpn, eng").required(false)))
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let requested = if ctx.is_slash() { ctx.slash_option("言語") } else { args.get(1).cloned() };
        let language = requested.map(|s| s.to_lowercase()).filter(|s| s == "jpn" || s == "eng").unwrap_or_else(|| "jpn".into());
        let attachments = ctx.message.as_ref().map(|m| m.attachments.clone()).unwrap_or_default();
        if attachments.is_empty() {
            ctx.say("画像ファイルを付けてもう一度実行してください。").await;
            return;
        }
        for attachment in attachments {
            let extension = attachment.filename.rsplit_once('.').map(|(_, e)| e.to_lowercase());
            let Some(extension) = extension.filter(|e| e == "jpg" || e == "png" || e == "jpeg") else {
                ctx.say(".JPG, .PNG のみ対応しています。").await;
                continue;
            };
            let folder = PathBuf::from("ocr");
            let _ = std::fs::create_dir_all(&folder);
            let file = folder.join(format!("{}.{extension}", util::short_id()));
            let result = ocr_one(ctx, &attachment.url, &file, &language).await;
            let _ = std::fs::remove_file(&file);
            match result {
                Ok(text) => {
                    ctx.say(format!("```{text}```")).await;
                }
                Err(OcrError::Unavailable) => {
                    ctx.say("このサーバーでは OCR を使用できません。(tesseract がインストールされていません)").await;
                }
                Err(OcrError::Failed) => {
                    ctx.say("解析に失敗しました。").await;
                }
            }
        }
    }
}

enum OcrError {
    Unavailable,
    Failed,
}

async fn ocr_one(ctx: &Ctx, url: &str, file: &PathBuf, language: &str) -> Result<String, OcrError> {
    let bytes = async {
        let r = ctx.app.http_client.get(url).header("user-agent", BOT_USER_AGENT).timeout(Duration::from_secs(30)).send().await.ok()?;
        r.error_for_status().ok()?.bytes().await.ok()
    }
    .await
    .ok_or(OcrError::Failed)?;
    std::fs::write(file, &bytes).map_err(|_| OcrError::Failed)?;
    let tesseract = util::find_on_path("tesseract").ok_or(OcrError::Unavailable)?;
    let mut command = vec![tesseract.to_string_lossy().into_owned(), file.to_string_lossy().into_owned(), "stdout".into(), "-l".into(), language.into()];
    let tessdata = PathBuf::from("tessdata");
    if tessdata.is_dir() {
        command.push("--tessdata-dir".into());
        command.push(tessdata.canonicalize().unwrap_or(tessdata).to_string_lossy().into_owned());
    }
    let result = util::run_process(&command, Duration::from_secs(120)).await.ok_or(OcrError::Unavailable)?;
    if !result.success() {
        tracing::warn!("[OCR] {}", result.describe_failure());
        return Err(OcrError::Failed);
    }
    Ok(result.stdout.join("\n").trim_end().to_string())
}
