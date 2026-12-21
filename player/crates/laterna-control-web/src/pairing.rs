//! Pairing a tablet: the page's address with the PIN as a QR code.

use qrcode::render::svg::Color;
use qrcode::QrCode;

/// Pixels: the picture scales, this is what it is drawn for.
const SIZE: u32 = 240;

/// `address` as a QR code (SVG), black on white with the white margin a camera needs. None: too long for one.
pub(crate) fn qr_code(address: &str) -> Option<String> {
    let code = QrCode::new(address).ok()?;
    Some(code.render().min_dimensions(SIZE, SIZE).quiet_zone(true).dark_color(Color("#000")).light_color(Color("#fff")).build())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_svg_of_its_own() {
        let svg = qr_code("http://show-mac.local:8600/?pin=4711").unwrap();
        assert!(svg.contains("<svg") && svg.contains("#fff"));
        assert_ne!(svg, qr_code("http://show-mac.local:8600/?pin=4712").unwrap());
        assert_eq!(qr_code(&"x".repeat(5000)), None);
    }
}
