use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
pub struct FeaturesDoc {
    pub features: HashMap<String, Feature>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Feature {
    #[serde(default)]
    pub include: Vec<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
    #[serde(default)]
    pub extends: Vec<String>,
    #[serde(default)]
    pub vars: HashMap<String, String>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Default)]
pub struct ResolvedFeatures {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub vars: HashMap<String, String>,
}

pub fn load_features_doc(root: &Path) -> Result<Option<(PathBuf, FeaturesDoc)>> {
    let p = root.join(".code2prompt").join("features.toml");
    if !p.exists() {
        return Ok(None);
    }
    let content = fs::read_to_string(&p)
        .with_context(|| format!("Failed to read features file at {}", p.display()))?;
    let doc: FeaturesDoc = toml::from_str(&content)
        .with_context(|| format!("Failed to parse TOML at {}", p.display()))?;
    Ok(Some((p, doc)))
}

pub fn list_features(doc: &FeaturesDoc) -> Vec<(&str, &Option<String>)> {
    let mut v: Vec<_> = doc.features
        .iter()
        .map(|(k, f)| (k.as_str(), &f.description))
        .collect();
    v.sort_by(|a, b| a.0.cmp(b.0));
    v
}

pub fn resolve_features(doc: &FeaturesDoc, names: &[String]) -> Result<ResolvedFeatures> {
    let mut visited = HashSet::new();
    let mut stack = Vec::new();
    let mut include = Vec::new();
    let mut exclude = Vec::new();
    let mut vars: HashMap<String, String> = HashMap::new();

    for name in names {
        resolve_one(name, doc, &mut visited, &mut stack, &mut include, &mut exclude, &mut vars)?;
    }

    // Optional: dedupe while preserving order
    include = dedup_preserve_order(include);
    exclude = dedup_preserve_order(exclude);

    Ok(ResolvedFeatures { include, exclude, vars })
}

fn resolve_one(
    name: &str,
    doc: &FeaturesDoc,
    visited: &mut HashSet<String>,
    stack: &mut Vec<String>,
    include: &mut Vec<String>,
    exclude: &mut Vec<String>,
    vars: &mut HashMap<String, String>,
) -> Result<()> {
    if !doc.features.contains_key(name) {
        bail!("Unknown feature '{}'", name);
    }
    if stack.contains(&name.to_string()) {
        bail!("Feature cycle detected: {} -> {}", stack.join(" -> "), name);
    }
    if visited.contains(name) {
        return Ok(());
    }

    stack.push(name.to_string());
    let f = doc.features.get(name).unwrap().clone();

    for parent in &f.extends {
        resolve_one(parent, doc, visited, stack, include, exclude, vars)?;
    }

    include.extend(f.include.clone());
    exclude.extend(f.exclude.clone());
    // child overrides parent on variable key conflicts
    for (k, v) in f.vars.into_iter() {
        vars.insert(k, v);
    }

    visited.insert(name.to_string());
    stack.pop();
    Ok(())
}

fn dedup_preserve_order(mut v: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    v.retain(|s| seen.insert(s.clone()));
    v
}
