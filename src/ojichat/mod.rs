//! おじさん構文の生成。
//!
//! [ojichat](https://github.com/greymd/ojichat) の Rust 版 [ojichat_rs](https://github.com/gamoutatsumi/ojichat_rs) (MIT License, Tatsumi Gamou)
//! のテンプレートとタグのデータを取り込んで、依存ライブラリを減らした版。
//! 形態素解析 (lindera) と人名の生成 (gimei) は使わず、句読点は文字列の簡易な判定で挿入する。

mod emoji_tag;
mod emoji_type;
mod ojisan_emotion;
mod onara_messages;
mod tag_type;
mod tags;

use emoji_type::EMOJI_TYPE;
use ojisan_emotion::OjisanEmotion;
use rand::seq::{IndexedRandom, SliceRandom};
use rand::Rng;
use regex::Regex;
use tag_type::TAG_TYPE;

/// 名前を指定しなかったときに使う名前
const NAMES: [(&str, &str, &str); 24] = [
    ("陽菜", "ヒナ", "ひな"),
    ("結衣", "ユイ", "ゆい"),
    ("美咲", "ミサキ", "みさき"),
    ("葵", "アオイ", "あおい"),
    ("さくら", "サクラ", "さくら"),
    ("花", "ハナ", "はな"),
    ("莉子", "リコ", "りこ"),
    ("彩", "アヤ", "あや"),
    ("愛", "アイ", "あい"),
    ("優花", "ユウカ", "ゆうか"),
    ("千尋", "チヒロ", "ちひろ"),
    ("真央", "マオ", "まお"),
    ("明日香", "アスカ", "あすか"),
    ("七海", "ナナミ", "ななみ"),
    ("咲", "サキ", "さき"),
    ("凛", "リン", "りん"),
    ("楓", "カエデ", "かえで"),
    ("心", "ココロ", "こころ"),
    ("遥", "ハルカ", "はるか"),
    ("紗希", "サキ", "さき"),
    ("麻衣", "マイ", "まい"),
    ("茜", "アカネ", "あかね"),
    ("夏美", "ナツミ", "なつみ"),
    ("瑞希", "ミズキ", "みずき"),
];

const PATTERNS: [&[OjisanEmotion]; 6] = [
    &[OjisanEmotion::GREETING, OjisanEmotion::QUESTION, OjisanEmotion::SYMPATHY],
    &[OjisanEmotion::GREETING, OjisanEmotion::REPORTING],
    &[OjisanEmotion::GREETING, OjisanEmotion::CHEERING],
    &[OjisanEmotion::GREETING, OjisanEmotion::QUESTION, OjisanEmotion::INVITATION],
    &[OjisanEmotion::PRAISING, OjisanEmotion::ADMIRATION],
    &[OjisanEmotion::SYMPATHY, OjisanEmotion::SYMPATHY],
];

fn random_firstname() -> String {
    let mut rng = rand::rng();
    let (kanji, katakana, hiragana) = NAMES[rng.random_range(0..NAMES.len())];
    match rng.random_range(0..3) {
        0 => kanji,
        1 => katakana,
        _ => hiragana,
    }
    .to_string()
}

fn random_name_suffix() -> &'static str {
    let n = rand::rng().random_range(0..99);
    if n < 5 {
        // たまに呼び捨てにするおじさん
        ""
    } else if n < 20 {
        // 時に「◯◯チャン」とカタカナにしてくるのも、おじさんの常套手段だ。
        "チャン"
    } else if n < 40 {
        // 「〇〇チャン」をさらに半角で表現する、そんなおじさんもいる
        "ﾁｬﾝ"
    } else {
        "ちゃん"
    }
}

fn to_katakana(text: &str) -> String {
    text.chars()
        .map(|c| if ('\u{3041}'..='\u{3096}').contains(&c) { char::from_u32(c as u32 + 0x60).unwrap_or(c) } else { c })
        .collect()
}

/// 文の終わりの数文字だけをカタカナにする (「なんちゃって」→「なんちゃッテ」)
fn katakana_katsuyou(message: &str, number: usize) -> String {
    let re = Regex::new(&format!(r"^(.+)(\p{{Hiragana}}{{{number}}})([^\p{{Hiragana}}]*)")).unwrap();
    match re.captures(message) {
        Some(caps) => format!("{}{}{}", &caps[1], to_katakana(&caps[2]), &caps[3]),
        None => message.to_string(),
    }
}

