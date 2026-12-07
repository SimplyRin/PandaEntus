//! コマンドの定義。

use crate::ctx::Ctx;
use crate::{activity, fun, games, info, media, music, owner, poll, tts, voice};
use async_trait::async_trait;
use std::sync::Arc;
use serenity::builder::CreateCommand;

/// コマンド名の照合方法
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MatchType {
    /// 大文字小文字を区別せずに一致 (`!ping`)
    EqualsIgnoreCase,
    /// 先頭が一致 (URL や `=` など)
    StartsWith,
    /// 含む
    Contains,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    Everyone,
    BotOwner,
    ServerAdministrator,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Group {
    General,
    Youtube,
}

#[async_trait]
pub trait Command: Send + Sync {
    /// コマンド名 (照合する文字列)
    fn command(&self) -> &'static str;

    fn aliases(&self) -> &'static [&'static str] {
        &[]
    }

    fn description(&self) -> Option<&'static str> {
        None
    }

    fn match_type(&self) -> MatchType {
        MatchType::EqualsIgnoreCase
    }

    fn permission(&self) -> Permission {
        Permission::Everyone
    }

    fn group(&self) -> Group {
        Group::General
    }

    /// 実行前に「入力中」を表示するか
    fn send_typing(&self) -> bool {
        true
    }

    /// スラッシュコマンドを最初に「考え中」で受け付けておくか
    fn defer_slash(&self) -> bool {
        true
    }

    /// スラッシュコマンドとして登録する定義
    fn slash(&self) -> Option<CreateCommand> {
        None
    }

    async fn execute(&self, ctx: &Ctx, args: &[String]);
}

/// 全てのコマンド
pub fn all() -> Vec<Arc<dyn Command>> {
    let mut commands: Vec<Arc<dyn Command>> = Vec::new();
    commands.extend(fun::commands());
    commands.extend(info::commands());
    commands.extend(poll::commands());
    commands.extend(media::commands());
    commands.extend(music::commands());
    commands.extend(tts::commands());
    commands.extend(games::commands());
    commands.extend(activity::commands());
    commands.extend(voice::commands());
    commands.extend(owner::commands());
    commands
}
