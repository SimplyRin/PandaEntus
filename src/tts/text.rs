//! 読み上げるメッセージの判定と、読み上げ用のテキストへの整形。

use regex::Regex;
use std::sync::OnceLock;

/// 読み上げる文字数の上限。これを超えた分は読まない
pub const MAX_LENGTH: usize = 80;

struct Patterns {
    code_block: Regex,
    spoiler: Regex,
    url: Regex,
    emoji_name: Regex,
    laugh: Regex,
    line_break: Regex,
    whitespace: Regex,
}

fn patterns() -> &'static Patterns {
    static P: OnceLock<Patterns> = OnceLock::new();
    P.get_or_init(|| Patterns {
        code_block: Regex::new(r"```[\s\S]*?```").unwrap(),
        spoiler: Regex::new(r"\|\|[\s\S]*?\|\|").unwrap(),
        url: Regex::new(r"https?://\S+").unwrap(),
        emoji_name: Regex::new(r":[A-Za-z0-9_]+:").unwrap(),
        laugh: Regex::new(r"[wWｗＷ]{2,}").unwrap(),
        line_break: Regex::new(r"\s*\n\s*").unwrap(),
        whitespace: Regex::new(r"\s+").unwrap(),
    })
}

/// 読み上げないメッセージかどうか。
/// 先頭が ; か ； のメッセージは読み上げない。コマンド (! で始まる) も読み上げない。
pub fn should_skip(raw: &str) -> bool {
    let text = raw.trim_start();
    text.starts_with(';') || text.starts_with('；') || text.starts_with('!')
}

/// Discord のメッセージ (メンションなどは名前に変換済みのもの) を、読み上げ用のテキストに整形する。
/// 読み上げるものが残らなければ None。
pub fn normalize(content: &str) -> Option<String> {
    let p = patterns();
    let text = p.code_block.replace_all(content, "コードブロック");
    let text = p.spoiler.replace_all(&text, "");
    let text = p.url.replace_all(&text, "URL");
    let text = p.emoji_name.replace_all(&text, "");
    let text = text.replace('`', "");
    let text = p.laugh.replace_all(&text, "わらわら");
    let text = p.line_break.replace_all(&text, "、");
    let text = p.whitespace.replace_all(&text, " ");
    let mut text = text.trim().to_string();
    if text.is_empty() {
        return None;
    }
    if text.chars().count() > MAX_LENGTH {
        text = text.chars().take(MAX_LENGTH).collect::<String>() + "、以下略";
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skip() {
        assert!(should_skip("; hello"));
        assert!(should_skip("  ；こんにちは"));
        assert!(should_skip("!play x"));
        assert!(!should_skip("こんにちは"));
    }

    #[test]
    fn normalize_basic() {
        assert_eq!(normalize("こんにちは"), Some("こんにちは".into()));
        assert_eq!(normalize("https://example.com/a見て"), Some("URL".into()));
        assert_eq!(normalize("wwww"), Some("わらわら".into()));
        assert_eq!(normalize("||ネタバレ||"), None);
        assert_eq!(normalize("a\nb"), Some("a、b".into()));
        assert_eq!(normalize(":smile:"), None);
        assert_eq!(normalize("```code```"), Some("コードブロック".into()));
    }

    #[test]
    fn normalize_truncates() {
        let long = "あ".repeat(100);
        let out = normalize(&long).unwrap();
        assert_eq!(out.chars().count(), MAX_LENGTH + "、以下略".chars().count());
        assert!(out.ends_with("、以下略"));
    }
}
