//! テキストチャンネルの発言を、Bot が参加しているボイスチャンネルで読み上げる。
//!
//! - `!ps` を実行したテキストチャンネルが読み上げの対象になる (サーバーごとに 1 チャンネル)。もう一度実行すると停止する。
//! - 通話に参加していなくても、そのテキストチャンネルの発言は読み上げる。
//! - ユーザーごとに声 (種類・ピッチ・速さ) が変わる。[`TtsVoice`] を参照。
//!
//! テキストの整形・声の決定・音声の生成は [tts-rs](https://github.com/SimplyRin/tts-rs) が行う。
//!
//! config.yml の設定 (省略可):
//! ```yaml
//! OpenJTalk:
//!   Binary: open_jtalk
//!   Dictionary: /var/lib/mecab/dic/open-jtalk/naist-jdic
//!   VoiceDirectories:        # この中の *.htsvoice を全て声として使う
//!     - voices
//!   Charset: UTF-8           # Windows 用の Shift_JIS の辞書を使うときは Shift_JIS
//! ```

pub mod dict;
mod hv;
mod kv;
mod ps;
pub mod coefont;

use crate::app::App;
use crate::command::Command;
use crate::config::Config;
use crate::music::TTS_FOLDER;
use dashmap::DashMap;
use serenity::all::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::mpsc;
use tts_rs::{text, OpenJTalk, OpenJTalkOptions, TtsVoice};

/// config.yml の `OpenJTalk` の設定から、Open JTalk を用意する
fn open_jtalk_from_config(config: &Config) -> OpenJTalk {
    OpenJTalk::new(OpenJTalkOptions {
        binary: config.get_nonempty("OpenJTalk.Binary"),
        dictionary: config.get_nonempty("OpenJTalk.Dictionary"),
        voice_directories: config.get_string_list("OpenJTalk.VoiceDirectories"),
        charset: config.get_nonempty("OpenJTalk.Charset"),
    })
}

/// 音声の生成待ち、再生待ちの上限。これを超えるほど発言が溜まったときは、新しい発言を読み上げない
const MAX_PENDING: usize = 10;
/// 読み上げ中のサーバーを data.yml に保存するキー。Bot を再起動したあとに、読み上げを再開するために使う
const SESSIONS_KEY: &str = "Tts.Sessions";

/// 読み上げの状態 (サーバーごと)
#[derive(Clone, Copy)]
pub struct Session {
    pub text_channel: ChannelId,
}

struct Job {
    guild: GuildId,
    text: String,
    voice: TtsVoice,
}

pub struct TtsManager {
    pub open_jtalk: OpenJTalk,
    sessions: DashMap<GuildId, Session>,
    // Bot の終了処理中は、切断されても読み上げを終了した扱いにしない (次の起動で再開するため)
    closing: AtomicBool,
    tx: mpsc::Sender<Job>,
    rx: parking_lot::Mutex<Option<mpsc::Receiver<Job>>>,
}

impl TtsManager {
    pub fn new(config: &Config) -> TtsManager {
        let (tx, rx) = mpsc::channel(MAX_PENDING);
        TtsManager { open_jtalk: open_jtalk_from_config(config), sessions: DashMap::new(), closing: AtomicBool::new(false), tx, rx: parking_lot::Mutex::new(Some(rx)) }
    }

    /// 発言の順番どおりに読み上げるため、音声の生成は 1 つのタスクで順に行う
    pub fn start_worker(&self, app: Arc<App>) {
        let Some(mut rx) = self.rx.lock().take() else { return };
        tokio::spawn(async move {
            while let Some(job) = rx.recv().await {
                app.tts.synthesize_and_play(&app, job).await;
            }
        });
    }

    pub fn get_session(&self, guild: GuildId) -> Option<Session> {
        self.sessions.get(&guild).map(|s| *s)
    }

    pub fn prepare_shutdown(&self) {
        self.closing.store(true, Ordering::SeqCst);
    }

    /// Bot がボイスチャンネルに参加していなければ、voice_channel に参加する。
    pub async fn connect(&self, app: &Arc<App>, guild: GuildId, voice_channel: ChannelId) {
        if app.bot_voice_channel(guild).is_none() {
            if let Err(e) = app.join_voice(guild, voice_channel, true).await {
                tracing::warn!("[TTS] ボイスチャンネルに参加できませんでした: {e}");
            }
        }
    }

    /// 読み上げを開始する。Bot がボイスチャンネルに参加していなければ、voice_channel に参加する。
    pub async fn start(&self, app: &Arc<App>, guild: GuildId, text_channel: ChannelId, voice_channel: ChannelId) {
        self.connect(app, guild, voice_channel).await;
        self.sessions.insert(guild, Session { text_channel });
        self.save_session(&app.data, guild, text_channel, voice_channel);
    }

    /// 読み上げを停止する。音楽を再生していなければ、ボイスチャンネルからも切断する。
    pub async fn stop(&self, app: &Arc<App>, guild: GuildId) {
        self.remove_session(&app.data, guild);
        app.music.tts_clear(guild).await;
        if !app.music.is_playing(guild).await {
            app.leave_voice(guild).await;
        }
    }

    pub async fn on_message(&self, app: &Arc<App>, sctx: &Context, msg: &Message) {
        if msg.webhook_id.is_some() || msg.author.bot {
            return;
        }
        let Some(guild) = msg.guild_id else { return };
        let Some(session) = self.get_session(guild) else { return };
        if session.text_channel != msg.channel_id {
            return;
        }
        if text::should_skip(&msg.content) {
            return;
        }
        // Bot が切断されていたら、読み上げは終了している
        if app.bot_voice_channel(guild).is_none() {
            self.remove_session(&app.data, guild);
            return;
        }
        let content = dict::apply(&msg.content_safe(&sctx.cache), &dict::entries(app, guild));
        let Some(text) = text::normalize(&content) else { return };
        let Some(voice) = TtsVoice::for_user(msg.author.id.get(), self.open_jtalk.voices()) else { return };
        // 溜まりすぎたら新しい発言は捨てる
        let _ = self.tx.try_send(Job { guild, text, voice });
    }