fn convert_tags(mut result: String) -> String {
    let mut rng = rand::rng();
    for val in TAG_TYPE.values() {
        let pattern = format!("{{{val}}}");
        while result.contains(&pattern) {
            let mut selected = tags::select_tags(val);
            selected.shuffle(&mut rng);
            result = result.replacen(&pattern, selected[0], 1);
        }
    }
    result
}

fn convert_emoji(mut result: String, emoji_num: usize) -> String {
    let mut rng = rand::rng();
    for val in EMOJI_TYPE.values() {
        let pattern = format!("{{{val}}}");
        while result.contains(&pattern) {
            let mut emoji_list = emoji_tag::select_tags(val);
            let mut n = if emoji_num == 0 { 0 } else { rng.random_range(0..emoji_num) };
            emoji_list.shuffle(&mut rng);
            if n > emoji_list.len() {
                n = emoji_list.len();
            }
            let content = emoji_list[0..n].join("");
            result = result.replacen(&pattern, &content, 1);
        }
    }
    result
}

/// 助詞・助動詞の後ろに読点を入れる (形態素解析の代わりの簡易な判定)
fn insert_punctuations(message: &str, level: usize) -> String {
    let (rate, markers): (u32, &[&str]) = match level {
        0 => return message.to_string(),
        1 => (30, &["だった", "ました", "です", "ます", "だよ", "かな", "だね", "ね", "よ"]),
        2 => (60, &["だった", "ました", "です", "ます", "だよ", "かな", "だね", "ね", "よ", "は", "が", "を", "に", "で", "と", "も", "の", "か", "な"]),
        _ => (100, &["だった", "ました", "です", "ます", "だよ", "かな", "だね", "ね", "よ", "は", "が", "を", "に", "で", "と", "も", "の", "か", "な"]),
    };
    let chars: Vec<char> = message.chars().collect();
    let mut rng = rand::rng();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let rest: String = chars[i..].iter().take(3).collect();
        if let Some(marker) = markers.iter().find(|m| rest.starts_with(**m)) {
            let len = marker.chars().count();
            out.extend(&chars[i..i + len]);
            i += len;
            let next = chars.get(i).copied();
            // すでに句読点などが続くときは入れない
            let ends = matches!(next, None | Some('、') | Some('。') | Some('!') | Some('！') | Some('?') | Some('？'));
            if !ends && rng.random_range(1..100) <= rate {
                out.push('、');
            }
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// おじさん構文を生成する。`target` が None のときは、ランダムな名前を使う
pub fn generate(target: Option<&str>, emoji_num: usize, punctuation_level: usize) -> String {
    let name = match target {
        Some(t) if !t.trim().is_empty() => t.to_string(),
        _ => random_firstname(),
    };
    let target = format!("{name}{}", random_name_suffix());
    let mut rng = rand::rng();
    let pattern = PATTERNS.choose(&mut rng).expect("patterns");
    let mut result = String::new();
    for &emotion in pattern.iter() {
        let mut template = onara_messages::select_template(emotion).to_string();
        if emotion != OjisanEmotion::GREETING {
            template = katakana_katsuyou(&template, rng.random_range(0..2));
        }
        result.push_str(&template);
    }
    let result = convert_tags(result);
    let result = convert_emoji(result, emoji_num);
    let result = result.replace("{TARGET_NAME}", &target);
    insert_punctuations(&result, punctuation_level.min(3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn katakana() {
        assert_eq!(katakana_katsuyou("なんちゃって", 2), "なんちゃッテ");
        assert_eq!(katakana_katsuyou("どうしちゃったのかな{EMOJI_POS}", 3), "どうしちゃったノカナ{EMOJI_POS}");
    }

    #[test]
    fn generates_without_placeholders() {
        for _ in 0..200 {
            let message = generate(Some("りん"), 4, 0);
            assert!(!message.contains('{') && !message.contains('}'), "{message}");
            assert!(!message.is_empty());
        }
    }

    #[test]
    fn punctuation_level_zero_is_identity() {
        assert_eq!(insert_punctuations("どうしちゃったのかな", 0), "どうしちゃったのかな");
    }
}
