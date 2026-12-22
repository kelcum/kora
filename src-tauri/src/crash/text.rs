use std::collections::HashSet;

const MAX_EVIDENCE: usize = 240;
const MAX_BLAMES: usize = 40;
const NOT_MODS: &[&str] = &[
    "minecraft",
    "java",
    "forge",
    "neoforge",
    "fml",
    "mcp",
    "fabricloader",
    "fabric-loader",
    "quilt_loader",
    "mixinextras",
    "mixinsquared",
];
const IGNORED_PACKAGES: &[&str] = &[
    "java.",
    "javax.",
    "jdk.",
    "sun.",
    "com.sun.",
    "net.minecraft.",
    "com.mojang.",
    "net.fabricmc.",
    "org.quiltmc.",
    "net.minecraftforge.",
    "net.neoforged.",
    "cpw.mods.",
    "org.spongepowered.",
    "org.objectweb.",
    "org.lwjgl.",
    "org.apache.",
    "com.google.",
    "io.netty.",
    "it.unimi.",
    "org.slf4j.",
    "org.joml.",
    "oshi.",
    "org.ow2.",
    "kotlin.",
    "kotlinx.",
    "scala.",
    "groovy.",
    "org.codehaus.",
    "com.llamalad7.mixinextras.",
    "com.electronwill.",
    "org.jetbrains.",
    "org.intellij.",
    "gnu.trove.",
    "com.ibm.",
    "paulscode.",
];
const HANDLERS: &[&str] = &[
    "handler",
    "redirect",
    "modify",
    "wrapOperation",
    "wrapWithCondition",
    "wrapMethod",
    "modifyExpressionValue",
    "modifyReturnValue",
    "modifyReceiver",
    "localvar",
    "constant",
    "args",
    "arg",
    "inject",
];
const FATAL_MARKERS: &[&str] = &[
    "Minecraft has crashed",
    "Incompatible mods found",
    "Incompatible mod set",
    "incompatible mod set",
    "Failed to start FML",
    "Error during pre-loading phase",
    "Loading errors encountered",
    "Unreported exception thrown",
    "Reported exception thrown",
    "Could not execute entrypoint",
    "Failed to start Minecraft",
    "Uncaught exception in thread \"main\"",
    "Uncaught exception in thread \"Render thread\"",
    "Uncaught exception in thread \"Client thread\"",
    "Exception in thread \"main\"",
    "Exception in thread \"Render thread\"",
    "Exception in thread \"Client thread\"",
    "FormattedException",
    "ModResolutionException",
    "Preparing crash report",
    "---- Minecraft Crash Report ----",
    "Encountered an unexpected exception",
];
const LOAD_FAILED: &[&str] = &[
    "Incompatible mods found",
    "Failed to start FML",
    "Error during pre-loading phase",
    "Loading errors encountered",
    "Failed to complete lifecycle event",
    "to a broken mod state",
];
const NOISE: &[&str] = &[
    "Error loading companion plugin class",
    "Perflib",
    "Failed to get system info",
    "BackgroundScanHandler",
    "Missing uniform",
    "Couldn't set icon",
    "Error loading class:",
];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Who {
    pub id: Option<String>,
    pub name: Option<String>,
    pub file: Option<String>,
    pub config: Option<String>,
    pub class: Option<String>,
}

impl Who {
    pub fn id(id: &str) -> Self {
        Self { id: Some(id.to_string()), ..Default::default() }
    }

    fn named(name: &str, id: &str) -> Self {
        Self { id: Some(id.to_string()), name: Some(name.to_string()), ..Default::default() }
    }

    pub fn label(&self) -> String {
        [&self.id, &self.file, &self.config, &self.class, &self.name].into_iter().flatten().next().cloned().unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub id: String,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Cause {
    Missing { target: Target, range: String },
    WrongVersion { target: Target, range: String, found: Option<String> },
    WrongGame,
    WrongJava { needs: Option<String> },
    WrongLoader { made_for: Option<String> },
    Clash { target: Target },
    Duplicate,
    Broken,
    Startup,
    Mixin,
    Load,
    Event,
    Named { alone: bool },
}

impl Cause {
    fn tag(&self) -> String {
        match self {
            Cause::Missing { target, .. } => format!("missing:{}", target.id),
            Cause::WrongVersion { target, .. } => format!("version:{}", target.id),
            Cause::WrongGame => "game".into(),
            Cause::WrongJava { .. } => "java".into(),
            Cause::WrongLoader { .. } => "loader".into(),
            Cause::Clash { target } => format!("clash:{}", target.id),
            Cause::Duplicate => "duplicate".into(),
            Cause::Broken => "broken".into(),
            Cause::Startup => "startup".into(),
            Cause::Mixin => "mixin".into(),
            Cause::Load => "load".into(),
            Cause::Event => "event".into(),
            Cause::Named { .. } => "named".into(),
        }
    }

    pub fn is_setup(&self) -> bool {
        !matches!(self, Cause::Startup | Cause::Mixin | Cause::Load | Cause::Event | Cause::Named { .. })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Blame {
    pub who: Who,
    pub cause: Cause,
    pub evidence: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub class: String,
    pub method: String,
    pub module: Option<String>,
    pub jar: Option<String>,
    pub line: String,
}

#[derive(Debug, Clone, Default)]
pub struct Thrown {
    pub headline: String,
    pub frames: Vec<Frame>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Problem {
    OutOfMemory,
    MemoryTooHigh,
    JavaArgs,
    JavaTooOld,
    JavaTooNew,
    LoaderTooOld,
    Graphics,
    Native { driver: bool },
    Path,
    Debug,
}

impl Problem {
    pub fn explains_everything(self) -> bool {
        !matches!(self, Problem::JavaTooOld | Problem::JavaTooNew | Problem::LoaderTooOld)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Reading {
    pub blames: Vec<Blame>,
    pub chain: Vec<Thrown>,
    pub problem: Option<Problem>,
    pub weak: bool,
    pub outdated: bool,
    pub signature: String,
}

pub fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {}
            '\u{a7}' | '\u{fffd}' if chars.peek().is_some_and(|n| n.is_ascii_hexdigit() || "klmnorKLMNOR".contains(*n)) => {
                chars.next();
            }
            c => out.push(c),
        }
    }
    out
}

pub fn shorten(line: &str) -> String {
    let line = line.trim();
    match line.char_indices().nth(MAX_EVIDENCE) {
        Some((at, _)) => format!("{}…", line[..at].trim_end()),
        None => line.to_string(),
    }
}

fn between<'a>(s: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let start = s.find(open)? + open.len();
    let end = s[start..].find(close)?;
    Some(&s[start..start + end])
}

fn is_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c)) && s.chars().any(|c| c.is_ascii_alphabetic())
}

