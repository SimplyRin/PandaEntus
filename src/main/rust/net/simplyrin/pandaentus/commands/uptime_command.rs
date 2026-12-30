use crate::classes::base_command::Command;
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::{self, colors};
use async_trait::async_trait;
use chrono::{DateTime, Local};
use super::*;
use crate::classes::panda_message_event::arg_or_slash;

pub struct Uptime;

#[async_trait]
impl Command for Uptime {
    fn command(&self) -> &'static str {
        "!uptime"
    }
    fn description(&self) -> Option<&'static str> {
        Some("Bot の起動時間を確認")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("uptime").description("Bot の起動時間を確認").add_option(CreateCommandOption::new(CommandOptionType::User, "ユーザー", "指定したユーザーの通話時間を確認").required(false)))
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let app = &ctx.app;
        if app.config.get_bool("Disable", false) {
            ctx.error_embed("この機能は現在一時的に無効にされています。").await;
            return;
        }
        let arguments = arg_or_slash(ctx, args, "ユーザー", "!uptime");
        if arguments.len() > 1 {
            let id = util::parse_user_id(&arguments[1]).unwrap_or(ctx.user.id.get());
            let in_voice = ctx.sctx.cache.guild(ctx.guild_id).map(|g| g.voice_states.get(&UserId::new(id)).and_then(|v| v.channel_id).is_some()).unwrap_or(false);
            if !in_voice || !app.time_manager.is_joined(id) {
                ctx.error_embed("このユーザーは現在通話していません。").await;
                return;
            }
            let embed = CreateEmbed::new()
                .colour(Colour::new(colors::GREEN))
                .author(CreateEmbedAuthor::new(&ctx.member_name).url(ctx.user.face()).icon_url(ctx.user.face()))
                .field("参加時間", app.time_manager.joined_time(id), true)
                .field("通話時間", app.time_manager.current_time(id), true);
            ctx.say_embed(embed).await;
            return;
        }
        let created = ctx.sctx.cache.guild(ctx.guild_id).and_then(|g| {
            let category = crate::utils::guildx::voice_category(&g)?;
            let channels = crate::utils::guildx::category_voice_channels(&g, category);
            // General-2 チャンネルの作成日時
            channels.get(1).map(|c| c.id.created_at())
        });
        let Some(created) = created else {
            ctx.say_embed(CreateEmbed::new().description("現在通話していません。").colour(Colour::new(colors::GREEN))).await;
            return;
        };
        let time = DateTime::from_timestamp(created.unix_timestamp(), 0).unwrap_or_default().with_timezone(&Local);
        ctx.say_embed(CreateEmbed::new().colour(Colour::new(colors::GREEN)).field("グループ合計通話時間", util::uptime_text(time), false)).await;
    }
}
