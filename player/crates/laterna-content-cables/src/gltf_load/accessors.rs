//! Accessor buffers (parseGltf): typed views of the binary chunk.

use gltf::json;

// ---------------------------------------------------------------------------------------------
// accessor buffers (parseGltf)

#[derive(Clone)]
pub(super) enum AccData {
    F32(Vec<f32>),
    U32(Vec<u32>),
    U16(Vec<u16>),
    U8(Vec<u8>),
    I8(Vec<i8>),
    /// unknown component type (SHORT): the JavaScript pushes null
    Null,
}

#[derive(Clone)]
pub(super) struct AccBuf {
    pub(super) data: AccData,
    /// dataBuff.cblStride: numComps for 4-byte types, the byte stride for the others
    pub(super) cbl_stride: usize,
}

impl AccBuf {
    pub(super) fn floats(&self) -> Vec<f32> {
        match &self.data {
            AccData::F32(v) => v.clone(),
            AccData::U32(v) => v.iter().map(|&x| x as f32).collect(),
            AccData::U16(v) => v.iter().map(|&x| x as f32).collect(),
            AccData::U8(v) => v.iter().map(|&x| x as f32).collect(),
            AccData::I8(v) => v.iter().map(|&x| x as f32).collect(),
            AccData::Null => vec![],
        }
    }
}

pub(super) fn num_comps(t: &json::validation::Checked<json::accessor::Type>) -> usize {
    use json::accessor::Type;
    match t {
        json::validation::Checked::Valid(Type::Scalar) => 1,
        json::validation::Checked::Valid(Type::Vec2) => 2,
        json::validation::Checked::Valid(Type::Vec3) => 3,
        json::validation::Checked::Valid(Type::Vec4) => 4,
        json::validation::Checked::Valid(Type::Mat4) => 16,
        _ => 0, // console.error("unknown accessor type")
    }
}

/// The accessor loop of parseGltf: reads from the BIN chunk with the view's byteStride.
/// DataView reads out of range throw in the browser (the whole load fails): Err here.
pub(super) fn read_accessors(root: &json::Root, bin: &[u8]) -> Result<Vec<AccBuf>, String> {
    use json::accessor::ComponentType as C;
    let mut out = vec![];
    if root.buffer_views.is_empty() {
        return Ok(out); // `if (views)`
    }
    for acc in &root.accessors {
        let Some(view) = acc.buffer_view.and_then(|v| root.buffer_views.get(v.value())) else { continue };
        let nc = num_comps(&acc.type_);
        let num = acc.count.0 as usize * nc;
        let mut pos = view.byte_offset.map(|o| o.0 as usize).unwrap_or(0) + acc.byte_offset.map(|o| o.0 as usize).unwrap_or(0);
        let view_stride = view.byte_stride.map(|s| s.0).unwrap_or(0);
        let ct = match &acc.component_type {
            json::validation::Checked::Valid(t) => Some(t.0),
            _ => None,
        };
        let size = match ct {
            Some(C::F32) | Some(C::U32) => 4,
            Some(C::U16) => 2,
            Some(C::U8) | Some(C::I8) => 1,
            _ => 0,
        };
        if size == 0 {
            out.push(AccBuf { data: AccData::Null, cbl_stride: 0 });
            continue;
        }
        let stride = if view_stride == 0 { size } else { view_stride };
        let mut bytes: Vec<&[u8]> = Vec::with_capacity(num);
        for j in 0..num {
            let b = bin.get(pos..pos + size).ok_or_else(|| format!("accessor read out of range at {}", pos))?;
            bytes.push(b);
            if stride != size && (j + 1) % nc == 0 {
                pos = (pos + stride).wrapping_sub(nc * size);
            }
            pos += size;
        }
        let data = match ct.unwrap() {
            C::F32 => AccData::F32(bytes.iter().map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()),
            C::U32 => AccData::U32(bytes.iter().map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()),
            C::U16 => AccData::U16(bytes.iter().map(|b| u16::from_le_bytes([b[0], b[1]])).collect()),
            C::U8 => AccData::U8(bytes.iter().map(|b| b[0]).collect()),
            _ => AccData::I8(bytes.iter().map(|b| b[0] as i8).collect()),
        };
        let cbl_stride = if size == 4 { nc } else { stride };
        out.push(AccBuf { data, cbl_stride });
    }
    Ok(out)
}