pub fn is_mod_id(s: &str) -> bool {
    is_id(s) && !NOT_MODS.contains(&s.to_lowercase().as_str())
}

pub fn is_api(id: &str) -> bool {
    let id = id.to_lowercase().replace('_', "-");
    let module = id.strip_prefix("fabric-").and_then(|r| r.rsplit_once("-v")).is_some_and(|(_, v)| !v.is_empty() && v.chars().all(|c| c.is_ascii_digit()));
    module || id.starts_with("quilted-fabric-") || ["fabric", "fabric-api", "fabric-api-base", "fabric-renderer-indigo", "qsl"].contains(&id.as_str())
}

pub fn can_be_blamed(id: &str) -> bool {
    is_mod_id(id) && !is_api(id)
}

fn name_and_id(s: &str) -> Option<(String, String)> {
    let s = s.trim().trim_end_matches(',');
    let open = s.rfind('(')?;
    let id = s[open + 1..].split(')').next()?.trim();
    let name = s[..open].trim().trim_matches('\'').trim();
    (is_id(id) && !name.is_empty()).then(|| (name.to_string(), id.to_string()))
}

fn name_start(text: &str) -> usize {
    let (mut round, mut square, mut after) = (0, 0, ' ');
    for (at, c) in text.char_indices().rev() {
        let cut = match c {
            '(' if round > 0 => {
                round -= 1;
                false
            }
            '[' if square > 0 => {
                square -= 1;
                false
            }
            '\'' => !(after.is_alphanumeric() && text[..at].ends_with(char::is_alphanumeric)),
            ')' | ']' => {
                *(if c == ')' { &mut round } else { &mut square }) += 1;
                false
            }
            c => "/\\[<>\"|,(\n".contains(c),
        };
        if cut {
            return at + c.len_utf8();
        }
        after = c;
    }
    0
}

pub fn jar_names(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find(".jar") {
        let mut end = from + at + 4;
        while text[end..].starts_with(".jar") {
            end += 4;
        }
        let name = text[name_start(&text[..end - 4])..end].trim();
        let name = name.rsplit(": ").next().unwrap_or(name).trim();
        if name.len() > 4 && !out.iter().any(|n| n == name) {
            out.push(name.to_string());
        }
        from = end;
    }
    out
}

fn target(raw: &str) -> Target {
    let raw = raw.trim().trim_start_matches("mod ").trim();
    match name_and_id(raw) {
        Some((name, id)) => Target { id, name: Some(name) },
        None => Target { id: raw.trim_matches(['\'', '"', '`']).to_string(), name: None },
    }
}

fn setup_cause(target: Target, range: &str, missing: bool, found: Option<String>) -> Cause {
    let id = target.id.to_lowercase();
    let range = range.trim().to_string();
    match id.as_str() {
        "minecraft" => Cause::WrongGame,
        "java" => Cause::WrongJava { needs: first_number(&range) },
        "fabricloader" | "fabric-loader" | "quilt_loader" | "forge" | "neoforge" | "fml" => Cause::WrongLoader { made_for: None },
        _ if missing => Cause::Missing { target, range },
        _ => Cause::WrongVersion { target, range, found },
    }
}

fn first_number(s: &str) -> Option<String> {
    let start = s.find(|c: char| c.is_ascii_digit())?;
    let digits: String = s[start..].chars().take_while(|c| c.is_ascii_digit()).collect();
    Some(digits)
}

