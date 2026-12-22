//! Operate as an app on a tablet's home screen: its manifest and icon. It starts with the PIN (an app there has
//! cookies of its own), and the system fetches both without the browser's cookie, so their addresses carry it too.

use serde_json::{json, Value};

/// The sizes of the icon there are (/icon-<n>.png).
pub(crate) const ICON_SIZES: [u32; 3] = [180, 192, 512];

/// /app.webmanifest
pub(crate) fn manifest(pin: &str) -> Value {
    let icon = |n: u32| json!({"src": format!("/icon-{}.png?pin={}", n, pin), "sizes": format!("{0}x{0}", n), "type": "image/png", "purpose": "any maskable"});
    json!({
        "name": "Laterna Live Switcher", "short_name": "Switcher", "id": "/", "start_url": format!("/?pin={}", pin), "scope": "/",
        "display": "fullscreen", "display_override": ["fullscreen", "standalone"], "background_color": "#0c0c0c", "theme_color": "#0c0c0c",
        "icons": [icon(192), icon(512)],
    })
}

/// Laterna's sign, an L of pixels with a beam of light from its corner: column, row, how bright (0..1). Also the terminal's banner.
pub const SIGN: [(u32, u32, f32); 16] = [
    (0, 0, 1.0), (0, 1, 1.0), (0, 2, 1.0), (0, 3, 1.0), (0, 4, 1.0), (0, 5, 1.0), (1, 5, 1.0), (2, 5, 1.0), (3, 5, 1.0),
    (1, 4, 0.8), (2, 4, 0.35), (2, 3, 0.6), (3, 3, 0.4), (3, 2, 0.3), (4, 2, 0.22), (4, 1, 0.14),
];

/// The app's icon, `n` pixels wide: the sign, light on dark (the same as the SVG in the pages' top bar). PNG.
pub(crate) fn icon(n: u32) -> Vec<u8> {
    const GROUND: f32 = 20.0;
    const LIGHT: f32 = 236.0;
    // six rows in the middle 60 % (a round mask cuts the corners), each pixel 82 % of its cell
    let cell = n as f32 * 0.1;
    let (left, top) = ((n as f32 - 5.0 * cell) / 2.0, (n as f32 - 6.0 * cell) / 2.0);
    let mut px = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (u, v) = ((x as f32 + 0.5 - left) / cell, (y as f32 + 0.5 - top) / cell);
            let lit = SIGN.iter().find(|(column, row, _)| (0.0..0.82).contains(&(u - *column as f32)) && (0.0..0.82).contains(&(v - *row as f32)));
            let grey = (GROUND + (LIGHT - GROUND) * lit.map_or(0.0, |(_, _, bright)| *bright)) as u8;
            px.extend([grey, grey, grey, 255]);
        }
    }
    laterna_base_media::png::encode_rgba(n, n, &px)
}
