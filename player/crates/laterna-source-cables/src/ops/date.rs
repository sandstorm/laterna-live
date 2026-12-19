//! Ops.Date.*: local date and time.

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::Registry;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

// Ops.Date.DateAndTime -------------------------------------------------------------------------------

#[repr(C)]
struct Tm {
    sec: i32,
    min: i32,
    hour: i32,
    mday: i32,
    mon: i32,
    year: i32,
    wday: i32,
    yday: i32,
    isdst: i32,
    gmtoff: std::ffi::c_long,
    zone: *const std::ffi::c_char,
}

extern "C" {
    fn localtime_r(t: *const i64, out: *mut Tm) -> *mut Tm;
}

/// Date.now(): the wall clock when playing live, the protocol's virtual clock in renders
fn date_now(e: &Engine) -> f64 {
    if laterna_base_media::audio::LIVE.load(std::sync::atomic::Ordering::Relaxed) {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as f64).unwrap_or(0.0)
    } else {
        1_700_000_000_000.0 + e.now * 1000.0
    }
}

struct DateAndTime {
    out: [PortId; 7],
    rate: PortId,
    update_rate: f64,
    due: f64,
}

pub fn date_and_time(b: &mut Builder) -> Box<dyn Op> {
    let out = ["Year", "Month", "Day", "Hours", "Minutes", "Seconds", "Timestamp"].map(|n| b.out_number(n));
    let rate = b.in_float("Update Rate", 500.0);
    b.before_frame();
    let mut op = DateAndTime { out, rate, update_rate: 500.0, due: 0.0 };
    // setTimeout(update, 500), then update(), which starts a second chain with the same due times
    op.update(b.e);
    op.due = b.e.timeout_due(0.5);
    Box::new(op)
}

impl DateAndTime {
    fn update(&mut self, e: &mut Engine) {
        let ms = date_now(e);
        let secs = (ms / 1000.0).floor() as i64;
        let mut tm: Tm = unsafe { std::mem::zeroed() };
        unsafe { localtime_r(&secs, &mut tm) };
        let v = [tm.year as f64 + 1900.0, tm.mon as f64, tm.mday as f64, tm.hour as f64, tm.min as f64, tm.sec as f64];
        // set order: seconds, minutes, hours, day, month, year, then the timestamp
        for k in (0..6).rev() {
            e.set_num(self.out[k], v[k]);
        }
        e.set_num(self.out[6], ms);
    }
}

impl Op for DateAndTime {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        let r = e.num(self.rate);
        if p == self.rate && r != 0.0 && r >= 50.0 {
            self.update_rate = r;
        }
    }
    fn before_frame(&mut self, e: &mut Engine, now: f64) {
        while self.due <= now {
            let prev = e.timer_now.replace(self.due);
            self.update(e);
            self.due = e.timeout_due(self.update_rate / 1000.0);
            e.timer_now = prev;
        }
    }
}

/// Days since 1970-01-01 -> (year, month 0-11, day 1-31), proleptic Gregorian (Howard Hinnant's civil_from_days)
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m - 1, d)
}

/// Ops.Date.DateDifference: the UTC fields of new Date(ts1 - ts2)
pub fn date_difference(b: &mut Builder) -> Box<dyn Op> {
    let ports = [
        F("Timestamp 1", 0.0), F("Timestamp 2", 0.0), B("Stop at 0", false),
        ON("Year", 0.0), ON("Month", 0.0), ON("Day", 0.0), ON("Hours", 0.0), ON("Minutes", 0.0), ON("Seconds", 0.0), ON("Milliseconds", 0.0), ON("Diff", 0.0),
    ];
    func(b, &ports, false, |c, ev| {
        if !matches!(ev, Ev::Change(0 | 1)) {
            return;
        }
        // TimeClip: NaN beyond +-8.64e15, else truncated
        let clip = |t: f64| if !t.is_finite() || t.abs() > 8.64e15 { f64::NAN } else { t.trunc() + 0.0 };
        let mut t = clip(c.n(0) - c.n(1));
        c.set(10, t);
        if c.b(2) && t < 0.0 {
            t = 0.0;
        }
        let f = if t.is_nan() {
            [f64::NAN; 7]
        } else {
            let ms = t as i64;
            let days = ms.div_euclid(86_400_000);
            let rem = ms.rem_euclid(86_400_000);
            let (y, m, d) = civil_from_days(days);
            [(rem % 1000) as f64, (rem / 1000 % 60) as f64, (rem / 60_000 % 60) as f64, (rem / 3_600_000) as f64, (d - 1) as f64, m as f64, (y - 1970) as f64]
        };
        // set order: ms, s, min, h, day, month, year
        for (k, port) in [9, 8, 7, 6, 5, 4, 3].into_iter().enumerate() {
            c.set(port, f[k]);
        }
    })
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Date.DateAndTime", date_and_time);
    r.insert("Ops.Date.DateDifference", date_difference);
}
