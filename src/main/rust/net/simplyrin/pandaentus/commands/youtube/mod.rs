//! 音楽 (YouTube / SoundCloud / Bandcamp など) のコマンド。

use crate::classes::base_command::Command;
use crate::classes::panda_message_event::Ctx;
use serenity::all::*;
use std::sync::Arc;

mod youtube_clear_playlist_command;
mod youtube_disconnect_command;
mod youtube_download_command;
mod youtube_force_loop_command;
mod youtube_help_command;
mod youtube_now_playing_command;
mod youtube_pause_command;
mod youtube_play_command;
mod youtube_queue_command;
mod youtube_loop_command;
mod youtube_resume_command;
mod youtube_shuffle_command;
mod youtube_skip_command;
mod youtube_stop_command;
mod youtube_volume_command;

pub fn commands() -> Vec<Arc<dyn Command>> {
    vec![
        Arc::new(youtube_play_command::Play),
        Arc::new(youtube_stop_command::Stop),
        Arc::new(youtube_disconnect_command::Disconnect),
        Arc::new(youtube_pause_command::Pause),
        Arc::new(youtube_resume_command::Resume),
        Arc::new(youtube_skip_command::Skip),
        Arc::new(youtube_volume_command::Volume),
        Arc::new(youtube_loop_command::Loop),
        Arc::new(youtube_force_loop_command::ForceLoop),
        Arc::new(youtube_now_playing_command::NowPlaying),
        Arc::new(youtube_queue_command::Queue),
        Arc::new(youtube_shuffle_command::Shuffle),
        Arc::new(youtube_clear_playlist_command::ClearPlaylist),
        Arc::new(youtube_help_command::Help),
        Arc::new(youtube_download_command::Download),
    ]
}

const NOT_PLAYING: &str = "現在何も再生していません。\n!play コマンドを利用して音楽を再生することができます。";

const NEED_VOICE: &str = "ボイスチャンネルに接続してください。";

/// 音楽のコマンドは、通話に参加している人だけが使える。参加していなければ案内して false を返す。
async fn require_voice(ctx: &Ctx) -> bool {
    if ctx.voice_channel().is_none() {
        ctx.say(NEED_VOICE).await;
        return false;
    }
    true
}

/// 再生中の曲があるか。なければ案内して false を返す。
async fn require_playing(ctx: &Ctx) -> bool {
    if !ctx.app.music.is_playing(ctx.guild_id).await {
        ctx.say(NOT_PLAYING).await;
        return false;
    }
    true
}

/// 停止・切断のときに、ループなどの状態も初期化する
async fn reset_modes(ctx: &Ctx) {
    let state = ctx.app.music.state(ctx.guild_id);
    let mut st = state.lock().await;
    st.loop_track = None;
    st.force_loop = None;
    st.previous = None;
    st.user_paused = false;
}

fn color(c: u32) -> Colour {
    Colour::new(c)
}
