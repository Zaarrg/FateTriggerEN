// Checks against a real install. Set FT_GAME to the game folder; skipped otherwise.
use crate::formats::{locres::LocRes, pak::Pak};
use crate::game::files::GameFiles;
use crate::patch::Analysis;
use crate::translation::files::TextFile;

fn root() -> Option<std::path::PathBuf> {
    std::env::var("FT_GAME").ok().map(Into::into)
}

#[test]
fn locres_round_trip_and_hashes() {
    let Some(root) = root() else { return };
    let exe = GameFiles::read_exe(&root).unwrap();
    let mut files = GameFiles::open(&root, &exe).unwrap();
    for culture in ["en-US", "zh-Hans", "ja-JP"] {
        let data = files.read(&format!("S1Game/Content/Localization/Game/{culture}/Game.locres")).unwrap();
        let locres = LocRes::read(&data).unwrap();
        assert!(locres.write() == data, "{culture} rebuild differs");
        let bad = locres.hash_mismatches(culture == "zh-Hans");
        assert!(bad.len() <= 1, "{culture}: {} hash mismatches, e.g. {:?}", bad.len(), &bad[..bad.len().min(5)]);
    }
}

#[test]
fn analysis_and_patch() {
    let Some(root) = root() else { return };
    let start = std::time::Instant::now();
    let analysis = Analysis::read(&root).unwrap();
    let plan = analysis.plan(&TextFile::default(), &TextFile::default());
    println!("analysis {:?}: entries {} missing {} stats user {} key {} text {} base {}", start.elapsed(), plan.entries.len(), plan.missing.len(),
        plan.stats.user, plan.stats.official_key, plan.stats.official_text, plan.stats.base);
    let bytes = analysis.build(&plan, 144).unwrap();
    let path = std::env::temp_dir().join("ften_test.pak");
    std::fs::write(&path, &bytes).unwrap();
    let exe = GameFiles::read_exe(&root).unwrap();
    let key = GameFiles::open(&root, &exe).unwrap().key;
    let mut pak = Pak::open(&path, &key).unwrap();
    let entries = std::mem::take(&mut pak.entries);
    let locres = LocRes::read(&pak.read(entries.iter().find(|e| e.path.ends_with("Game.locres")).unwrap()).unwrap()).unwrap().texts();
    for (ns, key, _, english) in &plan.entries {
        assert_eq!(locres.get(&(ns.clone(), key.clone())), Some(english));
    }
    let ini = pak.read(entries.iter().find(|e| e.path.ends_with("WindowsEngine.ini")).unwrap()).unwrap();
    assert!(String::from_utf8_lossy(&ini).contains("[ConsoleVariables]\r\nr.UserSettings.Lobby.MaxFPS=144\r\n"));
    assert!(String::from_utf8_lossy(&ini).contains("[Internationalization]\r\nLanguage=en-US\r\nCulture=en-US\r\n"));
    assert!(entries.iter().any(|e| e.path.ends_with("/en/Game.locres")));
}


#[test]
fn coverage_with_base_json() {
    let Some(root) = root() else { return };
    let base = TextFile::load(&crate::settings::data_dir().join("base.json")).unwrap();
    let analysis = Analysis::read(&root).unwrap();
    let plan = analysis.plan(&base, &TextFile::default());
    let s = plan.stats;
    println!("base.json texts {}: added {} (key {} text {} base {} outdated {}), missing {}", base.texts.len(), plan.entries.len(), s.official_key, s.official_text, s.base, s.outdated, s.missing);
    for text in plan.missing.iter().take(15) {
        println!("  missing: {}", text.chars().take(40).collect::<String>());
    }
    assert!(analysis.build(&plan, 0).unwrap().len() > 1_000_000);
}

/// Set FT_DIAG to a comma-separated list of Chinese strings to see where each comes from.
#[test]
fn diagnose_strings() {
    let (Some(root), Ok(list)) = (root(), std::env::var("FT_DIAG")) else { return };
    let base = TextFile::load(&crate::settings::data_dir().join("base.json")).unwrap();
    let analysis = Analysis::read(&root).unwrap();
    let plan = analysis.plan(&base, &TextFile::default());
    for word in list.split(',') {
        // A leading ~ searches for texts containing the word instead of equal to it.
        let matches = |text: &str| word.strip_prefix('~').map_or(text == word, |part| text.contains(part));
        let keys: Vec<_> = analysis.found().iter().filter(|(_, v)| matches(v)).map(|(k, v)| (k.clone(), v.chars().take(30).collect::<String>())).collect();
        let planned: Vec<_> = plan.entries.iter().filter(|e| matches(&e.2)).map(|e| format!("{}/{}={}", e.0, e.1, e.3)).take(3).collect();
        println!("DIAG {word}: {} asset keys {:?} | planned {:?}", keys.len(), keys.iter().take(3).collect::<Vec<_>>(), planned);
    }
}

