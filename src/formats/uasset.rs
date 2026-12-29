// Moving a cooked data asset to another package path. The header (.uasset) names its own path
// twice, in the summary and in the name map, and stores absolute offsets that shift with it.
// Only the simple layout of single-export data tables is supported; anything else is refused.
use super::ue::Reader;
use anyhow::{Context, Result, ensure};
use std::ops::Range;

const TOTAL_SIZE: usize = 0x1c;
const PATH: usize = 0x20;
/// 32-bit offset fields, relative to the end of the path in the summary: names, soft object paths,
/// gatherable text, exports, imports, depends, asset registry, preload dependencies.
const OFFSETS: [usize; 8] = [8, 16, 24, 32, 40, 44, 0x88, 0xa0];
const NAME_COUNT: usize = 4;
const EXPORT_COUNT: usize = 28;
const EXPORT_OFFSET: usize = 32;
const BULK_DATA_START: usize = 0x8c;
/// Within the export entry.
const SERIAL_SIZE: usize = 28;
const SERIAL_OFFSET: usize = 36;

/// Positions of the package path (with length prefix) in the summary and, plus 4 hash bytes, in the name map.
struct Header {
    path: Range<usize>,
    name: Range<usize>,
}

impl Header {
    fn read(asset: &[u8]) -> Result<Self> {
        let mut r = Reader::at(asset, PATH);
        let package = r.fstring()?;
        let path = PATH..r.pos;
        let count = int(asset, path.end + NAME_COUNT)?;
        let mut names = Reader::at(asset, int(asset, path.end + OFFSETS[0])?);
        for _ in 0..count {
            let start = names.pos;
            let text = names.fstring()?;
            names.bytes(4)?;
            if text == package {
                return Ok(Self { path, name: start..names.pos });
            }
        }
        anyhow::bail!("package path not in the name map")
    }
}

/// Returns the header of `asset` (whose .uexp has `data_len` bytes) with the package path of `target`.
pub fn move_to(asset: &[u8], data_len: usize, target: &[u8]) -> Result<Vec<u8>> {
    let old = Header::read(asset)?;
    let new = Header::read(target)?;
    let field = |offset: usize| old.path.end + offset;
    let export = int(asset, field(EXPORT_OFFSET))?;
    // The .uexp ends with a 4-byte tag that is not part of the export.
    let data = data_len.checked_sub(4).context("empty asset data")?;
    ensure!(
        int(asset, TOTAL_SIZE)? == asset.len()
            && int(asset, field(EXPORT_COUNT))? == 1
            && int(asset, field(BULK_DATA_START))? == asset.len() + data
            && int(asset, export + SERIAL_SIZE)? == data
            && int(asset, export + SERIAL_OFFSET)? == asset.len(),
        "unexpected asset layout"
    );
    let moved = |offset: usize| {
        let mut result = offset;
        for (old, new) in [(&old.path, &new.path), (&old.name, &new.name)] {
            if offset >= old.end {
                result = result + new.len() - old.len();
            }
        }
        result
    };
    let mut out = asset.to_vec();
    let positions = OFFSETS.iter().map(|&o| field(o)).chain([TOTAL_SIZE, field(BULK_DATA_START), export + SERIAL_OFFSET]);
    for position in positions {
        let value = moved(int(asset, position)?) as u32;
        out[position..position + 4].copy_from_slice(&value.to_le_bytes());
    }
    // Back to front, so the first range stays valid.
    out.splice(old.name, target[new.name].iter().copied());
    out.splice(old.path, target[new.path].iter().copied());
    Ok(out)
}

fn int(data: &[u8], position: usize) -> Result<usize> {
    Ok(Reader::at(data, position).u32()? as usize)
}
