use std::collections::HashSet;
use std::io::{BufReader, Cursor, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use serde_json::Value;
use zip::ZipArchive;

const MAX_META: u64 = 1024 * 1024;
const MAX_NESTED: u64 = 12 * 1024 * 1024;
const MAX_NESTED_JARS: usize = 120;

#[derive(Debug, Clone)]
pub struct JarFile {
    pub key: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Meta {
    pub ids: Vec<String>,
    pub name: Option<String>,
    pub version: Option<String>,
    pub needs: Vec<String>,
    pub configs: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Jar {
    pub key: String,
    pub meta: Meta,
    pub classes: HashSet<String>,
    pub configs: HashSet<String>,
    pub nested: Vec<Jar>,
}

#[derive(Debug, Clone, Default)]
pub struct Wanted {
    pub classes: HashSet<String>,
    pub configs: HashSet<String>,
    pub ids: HashSet<String>,
}

fn read_entry<R: Read + Seek>(zip: &mut ZipArchive<R>, name: &str, limit: u64) -> Option<Vec<u8>> {
    let entry = zip.by_name(name).ok()?;
    if entry.size() > limit {
        return None;
    }
    let mut buf = Vec::with_capacity(entry.size() as usize);
    entry.take(limit).read_to_end(&mut buf).ok()?;
    Some(buf)
}

fn loose_json(raw: &[u8]) -> Option<Value> {
    serde_json::from_slice(raw).ok().or_else(|| {
        let text: String = String::from_utf8_lossy(raw).trim_start_matches('\u{feff}').chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        serde_json::from_str(&text).ok()
    })
}

fn text(v: Option<&Value>) -> Option<String> {
    v.and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

fn strings(v: Option<&Value>, field: &str) -> Vec<String> {
    let one = |v: &Value| text(Some(v)).or_else(|| text(v.get(field)));
    match v {
        Some(Value::Array(list)) => list.iter().flat_map(|v| if v.is_array() { strings(Some(v), field) } else { one(v).into_iter().collect() }).collect(),
        Some(v) => one(v).into_iter().collect(),
        None => vec![],
    }
}

fn fabric(v: &Value) -> Meta {
    let mut ids: Vec<String> = text(v.get("id")).into_iter().collect();
    ids.extend(strings(v.get("provides"), "id"));
    Meta {
        ids,
        name: text(v.get("name")),
        version: text(v.get("version")),
        needs: v.get("depends").and_then(Value::as_object).map(|m| m.keys().cloned().collect()).unwrap_or_default(),
        configs: strings(v.get("mixins"), "config"),
    }
}

fn quilt(v: &Value) -> Meta {
    let loader = v.get("quilt_loader");
    let get = |k: &str| loader.and_then(|l| l.get(k));
    let mut ids: Vec<String> = text(get("id")).into_iter().collect();
    ids.extend(strings(get("provides"), "id"));
    let plain = |id: String| id.rsplit(':').next().unwrap_or(&id).to_string();
    let needs = match get("depends") {
        Some(Value::Array(list)) => list
            .iter()
            .filter(|d| !d.get("optional").and_then(Value::as_bool).unwrap_or(false))
            .flat_map(|d| strings(Some(d), "id"))
            .map(plain)
            .collect(),
        _ => vec![],
    };
    Meta {
        ids,
        name: text(get("metadata").and_then(|m| m.get("name"))),
        version: text(get("version")),
        needs,
        configs: strings(v.get("mixin"), "config"),
    }
}

fn toml_value(raw: &str) -> String {
    let raw = raw.trim();
    match raw.chars().next() {
        Some(q @ ('"' | '\'')) => raw[1..].split(q).next().unwrap_or_default().to_string(),
        _ => raw.split('#').next().unwrap_or_default().trim().to_string(),
    }
}

fn forge(toml: &str) -> Meta {
    let mut meta = Meta::default();
    let mut section = String::new();
    let mut need: Option<String> = None;
    for line in toml.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            meta.needs.extend(need.take().filter(|n| !n.is_empty()));
            section = line.trim_matches(['[', ']', ' ']).split(']').next().unwrap_or_default().trim().to_string();
            if section.starts_with("dependencies") {
                need = Some(String::new());
            }
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let (key, value) = (key.trim().trim_matches('"'), toml_value(value));
        match (section.as_str(), key) {
            ("mods", "modId") => meta.ids.push(value),
            ("mods", "displayName") if meta.name.is_none() => meta.name = Some(value),
            ("mods", "version") if meta.version.is_none() && !value.contains("${") => meta.version = Some(value),
            ("mixins", "config") => meta.configs.push(value),
            (s, "modId") if s.starts_with("dependencies") => {
                if need.is_some() {
                    need = Some(value);
                }
            }
            (s, "mandatory") if s.starts_with("dependencies") && value == "false" => need = None,
            (s, "type") if s.starts_with("dependencies") && value.to_lowercase() != "required" => need = None,
            _ => {}
        }
    }
    meta.needs.extend(need.filter(|n| !n.is_empty()));
    meta
}

fn old_forge(v: &Value) -> Meta {
    let list = v.get("modList").unwrap_or(v);
    let mods: Vec<&Value> = list.as_array().map(|l| l.iter().collect()).unwrap_or_default();
    Meta {
        ids: mods.iter().filter_map(|m| text(m.get("modid"))).collect(),
        name: mods.first().and_then(|m| text(m.get("name"))),
        version: mods.first().and_then(|m| text(m.get("version"))),
        needs: mods.iter().flat_map(|m| strings(m.get("requiredMods"), "modid")).map(|n| n.split('@').next().unwrap_or(&n).to_string()).collect(),
        configs: vec![],
    }
}

fn manifest_configs(raw: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(raw).replace("\r\n", "\n").replace("\n ", "");
    text.lines()
        .filter_map(|l| l.strip_prefix("MixinConfigs:"))
        .flat_map(|l| l.split(','))
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty())
        .collect()
}

pub fn meta<R: Read + Seek>(zip: &mut ZipArchive<R>) -> Meta {
    let mut meta = Meta::default();
    if let Some(raw) = read_entry(zip, "fabric.mod.json", MAX_META) {
        meta = loose_json(&raw).map(|v| fabric(&v)).unwrap_or_default();
    }
    if meta.ids.is_empty()
        && let Some(raw) = read_entry(zip, "quilt.mod.json", MAX_META)
    {
        meta = loose_json(&raw).map(|v| quilt(&v)).unwrap_or_default();
    }
    for file in ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        if let Some(raw) = read_entry(zip, file, MAX_META) {
            let other = forge(&String::from_utf8_lossy(&raw));
            if meta.ids.is_empty() {
                meta = other;
            } else {
                meta.ids.extend(other.ids.into_iter().filter(|i| !meta.ids.contains(i)).collect::<Vec<_>>());
                meta.needs.extend(other.needs);
                meta.configs.extend(other.configs);
            }
        }
    }
    if meta.ids.is_empty()
        && let Some(raw) = read_entry(zip, "mcmod.info", MAX_META)
    {
        meta = loose_json(&raw).map(|v| old_forge(&v)).unwrap_or_default();
    }
    if let Some(raw) = read_entry(zip, "META-INF/MANIFEST.MF", MAX_META) {
        meta.configs.extend(manifest_configs(&raw));
    }
    meta
}

fn look<R: Read + Seek>(zip: &mut ZipArchive<R>, key: &str, wanted: &Wanted) -> Jar {
    Jar {
        key: key.to_string(),
        meta: meta(zip),
        classes: wanted.classes.iter().filter(|c| zip.index_for_name(&format!("{}.class", c.replace('.', "/"))).is_some()).cloned().collect(),
        configs: wanted.configs.iter().filter(|c| zip.index_for_name(c.trim_start_matches('/')).is_some()).cloned().collect(),
        nested: vec![],
    }
}

fn open(path: &Path) -> Option<ZipArchive<BufReader<std::fs::File>>> {
    ZipArchive::new(BufReader::with_capacity(64 * 1024, std::fs::File::open(path).ok()?)).ok()
}

fn nested<R: Read + Seek>(zip: &mut ZipArchive<R>, wanted: &Wanted, until: Instant) -> Vec<Jar> {
    let names: Vec<String> = zip
        .file_names()
        .filter(|n| n.ends_with(".jar") && ["META-INF/jars/", "META-INF/jarjar/", "META-INF/jarjars/", "META-INF/dependencies/"].iter().any(|p| n.starts_with(p)))
        .take(MAX_NESTED_JARS)
        .map(String::from)
        .collect();
    let mut out = Vec::new();
    for name in names {
        if Instant::now() > until {
            break;
        }
        let Some(raw) = read_entry(zip, &name, MAX_NESTED) else { continue };
        if let Ok(mut inner) = ZipArchive::new(Cursor::new(raw)) {
            out.push(look(&mut inner, &name, wanted));
        }
    }
    out
}

fn spread<T: Send>(count: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(usize, T)>> = Mutex::new(Vec::with_capacity(count));
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(2, 8).min(count.max(1));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= count {
                        break;
                    }
                    let value = work(i);
                    done.lock().unwrap_or_else(|e| e.into_inner()).push((i, value));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap_or_else(|e| e.into_inner());
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, v)| v).collect()
}