fn loader_sentence(line: &str) -> Option<Blame> {
    let text = line.trim().trim_start_matches(['-', '*']).trim();
    let (verb, at) = [" requires ", " breaks ", " is incompatible with "].iter().filter_map(|v| text.find(v).map(|at| (*v, at))).min_by_key(|(_, at)| *at)?;
    let status_at = [", which ", ", but ", ", yet "].iter().filter_map(|s| text.rfind(s)).max()?;
    if status_at < at + verb.len() {
        return None;
    }
    let subject = text[..at].trim();
    let subject = subject.strip_prefix("Mod ").unwrap_or(subject).trim();
    let middle = text[at + verb.len()..status_at].trim();
    let status = text[status_at..].trim_start_matches(',').trim();
    let who = match (subject.starts_with('\''), subject.rfind("' (")) {
        (true, Some(q)) if q > 0 => Who::named(&subject[1..q], subject[q + 3..].split(')').next()?),
        _ => Who { name: Some(subject.to_string()), ..Default::default() },
    };
    if subject.len() > 120 {
        return None;
    }
    let (range, wanted) = middle.rsplit_once(" of ").unwrap_or(("", middle));
    let wanted = target(wanted);
    if !is_id(&wanted.id) {
        return None;
    }
    let cause = if verb == " requires " {
        let found = status.split_once("present: ").map(|(_, v)| v.trim_end_matches(['!', '.']).to_string());
        setup_cause(wanted, range, status.contains("missing"), found)
    } else if NOT_MODS.contains(&wanted.id.to_lowercase().as_str()) {
        setup_cause(wanted, range, false, None)
    } else {
        Cause::Clash { target: wanted }
    };
    Some(Blame { who, cause, evidence: shorten(text) })
}

fn forge_dependency(line: &str) -> Option<Blame> {
    let id = between(line, "Mod ID: '", "'")?;
    let by = between(line, "Requested by: '", "'")?;
    let range = between(line, "Expected range: '", "'").unwrap_or_default();
    let found = between(line, "Actual version: '", "'").unwrap_or_default();
    let missing = found.contains("MISSING") || found.is_empty();
    Some(Blame {
        who: Who::id(by),
        cause: setup_cause(Target { id: id.into(), name: None }, range, missing, (!missing).then(|| found.to_string())),
        evidence: shorten(line),
    })
}

fn forge_requires(line: &str, next: &str) -> Option<Blame> {
    let text = line.trim().trim_start_matches('-').trim();
    let text = text.split_once("Failure message: ").map(|(_, t)| t).unwrap_or(text);
    let text = text.find("Mod ").filter(|at| *at == 0 || text[..*at].ends_with(": ")).map(|at| &text[at + 4..])?;
    let next = next.trim();
    if let Some((subject, rest)) = text.split_once(" requires ") {
        let installed = next.strip_prefix("Currently, ")?;
        let (wanted, range) = rest.split_once(' ').unwrap_or((rest, ""));
        let missing = installed.contains("not installed");
        let found = installed.split_once(" is ").map(|(_, v)| v.trim_end_matches('.').to_string()).filter(|_| !missing);
        return Some(Blame {
            who: subject_of(subject),
            cause: setup_cause(target(wanted), range, missing, found),
            evidence: shorten(text),
        });
    }
    if let Some((subject, rest)) = text.split_once(" is incompatible with ") {
        let wanted = rest.split_whitespace().next()?;
        return Some(Blame { who: subject_of(subject), cause: setup_or_clash(target(wanted)), evidence: shorten(text) });
    }
    None
}

fn setup_or_clash(target: Target) -> Cause {
    if NOT_MODS.contains(&target.id.to_lowercase().as_str()) { setup_cause(target, "", false, None) } else { Cause::Clash { target } }
}

fn subject_of(s: &str) -> Who {
    let s = s.trim();
    match name_and_id(s) {
        Some((name, id)) => Who::named(&name, &id),
        None if is_id(s) => Who { id: Some(s.into()), name: Some(s.into()), ..Default::default() },
        None => Who { name: Some(s.trim_matches('\'').into()), ..Default::default() },
    }
}

fn forge_failure(line: &str) -> Option<Blame> {
    let text = line.trim().trim_start_matches('-').trim();
    let text = text.split_once("Failure message: ").map(|(_, t)| t).unwrap_or(text);
    for (needle, cause) in [
        (" has failed to load correctly", Cause::Load),
        (" encountered an error during the ", Cause::Load),
        (" encountered an error while dispatching", Cause::Event),
        (" has class loading errors", Cause::Load),
    ] {
        if let Some(at) = text.find(needle) {
            let subject = text[..at].rsplit(": ").next().unwrap_or(&text[..at]);
            let (name, id) = name_and_id(subject)?;
            return Some(Blame { who: Who::named(&name, &id), cause, evidence: shorten(text) });
        }
    }
    if let Some(rest) = text.split_once("Mixin application of ").map(|(_, r)| r)
        && let Some((name, id)) = rest.split_once(" from ").and_then(|(_, r)| r.split_once(" has failed")).and_then(|(m, _)| name_and_id(m))
    {
        return Some(Blame { who: Who::named(&name, &id), cause: Cause::Mixin, evidence: shorten(text) });
    }
    if let Some(rest) = text.split_once("Failed to create mod instance. ModID: ").map(|(_, r)| r) {
        let id = rest.split([',', ' ']).next()?;
        let class = rest.split_once("class ").map(|(_, c)| c.trim().to_string());
        return Some(Blame { who: Who { class, ..Who::id(id) }, cause: Cause::Load, evidence: shorten(text) });
    }
    if let Some(at) = text.find(" dispatch for modid ") {
        let id = text[at + 20..].split_whitespace().next()?;
        return Some(Blame { who: Who::id(id), cause: Cause::Event, evidence: shorten(text) });
    }
    if text.contains("LoaderExceptionModCrash") || text.starts_with("Caught exception from ") {
        let (name, id) = name_and_id(text.split_once("Caught exception from ")?.1.lines().next()?)?;
        return Some(Blame { who: Who::named(&name, &id), cause: Cause::Load, evidence: shorten(text) });
    }
    None
}

