//! 通話時間の記録。

use crate::utils::util::{clock_text, uptime_text};
use chrono::{DateTime, Local};
use dashmap::DashMap;

/// ユーザーごとの「いま通話している時間」(!uptime 用)
#[derive(Default)]
pub struct TimeManager {
    joined: DashMap<u64, DateTime<Local>>,
}

impl TimeManager {
    pub fn joined(&self, user: u64) {
        self.joined.insert(user, Local::now());
    }

    pub fn quit(&self, user: u64) {
        self.joined.remove(&user);
    }

    pub fn is_joined(&self, user: u64) -> bool {
        self.joined.contains_key(&user)
    }

    pub fn joined_time(&self, user: u64) -> String {
        self.joined.get(&user).map(|d| clock_text(*d)).unwrap_or_default()
    }

    pub fn current_time(&self, user: u64) -> String {
        uptime_text(self.joined.get(&user).map(|d| *d).unwrap_or_else(Local::now))
    }
}

#[derive(Default, Clone)]
pub struct CallTime {
    pub total_seconds: i64,
    joined_at: Option<DateTime<Local>>,
}

impl CallTime {
    pub fn join(&mut self) {
        if self.joined_at.is_none() {
            self.joined_at = Some(Local::now());
        }
    }

    pub fn quit(&mut self) {
        if let Some(at) = self.joined_at.take() {
            self.total_seconds += (Local::now() - at).num_seconds().max(0);
        }
    }

    pub fn text(&self) -> String {
        let total = self.total_seconds;
        let mut print = String::new();
        let hour = total / 3600;
        if hour >= 1 {
            print += &format!("{hour}時間 ");
        }
        let minute = total % 3600 / 60;
        if minute >= 1 {
            print += &format!("{minute}分 ");
        } else if hour >= 1 {
            print += "0分 ";
        }
        let seconds = total % 3600 % 60;
        if seconds >= 1 {
            print += &format!("{seconds}秒");
        } else if hour >= 1 || minute >= 1 {
            print += "0秒";
        }
        if print.is_empty() {
            print = "0秒".to_string();
        }
        print
    }
}

/// サーバーごと・ユーザーごとの通話時間の合計 (通話ログ用)
#[derive(Default)]
pub struct CallTimes {
    times: DashMap<(u64, u64), CallTime>,
}

impl CallTimes {
    pub fn join(&self, guild: u64, user: u64) {
        self.times.entry((guild, user)).or_default().join();
    }

    pub fn quit(&self, guild: u64, user: u64) {
        self.times.entry((guild, user)).or_default().quit();
    }

    pub fn list(&self, guild: u64) -> Vec<(u64, CallTime)> {
        self.times.iter().filter(|e| e.key().0 == guild).map(|e| (e.key().1, e.value().clone())).collect()
    }

    pub fn reset_guild(&self, guild: u64) {
        self.times.retain(|k, _| k.0 != guild);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn call_time_text() {
        let mut t = CallTime::default();
        assert_eq!(t.text(), "0秒");
        t.total_seconds = 3600;
        assert_eq!(t.text(), "1時間 0分 0秒");
        t.total_seconds = 3661;
        assert_eq!(t.text(), "1時間 1分 1秒");
        t.total_seconds = 125;
        assert_eq!(t.text(), "2分 5秒");
        t.total_seconds = 120;
        assert_eq!(t.text(), "2分 0秒");
    }
}
