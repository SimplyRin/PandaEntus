//! Bot 全体で共有する状態。

use crate::classes::base_command::Command;
use crate::utils::config::Config;
use crate::utils::guildx;
use crate::audio::MusicManager;
use crate::utils::time_manager::{CallTimes, TimeManager};
use crate::tools::external_tools::Tools;
use crate::utils::util::STOP_EXIT_CODE;
use chrono::{DateTime, Local};
use parking_lot::Mutex;
use serenity::all::*;
use songbird::Songbird;
use std::sync::{Arc, OnceLock};

pub struct Discord {
    pub http: Arc<Http>,
    pub cache: Arc<Cache>,
}

/// 「ダウンロード」のリアクションを付けたメッセージ
#[derive(Clone)]
pub struct ReactionMessage {
    pub message_id: MessageId,
    pub channel_id: ChannelId,
    pub content: String,
    pub emoji_name: String,
}

pub struct App {
    pub token: String,
    pub config: Arc<Config>,
    pub data: Arc<Config>,
    pub activity: Arc<Config>,
    pub pool: Arc<Config>,
    pub startup: DateTime<Local>,
    pub http_client: reqwest::Client,
    /// YouTube.Proxy (あれば) を経由する HTTP クライアント
    pub proxy_client: reqwest::Client,
    pub songbird: Arc<Songbird>,
    pub discord: OnceLock<Discord>,
    pub tools: Arc<Tools>,
    pub music: MusicManager,
    pub time_manager: TimeManager,
    pub call_times: CallTimes,
    pub reaction_messages: Mutex<Vec<ReactionMessage>>,
    pub commands: OnceLock<Vec<Arc<dyn Command>>>,
    pub game: crate::gamemanager::Games,
    pub vc_names: crate::gamemanager::voice_channel_name_manager::VcNames,
    pub tts: crate::tts::TtsManager,
    pub coefont: crate::coefont::CoeFont,
    pub activity_games: dashmap::DashMap<String, Vec<String>>,
}

impl App {
    pub fn http(&self) -> &Arc<Http> {
        &self.discord.get().expect("discord not attached").http
    }

    pub fn cache(&self) -> &Arc<Cache> {
        &self.discord.get().expect("discord not attached").cache
    }

    pub fn bot_id(&self) -> UserId {
        guildx::bot_id(self.cache())
    }

    /// Bot が参加しているボイスチャンネル
    pub fn bot_voice_channel(&self, guild: GuildId) -> Option<ChannelId> {
        guildx::voice_channel_of(self.cache(), guild, self.bot_id())
    }

    /// Bot が参加しているボイスチャンネルに、Bot 以外のユーザーがいるか
    pub fn voice_has_humans(&self, guild: GuildId) -> bool {
        let Some(channel) = self.bot_voice_channel(guild) else { return false };
        self.cache().guild(guild).map(|g| guildx::has_humans(&g, channel)).unwrap_or(false)
    }

    pub fn bot_owners(&self) -> Vec<String> {
        self.config.get_string_list("BotOwnerList")
    }

    pub fn is_bot_owner(&self, user: UserId) -> bool {
        let owners = self.bot_owners();
        if owners.is_empty() {
            tracing::warn!("Admin-ID が設定されていません。config.yml の BotOwnerList を設定してください。");
            return false;
        }
        owners.iter().any(|id| id == &user.get().to_string())
    }

    pub fn save_all(&self) {
        self.config.save_if_dirty();
        self.data.save_if_dirty();
        self.activity.save_if_dirty();
        self.pool.save_if_dirty();
    }

    /// 設定を保存して、終了する
    pub fn exit(&self, code: i32) -> ! {
        self.tts.prepare_shutdown();
        self.save_all();
        tracing::info!("Config ファイルを保存しました。");
        std::process::exit(code)
    }

    pub fn stop(&self) -> ! {
        self.exit(STOP_EXIT_CODE)
    }

    /// Bot オーナー全員の DM にメッセージを送る。送れなかった相手がいても、残りには送る
    pub async fn notify_bot_owners(&self, message: &str) {
        for id in self.bot_owners() {
            let Ok(id) = id.parse::<u64>() else { continue };
            let result: Result<(), serenity::Error> = async {
                let channel = UserId::new(id).create_dm_channel(self.http()).await?;
                channel.id.say(self.http(), message).await?;
                Ok(())
            }
            .await;
            if let Err(e) = result {
                tracing::warn!("[Notify] Bot オーナー ({id}) の DM に送れませんでした: {e}");
            }
        }
    }

    /// エラーの内容を Bot オーナーの DM にファイルで送る
    pub async fn post_error(&self, error: &str) {
        for id in self.bot_owners() {
            let Ok(id) = id.parse::<u64>() else { continue };
            let result: Result<(), serenity::Error> = async {
                let channel = UserId::new(id).create_dm_channel(self.http()).await?;
                channel.id.send_message(self.http(), CreateMessage::new().add_file(CreateAttachment::bytes(error.as_bytes().to_vec(), "error.txt"))).await?;
                Ok(())
            }
            .await;
            if let Err(e) = result {
                tracing::warn!("[Notify] エラーを Bot オーナー ({id}) に送れませんでした: {e}");
            }
        }
    }

    /// ボイスチャンネルに参加する。すでに参加している場合は移動する。
    pub async fn join_voice(&self, guild: GuildId, channel: ChannelId, deafen: bool) -> Result<(), songbird::error::JoinError> {
        let call = self.songbird.join(guild, channel).await?;
        if deafen {
            call.lock().await.deafen(true).await?;
        }
        Ok(())
    }

    pub async fn leave_voice(&self, guild: GuildId) {
        let _ = self.songbird.remove(guild).await;
    }

    /// 通話に Bot しかいなければ退出する。`!forceloop` が有効な間は残る。
    pub async fn leave_if_alone(self: &Arc<Self>, guild: GuildId) {
        if self.bot_voice_channel(guild).is_none() || self.voice_has_humans(guild) || self.music.is_force_loop(guild).await {
            return;
        }
        tracing::info!("[{}] 通話に誰もいなくなったため、退出します", guild.get());
        self.music.reset(guild).await;
        crate::audio::update_voice_status(self, guild, None, crate::audio::TrackStatus::End).await;
        // ステータスの更新を待つ間に、誰かが戻ってきたとき
        if self.voice_has_humans(guild) {
            return;
        }
        self.leave_voice(guild).await;
    }

    pub fn command_names(&self, group: crate::classes::base_command::Group) -> Vec<Arc<dyn Command>> {
        self.commands.get().map(|v| v.iter().filter(|c| c.group() == group).cloned().collect()).unwrap_or_default()
    }

}