fn file_problem(line: &str) -> Option<Blame> {
    let text = line.trim().trim_start_matches('-').trim();
    let cause = if let Some(kind) = ["Fabric", "Quilt", "LiteLoader", "OptiFine", "Bukkit", "Forge", "NeoForge"]
        .iter()
        .find(|k| text.contains(&format!("is a {k} mod and cannot be loaded")) || text.contains(&format!("is a {k} mod and can't be loaded")))
    {
        Cause::WrongLoader { made_for: Some(kind.to_string()) }
    } else if ["for an older version of ", "for a newer version of "].iter().any(|n| text.contains(n)) && text.contains(".jar") {
        Cause::WrongLoader { made_for: None }
    } else if ["is not a valid mod file", "is not a jar file", "Error analyzing [", "Error reading fabric.mod.json", "Error reading quilt.mod.json"].iter().any(|n| text.contains(n))
        || text.contains("ZipException") && text.contains(".jar")
    {
        Cause::Broken
    } else {
        return None;
    };
    let file = jar_names(text).into_iter().next()?;
    Some(Blame { who: Who { file: Some(file), ..Default::default() }, cause, evidence: shorten(text) })
}

fn duplicates(line: &str, following: &[&str]) -> Vec<Blame> {
    let text = line.trim().trim_start_matches('-').trim();
    let make = |id: Option<&str>, files: Vec<String>| -> Vec<Blame> {
        if files.len() < 2 {
            return vec![];
        }
        let evidence = shorten(&format!("{} is in {}", id.unwrap_or("The same mod"), files.join(" and ")));
        files
            .into_iter()
            .map(|f| Blame {
                who: Who { id: id.map(String::from), file: Some(f), ..Default::default() },
                cause: Cause::Duplicate,
                evidence: evidence.clone(),
            })
            .collect()
    };
    if text.contains("' from mod files: ") {
        return make(between(text, "Mod ID: '", "'"), jar_names(text.split_once("mod files: ").map(|(_, f)| f).unwrap_or_default()));
    }
    if let Some((id, files)) = text.split_once(" is present in multiple files: ") {
        return make(id.rsplit(' ').next(), jar_names(files));
    }
    if let Some(ids) = between(text, "Duplicate mandatory mod ids [", "]") {
        let files = following.iter().take_while(|l| !l.starts_with("--")).flat_map(|l| jar_names(l)).collect();
        return make(ids.split(',').next().map(str::trim), files);
    }
    if text.starts_with("Duplicate Mods:") {
        let mut out: Vec<(String, Vec<String>)> = Vec::new();
        for l in following.iter().take_while(|l| l.starts_with(['\t', ' ']) && l.contains(" : ")) {
            let (id, file) = l.trim().split_once(" : ").unwrap_or_default();
            let files = jar_names(file);
            match out.iter_mut().find(|(i, _)| i == id) {
                Some((_, list)) => list.extend(files),
                None => out.push((id.to_string(), files)),
            }
        }
        return out.into_iter().flat_map(|(id, files)| make(Some(&id), files)).collect();
    }
    vec![]
}

fn old_forge_requires(line: &str) -> Vec<Blame> {
    let Some((left, rest)) = line.split_once(" requires [") else { return vec![] };
    let Some((before, inside)) = left.split_once("Mod ").and_then(|(_, s)| s.trim_end_matches(')').split_once(" (")) else { return vec![] };
    let who = if is_id(before) && left.contains("MissingModsException") { Who::named(inside, before) } else { Who::named(before, inside) };
    let list = rest.rsplit_once(']').map(|(l, _)| l).unwrap_or(rest);
    let mut out = Vec::new();
    for part in list.split("), ").flat_map(|p| p.split("], ")) {
        let (wanted, range) = part.split_once('@').unwrap_or((part, ""));
        let wanted = wanted.trim();
        if is_id(wanted) {
            out.push(Blame {
                who: who.clone(),
                cause: setup_cause(Target { id: wanted.into(), name: None }, range, true, None),
                evidence: shorten(line),
            });
        }
    }
    out
}

fn loader_blames(text: &str) -> Vec<Blame> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if out.len() >= MAX_BLAMES {
            break;
        }
        if line.len() > 4000 || line.trim_start().starts_with("at ") {
            continue;
        }
        let next = lines.get(i + 1).copied().unwrap_or_default();
        if line.contains(" requires [") {
            out.extend(old_forge_requires(line));
            continue;
        }
        let found = forge_dependency(line)
            .or_else(|| loader_sentence(line))
            .or_else(|| forge_requires(line, next))
            .or_else(|| forge_failure(line))
            .or_else(|| file_problem(line));
        match found {
            Some(mut b) => {
                if b.who.id.is_none() && b.who.file.is_none() {
                    b.who.file = lines[i + 1..]
                        .iter()
                        .take_while(|l| !l.starts_with("--"))
                        .find(|l| l.trim_start().starts_with("- ") && l.contains("<mods>"))
                        .and_then(|l| jar_names(l).into_iter().next());
                }
                out.push(b);
            }
            None => out.extend(duplicates(line, &lines[i + 1..])),
        }
    }
    out
}

