//! What the network heard in the last seconds of sound: a tempo, its last beat and how sure it is.

/// One estimate of the network (`Net::estimate`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
    pub bpm: f64,
    /// the last beat was so many seconds before the newest sample
    pub ago: f64,
    /// 0..1
    pub confidence: f64,
    /// that beat's place in its bar of four (0: the one), if it is clear
    pub in_bar: Option<i64>,
}
