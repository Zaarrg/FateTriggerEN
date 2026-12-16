// Writing a small override pak: uncompressed, unencrypted file data, encrypted index
// (path hash index + full directory index) in the same version as the game's paks.
use super::{Footer, MAGIC};
use crate::formats::crypto::{self, Key};
use crate::formats::hash;
use crate::formats::ue::write_fstring;
use sha1::{Digest, Sha1};
use std::collections::BTreeMap;

/// `files` maps game-relative paths (`S1Game/...`) to contents. Mount point is the game root.
pub fn write(files: &BTreeMap<String, Vec<u8>>, key: &Key, base: &Footer) -> Vec<u8> {
    let mut data = Vec::new();
    let mut encoded = Vec::new();
    let mut dirs: BTreeMap<String, BTreeMap<String, u32>> = BTreeMap::from([("/".into(), BTreeMap::new())]);
    let mut path_index = Vec::new();
    for (path, content) in files {
        let offset = data.len() as u32;
        data.extend([0u8; 8]);
        data.extend((content.len() as u64).to_le_bytes());
        data.extend((content.len() as u64).to_le_bytes());
        data.extend(0u32.to_le_bytes());
        data.extend(Sha1::digest(content));
        data.push(0);
        data.extend(0u32.to_le_bytes());
        data.extend(content);
        let location = encoded.len() as u32;
        encoded.extend(((1u32 << 31) | (1 << 30) | (1 << 29)).to_le_bytes());
        encoded.extend(offset.to_le_bytes());
        encoded.extend((content.len() as u32).to_le_bytes());
        let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
        let mut parent = String::new();
        for part in dir.split('/').filter(|p| !p.is_empty()) {
            parent += part;
            parent += "/";
            dirs.entry(parent.clone()).or_default();
        }
        dirs.get_mut(&parent).unwrap_or_else(|| unreachable!()).insert(name.into(), location);
        path_index.push((hash::path_hash(path, 0), location));
    }
    let mut phi = (path_index.len() as u32).to_le_bytes().to_vec();
    path_index.iter().for_each(|(h, l)| {
        phi.extend(h.to_le_bytes());
        phi.extend(l.to_le_bytes());
    });
    phi.extend(0u32.to_le_bytes());
    let mut fdi = (dirs.len() as u32).to_le_bytes().to_vec();
    for (dir, names) in &dirs {
        write_fstring(&mut fdi, dir);
        fdi.extend((names.len() as u32).to_le_bytes());
        for (name, location) in names {
            write_fstring(&mut fdi, name);
            fdi.extend(location.to_le_bytes());
        }
    }
    pad(&mut phi);
    pad(&mut fdi);
    let phi_offset = data.len() as u64;
    let fdi_offset = phi_offset + phi.len() as u64;
    let mut index = Vec::new();
    write_fstring(&mut index, "../../../");
    index.extend((files.len() as u32).to_le_bytes());
    index.extend(0u64.to_le_bytes());
    for (offset, blob) in [(phi_offset, &phi), (fdi_offset, &fdi)] {
        index.extend(1u32.to_le_bytes());
        index.extend(offset.to_le_bytes());
        index.extend((blob.len() as u64).to_le_bytes());
        index.extend(Sha1::digest(blob));
    }
    index.extend((encoded.len() as u32).to_le_bytes());
    index.extend(&encoded);
    index.extend(0u32.to_le_bytes());
    pad(&mut index);
    let index_offset = fdi_offset + fdi.len() as u64;
    let index_hash = Sha1::digest(&index);
    let mut out = data;
    for mut blob in [phi, fdi, index.clone()] {
        crypto::ecb(key, &mut blob, true);
        out.extend(blob);
    }
    out.extend([0u8; 16]);
    out.push(1);
    out.extend(MAGIC.to_le_bytes());
    out.extend(base.version.to_le_bytes());
    out.extend(index_offset.to_le_bytes());
    out.extend((index.len() as u64).to_le_bytes());
    out.extend(index_hash);
    out.extend(&base.compression);
    out
}

fn pad(data: &mut Vec<u8>) {
    data.resize(data.len().div_ceil(16) * 16, 0);
}
