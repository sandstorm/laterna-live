//! JPEG encoding: a live picture small enough to send many times a second (the 3D view in the page).

/// `rgba` (`width` x `height`, the top row first) as a JPEG of this quality (1..100); alpha is left out.
pub fn encode_rgba(width: u16, height: u16, rgba: &[u8], quality: u8) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, quality).encode(rgba, width, height, jpeg_encoder::ColorType::Rgba).map_err(|e| e.to_string())?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_picture_comes_back_about_the_same() {
        let (w, h) = (32u16, 16u16);
        let rgba: Vec<u8> = (0..w as usize * h as usize).flat_map(|i| [(i % 32 * 8) as u8, 100, 200, 255]).collect();
        let jpeg = super::encode_rgba(w, h, &rgba, 80).unwrap();
        let back = crate::image::decode(&jpeg).unwrap();
        assert_eq!((back.width, back.height), (w as u32, h as u32));
        assert!((back.data[4 * 5 + 1] as i32 - 100).abs() < 12, "{}", back.data[4 * 5 + 1]);
    }
}
