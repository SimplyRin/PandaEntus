//! 読み上げ (`!ps`) の辞書。サーバーごとに「単語 → 読み」を登録して、読み上げる前に置き換える。
//!
//! data.yml の `Tts.Dictionary.<サーバー ID>` に `[単語, 読み]` のリストで保存する
//! (単語に "." が入っていてもパスと衝突しないよう、マップではなくリストにしている)。

use crate::app::App;
use crate::classes::base_command::Command;
use crate::classes::panda_message_event::{slash_args, Ctx};
use crate::utils::util::colors;
use async_trait::async_trait;
use serde_norway::Value;
use serenity::all::*;

const DICTIONARY_KEY: &str = "Tts.Dictionary";
/// 1 サーバーに登録できる単語の数
const MAX_ENTRIES: usize = 300;
const MAX_WORD_LENGTH: usize = 50;
const MAX_READING_LENGTH: usize = 100;
/// 一覧で 1 回に表示する件数
const LIST_PAGE_SIZE: usize = 30;

fn path(guild: GuildId) -> String {
    format!("{DICTIONARY_KEY}.{}", guild.get())
}

/// サーバーの辞書 (登録順)
pub fn entries(app: &App, guild: GuildId) -> Vec<(String, String)> {
    let Some(Value::Sequence(list)) = app.data.get_value(&path(guild)) else { return Vec::new() };
    list.iter()
        .filter_map(|entry| {
            let pair = entry.as_sequence()?;
            let word = pair.first()?.as_str()?.to_string();
            let reading = pair.get(1)?.as_str()?.to_string();
            (!word.is_empty()).then_some((word, reading))
        })
        .collect()
}

fn save(app: &App, guild: GuildId, entries: &[(String, String)]) {
    if entries.is_empty() {
        app.data.remove(&path(guild));
    } else {
        let list = entries.iter().map(|(word, reading)| Value::Sequence(vec![Value::String(word.clone()), Value::String(reading.clone())])).collect();
        app.data.set(&path(guild), Value::Sequence(list));
    }
    app.data.save_if_dirty();
}

/// 辞書の単語を読みに置き換える。長い単語を優先し、置き換えた結果はもう一度置き換えない。英字の大文字小文字は区別しない。
pub fn apply(text: &str, entries: &[(String, String)]) -> String {
    if entries.is_empty() {
        return text.to_string();
    }
    let mut words: Vec<(Vec<char>, &str)> = entries.iter().map(|(w, r)| (w.chars().collect(), r.as_str())).collect();
    words.sort_by_key(|(word, _)| std::cmp::Reverse(word.len()));
    let chars: Vec<char> = text.chars().collect();
    let mut result = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let found = words.iter().find(|(word, _)| {
            !word.is_empty() && chars.len() - i >= word.len() && word.iter().zip(&chars[i..]).all(|(a, b)| a.eq_ignore_ascii_case(b))
        });
        match found {
            Some((word, reading)) => {
                result.push_str(reading);
                i += word.len();
            }
            None => {
                result.push(chars[i]);
                i += 1;
            }
        }
    }
    result
}

fn embed(color: u32, text: impl Into<String>) -> CreateEmbed {
    CreateEmbed::new().colour(Colour::new(color)).description(text)
}

/// Discord の書式として解釈されないようにする
fn escape(text: &str) -> String {
    text.replace('`', "'")
}

pub struct Dict;