fn forge_sections(text: &str) -> Vec<Blame> {
    let mut out = Vec::new();
    for marker in ["\n-- MOD ", "\n-- Mod loading issue for: "] {
        for part in text.split(marker).skip(1) {
            let Some((id, body)) = part.split_once(" --") else { continue };
            let body = body.split("\n-- ").next().unwrap_or(body);
            let Some(message) = body.lines().find_map(|l| l.trim().strip_prefix("Failure message: ")) else { continue };
            let file = body.lines().find(|l| l.trim().to_lowercase().starts_with("mod file: ")).and_then(|l| jar_names(l).into_iter().next());
            let mut found = loader_blames(body);
            if found.is_empty() && !message.contains("MISSING") {
                found.push(Blame { who: Who::default(), cause: Cause::Load, evidence: shorten(message) });
            }
            for mut b in found {
                b.who.id = b.who.id.filter(|i| is_id(i)).or_else(|| Some(id.trim().to_string()).filter(|i| is_id(i)));
                b.who.file = b.who.file.or_else(|| file.clone());
                out.push(b);
            }
        }
    }
    out
}

fn suspected(text: &str) -> Vec<Blame> {
    let Some(at) = text.find("Suspected Mod") else { return vec![] };
    let body = text[at..].split("\n-- ").next().unwrap_or_default();
    let mut lines = body.lines();
    let first = lines.next().unwrap_or_default().split_once(':').map(|(_, r)| r.trim()).unwrap_or_default();
    if first == "NONE" || first == "Unknown" {
        return vec![];
    }
    let mut names: Vec<(String, String, String)> = Vec::new();
    let mut add = |raw: &str| {
        let raw = raw.split(", Version").next().unwrap_or(raw);
        if let Some((name, id)) = name_and_id(raw)
            && is_mod_id(&id)
            && !names.iter().any(|(_, i, _)| *i == id)
        {
            names.push((name, id, raw.trim().to_string()));
        }
    };
    if first.contains(", Version") {
        add(first);
    } else {
        first.split("), ").for_each(|s| add(&format!("{}{}", s, if s.ends_with(')') { "" } else { ")" })));
    }
    for l in lines.filter(|l| !l.trim().is_empty()) {
        let inner = l.trim();
        if !l.starts_with([' ', '\t']) || inner.contains(": ") && !inner.contains(", Version: ") && l.starts_with('\t') && !l.starts_with("\t\t") {
            break;
        }
        if inner.contains(", Version: ") {
            add(inner);
        }
    }
    let alone = names.len() == 1;
    names
        .into_iter()
        .map(|(name, id, raw)| Blame { who: Who::named(&name, &id), cause: Cause::Named { alone }, evidence: shorten(&format!("Suspected mod: {raw}")) })
        .collect()
}

fn frame(line: &str) -> Option<Frame> {
    let raw = line.trim();
    let rest = raw.strip_prefix("at ")?;
    let call = &rest[..rest.find('(')?];
    let lambda = call.find("$$Lambda");
    let named = &call[..lambda.unwrap_or(call.len())];
    let (prefix, path) = named.rsplit_once('/').unwrap_or(("", named));
    let (class, method) = match lambda {
        Some(_) => (path, "lambda"),
        None => path.rsplit_once('.')?,
    };
    if class.is_empty() || class.contains(' ') {
        return None;
    }
    let module = prefix.strip_prefix("TRANSFORMER/").map(|m| m.split('@').next().unwrap_or(m).to_string());
    let tail = &rest[rest.find(')').unwrap_or(rest.len())..];
    let jar = tail.find('[').and_then(|at| {
        let inner = &tail[at + 1..];
        inner.find(".jar").map(|end| inner[..end + 4].to_string())
    });
    Some(Frame { class: class.into(), method: method.into(), module, jar, line: shorten(raw) })
}

impl Frame {
    pub fn handler_ids(&self) -> Vec<&str> {
        let parts: Vec<&str> = self.method.split('$').collect();
        match parts.as_slice() {
            [kind, _, id, _, ..] if HANDLERS.contains(kind) => vec![id],
            [md, id, _, ..] if md.len() > 2 && md.starts_with("md") => vec![id],
            _ => vec![],
        }
    }

    pub fn ignored(&self) -> bool {
        IGNORED_PACKAGES.iter().any(|p| self.class.starts_with(p)) || !self.class.contains('.')
    }

    pub fn is_game(&self) -> bool {
        self.class.starts_with("net.minecraft.") || self.class.starts_with("com.mojang.blaze3d.") || !self.class.contains('.')
    }

    pub fn is_bottom(&self) -> bool {
        self.class == "net.minecraft.client.main.Main" || self.class.ends_with("KnotClient") || self.method == "main"
    }

    fn stable(&self) -> String {
        let method = self.handler_ids().first().map(|id| format!("{id}:{}", self.method.rsplit('$').next().unwrap_or_default()));
        format!("{}.{}", self.class, method.unwrap_or_else(|| self.method.clone()))
    }
}

