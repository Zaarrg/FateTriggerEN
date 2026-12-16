// Finds localizable Chinese text in the game's DataTables and UI widgets.
// A serialized FText stores namespace, key and source string as three FStrings in a row;
// string table assets (SD_*, ST_*) store their namespace once at the start, then key and source pairs.
// The namespace often differs from the file name (SD_Season uses "SD_Seanson"), so it is read from the data;
// when they differ, entries are recorded under both, in case the game still uses an older namespace.
use crate::game::files::GameFiles;
use anyhow::Result;
use std::collections::HashMap;

/// (namespace, key) -> Chinese source text.
pub type Texts = HashMap<(String, String), String>;

/// Folders whose assets can hold UI text. `Arts/UI` is mostly textures, so only widgets are read there.
const ROOTS: [&str; 3] = ["/Content/DataTable/", "/Content/BluePrints/", "/Plugins/TemaranWidgets/"];
const WIDGET_ROOT: &str = "/Content/Arts/UI/";
const WIDGET_PREFIXES: [&str; 4] = ["WBP_", "BP_", "UI_", "W_"];

fn wanted(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    path.ends_with(".uexp")
        && !path.contains("/CollisionStripper/")
        && (ROOTS.iter().any(|r| path.contains(r)) || (path.contains(WIDGET_ROOT) && WIDGET_PREFIXES.iter().any(|p| name.starts_with(p))))
}

pub fn scan(files: &mut GameFiles) -> Result<Texts> {
    let mut texts = Texts::new();
    files.for_each(wanted, |path, data| {
        let stem = path.rsplit('/').next().unwrap_or(path).trim_end_matches(".uexp");
        let mut namespaces = Vec::new();
        if stem.starts_with("SD_") || stem.starts_with("ST_") {
            namespaces.extend(table_namespace(data).filter(|ns| ns != stem));
            namespaces.push(stem.to_string());
        }
        scan_asset(data, &namespaces, &mut texts);
    })?;
    Ok(texts)
}

/// `table_namespaces` is empty for regular assets, or the namespaces of a string table.
fn scan_asset(data: &[u8], table_namespaces: &[String], texts: &mut Texts) {
    for start in 0..data.len().saturating_sub(4) {
        let len = i32::from_le_bytes(data[start..start + 4].try_into().unwrap());
        if !(-4000..-1).contains(&len) {
            continue;
        }
        let end = start + 4 + len.unsigned_abs() as usize * 2;
        let Some(text) = data.get(start..end).and_then(|s| utf16_string(s)) else { continue };
        if !has_cjk(&text) {
            continue;
        }
        let Some((key_start, key)) = string_before(data, start) else { continue };
        let namespaces = match table_namespaces {
            [] => match string_before(data, key_start) {
                Some((_, ns)) => vec![ns],
                None => continue,
            },
            table => table.to_vec(),
        };
        if key.is_empty() || has_cjk(&key) {
            continue;
        }
        for namespace in namespaces.into_iter().filter(|ns| !has_cjk(ns) || !table_namespaces.is_empty()) {
            texts.entry((namespace, key.clone())).or_insert_with(|| text.clone());
        }
    }
}

/// Namespace of a string table: the FString after the 6-byte export header, followed by the entry count.
fn table_namespace(data: &[u8]) -> Option<String> {
    let len = i32::from_le_bytes(data.get(6..10)?.try_into().ok()?);
    let end = 10 + if len < 0 { len.unsigned_abs() as usize * 2 } else { len as usize };
    let namespace = if len < 0 {
        utf16_string(data.get(6..end)?)?
    } else {
        let bytes = data.get(10..end)?;
        String::from_utf8(bytes.strip_suffix(&[0])?.to_vec()).ok()?
    };
    let count = i32::from_le_bytes(data.get(end..end + 4)?.try_into().ok()?);
    (0..200_000).contains(&count).then_some(namespace)
}

/// Decodes `[len][utf16 units][0 0]` if it is a clean UTF-16 FString.
fn utf16_string(s: &[u8]) -> Option<String> {
    if s[s.len() - 2..] != [0, 0] {
        return None;
    }
    let units: Vec<u16> = s[4..s.len() - 2].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    if units.contains(&0) {
        return None;
    }
    String::from_utf16(&units).ok()
}

/// Finds an FString ending exactly at `end`; returns its start and text.
fn string_before(data: &[u8], end: usize) -> Option<(usize, String)> {
    let lowest = end.saturating_sub(600);
    for start in (lowest + 1..end.saturating_sub(4)).rev() {
        let len = i32::from_le_bytes(data[start..start + 4].try_into().unwrap());
        if len > 0 && start + 4 + len as usize == end && data[end - 1] == 0 {
            if let Ok(text) = std::str::from_utf8(&data[start + 4..end - 1]) {
                if !text.contains('\0') {
                    return Some((start, text.to_string()));
                }
            }
        }
        if len < 0 && start + 4 + len.unsigned_abs() as usize * 2 == end {
            if let Some(text) = utf16_string(&data[start..end]) {
                return Some((start, text));
            }
        }
    }
    None
}

pub fn has_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{3400}'..='\u{9fff}').contains(&c))
}
