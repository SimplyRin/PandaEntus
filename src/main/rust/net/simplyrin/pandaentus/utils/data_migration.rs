//! config.yml に混在していた Bot のデータ (Guild, YouTube の動画情報など) を data.yml へ移す。

use crate::utils::config::Config;
use serde_norway::{Mapping, Value};

/// 丸ごと Bot のデータになっているセクション
const DATA_SECTIONS: [&str; 6] = ["Guild", "User", "Server", "DefaultChannelName", "VoiceOnlyChat", "LocalMessage"];

/// YouTube セクションのうち、手で設定する項目。これ以外は動画情報のキャッシュ (動画 ID ごとの Title / Duration / Path)
const YOUTUBE_SETTINGS: [&str; 4] = ["OAuth2", "Proxy", "PoToken", "VisitorData"];

fn key_text(key: &Value) -> String {
    match key {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

fn find_key(map: &Mapping, key: &Value) -> Option<Value> {
    let text = key_text(key);
    map.keys().find(|k| key_text(k) == text).cloned()
}

/// target[key] へ value を取り込む。セクション同士は再帰的に統合し、値が衝突した場合は target を優先する。
/// 取り込んだ (追加した) 項目数を返す。
fn merge_into(target: &mut Mapping, key: Value, value: Value) -> usize {
    match find_key(target, &key) {
        None => {
            target.insert(key, value);
            1
        }
        Some(existing_key) => {
            let existing = target.get_mut(&existing_key).expect("key exists");
            if let (Value::Mapping(existing), Value::Mapping(incoming)) = (existing, value) {
                let mut count = 0;
                for (k, v) in incoming {
                    if !v.is_null() {
                        count += merge_into(existing, k, v);
                    }
                }
                count
            } else {
                0
            }
        }
    }
}

/// config から data へデータを移す。移した項目数を返す (何も移すものがなければ 0)。
///
/// 同じキーが既に data にある場合は data の値を優先し、config 側の値は破棄する。
/// そのため、古い config.yml を戻して再起動しても data.yml の新しいデータは上書きされない。
pub fn migrate(config: &Config, data: &Config) -> usize {
    let mut moved = 0;

    for key in DATA_SECTIONS {
        let Some(value) = config.take_root_key(key) else { continue };
        moved += data.with_root(|root| match root.as_mapping_mut() {
            Some(map) => merge_into(map, Value::String(key.to_string()), value),
            None => 0,
        });
    }

    // YouTube セクションのうち、手で設定する項目以外 (動画情報のキャッシュ) を移す
    let (entries, now_empty): (Vec<(Value, Value)>, bool) = config.with_root(|root| {
        let Some(root) = root.as_mapping_mut() else { return (Vec::new(), false) };
        let Some(youtube_key) = find_key(root, &Value::String("YouTube".into())) else { return (Vec::new(), false) };
        let Some(Value::Mapping(youtube)) = root.get_mut(&youtube_key) else { return (Vec::new(), false) };
        let keys: Vec<Value> = youtube.keys().filter(|k| !YOUTUBE_SETTINGS.contains(&key_text(k).as_str())).cloned().collect();
        let mut entries = Vec::new();
        for k in keys {
            if let Some(v) = youtube.remove(&k) {
                if !v.is_null() {
                    entries.push((k, v));
                }
            }
        }
        let empty = youtube.is_empty();
        if empty {
            root.remove(&youtube_key);
        }
        (entries, empty)
    });
    let _ = now_empty;
    if !entries.is_empty() {
        moved += data.with_root(|root| {
            let Some(map) = root.as_mapping_mut() else { return 0 };
            let youtube_key = find_key(map, &Value::String("YouTube".into())).unwrap_or_else(|| Value::String("YouTube".into()));
            if !map.contains_key(&youtube_key) {
                map.insert(youtube_key.clone(), Value::Mapping(Mapping::new()));
            }
            let Some(Value::Mapping(youtube)) = map.get_mut(&youtube_key) else { return 0 };
            let mut count = 0;
            for (k, v) in entries {
                count += merge_into(youtube, k, v);
            }
            count
        });
    }

    moved
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(yaml: &str, name: &str) -> Config {
        let dir = std::env::temp_dir().join(format!("pandaentus-test-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("c.yml");
        std::fs::write(&path, yaml).unwrap();
        Config::load(path).unwrap()
    }

    #[test]
    fn moves_data_sections_and_keeps_existing() {
        let config = load("Token: abc\nGuild:\n  '1':\n    Voice-Volume: 5\n    New: 1\nYouTube:\n  Proxy:\n    Host: h\n  abcdefghijk:\n    Title: t\n", "a");
        let data = load("Guild:\n  '1':\n    Voice-Volume: 9\n", "b");
        let moved = migrate(&config, &data);
        assert_eq!(moved, 2);
        // 既にある値は data が優先
        assert_eq!(data.get_i64("Guild.1.Voice-Volume", 0), 9);
        assert_eq!(data.get_i64("Guild.1.New", 0), 1);
        assert_eq!(data.get_string("YouTube.abcdefghijk.Title").as_deref(), Some("t"));
        assert!(!config.contains("Guild"));
        assert!(config.contains("YouTube.Proxy.Host"));
        assert!(!config.contains("YouTube.abcdefghijk"));
        assert_eq!(config.get_string("Token").as_deref(), Some("abc"));
    }
}
