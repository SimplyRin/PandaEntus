use crate::classes::base_command::{Command, Permission};
use crate::classes::panda_message_event::Ctx;
use crate::tools::updater;
use crate::utils::version::BUILD_NUMBER;
use async_trait::async_trait;

pub struct Update;

#[async_trait]
impl Command for Update {
    fn command(&self) -> &'static str {
        "!update"
    }
    fn description(&self) -> Option<&'static str> {
        Some("PandaEntus のアップデートを確認し、最新バージョンにアップデートします。")
    }
    fn permission(&self) -> Permission {
        Permission::BotOwner
    }
    fn dm(&self) -> bool {
        true
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        if updater::is_dev_build() {
            ctx.say(format!("開発者ビルドを使用しているため、アップデートを確認できません。\n{}", updater::RELEASES_URL)).await;
            return;
        }
        let release = match updater::latest_release(&ctx.app.http_client).await {
            Ok(release) => release,
            Err(e) => {
                tracing::warn!("[Update] {e}");
                ctx.say("アップデートの確認に失敗しました。").await;
                return;
            }
        };
        match updater::compare(&release.number) {
            updater::Status::Same => {
                ctx.say(format!("最新の PandaEntus 🐼 を利用しています。\n{}", release.url)).await;
                return;
            }
            updater::Status::Older => {
                ctx.say(format!("最新のリリース (**{}**) が使用中のバージョン (**{BUILD_NUMBER}**) より古いため、更新しません。\n{}", release.number, release.url)).await;
                return;
            }
            updater::Status::Newer => {}
        }
        if !release.has_asset() {
            ctx.say(format!("最新のリリースに {} が添付されていませんでした。\n{}", updater::asset_name(), release.url)).await;
            return;
        }

        ctx.say(format!("アップデートを確認しました。PandaEntus 🐼 を更新しています...。\n現在のバージョン: **{BUILD_NUMBER}**\n最新のバージョン: **{}**\n{}", release.number, release.url)).await;
        match updater::install(&ctx.app.http_client, &release).await {
            Ok(None) => {
                ctx.say("PandaEntus を更新しました。再起動してください。(`!restart now`)").await;
            }
            Ok(Some(pending)) => {
                let name = pending.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                ctx.say(format!("新しいバージョンを {name} に保存しました。同梱の start.bat で再起動すると、自動で置き換わります。")).await;
            }
            Err(e) => {
                tracing::warn!("[Update] {e:#}");
                ctx.say(format!("アップデートに失敗しました。({e})")).await;
            }
        }
    }
}