pub fn scan(files: &[JarFile], wanted: &Wanted, until: Instant) -> Vec<Jar> {
    spread(files.len(), |i| {
        let f = &files[i];
        let empty = || Jar { key: f.key.clone(), ..Default::default() };
        if Instant::now() > until {
            return empty();
        }
        open(&f.path).map(|mut zip| look(&mut zip, &f.key, wanted)).unwrap_or_else(empty)
    })
}

pub fn unresolved(jars: &[Jar], wanted: &Wanted) -> Wanted {
    let mut left = wanted.clone();
    for jar in jars {
        left.classes.retain(|c| !jar.classes.contains(c));
        left.configs.retain(|c| !jar.configs.contains(c) && !jar.meta.configs.contains(c));
        left.ids.retain(|i| !jar.meta.ids.contains(i));
    }
    left
}

pub fn scan_nested(files: &[JarFile], jars: &mut [Jar], wanted: &Wanted, until: Instant) {
    let found = spread(files.len(), |i| {
        if Instant::now() > until {
            return vec![];
        }
        open(&files[i].path).map(|mut zip| nested(&mut zip, wanted, until)).unwrap_or_default()
    });
    for (jar, inner) in jars.iter_mut().zip(found) {
        jar.nested = inner;
    }
}

fn inner_ids(file: &JarFile, until: Instant) -> Option<Vec<String>> {
    let Some(mut zip) = open(&file.path) else { return Some(vec![]) };
    let ids = nested(&mut zip, &Wanted::default(), until).into_iter().flat_map(|j| j.meta.ids).collect();
    (Instant::now() <= until).then_some(ids)
}

