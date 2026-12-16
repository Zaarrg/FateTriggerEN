// Unreal LocRes v3 (Game.locres): read, add entries, write.
// Writing an unmodified file gives back the exact same bytes.
use crate::formats::hash;
use crate::formats::ue::{Reader, write_fstring};
use anyhow::{Result, ensure};
use std::collections::HashMap;

const MAGIC: [u8; 16] = [0x0e, 0x14, 0x74, 0x75, 0x67, 0x4a, 0x03, 0xfc, 0x4a, 0x15, 0x90, 0x9d, 0xc3, 0x37, 0x7f, 0x1b];

struct Entry {
    key_hash: u32,
    key: String,
    source_hash: u32,
    string: usize,
}

struct Namespace {
    hash: u32,
    name: String,
    entries: Vec<Entry>,
}

pub struct LocRes {
    namespaces: Vec<Namespace>,
    strings: Vec<(String, i32)>,
}

impl LocRes {
    pub fn read(data: &[u8]) -> Result<Self> {
        ensure!(data.len() > 29 && data[..16] == MAGIC && data[16] == 3, "Not a LocRes v3 file.");
        let mut strings_reader = Reader::at(data, i64::from_le_bytes(data[17..25].try_into()?) as usize);
        let strings = (0..strings_reader.i32()?).map(|_| Ok((strings_reader.fstring()?, strings_reader.i32()?))).collect::<Result<_>>()?;
        let mut r = Reader::at(data, 29);
        let namespaces = (0..r.u32()?)
            .map(|_| {
                let (hash, name) = (r.u32()?, r.fstring()?);
                let entries = (0..r.u32()?)
                    .map(|_| Ok(Entry { key_hash: r.u32()?, key: r.fstring()?, source_hash: r.u32()?, string: r.i32()? as usize }))
                    .collect::<Result<_>>()?;
                Ok(Namespace { hash, name, entries })
            })
            .collect::<Result<_>>()?;
        Ok(Self { namespaces, strings })
    }

    /// All entries as (namespace, key) -> text.
    pub fn texts(&self) -> HashMap<(String, String), String> {
        self.namespaces
            .iter()
            .flat_map(|ns| ns.entries.iter().map(|e| ((ns.name.clone(), e.key.clone()), self.strings[e.string].0.clone())))
            .collect()
    }

    /// Adds an entry, or replaces the text of an existing one.
    pub fn set(&mut self, namespace: &str, key: &str, source: &str, text: &str) {
        let index = match self.namespaces.iter().position(|ns| ns.name == namespace) {
            Some(index) => index,
            None => {
                self.namespaces.push(Namespace { hash: hash::text_key_hash(namespace), name: namespace.into(), entries: Vec::new() });
                self.namespaces.len() - 1
            }
        };
        self.strings.push((text.into(), 1));
        let entry = Entry { key_hash: hash::text_key_hash(key), key: key.into(), source_hash: hash::source_hash(source), string: self.strings.len() - 1 };
        let entries = &mut self.namespaces[index].entries;
        match entries.iter().position(|e| e.key == key) {
            Some(i) => {
                self.strings[entries[i].string].1 -= 1;
                entries[i] = entry;
            }
            None => entries.push(entry),
        }
    }

    pub fn write(&self) -> Vec<u8> {
        let mut body = Vec::new();
        for ns in &self.namespaces {
            body.extend(ns.hash.to_le_bytes());
            write_string(&mut body, &ns.name);
            body.extend((ns.entries.len() as u32).to_le_bytes());
            for e in &ns.entries {
                body.extend(e.key_hash.to_le_bytes());
                write_string(&mut body, &e.key);
                body.extend(e.source_hash.to_le_bytes());
                body.extend((e.string as i32).to_le_bytes());
            }
        }
        let total: usize = self.namespaces.iter().map(|ns| ns.entries.len()).sum();
        let mut out = MAGIC.to_vec();
        out.push(3);
        out.extend((33 + body.len() as i64).to_le_bytes());
        out.extend((total as u32).to_le_bytes());
        out.extend((self.namespaces.len() as u32).to_le_bytes());
        out.extend(body);
        out.extend((self.strings.len() as i32).to_le_bytes());
        for (text, refs) in &self.strings {
            write_string(&mut out, text);
            out.extend(refs.to_le_bytes());
        }
        out
    }
}

/// LocRes stores empty strings with their terminator (length 1), unlike regular FStrings.
fn write_string(out: &mut Vec<u8>, text: &str) {
    if text.is_empty() {
        out.extend([1, 0, 0, 0, 0]);
    } else {
        write_fstring(out, text);
    }
}

#[cfg(test)]
impl LocRes {
    /// Entries whose stored hashes differ from the computed ones; `source_is_text` for the native culture.
    pub fn hash_mismatches(&self, source_is_text: bool) -> Vec<String> {
        let mut bad = Vec::new();
        for ns in &self.namespaces {
            if ns.hash != hash::text_key_hash(&ns.name) {
                bad.push(format!("namespace {}", ns.name));
            }
            for e in &ns.entries {
                let source_ok = !source_is_text || e.source_hash == hash::source_hash(&self.strings[e.string].0);
                if e.key_hash != hash::text_key_hash(&e.key) || !source_ok {
                    bad.push(format!("{}/{}", ns.name, e.key));
                }
            }
        }
        bad
    }
}
