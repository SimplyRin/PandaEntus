//! YAML 設定ファイル。Kotlin 版の `Config` (SimplyRin/Config) と同じく、`A.B.C` 形式のパスで値を読み書きする。
//!
//! 既存の config.yml / data.yml / activity.yml / pool.yml をそのまま読めるように、キーは文字列として比較する
//! (YAML 上で数値になっているキーも、文字列キーも同じものとして扱う)。

use anyhow::{Context, Result};
use parking_lot::Mutex;
use serde_norway::{Mapping, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub struct Config {
    path: PathBuf,
    root: Mutex<Value>,
    dirty: AtomicBool,
    /// ファイルへの書き込みを 1 つずつ行うためのロック
    save_lock: Mutex<()>,
}

fn key_string(key: &Value) -> Option<String> {
    match key {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn find_key(map: &Mapping, key: &str) -> Option<Value> {
    map.keys().find(|k| key_string(k).as_deref() == Some(key)).cloned()
}

fn lookup<'a>(root: &'a Value, path: &str) -> Option<&'a Value> {
    let mut current = root;
    for part in path.split('.') {
        let map = current.as_mapping()?;
        let key = find_key(map, part)?;
        current = map.get(&key)?;
    }
    Some(current)
}

fn value_to_string(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

impl Config {
    /// ファイルを読み込む。なければ空の設定になる (ファイルはまだ作らない)。
    pub fn load(path: impl AsRef<Path>) -> Result<Config> {
        let path = path.as_ref().to_path_buf();
        let root = if path.is_file() {
            let text = std::fs::read_to_string(&path).with_context(|| format!("{} を読み込めません", path.display()))?;
            if text.trim().is_empty() {
                Value::Mapping(Mapping::new())
            } else {
                match serde_norway::from_str::<Value>(&text) {
                    Ok(Value::Mapping(m)) => Value::Mapping(m),
                    Ok(Value::Null) => Value::Mapping(Mapping::new()),
                    Ok(_) => anyhow::bail!("{} の形式が不正です (最上位がマップではありません)", path.display()),
                    Err(e) => return Err(e).with_context(|| format!("{} を解析できません", path.display())),
                }
            }
        } else {
            Value::Mapping(Mapping::new())
        };
        Ok(Config { path, root: Mutex::new(root), dirty: AtomicBool::new(false), save_lock: Mutex::new(()) })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn contains(&self, path: &str) -> bool {
        lookup(&self.root.lock(), path).is_some()
    }

    pub fn get_string(&self, path: &str) -> Option<String> {
        lookup(&self.root.lock(), path).and_then(value_to_string)
    }

    pub fn get_string_or(&self, path: &str, default: &str) -> String {
        self.get_string(path).unwrap_or_else(|| default.to_string())
    }

    /// 空文字でない値だけを返す
    pub fn get_nonempty(&self, path: &str) -> Option<String> {
        self.get_string(path).filter(|s| !s.trim().is_empty())
    }

    pub fn get_bool(&self, path: &str, default: bool) -> bool {
        match lookup(&self.root.lock(), path) {
            Some(Value::Bool(b)) => *b,
            Some(Value::String(s)) => s.eq_ignore_ascii_case("true"),
            _ => default,
        }
    }

    pub fn get_i64(&self, path: &str, default: i64) -> i64 {
        match lookup(&self.root.lock(), path) {
            Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(default),
            Some(Value::String(s)) => s.trim().parse().unwrap_or(default),
            _ => default,
        }
    }

    pub fn get_string_list(&self, path: &str) -> Vec<String> {
        match lookup(&self.root.lock(), path) {
            Some(Value::Sequence(seq)) => seq.iter().filter_map(value_to_string).collect(),
            _ => Vec::new(),
        }
    }

    /// 値をそのまま (リストやマップも) 取り出す
    pub fn get_value(&self, path: &str) -> Option<Value> {
        lookup(&self.root.lock(), path).cloned()
    }

    /// セクション (マップ) のキー一覧
    pub fn keys(&self, path: &str) -> Vec<String> {
        let root = self.root.lock();
        let node = if path.is_empty() { Some(&*root) } else { lookup(&root, path) };
        match node {
            Some(Value::Mapping(map)) => map.keys().filter_map(key_string).collect(),
            _ => Vec::new(),
        }
    }

    pub fn set(&self, path: &str, value: impl Into<Value>) {
        self.set_value(path, Some(value.into()));
    }

    /// 値を削除する
    pub fn remove(&self, path: &str) {
        self.set_value(path, None);
    }

    fn set_value(&self, path: &str, value: Option<Value>) {
        let mut root = self.root.lock();
        let parts: Vec<&str> = path.split('.').collect();
        let mut current: &mut Value = &mut root;
        for (i, part) in parts.iter().enumerate() {
            if !current.is_mapping() {
                if value.is_none() {
                    return;
                }
                *current = Value::Mapping(Mapping::new());
            }
            let map = current.as_mapping_mut().expect("mapping");
            let existing = find_key(map, part);
            let key = existing.unwrap_or_else(|| Value::String((*part).to_string()));
            if i == parts.len() - 1 {
                match &value {
                    Some(v) => {
                        map.insert(key, v.clone());
                    }
                    None => {
                        map.remove(&key);
                    }
                }
                break;
            }
            if !map.contains_key(&key) {
                if value.is_none() {
                    return;
                }
                map.insert(key.clone(), Value::Mapping(Mapping::new()));
            }
            current = map.get_mut(&key).expect("just inserted");
        }
        self.dirty.store(true, Ordering::Relaxed);
    }

    /// 変更があれば保存する。一時ファイルに書いてから置き換えるので、途中で止まってもファイルは壊れない。
    pub fn save(&self) -> Result<()> {
        let _saving = self.save_lock.lock();
        self.write()
    }

    /// `save_lock` を取った状態で呼ぶこと
    fn write(&self) -> Result<()> {
        let text = {
            // root のロック中に dirty を戻すので、このあとの変更は次の保存の対象になる
            let root = self.root.lock();
            let text = serde_norway::to_string(&*root)?;
            self.dirty.store(false, Ordering::Relaxed);
            text
        };
        let result = self.write_file(&text);
        if result.is_err() {
            // 次の保存でやり直す
            self.dirty.store(true, Ordering::Relaxed);
        }
        result
    }

    fn write_file(&self, text: &str) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let temp = self.path.with_extension("yml.tmp");
        std::fs::write(&temp, text)?;
        std::fs::rename(&temp, &self.path)?;
        Ok(())
    }

    pub fn save_if_dirty(&self) {
        // ほかで保存している最中なら、終わるまで待つ
        let _saving = self.save_lock.lock();
        if self.dirty.load(Ordering::Relaxed) {
            if let Err(e) = self.write() {
                tracing::error!("{} の保存に失敗しました: {e:#}", self.path.display());
            }
        }
    }

    /// 最上位のセクションを丸ごと取り出す (データ移行用)
    pub fn take_root_key(&self, key: &str) -> Option<Value> {
        let mut root = self.root.lock();
        let map = root.as_mapping_mut()?;
        let k = find_key(map, key)?;
        let v = map.remove(&k);
        if v.is_some() {
            self.dirty.store(true, Ordering::Relaxed);
        }
        v
    }

    pub fn with_root<R>(&self, f: impl FnOnce(&mut Value) -> R) -> R {
        let mut root = self.root.lock();
        self.dirty.store(true, Ordering::Relaxed);
        f(&mut root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> PathBuf {
        std::env::temp_dir().join(format!("pandaentus-config-{}", uuid::Uuid::new_v4()))
    }

    #[test]
    fn failed_save_is_retried() {
        let dir = temp_dir();
        std::fs::create_dir_all(&dir).unwrap();
        // 保存先と同じ名前のフォルダがあるので、置き換えに失敗する
        let path = dir.join("data.yml");
        let config = Config::load(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        config.set("A.B", "1");
        assert!(config.save().is_err());
        std::fs::remove_dir(&path).unwrap();
        config.save_if_dirty();
        assert_eq!(Config::load(&path).unwrap().get_string("A.B").as_deref(), Some("1"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn concurrent_changes_are_saved() {
        let dir = temp_dir();
        let path = dir.join("data.yml");
        let config = Config::load(&path).unwrap();
        std::thread::scope(|scope| {
            for t in 0..4 {
                let config = &config;
                scope.spawn(move || {
                    for i in 0..50 {
                        config.set(&format!("T{t}.K{i}"), i as i64);
                        config.save_if_dirty();
                    }
                });
            }
        });
        let saved = Config::load(&path).unwrap();
        for t in 0..4 {
            assert_eq!(saved.keys(&format!("T{t}")).len(), 50);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
