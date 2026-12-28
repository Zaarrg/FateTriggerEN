// Reading UE pak files (footer version 14, stock v11 index layout): AES-encrypted index,
// full directory index for paths, encoded entries, Oodle-compressed data.
use super::{FOOTER_LEN, Footer, MAGIC};
use crate::formats::crypto::{self, Key};
use crate::formats::ue::Reader;
use anyhow::{Context, Result, bail, ensure};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

pub struct Entry {
    /// Path relative to the game root, e.g. `S1Game/Content/DataTable/DT_ItemConfig.uexp`.
    pub path: String,
    offset: u64,
    size: u64,
    method: u32,
    encrypted: bool,
    blocks: Vec<(u64, u64)>,
    block_size: u64,
}

pub struct Pak {
    /// File name, for messages.
    pub name: String,
    file: File,
    len: u64,
    key: Key,
    pub footer: Footer,
    pub entries: Vec<Entry>,
}

impl Pak {
    pub fn open(path: &Path, key: &Key) -> Result<Self> {
        let mut file = File::open(path).with_context(|| format!("Cannot open {}", path.display()))?;
        let footer = read_footer(&mut file)?;
        let len = file.metadata()?.len();
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let mut pak = Self { name, file, len, key: *key, footer, entries: Vec::new() };
        let index = pak.read_blob(pak.footer.index_offset, pak.footer.index_size)?;
        let mut r = Reader::at(&index, 0);
        let mount = r.fstring()?;
        let mount = mount.trim_start_matches("../").to_string();
        r.bytes(12)?;
        let mut fdi = None;
        for part in 0..2 {
            if r.u32()? != 0 {
                let (offset, size) = (r.u64()?, r.u64()?);
                r.bytes(20)?;
                if part == 1 {
                    fdi = Some((offset, size));
                }
            }
        }
        let encoded_len = r.u32()? as usize;
        let encoded = r.bytes(encoded_len)?.to_vec();
        ensure!(r.u32()? == 0, "Unsupported pak: non-encoded entries");
        let (offset, size) = fdi.context("Pak has no directory index")?;
        let dirs = pak.read_blob(offset, size)?;
        let mut d = Reader::at(&dirs, 0);
        for _ in 0..d.u32()? {
            let dir = d.fstring()?;
            let dir = if dir == "/" { "" } else { dir.as_str() };
            for _ in 0..d.u32()? {
                let name = d.fstring()?;
                let location = d.i32()?;
                ensure!(location >= 0, "Unsupported pak: non-encoded entry");
                pak.entries.push(decode_entry(&encoded, location as usize, format!("{mount}{dir}{name}"))?);
            }
        }
        Ok(pak)
    }

    /// Reads and decompresses one file.
    pub fn read(&mut self, entry: &Entry) -> Result<Vec<u8>> {
        if entry.method == 0 {
            let mut data = self.read_at(entry.offset, entry.size, entry.encrypted)?;
            data.truncate(entry.size as usize);
            return Ok(data);
        }
        ensure!(self.footer.compression(entry.method) == "Oodle", "Unsupported compression in {}", entry.path);
        let mut out = vec![0u8; entry.size as usize];
        let mut written = 0;
        let mut extractor = oozextract::Extractor::new();
        for &(start, end) in &entry.blocks {
            let raw = self.read_at(start, end - start, entry.encrypted)?;
            let want = entry.block_size.min(entry.size - written as u64) as usize;
            let n = extractor.read_from_slice(&raw[..(end - start) as usize], &mut out[written..written + want]).map_err(|e| anyhow::anyhow!("Oodle: {e:?}"))?;
            ensure!(n == want, "Oodle size mismatch in {}", entry.path);
            written += n;
        }
        Ok(out)
    }

    fn read_at(&mut self, offset: u64, len: u64, encrypted: bool) -> Result<Vec<u8>> {
        let len = if encrypted { len.div_ceil(16) * 16 } else { len };
        ensure!(offset.checked_add(len).is_some_and(|end| end <= self.len), "data outside the file, incomplete or damaged");
        let mut data = vec![0u8; len as usize];
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.read_exact(&mut data)?;
        if encrypted {
            crypto::ecb(&self.key, &mut data, false);
        }
        Ok(data)
    }

    fn read_blob(&mut self, offset: u64, size: u64) -> Result<Vec<u8>> {
        let encrypted = self.footer.encrypted_index;
        self.read_at(offset, size, encrypted)
    }
}

/// Reads the footer and the first 16 bytes of the index (used to find the pak key).
pub fn read_footer(file: &mut File) -> Result<Footer> {
    let len = file.seek(SeekFrom::End(0))?;
    ensure!(len >= FOOTER_LEN, "not a pak file, only {len} bytes");
    let mut raw = vec![0u8; FOOTER_LEN as usize];
    file.seek(SeekFrom::Start(len - FOOTER_LEN))?;
    file.read_exact(&mut raw)?;
    let mut r = Reader::at(&raw, 16);
    let encrypted_index = r.bytes(1)?[0] != 0;
    ensure!(r.u32()? == MAGIC, "no pak signature, incomplete or another format");
    let version = r.i32()?;
    let (index_offset, index_size) = (r.u64()?, r.u64()?);
    r.bytes(20)?;
    let compression = raw[r.pos..].to_vec();
    let mut first_block = [0u8; 16];
    file.seek(SeekFrom::Start(index_offset))?;
    file.read_exact(&mut first_block)?;
    Ok(Footer { encrypted_index, version, index_offset, index_size, compression, first_block })
}

fn decode_entry(encoded: &[u8], location: usize, path: String) -> Result<Entry> {
    let mut r = Reader::at(encoded, location);
    let bits = r.u32()?;
    let block_size = if bits & 0x3f == 0x3f { r.u32()? as u64 } else { ((bits & 0x3f) as u64) << 11 };
    let method = (bits >> 23) & 0x3f;
    let mut read = |small: bool| -> Result<u64> { if small { Ok(r.u32()? as u64) } else { r.u64() } };
    let offset = read(bits & (1 << 31) != 0)?;
    let size = read(bits & (1 << 30) != 0)?;
    let compressed = if method != 0 { read(bits & (1 << 29) != 0)? } else { size };
    let encrypted = bits & (1 << 22) != 0;
    let count = ((bits >> 6) & 0xffff) as u64;
    let header = 53 + if method != 0 { 4 + count * 16 } else { 0 };
    let mut blocks = Vec::new();
    if count == 1 && !encrypted {
        blocks.push((offset + header, offset + header + compressed));
    } else {
        let mut cursor = offset + header;
        for _ in 0..count {
            let len = r.u32()? as u64;
            blocks.push((cursor, cursor + len));
            cursor += if encrypted { len.div_ceil(16) * 16 } else { len };
        }
    }
    if method != 0 && blocks.is_empty() {
        bail!("Compressed entry without blocks: {path}");
    }
    let block_size = if count == 1 { size } else { block_size };
    Ok(Entry { path, offset: offset + header, size, method, encrypted, blocks, block_size })
}