/// Needs no game: a small fake install with a base pak, a hotfix and unusable paks.
#[test]
fn skips_unreadable_paks_and_prefers_hotfixes() {
    use crate::formats::pak::{Footer, write};
    use base64::Engine;
    let root = std::env::temp_dir().join(format!("fate-trigger-en-paks-{}", std::process::id()));
    let paks = root.join(crate::game::PAKS);
    std::fs::create_dir_all(&paks).unwrap();
    let key = [7u8; 32];
    let exe = format!("\0{}\0", base64::engine::general_purpose::STANDARD.encode(key));
    let base = Footer { encrypted_index: true, version: 14, index_offset: 0, index_size: 0, compression: vec![0; 160], first_block: [0; 16] };
    let pak = |files: &[(&str, &str)], key| write(&files.iter().map(|(p, c)| (p.to_string(), c.as_bytes().to_vec())).collect(), key, &base);
    let game = pak(&[("S1Game/a.uexp", "old"), ("S1Game/b.uexp", "base")], &key);
    std::fs::write(paks.join("pakchunk0-Windows.pak"), &game).unwrap();
    std::fs::write(paks.join("patch_10000_p.pak"), pak(&[("S1Game/a.uexp", "new")], &key)).unwrap();
    std::fs::write(paks.join("a_other_mod.pak"), pak(&[("S1Game/a.uexp", "mod")], &[9u8; 32])).unwrap();
    std::fs::write(paks.join("empty.pak"), b"").unwrap();
    std::fs::write(paks.join("pakchunk1-Windows.pak"), &game[..game.len() - 40]).unwrap();

    let mut files = GameFiles::open(&root, exe.as_bytes()).unwrap();
    let mut visited = Vec::new();
    files.for_each(|_| true, |path, data| visited.push((path.to_string(), String::from_utf8_lossy(data).to_string())));
    visited.sort();
    let skipped = files.skipped.join(" | ");
    let read = files.read("S1Game/a.uexp").unwrap();
    // The hotfix loses its data after opening: its file is noted and the base copy is used.
    std::fs::OpenOptions::new().write(true).open(paks.join("patch_10000_p.pak")).unwrap().set_len(10).unwrap();
    let mut fallback = String::new();
    files.for_each(|path| path == "S1Game/a.uexp", |_, data| fallback = String::from_utf8_lossy(data).to_string());
    let damaged = files.skipped.last().unwrap().clone();
    drop(files);
    std::fs::remove_dir_all(&root).unwrap();
    println!("skipped: {skipped}");
    assert_eq!(visited, [("S1Game/a.uexp".into(), "new".into()), ("S1Game/b.uexp".into(), "base".into())]);
    assert_eq!(read, b"new");
    assert_eq!(fallback, "old");
    assert!(damaged.contains("patch_10000_p.pak") && damaged.contains("S1Game/a.uexp"), "{damaged}");
    assert!(["a_other_mod.pak", "empty.pak", "pakchunk1-Windows.pak"].iter().all(|name| skipped.contains(name)), "{skipped}");
}

/// The moved international language table must have the header of the real CN table, which has the
/// same rows; only the package id and the data size may differ.
#[test]
fn voice_tables_get_the_cn_header() {
    let Some(root) = root() else { return };
    let mut files = GameFiles::open(&root, &GameFiles::read_exe(&root).unwrap()).unwrap();
    let moved = crate::patch::voice_tables(&mut files).unwrap();
    assert_eq!(moved.len(), 4);
    let path = "S1Game/Content/L10N/Locale_Cn/DataTable/DT_IllnLanguageSupportCfg.uasset";
    let (cn, ours) = (files.read(path).unwrap(), &moved[path]);
    assert_eq!(cn.len(), ours.len());
    let different: Vec<usize> = (0..cn.len()).filter(|&i| cn[i] != ours[i]).collect();
    println!("different header bytes: {different:x?}");
    // Package id 0x9d..0xad, bulk data start 0xe9, export size 0x366.
    assert!(different.iter().all(|i| (0x9d..0xad).contains(i) || (0xe9..0xed).contains(i) || (0x366..0x36a).contains(i)));
}
