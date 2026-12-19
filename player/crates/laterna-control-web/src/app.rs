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
        "display": "fullscreen", "display_override": ["fullscreen", "standalone"], "background_color": "#141414", "theme_color": "#141414",
        "icons": [icon(192), icon(512)],
    })
}

/// The app's icon, `n` pixels wide: the grid's pads (blue SEL, red PGM, green PVW) on black. PNG.
pub(crate) fn icon(n: u32) -> Vec<u8> {
    const PADS: [[[u8; 3]; 3]; 3] = [
        [[58, 58, 58], [47, 125, 246], [58, 58, 58]],
        [[58, 58, 58], [224, 35, 28], [58, 58, 58]],
        [[31, 174, 60], [58, 58, 58], [58, 58, 58]],
    ];
    let mut px = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            // the pads within the middle 64 % (a round mask cuts the corners), each 80 % of its cell
            let at = |v: u32| (v as f32 / n as f32 - 0.18) / 0.64 * 3.0;
            let (u, v) = (at(x), at(y));
            let inside = |v: f32| (0.0..3.0).contains(&v) && (0.1..0.9).contains(&v.fract());
            let [r, g, b] = if inside(u) && inside(v) { PADS[v as usize][u as usize] } else { [20, 20, 20] };
            px.extend([r, g, b, 255]);
        }
    }
    laterna_base_media::png::encode_rgba(n, n, &px)
}
