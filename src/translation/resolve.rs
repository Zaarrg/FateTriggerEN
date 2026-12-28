// Decides the English for every text the en-US locres is missing or has only for an older Chinese
// version (the game rejects those by source hash and shows Chinese).
// Order: user.json, official English for the same key in its old namespace, official English for the
// same Chinese text, base.json, and for changed texts the old official English. The rest goes to new.json.
use super::files::TextFile;
use super::scan::Texts;
use std::collections::{BTreeSet, HashMap};

#[derive(Default, Clone, Copy)]
pub struct Stats {
    pub user: usize,
    pub official_key: usize,
    pub official_text: usize,
    pub base: usize,
    /// Official English kept for a changed Chinese text because nothing newer exists.
    pub outdated: usize,
    pub missing: usize,
}

pub struct Plan {
    /// (namespace, key, Chinese source, English) to add to the en-US locres.
    pub entries: Vec<(String, String, String, String)>,
    pub missing: BTreeSet<String>,
    pub stats: Stats,
}

/// `found`: Chinese texts from the assets. `zh`/`en`: the game's own locres texts.
pub fn resolve(found: &Texts, zh: &Texts, en: &Texts, base: &TextFile, user: &TextFile) -> Plan {
    let mut official: HashMap<&str, &str> = HashMap::new();
    for (key, source) in zh {
        if let Some(english) = en.get(key) {
            official.entry(source.as_str()).or_insert(english.as_str());
        }
    }
    let mut plan = Plan { entries: Vec::new(), missing: BTreeSet::new(), stats: Stats::default() };
    // Missing from en-US, or the asset's Chinese changed since the official English was made.
    let candidates = zh.iter().chain(found.iter()).filter(|(key, source)| !en.contains_key(*key) || zh.get(*key) != Some(*source));
    let mut seen = BTreeSet::new();
    for ((ns, key), source) in candidates {
        if !seen.insert((ns, key)) || source.trim().is_empty() || source.trim_start().starts_with("##") {
            continue;
        }
        let old_key = (String::new(), key.clone());
        let english = if let Some(text) = user.texts.get(source).filter(|t| !t.trim().is_empty()) {
            plan.stats.user += 1;
            text.as_str()
        } else if let Some(text) = en.get(&old_key).filter(|_| zh.get(&old_key) == Some(source)) {
            plan.stats.official_key += 1;
            text.as_str()
        } else if let Some(text) = official.get(source.as_str()) {
            plan.stats.official_text += 1;
            text
        } else if let Some(text) = base.texts.get(source).filter(|t| !t.trim().is_empty()) {
            plan.stats.base += 1;
            text.as_str()
        } else if let Some(text) = en.get(&(ns.clone(), key.clone())) {
            plan.stats.outdated += 1;
            plan.missing.insert(source.clone());
            text.as_str()
        } else {
            plan.missing.insert(source.clone());
            continue;
        };
        plan.entries.push((ns.clone(), key.clone(), source.clone(), english.to_string()));
    }
    plan.stats.missing = plan.missing.len();
    plan
}
