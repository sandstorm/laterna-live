//! Font files as ttf-parser reads them: WOFF and WOFF2 decoded to sfnt.


// --- text ---
/// A font file as the browser's FontFace accepts it, as plain sfnt (TrueType/OpenType) data.
/// WOFF 1 is unpacked (zlib per table); WOFF 2 needs Brotli plus the glyf/loca transforms and
/// is not supported.
pub fn decode_font_file(b: &[u8]) -> Result<Vec<u8>, String> {
    let be32 = |o: usize| -> Result<u32, String> {
        b.get(o..o + 4).map(|s| u32::from_be_bytes([s[0], s[1], s[2], s[3]])).ok_or_else(|| "truncated font file".to_string())
    };
    match b.get(0..4) {
        Some(b"wOFF") => {}
        Some(b"wOF2") => return Err("WOFF2 fonts are not supported".into()),
        Some(_) => return Ok(b.to_vec()),
        None => return Err("empty font file".into()),
    }
    let flavor = be32(4)?;
    let num = (be32(12)? >> 16) as usize;
    let mut tables = vec![];
    for i in 0..num {
        let d = 44 + i * 20;
        let (tag, off, comp, orig, sum) = (be32(d)?, be32(d + 4)? as usize, be32(d + 8)? as usize, be32(d + 12)? as usize, be32(d + 16)?);
        let src = b.get(off..off + comp).ok_or("truncated WOFF table")?;
        let data = if comp < orig {
            zune_inflate::DeflateDecoder::new(src).decode_zlib().map_err(|e| format!("WOFF table: {:?}", e))?
        } else {
            src.to_vec()
        };
        if data.len() != orig {
            return Err("WOFF table has the wrong size".into());
        }
        tables.push((tag, sum, data));
    }
    // sfnt offset table + table records, tables 4-byte aligned
    let mut sel = 0u16;
    while (2u32 << sel) <= num as u32 {
        sel += 1;
    }
    let range = (1u16 << sel) * 16;
    let mut out = Vec::new();
    out.extend(flavor.to_be_bytes());
    out.extend((num as u16).to_be_bytes());
    out.extend(range.to_be_bytes());
    out.extend(sel.to_be_bytes());
    out.extend(((num as u16) * 16 - range).to_be_bytes());
    let mut off = 12 + 16 * num;
    for (tag, sum, data) in &tables {
        out.extend(tag.to_be_bytes());
        out.extend(sum.to_be_bytes());
        out.extend((off as u32).to_be_bytes());
        out.extend((data.len() as u32).to_be_bytes());
        off += data.len().div_ceil(4) * 4;
    }
    for (_, _, data) in &tables {
        out.extend(data);
        out.resize(out.len().div_ceil(4) * 4, 0);
    }
    Ok(out)
}
