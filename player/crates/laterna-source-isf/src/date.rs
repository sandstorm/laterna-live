//! ISF's DATE uniform.

/// UTC date as ISF's DATE: (year, month, day, seconds into the day).
pub(crate) fn date_now() -> [f32; 4] {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
    let days = (t / 86400.0).floor() as i64;
    let secs = t - days as f64 * 86400.0;
    // days since 1970-01-01 to a civil date (Howard Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (m <= 2) as i64;
    [y as f32, m as f32, d as f32, secs as f32]
}
