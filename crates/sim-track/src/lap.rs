//! ラップ跨ぎ検出（純粋関数）。
//!
//! ラップ *カウント* の意味付けは `sim-race` の責務である。
//! ここでは幾何的な **跨ぎ検出プリミティブ** のみを提供する。

use crate::track::Track;

/// スタート/フィニッシュラインの跨ぎ判定結果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LapCrossing {
    /// 跨いでいない。
    None,
    /// 正方向にスタート/フィニッシュラインを跨いだ。
    Forward,
    /// 逆走で跨いだ。
    Backward,
    /// 1 tick の移動量が `max_ds` を超えた。テレポート / リセットの疑い。
    /// **この場合ラップを加算してはならない。**
    Suspect,
}

/// S/F ラインからの前進距離（長さ `length` の閉コース）。順位 `(laps_completed, s)` の `s` と
/// 積算距離 `laps * length + s` は、周回数が増える点（S/F）を原点にしたこの値で比べる
/// （監査 A1-1-26: 弧長の原点 0 のままだと、S/F が 0 でないコースで順位が逆転する）。
///
/// - `start_finish_s == 0` では `s` をそのまま返す（折り返しを通さない。`s` が端の `length`
///   ちょうどのときも含めて 1 ビットも変えない）。
/// - S/F のごくわずかに手前では、丸めで `length` ちょうどになりうる（`wrap_periodic` の端、
///   A1-1-01）。これは「この周の終わり」なので 0 に倒さない（倒すと 1 周ぶん後ろに落ちる）。
#[inline]
pub fn distance_from_start_finish(s: f64, start_finish_s: f64, length: f64) -> f64 {
    if start_finish_s == 0.0 {
        s
    } else {
        sim_math::wrap_periodic(s - start_finish_s, length)
    }
}

/// `prev_s` から `new_s` への移動でスタート/フィニッシュラインを跨いだか判定する。
///
/// `max_ds` は 1 tick で移動しうる最大距離 [m]（例: 60 Hz で 110 m/s なら 1.83 m。
/// 余裕を見て 5.0 m 程度を渡す）。これを超える移動は `Suspect` とし、
/// ラップカウントの暴走を構造的に防ぐ。
pub fn detect_lap_crossing(track: &Track, prev_s: f64, new_s: f64, max_ds: f64) -> LapCrossing {
    let delta = track.signed_delta_s(prev_s, new_s);
    if delta.abs() > max_ds {
        return LapCrossing::Suspect;
    }

    let sf = track.start_finish_s();
    // `sf` からの符号付き相対位置。ラインをまだ越えていなければ負、越えていれば非負。
    let rel_prev = track.signed_delta_s(sf, prev_s);
    // 短い移動 `delta` の範囲では、ラップ境界での折り返しを考慮しない
    // 「巻き戻しなしの」相対位置として `rel_prev + delta` が使える（対蹠点で折り返さない）。
    line_crossing(rel_prev, delta)
}

/// 線からの符号付き相対位置 `rel_prev` [m]（手前が負）から `delta` [m] 動いたときの跨ぎ。
/// [`detect_lap_crossing`] の判定そのもので、`Track` を持たない呼び出し元（青旗）も使う。
///
/// 線上ちょうどは「先」側に属する。前進で線上に着けば前進跨ぎ、線上から戻れば後退跨ぎ。
/// どちら向きも同じ区切りなので、線の上を往復しても前進と後退が同じ回数になる
/// （監査 A1-1-25）。
#[inline]
pub fn line_crossing(rel_prev: f64, delta: f64) -> LapCrossing {
    let raw = rel_prev + delta;
    if rel_prev < 0.0 && raw >= 0.0 {
        LapCrossing::Forward
    } else if rel_prev >= 0.0 && raw < 0.0 {
        LapCrossing::Backward
    } else {
        LapCrossing::None
    }
}

/// S/F ラインを越えた回数。前進で +1、後退で -1 と数え、その最高値を新しく超えた前進だけを
/// 1 周とみなす。線の上で戻って越え直しても、逆走で越えて戻っても、周は増えない。
/// `World` の `laps_completed` と `LapTimer` がこの同じ規則で数える（監査 A1-1-25、A3-3ab-14）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LineCounter {
    count: i64,
    high_water: i64,
}

impl LineCounter {
    /// 跨ぎを 1 回数える。周が 1 つ増えるとき `true`。
    #[inline]
    pub fn record(&mut self, crossing: LapCrossing) -> bool {
        match crossing {
            LapCrossing::Forward => self.count += 1,
            LapCrossing::Backward => self.count -= 1,
            LapCrossing::None | LapCrossing::Suspect => {}
        }
        let new_lap = self.count > self.high_water;
        self.high_water = self.high_water.max(self.count);
        new_lap
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