pub fn only_inside(files: &[JarFile], jars: &[Jar], leaving: &[usize], until: Instant) -> HashSet<String> {
    let staying: Vec<usize> = (0..jars.len()).filter(|i| !leaving.contains(i)).collect();
    let mut ids: HashSet<String> = leaving.iter().filter_map(|i| inner_ids(&files[*i], until)).flatten().collect();
    ids.retain(|id| staying.iter().any(|i| jars[*i].meta.needs.contains(id)));
    if ids.is_empty() {
        return ids;
    }
    match spread(staying.len(), |n| inner_ids(&files[staying[n]], until)).into_iter().collect::<Option<Vec<_>>>() {
        Some(others) => others.iter().flatten().for_each(|id| {
            ids.remove(id);
        }),
        None => ids.clear(),
    }
    ids
}

fn version_key(v: &str) -> Vec<(u64, String)> {
    v.split(['.', '-', '+', '_'])
        .map(|p| {
            let digits: String = p.chars().take_while(char::is_ascii_digit).collect();
            (digits.parse().unwrap_or(0), p[digits.len()..].to_string())
        })
        .collect()
}

pub fn newest(jars: &[Jar], copies: &[usize]) -> Option<usize> {
    copies.iter().copied().max_by_key(|i| (version_key(jars[*i].meta.version.as_deref().unwrap_or_default()), jars[*i].key.clone()))
}

