//! 音楽 (YouTube / SoundCloud / Bandcamp など) の再生とコマンド、YouTube の「ダウンロード」リアクション。

pub mod download_reaction;
mod manager;

pub use manager::*;

use crate::command::Command;
use crate::ctx::Ctx;
use crate::music::{update_voice_status, TrackStatus};
use serenity::all::*;
use std::sync::Arc;

mod clear_playlist;
mod disconnect;
mod download;
mod force_loop;
mod help;
mod now_playing;
mod pause;
mod play;
mod queue;
mod repeat;
mod resume;
mod shuffle;
mod skip;
mod stop;
mod volume;

pub fn commands() -> Vec<Arc<dyn Command>> {
    vec![
        Arc::new(play::Play),
        Arc::new(stop::Stop),
        Arc::new(disconnect::Disconnect),
        Arc::new(pause::Pause),
        Arc::new(resume::Resume),
        Arc::new(skip::Skip),
        Arc::new(volume::Volume),
        Arc::new(repeat::Loop),
        Arc::new(force_loop::ForceLoop),
        Arc::new(now_playing::NowPlaying),
        Arc::new(queue::Queue),
        Arc::new(shuffle::Shuffle),
        Arc::new(clear_playlist::ClearPlaylist),
        Arc::new(help::Help),
        Arc::new(download::Download),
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