pub fn chain(block: &str) -> Vec<Thrown> {
    let mut out: Vec<Thrown> = Vec::new();
    let mut cur = Thrown::default();
    let mut suppressed: Option<usize> = None;
    for line in block.lines() {
        let indent = line.len() - line.trim_start().len();
        let text = line.trim();
        if let Some(at) = suppressed {
            if indent >= at || text.is_empty() {
                continue;
            }
            suppressed = None;
        }
        if text.starts_with("Suppressed: ") {
            suppressed = Some(indent.max(1));
            continue;
        }
        if let Some(cause) = text.strip_prefix("Caused by: ") {
            out.push(std::mem::take(&mut cur));
            cur.headline = cause.to_string();
            continue;
        }
        if let Some(f) = frame(line) {
            if cur.frames.len() < 200 {
                cur.frames.push(f);
            }
            continue;
        }
        if text.is_empty() || text.starts_with("... ") {
            continue;
        }
        if cur.frames.is_empty() {
            if cur.headline.len() < 6000 {
                if !cur.headline.is_empty() {
                    cur.headline.push('\n');
                }
                cur.headline.push_str(text);
            }
        } else if !text.starts_with("at ") {
            break;
        }
    }
    out.push(cur);
    out.retain(|t| !t.headline.is_empty() || !t.frames.is_empty());
    out
}

fn mixin_blame(headline: &str) -> Option<Blame> {
    if !headline.to_lowercase().contains("mixin") {
        return None;
    }
    let line = headline.lines().find(|l| l.contains(".json")).unwrap_or(headline.lines().next()?);
    if NOISE.iter().any(|n| line.contains(n)) {
        return None;
    }
    let config = line
        .split(|c: char| !(c.is_ascii_alphanumeric() || "._-/".contains(c)))
        .find(|w| w.ends_with(".json") && w.len() > 5 && !w.ends_with("refmap.json"))
        .map(String::from);
    let id = [" from mod ", "for mod "]
        .iter()
        .find_map(|n| line.split_once(n))
        .map(|(_, r)| r.split(|c: char| !(c.is_ascii_alphanumeric() || "_-".contains(c))).next().unwrap_or_default().to_string())
        .filter(|i| is_mod_id(i) && i != "unknown");
    if config.is_none() && id.is_none() {
        return None;
    }
    Some(Blame { who: Who { id, config, ..Default::default() }, cause: Cause::Mixin, evidence: shorten(line) })
}

fn thrown_blames(chain: &[Thrown]) -> Vec<Blame> {
    let mut out = Vec::new();
    for t in chain {
        let head = t.headline.as_str();
        if let Some(b) = mixin_blame(head) {
            out.push(b);
            continue;
        }
        let first = head.lines().next().unwrap_or_default();
        if let Some(id) = between(head, "provided by '", "'") {
            let class = head.split_once("' at '").and_then(|(_, r)| r.split('\'').next()).map(|c| c.split("::").next().unwrap_or(c).to_string());
            out.push(Blame { who: Who { class, ..Who::id(id) }, cause: Cause::Startup, evidence: shorten(first) });
        } else if let Some(rest) = head.split_once("Failed to read accessWidener file from mod ").map(|(_, r)| r) {
            out.push(Blame { who: Who::id(rest.split_whitespace().next().unwrap_or_default()), cause: Cause::Mixin, evidence: shorten(first) });
        } else if first.contains("UnsupportedClassVersionError: ") {
            let class = first.split_once("UnsupportedClassVersionError: ").and_then(|(_, r)| r.split_whitespace().next()).map(|c| c.replace('/', "."));
            let needs = between(first, "class file version ", ".").and_then(|v| v.trim().parse::<u32>().ok()).filter(|v| *v > 44).map(|v| (v - 44).to_string());
            if class.as_ref().is_some_and(|c| c.contains('.') && !IGNORED_PACKAGES.iter().any(|p| c.starts_with(p))) {
                out.push(Blame { who: Who { class, ..Default::default() }, cause: Cause::WrongJava { needs }, evidence: shorten(first) });
            }
        }
    }
    out
}

struct Event<'a> {
    fatal: bool,
    second: Option<i64>,
    text: &'a str,
}

fn event_head(line: &str) -> Option<(bool, Option<i64>)> {
    if !line.starts_with('[') {
        return None;
    }
    let head: String = line.chars().take(140).collect();
    let level = ["/ERROR]", "/FATAL]", "/WARN]", "/INFO]", "/DEBUG]", "/TRACE]"].iter().position(|l| head.contains(l))?;
    let clock = head.split(']').next().unwrap_or_default();
    let second = clock.as_bytes().windows(8).find_map(|w| {
        let s = std::str::from_utf8(w).ok()?;
        let (h, m, s) = (s.get(0..2)?.parse::<i64>().ok()?, s.get(3..5)?.parse::<i64>().ok()?, s.get(6..8)?.parse::<i64>().ok()?);
        (w[2] == b':' && w[5] == b':').then_some(h * 3600 + m * 60 + s)
    });
    Some((level < 2, second))
}