pub fn adds_content(path: &Path) -> bool {
    let Some(zip) = open(path) else { return false };
    zip.file_names().any(|n| {
        let mut parts = n.split('/');
        let (root, ns, kind) = (parts.next(), parts.next(), parts.next());
        n.ends_with(".json")
            && ns.is_some_and(|ns| ns != "minecraft")
            && matches!((root, kind), (Some("data"), Some("loot_table" | "loot_tables")) | (Some("assets"), Some("blockstates")))
    })
}

pub struct Owners<'a> {
    pub jars: &'a [Jar],
}

impl<'a> Owners<'a> {
    fn single(mut hits: impl Iterator<Item = usize>) -> Option<usize> {
        let first = hits.next()?;
        hits.next().is_none().then_some(first)
    }

    pub fn copies(&self, jar: usize) -> Vec<usize> {
        match self.jars[jar].meta.ids.first() {
            Some(id) => self.positions(|j| j.meta.ids.first() == Some(id)),
            None => vec![jar],
        }
    }

    fn one_mod(&self, hits: Vec<usize>) -> Option<usize> {
        let copies = self.copies(*hits.first()?);
        hits.iter().all(|i| copies.contains(i)).then(|| newest(self.jars, &hits))?
    }

    fn positions(&self, test: impl Fn(&Jar) -> bool) -> Vec<usize> {
        self.jars.iter().enumerate().filter(|(_, j)| test(j)).map(|(i, _)| i).collect()
    }

    pub fn by_id(&self, id: &str) -> Option<usize> {
        let has = |j: &Jar| j.meta.ids.iter().any(|i| i.eq_ignore_ascii_case(id));
        let main = self.positions(|j| j.meta.ids.first().is_some_and(|i| i.eq_ignore_ascii_case(id)));
        newest(self.jars, &main).or_else(|| self.positions(has).first().copied()).or_else(|| self.one_mod(self.positions(|j| j.nested.iter().any(has))))
    }

    pub fn by_file(&self, file: &str) -> Option<usize> {
        let base = |j: &Jar| j.key.rsplit('/').next().unwrap_or(&j.key).to_string();
        let cut = |long: &str, short: &str| short.len() > 8 && long.strip_suffix(short).is_some_and(|rest| rest.ends_with([' ', '/', '\\', '[', '<', '>', '"', '\'', '|', ',', '(', ':']));
        Self::single(self.positions(|j| base(j) == file).into_iter()).or_else(|| Self::single(self.positions(|j| cut(&base(j), file) || cut(file, &base(j))).into_iter()))
    }

    pub fn by_config(&self, config: &str) -> Option<usize> {
        let has = |j: &Jar| j.configs.contains(config) || j.meta.configs.iter().any(|c| c == config);
        self.one_mod(self.positions(has)).or_else(|| self.one_mod(self.positions(|j| j.nested.iter().any(has))))
    }

    pub fn by_class(&self, class: &str) -> Option<usize> {
        let direct = self.positions(|j| j.classes.contains(class));
        if !direct.is_empty() {
            return self.one_mod(direct);
        }
        let is_mod = |n: &Jar| n.classes.contains(class) && !n.meta.ids.is_empty() && !n.meta.ids.iter().any(|i| i.contains("com_") || i.contains("org_") || i.contains("io_github"));
        self.one_mod(self.positions(|j| j.nested.iter().any(is_mod)))
    }

    pub fn by_name(&self, name: &str) -> Option<usize> {
        self.one_mod(self.positions(|j| j.meta.name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(name))))
    }

    pub fn dependents(&self, leaving: &[usize], inside: HashSet<String>) -> Vec<usize> {
        let mut off = leaving.to_vec();
        let mut gone = inside;
        loop {
            gone.extend(off.iter().flat_map(|i| self.jars[*i].meta.ids.iter().cloned()));
            for (i, jar) in self.jars.iter().enumerate() {
                if !off.contains(&i) {
                    jar.meta.ids.iter().for_each(|id| {
                        gone.remove(id);
                    });
                }
            }
            let more = self.positions(|j| j.meta.needs.iter().any(|n| gone.contains(n))).into_iter().filter(|i| !off.contains(i)).collect::<Vec<_>>();
            if more.is_empty() {
                return off.split_off(leaving.len());
            }
            off.extend(more);
        }
    }
}
