mod jars;
mod text;

use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{Emitter, State};

use crate::bail;
use crate::content::{self, ContentEntry};
use crate::error::{Error, Result};
use crate::instances::{self, Instance};
use crate::minecraft::launch::GameExit;
use crate::modrinth;
use crate::settings;
use crate::state::AppState;
use crate::util;

use jars::{Jar, JarFile, Owners, Wanted};
use text::{Blame, Cause, Problem, Reading, Target, Who};

const COSMETICS_KEY: &str = "kora:cosmetics";
const MAX_REPORT: u64 = 2 * 1024 * 1024;
const MAX_LOG: u64 = 1536 * 1024;
const SCAN_BUDGET: Duration = Duration::from_millis(900);
const FIRST_PASS: Duration = Duration::from_millis(2000);
const MAX_SUSPECTS: usize = 30;
const MAX_FRAME_SUSPECTS: usize = 3;
const MAX_DEPTH: usize = 14;
const MAX_TRIALS: usize = 12;
const MAX_INNOCENT: usize = 60;
const PROVEN_AFTER: Duration = Duration::from_secs(60);

const KNOWN_MODS: &[(&str, &str, &str)] = &[
    ("fabric", "fabric-api", "Fabric API"),
    ("fabric-api", "fabric-api", "Fabric API"),
    ("quilted_fabric_api", "qsl", "Quilted Fabric API"),
    ("qsl", "qsl", "Quilted Fabric API"),
    ("fabric-language-kotlin", "fabric-language-kotlin", "Fabric Language Kotlin"),
    ("kotlinforforge", "kotlin-for-forge", "Kotlin for Forge"),
    ("cloth-config", "cloth-config", "Cloth Config"),
    ("cloth-config2", "cloth-config", "Cloth Config"),
    ("cloth_config", "cloth-config", "Cloth Config"),
    ("modmenu", "modmenu", "Mod Menu"),
    ("architectury", "architectury-api", "Architectury API"),
    ("yet_another_config_lib_v3", "yacl", "YetAnotherConfigLib"),
    ("yet-another-config-lib", "yacl", "YetAnotherConfigLib"),
    ("geckolib", "geckolib", "GeckoLib"),
    ("geckolib3", "geckolib", "GeckoLib"),
    ("curios", "curios", "Curios API"),
    ("trinkets", "trinkets", "Trinkets"),
    ("jei", "jei", "Just Enough Items"),
    ("patchouli", "patchouli", "Patchouli"),
    ("balm", "balm", "Balm"),
    ("balm-fabric", "balm", "Balm"),
    ("puzzleslib", "puzzles-lib", "Puzzles Lib"),
    ("forgeconfigapiport", "forge-config-api-port", "Forge Config API Port"),
    ("cardinal-components-base", "cardinal-components-api", "Cardinal Components API"),
    ("cardinal-components-entity", "cardinal-components-api", "Cardinal Components API"),
    ("cardinal-components", "cardinal-components-api", "Cardinal Components API"),
    ("owo", "owo-lib", "oωo"),
    ("owo-lib", "owo-lib", "oωo"),
    ("midnightlib", "midnightlib", "MidnightLib"),
    ("supermartijn642corelib", "supermartijn642s-core-lib", "SuperMartijn642's Core Lib"),
    ("supermartijn642configlib", "supermartijn642s-config-lib", "SuperMartijn642's Config Lib"),
    ("playeranimator", "playeranimator", "playerAnimator"),
    ("player-animator", "playeranimator", "playerAnimator"),
    ("collective", "collective", "Collective"),
    ("moonlight", "moonlight", "Moonlight Lib"),
    ("resourcefullib", "resourceful-lib", "Resourceful Lib"),
    ("resourcefulconfig", "resourceful-config", "Resourceful Config"),
    ("terrablender", "terrablender", "TerraBlender"),
    ("polymer-core", "polymer", "Polymer"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Confidence {
    Sure,
    Likely,
    Maybe,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dependent {
    pub key: String,
    pub title: String,
    pub adds_content: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suspect {
    pub key: String,
    pub title: String,
    pub file_name: String,
    pub icon_url: Option<String>,
    pub local_icon: Option<String>,
    pub confidence: Confidence,
    pub why: String,
    pub evidence: String,
    pub suggested: bool,
    pub cosmetics: bool,
    pub adds_content: bool,
    pub dependents: Vec<Dependent>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissingMod {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fix {
    pub kind: &'static str,
    pub label: String,
    pub detail: String,
    pub keys: Vec<String>,
    pub mods: Vec<MissingMod>,
    pub memory_mb: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuledOut {
    pub mods: Vec<TrialMod>,
    pub cosmetics: bool,
    pub same: bool,
    pub on: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnosis {
    pub suspects: Vec<Suspect>,
    pub fixes: Vec<Fix>,
    pub hints: Vec<String>,
    pub ruled_out: Vec<RuledOut>,
    pub signature: String,
    pub has_worlds: bool,
}

#[derive(Debug, Clone, PartialEq)]
enum Reason {
    Said(Cause),
    ClashWith(usize),
    Copy,
    Code { top: bool, patch: bool },
}

#[derive(Debug, Clone, PartialEq)]
struct Verdict {
    jar: usize,
    confidence: Confidence,
    reason: Reason,
    evidence: String,
    suggested: bool,
}

#[cfg(windows)]
fn from_system_encoding(raw: &[u8]) -> String {
    use windows::Win32::Globalization::{CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar};
    let mut wide = vec![0u16; raw.len()];
    let len = unsafe { MultiByteToWideChar(CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), raw, Some(&mut wide)) };
    String::from_utf16_lossy(&wide[..len.max(0) as usize])
}

#[cfg(not(windows))]
fn from_system_encoding(raw: &[u8]) -> String {
    String::from_utf8_lossy(raw).into_owned()
}

fn decode(raw: &[u8]) -> String {
    raw.split_inclusive(|b| *b == b'\n').map(|l| std::str::from_utf8(l).map(String::from).unwrap_or_else(|_| from_system_encoding(l))).collect()
}

fn read_part(path: &Path, limit: u64, from_end: bool) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    if from_end && len > limit {
        file.seek(SeekFrom::Start(len - limit)).ok()?;
    }
    let mut buf = Vec::with_capacity(len.min(limit) as usize);
    file.take(limit).read_to_end(&mut buf).ok()?;
    Some(decode(&buf))
}

fn modified(path: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

fn launch_record(game_dir: &Path) -> PathBuf {
    game_dir.join("logs").join("vitra-launch.txt")
}

fn fresh_log(game_dir: &Path) -> Option<String> {
    let log = game_dir.join("logs").join("latest.log");
    let started = modified(&launch_record(game_dir));
    if started.is_some_and(|s| modified(&log).is_none_or(|m| m < s)) {
        return None;
    }
    read_part(&log, MAX_LOG, true)
}

fn read_crash(game_dir: &Path, crash_report: Option<&str>, tail: &[String], code: Option<i32>) -> Reading {
    let report = crash_report
        .and_then(|p| p.rsplit(['/', '\\']).next())
        .filter(|n| n.ends_with(".txt"))
        .and_then(|n| read_part(&game_dir.join("crash-reports").join(n), MAX_REPORT, false));
    let log = if report.is_none() { fresh_log(game_dir) } else { None };
    let mut tail = tail.join("\n");
    if let Some((at, _)) = tail.char_indices().rev().nth(400_000) {
        tail = tail.split_off(at);
    }
    text::read(report.as_deref(), log.as_deref(), &tail, code)
}

fn cosmetics_jar(game_dir: &Path) -> Option<JarFile> {
    let record = read_part(&launch_record(game_dir), MAX_REPORT, false)?;
    let path = PathBuf::from(record.lines().find_map(|l| l.strip_prefix("-Dfabric.addMods="))?);
    path.is_file().then(|| JarFile { key: COSMETICS_KEY.into(), path })
}

fn wanted(reading: &Reading) -> Wanted {
    let mut w = Wanted::default();
    for b in &reading.blames {
        w.classes.extend(b.who.class.iter().cloned());
        w.configs.extend(b.who.config.iter().cloned());
        w.ids.extend(b.who.id.iter().filter(|i| text::is_mod_id(i)).cloned());
    }
    for t in reading.chain.iter().rev() {
        for f in t.frames.iter().take(40) {
            w.ids.extend(f.handler_ids().into_iter().filter(|i| text::can_be_blamed(i)).map(String::from));
            w.ids.extend(f.module.iter().filter(|m| text::can_be_blamed(m)).cloned());
            if !f.ignored() && !f.is_game() && w.classes.len() < 80 {
                w.classes.insert(f.class.clone());
            }
        }
    }
    w
}

fn locate(owners: &Owners, who: &Who) -> Option<usize> {
    let id = who.id.as_deref().filter(|i| text::is_mod_id(i));
    who.file
        .as_deref()
        .and_then(|f| owners.by_file(f))
        .or_else(|| id.and_then(|i| owners.by_id(i)))
        .or_else(|| who.config.as_deref().and_then(|c| owners.by_config(c)))
        .or_else(|| who.class.as_deref().and_then(|c| owners.by_class(c)))
        .or_else(|| who.name.as_deref().and_then(|n| owners.by_name(n)))
}

fn older_copies(jars: &[Jar], copies: &[usize]) -> Vec<usize> {
    let newest = jars::newest(jars, copies);
    copies.iter().copied().filter(|i| Some(*i) != newest).collect()
}

struct Hit {
    jar: usize,
    top: bool,
    patch: bool,
    line: String,
}

fn frame_hits(reading: &Reading, owners: &Owners) -> Vec<Hit> {
    let mut out: Vec<Hit> = Vec::new();
    for (n, thrown) in reading.chain.iter().rev().enumerate() {
        if n > 0 && out.iter().any(|h| h.top) {
            break;
        }
        let (mut top, mut depth) = (n == 0, 0);
        let limit = if n == 0 { MAX_DEPTH } else { 6 };
        for f in &thrown.frames {
            if f.is_bottom() || depth >= limit {
                break;
            }
            let patch = f.handler_ids().into_iter().filter(|i| text::can_be_blamed(i)).find_map(|i| owners.by_id(i));
            let owner = patch.or_else(|| {
                if f.ignored() {
                    return None;
                }
                f.module
                    .as_deref()
                    .filter(|m| text::can_be_blamed(m))
                    .and_then(|m| owners.by_id(m))
                    .or_else(|| f.jar.as_deref().and_then(|j| owners.by_file(j)))
                    .or_else(|| owners.by_class(&f.class))
            });
            match owner {
                Some(jar) => {
                    depth += 1;
                    if !out.iter().any(|h| h.jar == jar) {
                        out.push(Hit { jar, top, patch: patch.is_some(), line: f.line.clone() });
                    }
                }
                None if f.is_game() => {
                    depth += 1;
                    top = false;
                }
                None => {}
            }
        }
    }
    out
}

fn judge(reading: &Reading, owners: &Owners, cleared: &[usize]) -> Vec<Verdict> {
    let mut out: Vec<Verdict> = Vec::new();
    let mut add = |v: Verdict| match out.iter_mut().find(|o| o.jar == v.jar) {
        Some(o) if v.confidence < o.confidence => *o = v,
        Some(_) => {}
        None => out.push(v),
    };
    let everything = reading.problem.is_some_and(Problem::explains_everything);
    let placed: Vec<(&Blame, usize)> = reading.blames.iter().filter_map(|b| locate(owners, &b.who).map(|i| (b, i))).filter(|(b, i)| b.cause.is_setup() || !everything && !cleared.contains(i)).collect();
    let patcher = placed.iter().find(|(b, _)| b.cause == Cause::Mixin).map(|(_, i)| *i);
    let copies: Vec<usize> = placed.iter().filter(|(b, _)| b.cause == Cause::Duplicate).map(|(_, i)| *i).collect();
    let mut old_copies: HashSet<usize> = HashSet::new();
    for i in &copies {
        let same: Vec<usize> = copies.iter().copied().filter(|j| owners.jars[*j].meta.ids.first() == owners.jars[*i].meta.ids.first()).collect();
        old_copies.extend(older_copies(owners.jars, &same));
    }
    for (b, i) in &placed {
        let confidence = match &b.cause {
            Cause::Duplicate if !old_copies.contains(i) => continue,
            Cause::Named { alone: true } => Confidence::Likely,
            Cause::Named { alone: false } => Confidence::Maybe,
            Cause::Startup if patcher.is_some_and(|p| p != *i) => Confidence::Maybe,
            Cause::Event => Confidence::Likely,
            _ => Confidence::Sure,
        };
        add(Verdict { jar: *i, confidence, reason: Reason::Said(b.cause.clone()), evidence: b.evidence.clone(), suggested: false });
        if let Cause::Clash { target } = &b.cause
            && let Some(other) = owners.by_id(&target.id).filter(|o| o != i)
        {
            add(Verdict { jar: other, confidence: Confidence::Sure, reason: Reason::ClashWith(*i), evidence: b.evidence.clone(), suggested: false });
        }
    }
    let sure = placed.iter().any(|(b, _)| !matches!(b.cause, Cause::Named { .. } | Cause::Event | Cause::Duplicate)) || !old_copies.is_empty();
    if !everything {
        let mut hits = frame_hits(reading, owners);
        hits.retain(|h| !cleared.contains(&h.jar));
        let tops: Vec<usize> = hits.iter().filter(|h| h.top).map(|h| h.jar).collect();
        let lead = tops.first().map(|first| {
            let ids = &owners.jars[*first].meta.ids;
            tops.iter().skip(1).find(|i| owners.jars[**i].meta.needs.iter().any(|n| ids.contains(n))).unwrap_or(first)
        });
        let mut list: Vec<&Hit> = hits.iter().filter(|h| h.top || !sure).collect();
        list.sort_by_key(|h| (Some(&h.jar) != lead, !h.top));
        for h in list.into_iter().take(MAX_FRAME_SUSPECTS) {
            let likely = Some(&h.jar) == lead && !sure && !reading.weak;
            add(Verdict {
                jar: h.jar,
                confidence: if likely { Confidence::Likely } else { Confidence::Maybe },
                reason: Reason::Code { top: h.top && !reading.weak, patch: h.patch },
                evidence: h.line.clone(),
                suggested: false,
            });
        }
    }
    out.sort_by_key(|v| v.confidence);
    out.truncate(MAX_SUSPECTS);
    let setup = |v: &Verdict| v.confidence == Confidence::Sure && matches!(&v.reason, Reason::Said(c) if c.is_setup());
    let any_setup = out.iter().any(setup);
    let mut taken: Vec<usize> = Vec::new();
    for (n, v) in out.iter_mut().enumerate() {
        let clashing = matches!(&v.reason, Reason::Said(Cause::Clash { target }) if owners.by_id(&target.id).is_some_and(|o| taken.contains(&o)));
        v.suggested = if any_setup { setup(v) && !clashing } else { n == 0 };
        if v.suggested {
            taken.push(v.jar);
        }
    }
    for (n, v) in out.clone().iter().enumerate().rev().filter(|(_, v)| v.reason != Reason::Said(Cause::Duplicate)) {
        for copy in owners.copies(v.jar) {
            if !out.iter().any(|o| o.jar == copy) {
                out.insert(n + 1, Verdict { jar: copy, reason: Reason::Copy, ..v.clone() });
            }
        }
    }
    out
}

fn pretty_id(id: &str) -> String {
    if let Some((_, _, title)) = KNOWN_MODS.iter().find(|(i, _, _)| i.eq_ignore_ascii_case(id)) {
        return title.to_string();
    }
    id.split(['-', '_', ' '])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn loader_name(loader: &str) -> &str {
    match loader {
        "fabric" => "Fabric",
        "quilt" => "Quilt",
        "forge" => "Forge",
        "neoforge" => "NeoForge",
        _ => "the mod loader",
    }
}

fn plain_range(range: &str) -> Option<String> {
    let r = range.trim();
    if r.is_empty() || r.contains("any version") || r.contains("all versions") {
        return None;
    }
    let r = r.trim_start_matches("version").trim();
    if let Some(open) = r.strip_prefix('[') {
        let (low, high) = open.trim_end_matches([')', ']']).split_once(',').unwrap_or((open.trim_end_matches([')', ']']), "="));
        let (low, high) = (low.trim(), high.trim());
        return match high {
            "" | "∞" => (!low.is_empty()).then(|| format!("{low} or newer")),
            "=" => Some(low.to_string()),
            _ => None,
        };
    }
    if r.contains(" and below ") || r.contains("between") || r.contains('(') || r.contains(',') {
        return None;
    }
    Some(r.replace("or later", "or newer").replace("or above", "or newer")).filter(|r| r.starts_with(|c: char| c.is_ascii_digit()) && r.len() < 40)
}

struct Names<'a> {
    owners: &'a Owners<'a>,
    titles: &'a [String],
    disabled: &'a [Jar],
}

impl Names<'_> {
    fn target(&self, t: &Target) -> String {
        self.owners
            .by_id(&t.id)
            .filter(|i| self.owners.jars[*i].meta.ids.iter().any(|id| id.eq_ignore_ascii_case(&t.id)))
            .map(|i| self.titles[i].clone())
            .or_else(|| t.name.clone().filter(|n| *n != t.id))
            .unwrap_or_else(|| pretty_id(&t.id))
    }

    fn turned_off(&self, t: &Target) -> Option<&Jar> {
        self.disabled.iter().find(|j| j.meta.ids.iter().any(|i| i.eq_ignore_ascii_case(&t.id)))
    }
}

fn explain(reason: &Reason, inst: &Instance, names: &Names, outdated: bool) -> String {
    let loader = loader_name(&inst.loader);
    let stale = if outdated { " It's probably made for another Minecraft version." } else { "" };
    match reason {
        Reason::Copy => "It's another copy of the same mod.".into(),
        Reason::ClashWith(other) => format!("{} says it doesn't work together with this mod.", names.titles[*other]),
        Reason::Code { top: true, patch: false } => format!("The crash started in its code.{stale}"),
        Reason::Code { top: true, patch: true } => format!("The crash started in a change it makes to the game.{stale}"),
        Reason::Code { top: false, patch: false } => "Its code ran right before the crash.".into(),
        Reason::Code { top: false, patch: true } => "A change it makes to the game ran right before the crash.".into(),
        Reason::Said(cause) => match cause {
            Cause::Missing { target, .. } if names.turned_off(target).is_some() => {
                let title = names.turned_off(target).and_then(|j| j.meta.name.clone()).unwrap_or_else(|| names.target(target));
                format!("It needs {title}, which is turned off.")
            }
            Cause::Missing { target, range } => match plain_range(range) {
                Some(r) => format!("It needs {} {r}, which isn't installed.", names.target(target)),
                None => format!("It needs {}, which isn't installed.", names.target(target)),
            },
            Cause::WrongVersion { target, range, found } => match (plain_range(range), found) {
                (Some(r), Some(f)) => format!("It needs {} {r}, but you have {f}.", names.target(target)),
                (Some(r), None) => format!("It needs {} {r}.", names.target(target)),
                _ => format!("It needs a different version of {} than the one you have.", names.target(target)),
            },
            Cause::WrongGame => format!("It isn't made for Minecraft {}.", inst.game_version),
            Cause::WrongJava { needs: Some(n) } => format!("It needs Java {n} or newer."),
            Cause::WrongJava { needs: None } => "It needs a newer Java than this Minecraft version uses.".into(),
            Cause::WrongLoader { made_for: Some(other) } => format!("It's a {other} mod, but this instance uses {loader}."),
            Cause::WrongLoader { made_for: None } => format!("It needs a different version of {loader}."),
            Cause::Clash { target } => format!("It doesn't work together with {}.", names.target(target)),
            Cause::Duplicate => "This mod is installed twice, and this is the older copy.".into(),
            Cause::Broken => "Its file is damaged or isn't a mod Minecraft can read.".into(),
            Cause::Startup => format!("It failed while Minecraft was starting.{stale}"),
            Cause::Mixin => "It couldn't change the game the way it wanted to. It's probably made for another Minecraft version, or it clashes with another mod.".into(),
            Cause::Load => format!("It failed to load.{stale}"),
            Cause::Event => "It failed while the game was running.".into(),
            Cause::Named { alone: true } => format!("{loader} points at it as the likely cause."),
            Cause::Named { alone: false } => format!("{loader} lists it as one of the mods that may be involved."),
        },
    }
}

#[derive(Debug, Clone, Copy)]
struct Machine {
    memory: u32,
    total: u32,
    modded: bool,
    custom_java: bool,
}

fn raised_memory(m: Machine) -> Option<u32> {
    let cap = (m.total / 8 * 5).min(12_288).min(m.total.saturating_sub(2048));
    let goal = (m.memory + (m.memory / 2).max(1024)).max(if m.modded { 4096 } else { 2048 });
    let next = goal.min(cap) / 512 * 512;
    (next >= m.memory + 512).then_some(next)
}

fn lowered_memory(m: Machine) -> Option<u32> {
    let next = (m.memory / 3 * 2).min(m.total / 2).max(1024) / 512 * 512;
    (next < m.memory).then_some(next)
}

fn amount(mb: u32) -> String {
    if mb % 1024 == 0 { format!("{} GB", mb / 1024) } else { format!("{:.1} GB", mb as f32 / 1024.0) }
}

fn list_names(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [a, rest @ ..] => format!("{a} and {} more", rest.len()),
    }
}

fn hints(reading: &Reading, machine: Machine, suspects: usize, unplaced: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    match reading.problem {
        Some(Problem::OutOfMemory) => out.push(match raised_memory(machine) {
            Some(_) => format!("Minecraft ran out of memory. It had {}.", amount(machine.memory)),
            None => format!("Minecraft ran out of memory. It already has {}, about as much as this computer can spare, so try fewer mods or a lower render distance.", amount(machine.memory)),
        }),
        Some(Problem::MemoryTooHigh) => out.push(format!("Your computer couldn't give Minecraft the {} it asked for. Closing other apps or giving it less can help.", amount(machine.memory))),
        Some(Problem::JavaArgs) => out.push("Java didn't accept one of the launch arguments. Check the extra Java arguments in this instance's settings, or set its performance preset back to Balanced.".into()),
        None | Some(Problem::JavaTooOld) if machine.custom_java && (reading.problem.is_some() || reading.blames.iter().any(|b| matches!(b.cause, Cause::WrongJava { .. }))) => out.push("This instance uses a Java version you picked, and it's too old for the game or one of its mods.".into()),
        Some(Problem::JavaTooOld) if suspects == 0 => out.push("Something here needs a newer Java than this Minecraft version uses.".into()),
        Some(Problem::JavaTooNew) if machine.custom_java => out.push("This instance uses a Java version you picked, and it may be too new for the game or one of its mods.".into()),
        Some(Problem::LoaderTooOld) => out.push("The mod loader is too old for this Minecraft version. Update it in the instance's settings.".into()),
        Some(Problem::Graphics) => out.push("Your graphics driver couldn't start Minecraft. Updating the driver usually fixes this.".into()),
        Some(Problem::Native { driver: true }) => out.push("Your graphics driver crashed. Updating it usually fixes this.".into()),
        Some(Problem::Native { driver: false }) => {
            out.push("Java itself crashed, so there's no mod to point at. The usual causes are the graphics driver or an overlay like Discord or RivaTuner.".into())
        }
        Some(Problem::Path) => out.push("Java can't read some of the letters in the path to your game folder. Move it somewhere with plain English letters, like C:\\Games.".into()),
        Some(Problem::Debug) => out.push("This was a test crash. Minecraft makes one when you hold F3 and C.".into()),
        _ => {}
    }
    if suspects == 0 && unplaced > 0 && out.is_empty() {
        let mixin = reading.blames.iter().any(|b| b.cause == Cause::Mixin);
        out.push(if mixin {
            "A mod couldn't change the game the way it wanted to, but the log doesn't say which one. Turning off the mods you added last is a good start.".into()
        } else {
            let lines: Vec<String> = reading.blames.iter().take(3).map(|b| b.evidence.clone()).collect();
            format!("The mod loader said: {}", lines.join(" "))
        });
    }
    out
}

fn fixes(reading: &Reading, suspects: &[Suspect], verdicts: &[Verdict], jars: &[Jar], updatable: &HashSet<String>, names: &Names, machine: Machine) -> Vec<Fix> {
    let mut out: Vec<Fix> = Vec::new();
    let java = matches!(reading.problem, Some(Problem::JavaTooOld | Problem::JavaTooNew | Problem::JavaArgs | Problem::MemoryTooHigh))
        || reading.blames.iter().any(|b| matches!(b.cause, Cause::WrongJava { .. }));
    match reading.problem {
        Some(Problem::OutOfMemory) => out.extend(raised_memory(machine).map(|mb| Fix {
            kind: "memory",
            label: format!("Give it {} and relaunch", amount(mb)),
            detail: "You can change this later in the instance's settings.".into(),
            memory_mb: Some(mb),
            ..Default::default()
        })),
        Some(Problem::MemoryTooHigh) => out.extend(lowered_memory(machine).map(|mb| Fix {
            kind: "memory",
            label: format!("Lower it to {} and relaunch", amount(mb)),
            detail: format!("It asks for {} now. You can change this later in the instance's settings.", amount(machine.memory)),
            memory_mb: Some(mb),
            ..Default::default()
        })),
        _ => {}
    }
    if java && machine.custom_java {
        let fix = Fix {
            kind: "java",
            label: "Set Java to Automatic and relaunch".into(),
            detail: "KØRA then picks the Java this Minecraft version needs.".into(),
            ..Default::default()
        };
        if out.is_empty() { out.push(fix) } else { out.insert(1, fix) }
    }
    let mut missing: Vec<MissingMod> = Vec::new();
    let mut wake: Vec<(String, String)> = Vec::new();
    for b in &reading.blames {
        let Cause::Missing { target, .. } = &b.cause else { continue };
        if jars.iter().any(|j| j.meta.ids.iter().any(|i| i.eq_ignore_ascii_case(&target.id))) {
            continue;
        }
        let title = names.target(target);
        match names.turned_off(target) {
            Some(j) if !wake.iter().any(|(k, _)| *k == j.key) => wake.push((j.key.clone(), j.meta.name.clone().unwrap_or(title))),
            Some(_) => {}
            None if !missing.iter().any(|m| m.id == target.id || m.title == title) && missing.len() < 10 => missing.push(MissingMod { id: target.id.clone(), title }),
            None => {}
        }
    }
    if !wake.is_empty() {
        let titles: Vec<String> = wake.iter().map(|(_, t)| t.clone()).collect();
        out.push(Fix {
            kind: "enable",
            label: format!("Turn {} back on and relaunch", list_names(&titles)),
            detail: "You already have it. It's just turned off.".into(),
            keys: wake.into_iter().map(|(k, _)| k).collect(),
            ..Default::default()
        });
    }
    if !missing.is_empty() {
        let titles: Vec<String> = missing.iter().map(|m| m.title.clone()).collect();
        out.push(Fix {
            kind: "install",
            label: format!("Install {}", list_names(&titles)),
            detail: "KØRA looks it up on Modrinth and shows you what it found first.".into(),
            mods: missing,
            ..Default::default()
        });
    }
    let suggested: Vec<&Suspect> = suspects.iter().filter(|s| s.suggested).collect();
    if !suggested.is_empty() {
        let only_copies = verdicts.iter().filter(|v| v.suggested).all(|v| v.reason == Reason::Said(Cause::Duplicate));
        let cosmetics = suggested.iter().all(|s| s.cosmetics);
        let (kind, detail) = match (cosmetics, only_copies) {
            (true, _) => ("cosmetics", "Only for this one launch. Your KØRA cosmetics come back the next time you play."),
            (_, true) => ("duplicate", "The newer copy stays on."),
            _ => ("disable", "Nothing gets deleted. You can turn it back on any time."),
        };
        out.push(Fix {
            kind,
            label: match (kind, suggested.len()) {
                ("duplicate", 1) => "Turn off the older copy and relaunch".into(),
                (_, 1) => "Turn it off and relaunch".into(),
                (_, n) => format!("Turn off {n} mods and relaunch"),
            },
            detail: detail.into(),
            keys: suggested.iter().map(|s| s.key.clone()).collect(),
            ..Default::default()
        });
    }
    let mut update: Vec<(String, String)> = Vec::new();
    for v in verdicts.iter().filter(|v| v.confidence != Confidence::Maybe) {
        let picks = match &v.reason {
            Reason::Said(Cause::Duplicate | Cause::WrongLoader { made_for: Some(_) }) => vec![],
            Reason::Said(Cause::WrongVersion { target, .. } | Cause::Clash { target }) => {
                names.owners.by_id(&target.id).into_iter().chain([v.jar]).collect()
            }
            _ => vec![v.jar],
        };
        for i in picks {
            if updatable.contains(&jars[i].key) && !update.iter().any(|(k, _)| *k == jars[i].key) {
                update.push((jars[i].key.clone(), names.titles[i].clone()));
            }
        }
    }
    if !update.is_empty() {
        let titles: Vec<String> = update.iter().map(|(_, t)| t.clone()).collect();
        out.push(Fix {
            kind: "update",
            label: format!("Look for an update to {}", list_names(&titles)),
            detail: "A newer version may already fix this.".into(),
            keys: update.into_iter().map(|(k, _)| k).collect(),
            ..Default::default()
        });
    }
    out
}

fn mod_files(game_dir: &Path) -> (Vec<JarFile>, Vec<JarFile>) {
    let mut files = content::mod_files(game_dir);
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let (on, off): (Vec<_>, Vec<_>) = files.into_iter().partition(|(_, _, enabled)| *enabled);
    let strip = |list: Vec<(String, PathBuf, bool)>| list.into_iter().map(|(key, path, _)| JarFile { key, path }).collect();
    (strip(on), strip(off))
}

fn has_worlds(game_dir: &Path) -> bool {
    std::fs::read_dir(game_dir.join("saves")).is_ok_and(|d| d.flatten().any(|e| e.path().join("level.dat").is_file()))
}

fn scan_all(files: &[JarFile], reading: &Reading, until: Instant) -> Vec<Jar> {
    let wanted = wanted(reading);
    let mut found = jars::scan(files, &wanted, until.max(Instant::now() + FIRST_PASS));
    let left = jars::unresolved(&found, &wanted);
    if !left.classes.is_empty() || !left.configs.is_empty() || !left.ids.is_empty() {
        jars::scan_nested(files, &mut found, &left, until.max(Instant::now() + Duration::from_millis(250)));
    }
    found
}

struct Scene<'a> {
    inst: &'a Instance,
    game_dir: PathBuf,
    index: HashMap<String, ContentEntry>,
    default_memory: u32,
    total_memory: u32,
    icon: &'a dyn Fn(&Path) -> Option<String>,
    budget: Duration,
    cleared: HashSet<String>,
}

fn diagnose(scene: &Scene, reading: &Reading) -> Diagnosis {
    let until = Instant::now() + scene.budget;
    let Scene { inst, game_dir, index, .. } = scene;
    let (mut files, off) = mod_files(game_dir);
    let modded = !files.is_empty();
    files.extend(cosmetics_jar(game_dir));
    let found = scan_all(&files, reading, until);
    let owners = Owners { jars: &found };
    let base = |key: &str| key.rsplit('/').next().unwrap_or(key).to_string();
    let mut titles: Vec<String> = found
        .iter()
        .map(|j| {
            let named = index.get(&j.key).map(|e| e.title.clone()).filter(|t| !t.is_empty());
            named.or_else(|| j.meta.name.clone()).unwrap_or_else(|| base(&j.key).trim_end_matches(".jar").to_string())
        })
        .collect();
    let shared: Vec<usize> = (0..titles.len()).filter(|i| titles.iter().filter(|t| **t == titles[*i]).count() > 1).collect();
    for i in shared {
        let version = |i: usize| found[i].meta.version.as_deref();
        let alone = owners.copies(i).iter().all(|o| *o == i || version(*o) != version(i));
        titles[i] = version(i).filter(|_| alone).map(|v| format!("{} {v}", titles[i])).unwrap_or_else(|| base(&found[i].key).trim_end_matches(".jar").to_string());
    }
    let needs_more = reading.blames.iter().any(|b| matches!(b.cause, Cause::Missing { .. }));
    let disabled = if needs_more { jars::scan(&off, &Wanted::default(), until.max(Instant::now() + Duration::from_millis(200))) } else { vec![] };
    let names = Names { owners: &owners, titles: &titles, disabled: &disabled };
    let machine = Machine {
        memory: inst.memory_mb.unwrap_or(scene.default_memory),
        total: scene.total_memory,
        modded,
        custom_java: inst.java_path.as_deref().is_some_and(|p| !p.trim().is_empty()),
    };
    let cleared: Vec<usize> = (0..files.len()).filter(|i| scene.cleared.contains(&files[*i].key)).collect();
    let mut verdicts = judge(reading, &owners, &cleared);
    verdicts.retain(|v| !(machine.custom_java && files[v.jar].key == COSMETICS_KEY && matches!(v.reason, Reason::Said(Cause::WrongJava { .. }))));
    let late = until.max(Instant::now() + Duration::from_millis(400));
    let has_worlds = has_worlds(game_dir);
    let adds = |i: usize| has_worlds && files[i].key != COSMETICS_KEY && jars::adds_content(&files[i].path);
    let suspects: Vec<Suspect> = verdicts
        .iter()
        .map(|v| {
            let file = &files[v.jar];
            let entry = index.get(&file.key);
            let cosmetics = file.key == COSMETICS_KEY;
            let (icon_url, mut local_icon) = entry.map(|e| (e.icon_url.clone(), e.local_icon.clone())).unwrap_or_default();
            if icon_url.is_none() && local_icon.is_none() {
                local_icon = (scene.icon)(&file.path);
            }
            let duplicate = v.reason == Reason::Said(Cause::Duplicate);
            let dependents = if cosmetics || duplicate {
                vec![]
            } else {
                let leaving = owners.copies(v.jar);
                owners.dependents(&leaving, jars::only_inside(&files, &found, &leaving, late))
            };
            Suspect {
                key: file.key.clone(),
                title: titles[v.jar].clone(),
                file_name: file.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                icon_url,
                local_icon,
                confidence: v.confidence,
                why: explain(&v.reason, inst, &names, reading.outdated),
                evidence: v.evidence.clone(),
                suggested: v.suggested,
                cosmetics,
                adds_content: !duplicate && adds(v.jar),
                dependents: dependents.into_iter().map(|i| Dependent { key: found[i].key.clone(), title: titles[i].clone(), adds_content: adds(i) }).collect(),
            }
        })
        .collect();
    let updatable: HashSet<String> = index.iter().filter(|(_, e)| e.source == "modrinth" && e.project_id.is_some()).map(|(k, _)| k.clone()).collect();
    let unplaced = reading.blames.iter().filter(|b| locate(&owners, &b.who).is_none()).count();
    Diagnosis {
        fixes: fixes(reading, &suspects, &verdicts, &found, &updatable, &names, machine),
        hints: hints(reading, machine, suspects.len(), unplaced),
        suspects,
        ruled_out: vec![],
        signature: reading.signature.clone(),
        has_worlds,
    }
}

#[tauri::command]
pub async fn diagnose_crash(
    state: State<'_, Arc<AppState>>,
    instance_id: String,
    crash_report: Option<String>,
    tail: Vec<String>,
    code: Option<i32>,
) -> Result<Diagnosis> {
    let state = state.inner().clone();
    let inst = instances::load(&state, &instance_id)?;
    tokio::task::spawn_blocking(move || {
        let started = Instant::now();
        let game_dir = instances::game_dir(&state, &inst);
        let reading = read_crash(&game_dir, crash_report.as_deref(), &tail, code);
        let book = open_book(&state, &inst.id);
        let scene = Scene {
            inst: &inst,
            game_dir,
            index: content::load_index(&state, &inst.id),
            default_memory: state.settings().default_memory_mb,
            total_memory: settings::total_memory_mb(),
            icon: &|path| content::mod_icon(&state, path),
            budget: SCAN_BUDGET,
            cleared: book.cleared(&reading.signature).map(|m| m.key.clone()).collect(),
        };
        let mut out = diagnose(&scene, &reading);
        out.ruled_out = ruled_out(&book, &reading.signature);
        out.ruled_out.extend(back_on(&book, &reading.signature, &scene.game_dir));
        log::info!("Looked into a crash of {} in {} ms", inst.id, started.elapsed().as_millis());
        out
    })
    .await
    .map_err(|e| Error::Msg(e.to_string()))
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TrialMod {
    pub key: String,
    pub title: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Progress {
    #[default]
    Waiting,
    Worked,
    Failed,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Trial {
    mods: Vec<TrialMod>,
    cosmetics: bool,
    signature: String,
    progress: Progress,
    same: bool,
    shown: bool,
    run: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Book {
    last_run: i64,
    trials: Vec<Trial>,
    innocent: Vec<Innocent>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Innocent {
    #[serde(flatten)]
    which: TrialMod,
    signature: String,
}

#[derive(Debug, Clone, PartialEq)]
enum Outcome {
    Fine,
    Stopped,
    Crashed(String),
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FixResult {
    pub instance_id: String,
    pub instance_name: String,
    pub mods: Vec<TrialMod>,
    pub cosmetics: bool,
}

static BOOKS: Mutex<()> = Mutex::new(());

impl Book {
    fn tidy(&mut self, is_off: impl Fn(&str) -> bool) {
        for t in &mut self.trials {
            t.mods.retain(|m| is_off(&m.key));
        }
        self.trials.retain(|t| !t.mods.is_empty() || t.cosmetics && !(t.progress != Progress::Waiting && t.shown));
        let extra = self.trials.len().saturating_sub(MAX_TRIALS);
        self.trials.drain(..extra);
    }

    fn begin(&mut self, run: i64, without_cosmetics: bool) -> bool {
        self.last_run = run;
        for t in self.trials.iter_mut().filter(|t| t.cosmetics && !without_cosmetics) {
            t.cosmetics = false;
        }
        self.trials.retain(|t| t.cosmetics || !t.mods.is_empty());
        self.trials.iter().any(|t| t.progress == Progress::Waiting)
    }

    fn settle(&mut self, run: i64, outcome: &Outcome) -> bool {
        let mut worked = false;
        for t in &mut self.trials {
            match (t.progress, outcome) {
                (Progress::Waiting, Outcome::Fine) => {
                    t.progress = Progress::Worked;
                    t.run = run;
                    worked = true;
                }
                (Progress::Waiting, Outcome::Crashed(sig)) => {
                    t.progress = Progress::Failed;
                    t.same = *sig == t.signature;
                    t.run = run;
                }
                (Progress::Worked | Progress::Failed, Outcome::Crashed(sig)) if *sig == t.signature || t.run == run && !t.shown => {
                    t.progress = Progress::Failed;
                    t.same = *sig == t.signature;
                    t.run = run;
                }
                _ => {}
            }
        }
        for t in self.trials.iter().filter(|t| t.progress == Progress::Failed && t.same) {
            let cosmetics = t.cosmetics.then(|| TrialMod { key: COSMETICS_KEY.into(), title: "KØRA cosmetics".into() });
            for which in t.mods.iter().cloned().chain(cosmetics) {
                let one = Innocent { which, signature: t.signature.clone() };
                if !self.innocent.contains(&one) {
                    self.innocent.push(one);
                }
            }
        }
        let extra = self.innocent.len().saturating_sub(MAX_INNOCENT);
        self.innocent.drain(..extra);
        worked
    }

    fn cleared<'a>(&'a self, signature: &'a str) -> impl Iterator<Item = &'a TrialMod> {
        self.innocent.iter().filter(move |i| i.signature == signature).map(|i| &i.which)
    }
}

fn ruled_out(book: &Book, signature: &str) -> Vec<RuledOut> {
    book.trials
        .iter()
        .filter(|t| t.progress == Progress::Failed && (t.run == book.last_run || t.same && t.signature == signature))
        .map(|t| RuledOut { mods: t.mods.clone(), cosmetics: t.cosmetics, same: t.same, on: false })
        .collect()
}

fn back_on(book: &Book, signature: &str, game_dir: &Path) -> Option<RuledOut> {
    let running: HashSet<String> = mod_files(game_dir).0.into_iter().chain(cosmetics_jar(game_dir)).map(|f| f.key).collect();
    let (ours, mods): (Vec<_>, Vec<_>) = book.cleared(signature).filter(|m| running.contains(&m.key)).cloned().partition(|m| m.key == COSMETICS_KEY);
    (!mods.is_empty() || !ours.is_empty()).then(|| RuledOut { mods, cosmetics: !ours.is_empty(), same: true, on: true })
}

fn book_path(state: &AppState, id: &str) -> PathBuf {
    instances::instance_dir(state, id).join("crash-fix.json")
}

fn open_book(state: &AppState, id: &str) -> Book {
    let path = book_path(state, id);
    if !path.is_file() {
        return Book::default();
    }
    let mut book: Book = util::read_json_or_default(&path);
    if let Ok(inst) = instances::load(state, id) {
        let game_dir = instances::game_dir(state, &inst);
        book.tidy(|key| content::is_off(&game_dir, key));
    }
    book
}

fn with_book<T>(state: &AppState, id: &str, change: impl FnOnce(&mut Book) -> T) -> T {
    let _guard = BOOKS.lock().unwrap_or_else(|e| e.into_inner());
    let before: Book = util::read_json_or_default(&book_path(state, id));
    let mut book = open_book(state, id);
    let out = change(&mut book);
    if book != before
        && let Err(e) = util::write_json(&book_path(state, id), &book)
    {
        log::warn!("Couldn't remember the crash fix: {e}");
    }
    out
}

pub fn game_started(state: Arc<AppState>, id: String, pid: u32, run: i64, without_cosmetics: bool) {
    if !book_path(&state, &id).is_file() || !with_book(&state, &id, |b| b.begin(run, without_cosmetics)) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(PROVEN_AFTER).await;
        let still_running = || state.running.lock().unwrap().get(&id).is_some_and(|g| g.pid == pid && g.started_at == run);
        if !still_running() {
            return;
        }
        let Ok(inst) = instances::load(&state, &id) else { return };
        let game_dir = instances::game_dir(&state, &inst);
        let stuck = tokio::task::spawn_blocking(move || {
            crate::minecraft::launch::newest_crash_report(&game_dir, run).is_some() || fresh_log(&game_dir).is_some_and(|l| text::failed_to_load(&l))
        })
        .await
        .unwrap_or(true);
        if !stuck && still_running() && with_book(&state, &id, |b| b.settle(run, &Outcome::Fine)) {
            let _ = state.app.emit("crash://worked", serde_json::json!({ "instanceId": id }));
        }
    });
}

pub fn game_ended(state: &AppState, exit: &GameExit, game_dir: &Path, run: i64) {
    let id = &exit.instance_id;
    if !book_path(state, id).is_file() {
        return;
    }
    let outcome = if exit.crashed {
        Outcome::Crashed(read_crash(game_dir, exit.crash_report.as_deref(), &exit.tail, exit.code).signature)
    } else if exit.killed || fresh_log(game_dir).is_some_and(|l| text::failed_to_load(&l)) {
        Outcome::Stopped
    } else {
        Outcome::Fine
    };
    with_book(state, id, |b| b.settle(run, &outcome));
}

fn content_changed(state: &AppState, id: &str) {
    let _ = state.app.emit("content://changed", serde_json::json!({ "instanceId": id }));
}

#[tauri::command]
pub fn turn_off_mods(state: State<'_, Arc<AppState>>, instance_id: String, mods: Vec<TrialMod>, cosmetics: bool, signature: String) -> Result<()> {
    let inst = instances::load(&state, &instance_id)?;
    if state.in_use(&instance_id) {
        bail!("Close Minecraft first.");
    }
    let mut done: Vec<TrialMod> = Vec::new();
    for m in mods.into_iter().filter(|m| m.key.starts_with("mods/")) {
        match content::switch(&state, &inst, &m.key, false) {
            Ok(true) => done.push(m),
            Ok(false) => {}
            Err(e) => {
                for m in &done {
                    let _ = content::switch(&state, &inst, &m.key, true);
                }
                return Err(e);
            }
        }
    }
    with_book(&state, &instance_id, |b| {
        b.trials.retain(|t| t.progress != Progress::Waiting || !t.mods.is_empty());
        b.trials.push(Trial { mods: done, cosmetics, signature, ..Default::default() });
    });
    content_changed(&state, &instance_id);
    Ok(())
}

#[tauri::command]
pub fn turn_on_mods(state: State<'_, Arc<AppState>>, instance_id: String, keys: Vec<String>) -> Result<()> {
    let inst = instances::load(&state, &instance_id)?;
    let result = keys.iter().filter(|k| k.starts_with("mods/")).try_for_each(|k| content::switch(&state, &inst, k, true).map(|_| ()));
    with_book(&state, &instance_id, |_| ());
    content_changed(&state, &instance_id);
    result
}

#[tauri::command]
pub fn take_crash_results(state: State<'_, Arc<AppState>>) -> Vec<FixResult> {
    let mut out = Vec::new();
    for inst in instances::list_all(&state) {
        if !book_path(&state, &inst.id).is_file() {
            continue;
        }
        with_book(&state, &inst.id, |b| {
            for t in b.trials.iter_mut().filter(|t| t.progress == Progress::Worked && !t.shown) {
                t.shown = true;
                out.push(FixResult { instance_id: inst.id.clone(), instance_name: inst.name.clone(), mods: t.mods.clone(), cosmetics: t.cosmetics });
            }
        });
    }
    out
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundMod {
    pub id: String,
    pub project_id: String,
    pub title: String,
}

fn plain(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

#[tauri::command]
pub async fn find_missing_mods(state: State<'_, Arc<AppState>>, instance_id: String, ids: Vec<String>) -> Result<Vec<FoundMod>> {
    let inst = instances::load(&state, &instance_id)?;
    let ids: Vec<String> = ids.into_iter().filter(|i| text::is_mod_id(i)).take(10).collect();
    let slug = |id: &str| KNOWN_MODS.iter().find(|(i, _, _)| i.eq_ignore_ascii_case(id)).map(|(_, s, _)| s.to_string()).unwrap_or_else(|| id.to_string());
    let slugs: Vec<String> = ids.iter().map(|i| slug(i)).collect();
    let projects = modrinth::projects(&state, &slugs).await?;
    let mut out: Vec<FoundMod> = Vec::new();
    for (id, slug) in ids.iter().zip(&slugs) {
        let mut hit = projects.iter().find(|p| p.slug.eq_ignore_ascii_case(slug) && p.project_type == "mod").map(|p| (p.id.clone(), p.title.clone()));
        if hit.is_none() {
            let params = modrinth::SearchParams {
                query: pretty_id(id),
                project_type: "mod".into(),
                loader: Some(inst.loader.clone()),
                game_version: Some(inst.game_version.clone()),
                categories: vec![],
                sort: None,
                offset: 0,
                limit: 10,
            };
            let found = modrinth::modrinth_search(state.clone(), params).await?;
            hit = found["hits"].as_array().into_iter().flatten().find_map(|h| {
                let (slug, title) = (h["slug"].as_str()?, h["title"].as_str()?);
                ([slug, title].iter().any(|s| plain(s) == plain(id))).then(|| Some((h["project_id"].as_str()?.to_string(), title.to_string())))?
            });
        }
        if let Some((project_id, title)) = hit
            && !out.iter().any(|f| f.project_id == project_id)
        {
            out.push(FoundMod { id: id.clone(), project_id, title });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