fn events(log: &str) -> Vec<Event<'_>> {
    let mut starts: Vec<(usize, bool, Option<i64>)> = Vec::new();
    let mut at = 0;
    for line in log.split_inclusive('\n') {
        if let Some((fatal, second)) = event_head(line) {
            starts.push((at, fatal, second));
        }
        at += line.len();
    }
    starts
        .iter()
        .enumerate()
        .map(|(i, (from, fatal, second))| Event {
            fatal: *fatal,
            second: *second,
            text: &log[*from..starts.get(i + 1).map(|s| s.0).unwrap_or(log.len())],
        })
        .collect()
}

fn has_marker(text: &str) -> bool {
    FATAL_MARKERS.iter().any(|m| text.contains(m))
}

fn solver_blames(events: &[Event]) -> Vec<Blame> {
    let note = |head: &str| events.iter().rev().find_map(|e| message(e.text).trim_end().strip_prefix(head));
    let Some(reasons) = note("Reason: [") else { return vec![] };
    let added = note("Fix: add [").and_then(|f| f.split("], remove [").next()).unwrap_or_default();
    let details: Vec<&str> = events.iter().filter(|e| e.fatal && has_marker(e.text)).flat_map(|e| e.text.lines()).filter(|l| l.trim_start().starts_with("- ")).collect();
    let mut out = Vec::new();
    for part in reasons.split('}').take(MAX_BLAMES) {
        let Some((left, dep)) = part.rsplit_once('{') else { continue };
        let mut words = left.split_whitespace().rev().skip(1);
        let Some(id) = words.next().filter(|i| is_mod_id(i)) else { continue };
        let Some((verb, (wanted, range))) = dep.split_once(' ').and_then(|(v, r)| Some((v, r.split_once(" @ ")?))) else { continue };
        let range = range.trim_matches(['[', ']']);
        let range = match range.strip_prefix(">=") {
            Some(low) if !low.contains(' ') => format!("{low} or later"),
            _ => range.replace('*', "any version"),
        };
        let target = Target { id: wanted.into(), name: None };
        let cause = match verb {
            "depends" => setup_cause(target, &range, added.contains(&format!("add:{wanted} ")), None),
            "breaks" => setup_or_clash(target),
            _ => continue,
        };
        let told = details.iter().rev().find(|l| l.contains(&format!("({id})")) && l.contains(wanted)).map(|l| l.trim_start().trim_start_matches("- "));
        out.push(Blame { who: Who::id(id), cause, evidence: shorten(told.unwrap_or(&format!("{left}{{{dep}}}"))) });
    }
    out
}

fn message(event: &str) -> &str {
    event.find("]: ").map(|at| &event[at + 3..]).unwrap_or(event)
}

fn log_block<'a>(events: &'a [Event<'a>]) -> Option<(&'a str, bool)> {
    let marked = |e: &&Event| e.fatal && has_marker(e.text.split("\n\tat ").next().unwrap_or_default());
    if let Some(e) = events.iter().rev().find(marked) {
        return Some((message(e.text), false));
    }
    let end = events.iter().rev().find_map(|e| e.second)?;
    let last = events.iter().rev().find(|e| e.fatal && e.text.contains("\n\tat ") && !NOISE.iter().any(|n| e.text.contains(n)))?;
    let gap = (end - last.second?).rem_euclid(86_400);
    (gap <= 10).then(|| (message(last.text), true))
}

fn tail_block(tail: &str) -> Option<&str> {
    let at = FATAL_MARKERS.iter().filter_map(|m| tail.rfind(m)).max()?;
    let start = tail[..at].rfind('\n').map(|i| i + 1).unwrap_or(0);
    Some(&tail[start..])
}

fn report_block(report: &str) -> &str {
    let main = report.split("\nA detailed walkthrough of the error").next().unwrap_or(report);
    match main.find("\nDescription: ") {
        Some(at) => main[at + 1..].split_once('\n').map(|(_, r)| r).unwrap_or_default(),
        None => main,
    }
}

fn problem(chain: &[Thrown], reported: bool, tail: &str, code: Option<i32>) -> Option<Problem> {
    let heads: String = chain.iter().map(|t| t.headline.as_str()).collect::<Vec<_>>().join("\n");
    let near = format!("{heads}\n{tail}").to_lowercase();
    let has = |needles: &[&str]| needles.iter().any(|n| near.contains(n));
    if heads.contains("Manually triggered debug crash") {
        return Some(Problem::Debug);
    }
    if has(&["invalidpathexception: illegal char <?>"]) {
        return Some(Problem::Path);
    }
    if has(&["could not reserve enough space", "insufficient memory for the java runtime"]) {
        return Some(Problem::MemoryTooHigh);
    }
    if has(&[
        "unrecognized vm option",
        "unrecognized option:",
        "conflicting collector combinations",
        "could not create the java virtual machine",
        "initial heap size set to a larger value",
        "invalid maximum heap size",
        "invalid initial heap size",
        "too small maximum heap",
    ]) || near.contains("error: vm option") && near.contains("is experimental")
    {
        return Some(Problem::JavaArgs);
    }
    if has(&["java.lang.outofmemoryerror"]) && !near.contains("unable to create") {
        return Some(Problem::OutOfMemory);
    }
    if has(&[
        "pixel format not accelerated",
        "does not appear to support opengl",
        "failed to create window",
        "glfw error 65542",
        "glfw error 65543",
        "no opengl context is current",
    ]) {
        return Some(Problem::Graphics);
    }
    let native = has(&["exception_access_violation", "a fatal error has been detected by the java runtime"]) || matches!(code, Some(-1073740791 | -1073741819));
    if native && !reported {
        let driver = ["nvoglv", "nvwgf", "atio6axx", "atig6", "amdxx", "ig9icd", "ig11icd", "ig75icd", "igxelp", "igc64"].iter().any(|d| near.contains(d));
        return Some(Problem::Native { driver });
    }
    if heads.contains("Unsupported class file major version") {
        return Some(Problem::LoaderTooOld);
    }
    if near.contains("unsupportedclassversionerror") || near.contains("has been compiled by a more recent version of the java runtime") {
        return Some(Problem::JavaTooOld);
    }
    if has(&["inaccessibleobjectexception", "does not \"opens ", "because module java.base does not export", "classcastexception: class jdk.internal.loader.classloaders$appclassloader"]) {
        return Some(Problem::JavaTooNew);
    }
    None
}

