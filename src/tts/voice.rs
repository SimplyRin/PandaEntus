//! 読み上げの声。声の種類 (音声モデル) とピッチ (半音単位の上げ下げ) は人ごとに変わり、話す速さは全員 ×1.4 で固定。

use std::path::PathBuf;

/// 聞き取りやすい範囲に収める。差が小さいと別の人の声に聞こえないので、間隔を空けている
const PITCHES: [f64; 6] = [-3.0, -1.5, 0.0, 1.5, 3.0, 4.5];

/// 話す速さは全員同じ (×1.4 固定)
pub const RATE: f64 = 1.4;

#[derive(Clone, Debug)]
pub struct TtsVoice {
    pub file: PathBuf,
    pub pitch: f64,
    pub rate: f64,
}

/// SplitMix64。ユーザー ID (連番に近い値) を、偏りのない値に変換する。
fn mix(value: u64) -> u64 {
    let mut z = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Kotlin 版の Math.floorMod(Long, Long) と同じ (ハッシュは符号付きの Long として扱う)
fn index(hash: u64, size: usize) -> usize {
    (hash as i64).rem_euclid(size as i64) as usize
}

impl TtsVoice {
    /// ユーザー ID から声を決める。同じユーザーは、いつでも同じ声になる。使える声がなければ None
    pub fn for_user(user_id: u64, voices: &[PathBuf]) -> Option<TtsVoice> {
        if voices.is_empty() {
            return None;
        }
        // 声の種類とピッチを、それぞれ別のハッシュ値から選ぶ (ID の下位桁だけに偏らないようにする)
        let h1 = mix(user_id);
        let h2 = mix(h1);
        Some(TtsVoice { file: voices[index(h1, voices.len())].clone(), pitch: PITCHES[index(h2, PITCHES.len())], rate: RATE })
    }

    /// 声の内容を人が読める形で返す
    pub fn describe(&self) -> String {
        let name = self.file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        format!("声: {} / ピッチ: {:+.1} / 速さ: ×{:.1}", name, self.pitch, self.rate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_user_same_voice() {
        let voices = vec![PathBuf::from("a.htsvoice"), PathBuf::from("b.htsvoice"), PathBuf::from("c.htsvoice")];
        let a = TtsVoice::for_user(224428706209202177, &voices).unwrap();
        let b = TtsVoice::for_user(224428706209202177, &voices).unwrap();
        assert_eq!(a.file, b.file);
        assert_eq!(a.pitch, b.pitch);
        assert!(TtsVoice::for_user(1, &[]).is_none());
    }

    #[test]
    fn splitmix_known_values() {
        // SplitMix64 の公開されている参照値 (seed = 0 のときの最初の出力)
        assert_eq!(mix(0), 0xE220_A839_7B1D_CDAF);
    }

    #[test]
    fn index_is_floor_mod() {
        // 負の Long になるハッシュでも、範囲内に収まる
        assert!(index(u64::MAX, 6) < 6);
        assert_eq!(index(5, 3), 2);
    }
}