#[async_trait]
impl Command for Dict {
    fn command(&self) -> &'static str {
        "!dict"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["!dic"]
    }
    fn description(&self) -> Option<&'static str> {
        Some("読み上げの辞書を管理")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(
            CreateCommand::new("dict")
                .description("読み上げの辞書を管理")
                .add_option(CreateCommandOption::new(CommandOptionType::String, "操作", "登録・削除・一覧").required(true).add_string_choice("登録", "add").add_string_choice("削除", "remove").add_string_choice("一覧", "list"))
                .add_option(CreateCommandOption::new(CommandOptionType::String, "単語", "読み方を変える単語").required(false))
                .add_option(CreateCommandOption::new(CommandOptionType::String, "読み", "読み方 (登録のとき)").required(false)),
        )
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let args = slash_args(ctx, args, &["操作", "単語", "読み"]);
        let name = if ctx.is_slash() { "/dict".to_string() } else { args.first().cloned().unwrap_or_default() };
        let app = &ctx.app;
        let guild = ctx.guild_id;
        let sub = args.get(1).map(|s| s.to_lowercase()).unwrap_or_default();
        match sub.as_str() {
            "add" | "set" => {
                let (Some(word), true) = (args.get(2).map(|w| w.trim().to_string()), args.len() > 3) else {
                    ctx.say_embed(embed(colors::RED, format!("使用方法: {name} add <単語> <読み>"))).await;
                    return;
                };
                let reading = args[3..].join(" ").trim().to_string();
                if word.is_empty() || reading.is_empty() {
                    ctx.say_embed(embed(colors::RED, format!("使用方法: {name} add <単語> <読み>"))).await;
                    return;
                }
                if word.chars().count() > MAX_WORD_LENGTH || reading.chars().count() > MAX_READING_LENGTH {
                    ctx.say_embed(embed(colors::RED, format!("単語は {MAX_WORD_LENGTH} 文字、読みは {MAX_READING_LENGTH} 文字までです。"))).await;
                    return;
                }
                let mut list = entries(app, guild);
                let existing = list.iter().position(|(w, _)| w.to_lowercase() == word.to_lowercase());
                if existing.is_none() && list.len() >= MAX_ENTRIES {
                    ctx.say_embed(embed(colors::RED, format!("登録できるのは {MAX_ENTRIES} 個までです。使わない単語を削除してください。"))).await;
                    return;
                }
                let message = match existing {
                    Some(i) => {
                        list[i] = (word.clone(), reading.clone());
                        format!("`{}` の読みを `{}` に変更しました。", escape(&word), escape(&reading))
                    }
                    None => {
                        list.push((word.clone(), reading.clone()));
                        format!("`{}` を `{}` と読むように登録しました。", escape(&word), escape(&reading))
                    }
                };
                save(app, guild, &list);
                ctx.say_embed(embed(colors::GREEN, message)).await;
            }
            "remove" | "delete" | "del" => {
                let Some(word) = args.get(2).map(|_| args[2..].join(" ").trim().to_string()).filter(|w| !w.is_empty()) else {
                    ctx.say_embed(embed(colors::RED, format!("使用方法: {name} remove <単語>"))).await;
                    return;
                };
                let mut list = entries(app, guild);
                let before = list.len();
                list.retain(|(w, _)| w.to_lowercase() != word.to_lowercase());
                if list.len() == before {
                    ctx.say_embed(embed(colors::RED, format!("`{}` は登録されていません。", escape(&word)))).await;
                    return;
                }
                save(app, guild, &list);
                ctx.say_embed(embed(colors::GREEN, format!("`{}` を辞書から削除しました。", escape(&word)))).await;
            }
            "list" => {
                let list = entries(app, guild);
                if list.is_empty() {
                    ctx.say_embed(embed(colors::GRAY, format!("辞書には何も登録されていません。`{name} add <単語> <読み>` で登録できます。"))).await;
                    return;
                }
                let pages = list.len().div_ceil(LIST_PAGE_SIZE);
                let page = args.get(2).and_then(|p| p.parse::<usize>().ok()).unwrap_or(1).clamp(1, pages);
                let lines: Vec<String> = list.iter().skip((page - 1) * LIST_PAGE_SIZE).take(LIST_PAGE_SIZE).map(|(w, r)| format!("`{}` → {}", escape(w), escape(r))).collect();
                let mut e = embed(colors::CYAN, lines.join("\n")).title(format!("📖 読み上げ辞書 ({} 件)", list.len()));
                if pages > 1 {
                    let hint = if ctx.is_slash() { String::new() } else { format!(" ・ {name} list <ページ> で切り替え") };
                    e = e.footer(CreateEmbedFooter::new(format!("{page} / {pages} ページ{hint}")));
                }
                ctx.say_embed(e).await;
            }
            _ => {
                ctx.say_embed(embed(colors::RED, format!("使用方法:\n`{name} add <単語> <読み>` 登録 (同じ単語は上書き)\n`{name} remove <単語>` 削除\n`{name} list` 一覧"))).await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::apply;

    fn dict(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(w, r)| (w.to_string(), r.to_string())).collect()
    }

    #[test]
    fn replaces_words() {
        assert_eq!(apply("rinさんこんにちは", &dict(&[("rin", "りん")])), "りんさんこんにちは");
    }

    #[test]
    fn ignores_ascii_case() {
        assert_eq!(apply("RIN と Rin", &dict(&[("rin", "りん")])), "りん と りん");
    }

    #[test]
    fn prefers_longer_words() {
        assert_eq!(apply("PandaEntus", &dict(&[("panda", "ぱんだ"), ("PandaEntus", "ぱんだえんたす")])), "ぱんだえんたす");
    }

    #[test]
    fn does_not_replace_twice() {
        assert_eq!(apply("ab", &dict(&[("a", "b"), ("b", "c")])), "bc");
    }

    #[test]
    fn empty_dictionary() {
        assert_eq!(apply("そのまま", &[]), "そのまま");
    }
}