    /// 通話から誰もいなくなったら、読み上げを終了する。
    pub async fn on_voice_update(&self, app: &Arc<App>, guild: GuildId, channel_left: Option<ChannelId>) {
        if !self.sessions.contains_key(&guild) {
            return;
        }
        let Some(bot_channel) = app.bot_voice_channel(guild) else { return };
        if channel_left == Some(bot_channel) && !app.voice_has_humans(guild) {
            tracing::info!("[{}] 通話に誰もいなくなったため、読み上げを終了します", guild.get());
            self.stop(app, guild).await;
        }
    }

    /// 再起動の前に読み上げていたサーバーに再接続して、読み上げを再開する。起動が終わったあとに 1 回だけ呼ぶ。
    /// ボイスチャンネルに誰もいない、チャンネルが消えているなどのときは、再開せずに保存した状態も消す。
    pub async fn restore_sessions(&self, app: &Arc<App>) {
        for key in app.data.keys(SESSIONS_KEY) {
            let Ok(guild) = key.parse::<u64>() else { continue };
            self.restore_session(app, GuildId::new(guild)).await;
        }
    }

    async fn restore_session(&self, app: &Arc<App>, guild: GuildId) {
        let text_channel = app.data.get_i64(&format!("{SESSIONS_KEY}.{}.TextChannel", guild.get()), 0) as u64;
        let voice_channel = app.data.get_i64(&format!("{SESSIONS_KEY}.{}.VoiceChannel", guild.get()), 0) as u64;
        let (Some(text_channel), Some(voice_channel)) = (crate::util::channel_id(text_channel), crate::util::channel_id(voice_channel)) else {
            self.remove_session(&app.data, guild);
            return;
        };
        let state = app.cache().guild(guild).map(|g| {
            (
                g.name.clone(),
                g.channels.get(&voice_channel).map(|c| c.name.clone()),
                crate::guildx::has_humans(&g, voice_channel),
                crate::guildx::self_has_permission(&g, app.bot_id(), voice_channel, Permissions::CONNECT),
            )
        });
        let Some((guild_name, Some(channel_name), has_humans, can_connect)) = state else {
            tracing::info!("[TTS] 読み上げを再開できません (サーバーまたはボイスチャンネルが見つかりません): {}", guild.get());
            self.remove_session(&app.data, guild);
            return;
        };
        if !has_humans {
            tracing::info!("[{guild_name}@{}] 通話に誰もいないため、読み上げを再開しません", guild.get());
            self.remove_session(&app.data, guild);
            return;
        }
        if !self.open_jtalk.is_ready().await || !can_connect {
            tracing::info!("[{guild_name}@{}] 読み上げを再開できません (Open JTalk の未設定、または接続の権限がありません)", guild.get());
            self.remove_session(&app.data, guild);
            return;
        }
        self.start(app, guild, text_channel, voice_channel).await;
        tracing::info!("[{guild_name}@{}] 再起動前の読み上げを再開しました: {channel_name}", guild.get());
        if let Err(e) = text_channel.say(app.http(), "🔊 再起動したため、読み上げに再接続しました。(!ps で停止)").await {
            tracing::warn!("[TTS] {e}");
        }
    }

    fn save_session(&self, data: &Config, guild: GuildId, text_channel: ChannelId, voice_channel: ChannelId) {
        data.set(&format!("{SESSIONS_KEY}.{}.TextChannel", guild.get()), text_channel.get() as i64);
        data.set(&format!("{SESSIONS_KEY}.{}.VoiceChannel", guild.get()), voice_channel.get() as i64);
        data.save_if_dirty();
    }

    fn remove_session(&self, data: &Config, guild: GuildId) {
        self.sessions.remove(&guild);
        if self.closing.load(Ordering::SeqCst) {
            return;
        }
        let path = format!("{SESSIONS_KEY}.{}", guild.get());
        if data.contains(&path) {
            data.remove(&path);
            data.save_if_dirty();
        }
    }

    async fn synthesize_and_play(&self, app: &Arc<App>, job: Job) {
        if app.music.tts_pending(job.guild).await >= MAX_PENDING {
            return;
        }
        let _ = std::fs::create_dir_all(TTS_FOLDER);
        let file = PathBuf::from(TTS_FOLDER).join(format!("{}.wav", uuid::Uuid::new_v4()));
        if !self.open_jtalk.synthesize(&job.text, &job.voice, &file).await {
            tracing::warn!("[TTS] 音声の生成に失敗しました: {}", job.text);
            let _ = std::fs::remove_file(&file);
            return;
        }
        self.enqueue_file(app, job.guild, file).await;
    }

    /// 音声ファイル (wav) を、読み上げと同じ経路で再生する。再生が終わったらファイルは削除する。
    /// ファイルは tts フォルダの直下に置くこと。
    pub async fn enqueue_file(&self, app: &Arc<App>, guild: GuildId, file: PathBuf) {
        app.music.tts_enqueue(app, guild, file).await;
    }
}

pub fn commands() -> Vec<Arc<dyn Command>> {
    vec![Arc::new(hv::Hv), Arc::new(kv::Kv), Arc::new(ps::Ps), Arc::new(dict::Dict)]
}