fn exception_class(headline: &str) -> &str {
    let first = headline.lines().next().unwrap_or_default();
    first.split(": ").find(|p| !p.contains(' ') && (p.ends_with("Exception") || p.ends_with("Error"))).unwrap_or(first.split(": ").next().unwrap_or_default())
}

fn signature(blames: &[Blame], chain: &[Thrown], problem: Option<Problem>, code: Option<i32>) -> String {
    let mut setup: Vec<String> = blames.iter().filter(|b| b.cause.is_setup()).map(|b| format!("{}>{}", b.who.label(), b.cause.tag())).collect();
    if !setup.is_empty() {
        setup.sort();
        setup.dedup();
        return format!("setup|{}", setup.join("|"));
    }
    if let Some(root) = chain.last() {
        let named = blames.iter().rev().find(|b| b.cause == Cause::Mixin).map(|b| b.who.label()).unwrap_or_default();
        let mut frames: Vec<&Frame> = root.frames.iter().filter(|f| !f.class.starts_with("java.")).collect();
        let first = frames.first().copied();
        frames.retain(|f| Some(*f) == first || f.handler_ids().is_empty());
        let frames: Vec<String> = frames.into_iter().take(3).map(Frame::stable).collect();
        return format!("thrown|{}|{named}|{}", exception_class(&root.headline), frames.join("|"));
    }
    match problem {
        Some(p) => format!("problem|{p:?}"),
        None => format!("exit|{}", code.map(|c| c.to_string()).unwrap_or_default()),
    }
}

const OUTDATED: &[&str] = &[
    "NoSuchMethodError",
    "NoSuchFieldError",
    "NoClassDefFoundError",
    "ClassNotFoundException",
    "IllegalAccessError",
    "AbstractMethodError",
    "IncompatibleClassChangeError",
    "InvalidInjectionException",
    "InvalidMixinException",
];

pub fn read(report: Option<&str>, log: Option<&str>, tail: &str, code: Option<i32>) -> Reading {
    let report = report.map(clean);
    let log = log.map(clean);
    let tail = clean(tail);
    let mut blames: Vec<Blame> = Vec::new();
    let mut weak = false;
    let stack;
    if let Some(report) = &report {
        let head = report.split("\n-- Plugin State --").next().unwrap_or(report);
        stack = chain(report_block(head));
        blames.extend(thrown_blames(&stack));
        blames.extend(forge_sections(report));
        blames.extend(loader_blames(report_block(head)));
        blames.extend(suspected(report));
    } else {
        let list = log.as_deref().map(events).unwrap_or_default();
        let block = match log_block(&list) {
            Some((text, w)) => {
                weak = w;
                Some(text)
            }
            None => tail_block(&tail),
        };
        stack = block.map(chain).unwrap_or_default();
        blames.extend(thrown_blames(&stack));
        blames.extend(stack.iter().skip(1).flat_map(|t| loader_blames(&t.headline)));
        for e in list.iter().filter(|e| e.fatal) {
            if blames.len() >= MAX_BLAMES {
                break;
            }
            let text = e.text.split("\n\tat ").next().unwrap_or_default();
            blames.extend(loader_blames(message(text)));
        }
        if blames.is_empty() {
            blames.extend(tail_block(&tail).map(loader_blames).unwrap_or_default());
        }
        if !blames.iter().any(|b| b.cause.is_setup()) {
            blames.extend(solver_blames(&list));
        }
        if blames.is_empty() && weak {
            let end = list.iter().rev().find_map(|e| e.second);
            let recent = |e: &&Event| e.second.zip(end).is_some_and(|(s, end)| (end - s).rem_euclid(86_400) <= 60);
            blames.extend(list.iter().filter(|e| e.fatal && e.text.contains("Mixin apply for mod ")).filter(recent).filter_map(|e| mixin_blame(message(e.text))));
        }
    }
    let problem = problem(&stack, report.is_some(), &tail, code);
    let signature = signature(&blames, &stack, problem, code);
    let mut seen = HashSet::new();
    blames.retain(|b| seen.insert((b.who.id.clone(), b.who.file.clone(), b.who.name.clone().filter(|_| b.who.id.is_none()), b.cause.tag())));
    let outdated = stack.iter().any(|t| OUTDATED.iter().any(|o| t.headline.contains(o)));
    Reading { blames, chain: stack, problem, weak, outdated, signature }
}

pub fn failed_to_load(log: &str) -> bool {
    LOAD_FAILED.iter().any(|m| log.contains(m))
}
