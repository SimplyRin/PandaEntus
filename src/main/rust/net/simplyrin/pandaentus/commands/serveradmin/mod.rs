//! サーバー管理者向けのコマンド (自動チャンネル管理・通話ログなど)。

use crate::classes::panda_message_event::Ctx;
use serenity::all::*;

pub mod add_voice_channel_command;
pub mod channel_management_command;
pub mod default_channel_name_command;
pub mod init_command;
pub mod voice_only_chat_command;
pub mod voice_text_channel_command;
pub mod voice_time_log_command;

pub(crate) fn embed(color: u32, text: impl Into<String>) -> CreateEmbed {
    CreateEmbed::new().colour(Colour::new(color)).description(text)
}

/// 設定の true/false を入れ替えて、新しい値を返す
pub(crate) fn toggle(ctx: &Ctx, path: &str) -> bool {
    let value = !ctx.app.data.get_bool(path, false);
    ctx.app.data.set(path, value);
    ctx.app.data.save_if_dirty();
    value
}
