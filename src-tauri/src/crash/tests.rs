use std::io::Write;

use super::*;

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!("fixtures/", $name, ".txt"))
    };
}

struct Pack {
    dir: PathBuf,
    inst: Instance,
    index: HashMap<String, ContentEntry>,
    cleared: HashSet<String>,
}

impl Drop for Pack {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, body) in entries {
        w.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(body).unwrap();
    }
    w.finish().unwrap().into_inner()
}

fn fabric_mod(id: &str, name: &str, version: &str, needs: &[&str]) -> String {
    let depends: serde_json::Map<String, serde_json::Value> = needs.iter().map(|n| (n.to_string(), "*".into())).collect();
    serde_json::json!({ "schemaVersion": 1, "id": id, "name": name, "version": version, "depends": depends }).to_string()
}

fn forge_mod(id: &str, name: &str, version: &str, needs: &[&str]) -> String {
    let mut out = format!("modLoader=\"javafml\"\n[[mods]] #mandatory\nmodId=\"{id}\" #mandatory\nversion=\"{version}\"\ndisplayName=\"{name}\"\n");
    for n in needs {
        out.push_str(&format!("[[dependencies.{id}]]\n    modId=\"{n}\"\n    mandatory=true\n    versionRange=\"[1,)\"\n"));
    }
    out
}

impl Pack {
    fn new(loader: &str, game_version: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("vitra-crash-{}", uuid::Uuid::new_v4()));
        for sub in ["mods", "logs", "crash-reports"] {
            std::fs::create_dir_all(dir.join(sub)).unwrap();
        }
        let inst = Instance { id: "demo".into(), loader: loader.into(), game_version: game_version.into(), ..Default::default() };
        Self { dir, inst, index: HashMap::new(), cleared: HashSet::new() }
    }

    fn raw(self, file: &str, bytes: &[u8]) -> Self {
        std::fs::write(self.dir.join("mods").join(file), bytes).unwrap();
        self
    }

    fn fabric(self, file: &str, id: &str, name: &str, needs: &[&str], extra: &[&str]) -> Self {
        let version = file.trim_end_matches(".disabled").trim_end_matches(".jar").rsplit('-').next().unwrap().to_string();
        let json = fabric_mod(id, name, &version, needs);
        let mut entries: Vec<(&str, &[u8])> = vec![("fabric.mod.json", json.as_bytes())];
        entries.extend(extra.iter().map(|e| (*e, b"{}".as_slice())));
        self.raw(file, &zip_bytes(&entries))
    }

    fn forge(self, file: &str, id: &str, name: &str, needs: &[&str], extra: &[&str]) -> Self {
        let toml = forge_mod(id, name, "1.0.0", needs);
        let mut entries: Vec<(&str, &[u8])> = vec![("META-INF/mods.toml", toml.as_bytes())];
        entries.extend(extra.iter().map(|e| (*e, b"{}".as_slice())));
        self.raw(file, &zip_bytes(&entries))
    }

    fn world(self) -> Self {
        std::fs::create_dir_all(self.dir.join("saves/World")).unwrap();
        std::fs::write(self.dir.join("saves/World/level.dat"), b"x").unwrap();
        self
    }

    fn from_modrinth(mut self, key: &str, title: &str) -> Self {
        self.index.insert(key.into(), ContentEntry { title: title.into(), project_id: Some("AAAA".into()), source: "modrinth".into(), ..Default::default() });
        self
    }

    fn look(&self, reading: &Reading) -> Diagnosis {
        let scene = Scene { inst: &self.inst, game_dir: self.dir.clone(), index: self.index.clone(), default_memory: 4096, total_memory: 32_768, icon: &|_| None, budget: Duration::from_secs(30), cleared: self.cleared.clone() };
        diagnose(&scene, reading)
    }

    fn report(&self, text: &str) -> Diagnosis {
        self.look(&text::read(Some(text), None, "", Some(-1)))
    }

    fn log(&self, text: &str) -> Diagnosis {
        self.look(&text::read(None, Some(text), "", Some(1)))
    }

    fn tail(&self, text: &str, code: i32) -> Diagnosis {
        self.look(&text::read(None, None, text, Some(code)))
    }
}

fn brief(d: &Diagnosis) -> Vec<(&str, Confidence, bool)> {
    d.suspects.iter().map(|s| (s.title.as_str(), s.confidence, s.suggested)).collect()
}

fn kinds(d: &Diagnosis) -> Vec<&str> {
    d.fixes.iter().map(|f| f.kind).collect()
}

fn fabric_pack() -> Pack {
    Pack::new("fabric", "26.3")
        .fabric("crashy-1.0.0.jar", "crashy", "Crashy Mod", &["minecraft"], &["test/crashy/Crashy.class", "assets/crashy/blockstates/gem.json", "data/crashy/loot_table/blocks/gem.json"])
        .fabric("innocent-1.0.0.jar", "innocent", "Innocent Mod", &[], &["test/innocent/Innocent.class"])
}

#[test]
fn a_failed_entrypoint_is_named() {
    let pack = fabric_pack().fabric("crashy-addon-1.0.0.jar", "crashy-addon", "Crashy Addon", &["crashy"], &["data/crashy-addon/loot_table/blocks/x.json"]).world();
    let d = pack.report(fixture!("fabric-entrypoint-report"));
    assert_eq!(brief(&d), vec![("Crashy Mod", Confidence::Sure, true)]);
    let s = &d.suspects[0];
    assert_eq!(s.key, "mods/crashy-1.0.0.jar");
    assert_eq!(s.why, "It failed while Minecraft was starting.");
    assert!(s.evidence.contains("provided by 'crashy'"), "{}", s.evidence);
    assert!(s.adds_content);
    assert_eq!(s.dependents, vec![Dependent { key: "mods/crashy-addon-1.0.0.jar".into(), title: "Crashy Addon".into(), adds_content: true }]);
    assert_eq!(kinds(&d), vec!["disable"]);
    assert_eq!(d.fixes[0].label, "Turn it off and relaunch");
    assert!(d.hints.is_empty());
}

#[test]
fn blocks_only_matter_when_there_are_worlds() {
    let d = fabric_pack().report(fixture!("fabric-entrypoint-report"));
    assert!(!d.has_worlds);
    assert!(!d.suspects[0].adds_content);
}

#[test]
fn a_mod_that_only_shows_up_as_a_handler_counts() {
    let pack = fabric_pack().fabric("ticker-1.0.0.jar", "ticker-test", "Ticker", &[], &["test/ticker/mixin/MinecraftMixin.class"]);
    let d = pack.report(fixture!("fabric-handler-report"));
    assert_eq!(brief(&d), vec![("Ticker", Confidence::Likely, true)]);
    assert_eq!(d.suspects[0].why, "The crash started in a change it makes to the game.");
}

#[test]
fn the_top_of_the_stack_is_likely() {
    let pack = fabric_pack().fabric("deeptick-1.0.0.jar", "deeptick", "Deep Tick", &[], &["test/deeptick/Helper.class"]);
    let d = pack.report(fixture!("fabric-tick-report"));
    assert_eq!(brief(&d), vec![("Deep Tick", Confidence::Likely, true)]);
    assert_eq!(d.suspects[0].why, "The crash started in its code.");
    assert!(d.suspects[0].evidence.contains("test.deeptick.Helper.run"));
}

#[test]
fn classes_in_nested_mods_count_for_the_mod_around_them() {
    let inner = zip_bytes(&[("fabric.mod.json", fabric_mod("deeptick", "Deep Core", "1.0.0", &[]).as_bytes()), ("test/deeptick/Helper.class", b"x")]);
    let outer = zip_bytes(&[("fabric.mod.json", fabric_mod("bundle", "Bundle", "1.0.0", &[]).as_bytes()), ("META-INF/jars/deeptick.jar", &inner)]);
    let d = fabric_pack().raw("bundle-1.0.0.jar", &outer).report(fixture!("fabric-tick-report"));
    assert_eq!(brief(&d), vec![("Bundle", Confidence::Likely, true)]);
}

#[test]
fn shared_classes_blame_nobody() {
    let pack = Pack::new("fabric", "26.3")
        .fabric("one-1.0.0.jar", "one", "One", &[], &["test/deeptick/Helper.class"])
        .fabric("two-1.0.0.jar", "two", "Two", &[], &["test/deeptick/Helper.class"]);
    assert!(pack.report(fixture!("fabric-tick-report")).suspects.is_empty());
}

#[test]
fn turned_off_mods_are_never_blamed() {
    let pack = Pack::new("fabric", "26.3").fabric("crashy-1.0.0.jar.disabled", "crashy", "Crashy Mod", &[], &["test/crashy/Crashy.class"]);
    assert!(pack.report(fixture!("fabric-entrypoint-report")).suspects.is_empty());
}

#[test]
fn missing_mods_can_be_installed() {
    let pack = fabric_pack().fabric("needslib-1.0.0.jar", "needslib", "Needs A Library", &["cloth-config", "modmenu"], &[]);
    let d = pack.log(fixture!("fabric-missing-log"));
    assert_eq!(brief(&d), vec![("Needs A Library", Confidence::Sure, true)]);
    assert_eq!(d.suspects[0].why, "It needs Cloth Config 20 or newer, which isn't installed.");
    assert_eq!(kinds(&d), vec!["install", "disable"]);
    assert_eq!(d.fixes[0].label, "Install Cloth Config and Mod Menu");
    assert_eq!(d.fixes[0].mods.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), vec!["cloth-config", "modmenu"]);
}

#[test]
fn a_missing_mod_that_is_only_turned_off_comes_back_on() {
    let pack = fabric_pack()
        .fabric("needslib-1.0.0.jar", "needslib", "Needs A Library", &["cloth-config", "modmenu"], &[])
        .fabric("cloth-config-20.0.jar.disabled", "cloth-config", "Cloth Config v20", &[], &[]);
    let d = pack.log(fixture!("fabric-missing-log"));
    assert_eq!(d.suspects[0].why, "It needs Cloth Config v20, which is turned off.");
    assert_eq!(kinds(&d), vec!["enable", "install", "disable"]);
    assert_eq!(d.fixes[0].keys, vec!["mods/cloth-config-20.0.jar"]);
    assert_eq!(d.fixes[0].label, "Turn Cloth Config v20 back on and relaunch");
    assert_eq!(d.fixes[1].label, "Install Mod Menu");
}

#[test]
fn mods_for_another_version_are_named() {
    let pack = fabric_pack().fabric("oldmc-1.2.0.jar", "oldmc", "Old Mod", &[], &[]).from_modrinth("mods/oldmc-1.2.0.jar", "Old Mod!");
    let d = pack.log(fixture!("fabric-wrong-game-log"));
    assert_eq!(brief(&d), vec![("Old Mod!", Confidence::Sure, true)]);
    assert_eq!(d.suspects[0].why, "It isn't made for Minecraft 26.3.");
    assert_eq!(kinds(&d), vec!["disable", "update"]);
    assert_eq!(d.fixes[1].keys, vec!["mods/oldmc-1.2.0.jar"]);
}

#[test]
fn clashing_mods_are_both_shown_but_only_one_is_picked() {
    let pack = fabric_pack().fabric("hater-1.0.0.jar", "hater", "Hater", &[], &[]);
    let d = pack.log(fixture!("fabric-breaks-log"));
    assert_eq!(brief(&d), vec![("Hater", Confidence::Sure, true), ("Innocent Mod", Confidence::Sure, false)]);
    assert_eq!(d.suspects[0].why, "It doesn't work together with Innocent Mod.");
    assert_eq!(d.suspects[1].why, "Hater says it doesn't work together with this mod.");
    assert_eq!(d.fixes[0].keys, vec!["mods/hater-1.0.0.jar"]);
}

#[test]
fn an_old_dependency_is_explained_and_can_be_updated() {
    let pack = fabric_pack().fabric("libuser-1.0.0.jar", "libuser", "Library User", &["innocent"], &[]).from_modrinth("mods/innocent-1.0.0.jar", "Innocent Mod");
    let d = pack.log(fixture!("fabric-wrong-version-log"));
    assert_eq!(brief(&d), vec![("Library User", Confidence::Sure, true)]);
    assert_eq!(d.suspects[0].why, "It needs Innocent Mod 2.0.0 or newer, but you have 1.0.0.");
    assert_eq!(kinds(&d), vec!["disable", "update"]);
    assert_eq!(d.fixes[1].label, "Look for an update to Innocent Mod");
}

#[test]
fn a_mod_that_needs_newer_java() {
    let mut pack = fabric_pack().fabric("newjava-1.0.0.jar", "newjava", "New Java Mod", &[], &[]);
    let d = pack.log(fixture!("fabric-java-log"));
    assert_eq!(d.suspects[0].why, "It needs Java 99 or newer.");
    assert_eq!(kinds(&d), vec!["disable"]);
    pack.inst.java_path = Some("C:/java/bin/java.exe".into());
    assert_eq!(kinds(&pack.log(fixture!("fabric-java-log"))), vec!["java", "disable"]);
}

#[test]
fn a_damaged_jar_is_found_by_its_file_name() {
    let pack = fabric_pack().raw("broken-1.0.0.jar", b"PK\x03\x04 nope");
    let d = pack.log(fixture!("fabric-broken-jar-log"));
    assert_eq!(brief(&d), vec![("broken-1.0.0", Confidence::Sure, true)]);
    assert_eq!(d.suspects[0].why, "Its file is damaged or isn't a mod Minecraft can read.");
}

#[test]
fn a_mixin_failure_is_traced_to_its_mod() {
    let pack = fabric_pack().fabric("badmixin-2.1.0.jar", "badmixin", "Bad Mixin", &[], &["badmixin.mixins.json"]);
    let d = pack.log(fixture!("fabric-mixin-log"));
    assert_eq!(brief(&d), vec![("Bad Mixin", Confidence::Sure, true)]);
    assert!(d.suspects[0].why.starts_with("It couldn't change the game"), "{}", d.suspects[0].why);
    assert!(d.suspects[0].evidence.contains("badmixin.mixins.json"));
}

#[test]
fn an_old_mixin_error_is_traced_by_its_config_alone() {
    let text = "---- Minecraft Crash Report ----\n\nDescription: Initializing game\n\njava.lang.RuntimeException: Mixin transformation of net.minecraft.class_310 failed\n\tat net.fabricmc.loader.launch.knot.KnotClassDelegate.loadClassData(KnotClassDelegate.java:210)\n\tat net.minecraft.client.main.Main.main(Main.java:170)\nCaused by: org.spongepowered.asm.mixin.transformer.throwables.MixinTransformerError: An unexpected critical error was encountered\n\tat org.spongepowered.asm.mixin.transformer.MixinProcessor.applyMixins(MixinProcessor.java:363)\nCaused by: org.spongepowered.asm.mixin.injection.throwables.InvalidInjectionException: Critical injection failure: @Inject annotation on tick could not find any targets matching 'gone' in net/minecraft/class_310. Using refmap bad-refmap.json [PREINJECT Applicator Phase -> looks.odd.json:MinecraftMixin -> Prepare Injections]\n\tat org.spongepowered.asm.mixin.injection.selectors.TargetSelectors.validate(TargetSelectors.java:346)\n\n\nA detailed walkthrough of the error, its code path and all known details is as follows:\n";
    let pack = fabric_pack().fabric("odd-3.0.0.jar", "odd", "Odd Looks", &[], &["looks.odd.json"]);
    assert_eq!(brief(&pack.report(text)), vec![("Odd Looks", Confidence::Sure, true)]);
    let nobody = fabric_pack().report(text);
    assert!(nobody.suspects.is_empty());
    assert_eq!(nobody.hints.len(), 1);
}

#[test]
fn a_mixin_failure_beats_the_entrypoint_it_happened_in() {
    let text = "---- Minecraft Crash Report ----\n\nDescription: Initializing game\n\njava.lang.RuntimeException: Could not execute entrypoint stage 'main' due to errors, provided by 'innocent'!\n\tat net.fabricmc.loader.impl.FabricLoaderImpl.invokeEntrypoints(FabricLoaderImpl.java:388)\nCaused by: java.lang.RuntimeException: Mixin transformation of net.minecraft.class_1234 failed\n\tat net.fabricmc.loader.impl.launch.knot.KnotClassDelegate.getPostMixinClassByteArray(KnotClassDelegate.java:427)\nCaused by: org.spongepowered.asm.mixin.throwables.MixinApplyError: Mixin [badmixin.mixins.json:ItemMixin from mod badmixin] from phase [DEFAULT] in config [badmixin.mixins.json] FAILED during APPLY\n\tat org.spongepowered.asm.mixin.transformer.MixinProcessor.handleMixinError(MixinProcessor.java:638)\n";
    let pack = fabric_pack().fabric("badmixin-2.1.0.jar", "badmixin", "Bad Mixin", &[], &["badmixin.mixins.json"]);
    assert_eq!(brief(&pack.report(text)), vec![("Bad Mixin", Confidence::Sure, true), ("Innocent Mod", Confidence::Maybe, false)]);
}

#[test]
fn quilt_reports() {
    let pack = Pack::new("quilt", "1.21.1").fabric("needslib-1.0.0.jar", "needslib", "Needs A Library", &["cloth-config", "modmenu"], &[]);
    let d = pack.report(fixture!("quilt-missing-report"));
    assert_eq!(brief(&d), vec![("Needs A Library", Confidence::Sure, true)]);
    assert_eq!(d.fixes[0].mods.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), vec!["modmenu", "cloth-config"]);

    let pack = Pack::new("quilt", "1.21.1").fabric("twin-1.0.0.jar", "twin", "Twin", &[], &[]).fabric("twin-1.1.0.jar", "twin", "Twin", &[], &[]);
    let d = pack.report(fixture!("quilt-duplicate-report"));
    assert_eq!(d.suspects.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(), vec!["mods/twin-1.0.0.jar"]);
    assert_eq!(kinds(&d), vec!["duplicate"]);
    assert_eq!(d.fixes[0].label, "Turn off the older copy and relaunch");

    let pack = Pack::new("quilt", "1.21.1").fabric("hater-1.0.0.jar", "hater", "Hater", &[], &[]).fabric("innocent-1.0.0.jar", "innocent", "Innocent Mod", &[], &[]);
    let d = pack.report(fixture!("quilt-breaks-report"));
    assert_eq!(brief(&d), vec![("Hater", Confidence::Sure, true), ("Innocent Mod", Confidence::Sure, false)]);
}

#[test]
fn forge_loading_errors() {
    let pack = Pack::new("forge", "1.21.1")
        .forge("oldpets-forge-1.0.3-1.20.1.jar", "oldpets", "Old Pets", &[], &[])
        .forge("lantern-2.0.jar", "lantern", "Lantern", &[], &[])
        .forge("fine-1.0.jar", "fine", "Fine", &[], &[]);
    let d = pack.report(fixture!("forge-loading-report"));
    assert_eq!(d.suspects.len(), 2);
    let why = |t: &str| d.suspects.iter().find(|s| s.title == t).map(|s| (s.confidence, s.why.clone())).unwrap();
    assert_eq!(why("Old Pets"), (Confidence::Sure, "It isn't made for Minecraft 1.21.1.".into()));
    assert_eq!(why("Lantern"), (Confidence::Sure, "It failed to load.".into()));

    let pack = Pack::new("forge", "1.20.1").forge("forge-crashy.jar", "crashy", "Crashy Mod", &[], &["test/crashy/Crashy.class"]);
    assert_eq!(brief(&pack.log(fixture!("forge-load-log"))), vec![("Crashy Mod", Confidence::Sure, true)]);

    let pack = Pack::new("forge", "1.20.1").forge("forge-missing.jar", "needslib", "Needs A Library", &["geckolib"], &[]);
    let d = pack.log(fixture!("forge-missing-log"));
    assert_eq!(brief(&d), vec![("Needs A Library", Confidence::Sure, true)]);
    assert_eq!(d.suspects[0].why, "It needs GeckoLib 4.2 or newer, which isn't installed.");
    assert_eq!(kinds(&d), vec!["install", "disable"]);
}

#[test]
fn forge_suspects_prefer_the_mod_over_its_library() {
    let pack = Pack::new("forge", "1.20.1")
        .forge("geckolib-forge-1.20.1-4.4.4.jar", "geckolib", "GeckoLib 4", &[], &["software/bernie/geckolib/animatable/GeoEntity.class"])
        .forge("beasts-1.4.0.jar", "beasts", "Beasts", &["geckolib"], &["com/example/beasts/entity/Mammoth.class"]);
    let d = pack.report(fixture!("forge-suspected-report"));
    assert_eq!(brief(&d), vec![("Beasts", Confidence::Likely, true), ("GeckoLib 4", Confidence::Maybe, false)]);
}

#[test]
fn a_single_forge_suspect_is_likely() {
    let text = "---- Minecraft Crash Report ----\n\nDescription: Unexpected error\n\njava.lang.ArithmeticException: / by zero\n\tat net.minecraft.client.Minecraft.tick(Minecraft.java:1)\n\n\nA detailed walkthrough of the error, its code path and all known details is as follows:\n\n-- System Details --\nDetails:\n\tMinecraft Version: 1.12.2\n\tSuspected Mods: Tinker Tools (tinkertools)\n";
    let pack = Pack::new("forge", "1.12.2").raw("tinker.jar", &zip_bytes(&[("mcmod.info", br#"[{"modid":"tinkertools","name":"Tinker Tools","version":"1"}]"#)]));
    let d = pack.report(text);
    assert_eq!(brief(&d), vec![("Tinker Tools", Confidence::Likely, true)]);
    assert_eq!(d.suspects[0].why, "Forge points at it as the likely cause.");
}

#[test]
fn old_forge_crashes() {
    let info = br#"{"modListVersion":2,"modList":[{"modid":"tinkertools","name":"Tinker Tools","version":"2.9"}]}"#;
    let pack = Pack::new("forge", "1.12.2").raw("TinkerTools-2.9.jar", &zip_bytes(&[("mcmod.info", info), ("com/example/tinkertools/Items.class", b"x")]));
    let d = pack.report(fixture!("forge-old-report"));
    assert_eq!(brief(&d), vec![("Tinker Tools", Confidence::Sure, true)]);
    assert_eq!(d.suspects[0].why, "It failed to load. It's probably made for another Minecraft version.");

    let needs = "[18:00:00] [main/ERROR] [FML]: net.minecraftforge.fml.common.MissingModsException: Mod tinkertools (Tinker Tools) requires [mantle@[1.12-1.3.3,)]\n\tat net.minecraftforge.fml.common.Loader.sortModList(Loader.java:266)\n";
    let d = pack.log(needs);
    assert_eq!(brief(&d), vec![("Tinker Tools", Confidence::Sure, true)]);
    assert_eq!(d.fixes[0].mods, vec![MissingMod { id: "mantle".into(), title: "Mantle".into() }]);
}

#[test]
fn neoforge_loading_errors() {
    let pack = Pack::new("neoforge", "26.3").forge("neo-crashy.jar", "crashy", "Crashy Mod", &[], &["test/crashy/Crashy.class"]);
    assert_eq!(brief(&pack.report(fixture!("neoforge-load-report"))), vec![("Crashy Mod", Confidence::Sure, true)]);

    let pack = Pack::new("neoforge", "26.3").forge("neo-missing.jar", "needslib", "Needs A Library", &["geckolib"], &[]);
    let d = pack.log(fixture!("neoforge-missing-log"));
    assert_eq!(brief(&d), vec![("Needs A Library", Confidence::Sure, true)]);
    assert_eq!(d.fixes[0].mods, vec![MissingMod { id: "geckolib".into(), title: "GeckoLib".into() }]);

    let pack = Pack::new("neoforge", "26.3").forge("neo-oldmc.jar", "oldmc", "Old Mod", &[], &[]);
    assert_eq!(pack.log(fixture!("neoforge-wrong-game-log")).suspects[0].why, "It isn't made for Minecraft 26.3.");

    let pack = Pack::new("neoforge", "26.3").forge("neo-badmixin.jar", "badmixin", "Bad Mixin", &[], &["badmixin.mixins.json"]).forge("other.jar", "other", "Other", &[], &[]);
    assert_eq!(brief(&pack.log(fixture!("neoforge-mixin-log"))), vec![("Bad Mixin", Confidence::Sure, true)]);
}

#[test]
fn files_for_another_loader() {
    let log = "[12:00:00] [main/ERROR] [ne.mi.fm.lo.mo.ModValidator/]: File C:\\Games\\minecraft\\mods\\sodium-fabric-0.5.jar is a Fabric mod and cannot be loaded\n";
    let pack = Pack::new("forge", "1.20.1").raw("sodium-fabric-0.5.jar", &zip_bytes(&[("fabric.mod.json", fabric_mod("sodium", "Sodium", "0.5", &[]).as_bytes())]));
    let d = pack.log(log);
    assert_eq!(brief(&d), vec![("Sodium", Confidence::Sure, true)]);
    assert_eq!(d.suspects[0].why, "It's a Fabric mod, but this instance uses Forge.");
}

#[test]
fn forge_duplicates_turn_off_the_older_copy() {
    let log = "[12:00:00] [main/ERROR] [net.minecraftforge.fml.loading.ModDiscoverer/]: Found duplicate mods:\n\tMod ID: 'twin' from mod files: twin-b.jar, twin-a.jar\n";
    let jar = |v: &str| zip_bytes(&[("META-INF/mods.toml", forge_mod("twin", "Twin", v, &[]).as_bytes())]);
    let pack = Pack::new("forge", "1.20.1").raw("twin-a.jar", &jar("1.10.0")).raw("twin-b.jar", &jar("1.9.0"));
    let d = pack.log(log);
    assert_eq!(d.suspects.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(), vec!["mods/twin-b.jar"]);
    assert_eq!(kinds(&d), vec!["duplicate"]);
}

#[test]
fn a_vanilla_crash_blames_nobody() {
    let d = fabric_pack().report(fixture!("vanilla-report"));
    assert!(d.suspects.is_empty(), "{:?}", brief(&d));
    assert!(d.fixes.is_empty());
    assert!(d.hints.is_empty(), "{:?}", d.hints);
}

#[test]
fn a_healthy_log_blames_nobody() {
    let d = fabric_pack().fabric("twin-1.1.0.jar", "twin", "Twin", &[], &[]).log(fixture!("fabric-healthy-log"));
    assert!(d.suspects.is_empty(), "{:?}", brief(&d));
    assert!(!text::failed_to_load(fixture!("fabric-healthy-log")));
    assert!(text::failed_to_load(fixture!("forge-load-log")));
    assert!(text::failed_to_load(fixture!("neoforge-missing-log")));
}

#[test]
fn driver_crashes_blame_nobody() {
    let native = "[12:00:01] [Render thread/INFO]: Loaded 1290 recipes\n#\n# A fatal error has been detected by the Java Runtime Environment:\n#\n#  EXCEPTION_ACCESS_VIOLATION (0xc0000005) at pc=0x00007ff8, pid=1, tid=2\n#\n# Problematic frame:\n# C  [nvoglv64.dll+0x8d1a5b]\n#";
    let d = fabric_pack().tail(native, -1073741819);
    assert!(d.suspects.is_empty() && d.fixes.is_empty());
    assert_eq!(d.hints, vec!["Your graphics driver crashed. Updating it usually fixes this."]);

    let d = fabric_pack().tail("", -1073740791);
    assert!(d.suspects.is_empty());
    assert!(d.hints[0].starts_with("Java itself crashed"));

    let window = "---- Minecraft Crash Report ----\n\nDescription: Initializing game\n\njava.lang.IllegalStateException: Failed to create window: GLFW error 65542: WGL: The driver does not appear to support OpenGL\n\tat com.mojang.blaze3d.platform.Window.<init>(Window.java:98)\n\tat net.minecraft.client.Minecraft.handler$abc000$crashy$window(Minecraft.java:500)\n";
    let d = fabric_pack().report(window);
    assert!(d.suspects.is_empty());
    assert!(d.hints[0].starts_with("Your graphics driver couldn't start"));
}

#[test]
fn running_out_of_memory_blames_nobody_and_offers_more() {
    let d = fabric_pack().log(fixture!("out-of-memory-log"));
    assert!(d.suspects.is_empty(), "{:?}", brief(&d));
    assert_eq!(kinds(&d), vec!["memory"]);
    assert_eq!(d.fixes[0].memory_mb, Some(6144));
    assert_eq!(d.fixes[0].label, "Give it 6 GB and relaunch");
    let in_a_mod = fixture!("fabric-tick-report").replace("java.lang.IndexOutOfBoundsException: Index 5 out of bounds for length 3", "java.lang.OutOfMemoryError: Java heap space");
    let pack = fabric_pack().fabric("deeptick-1.0.0.jar", "deeptick", "Deep Tick", &[], &["test/deeptick/Helper.class"]);
    assert!(pack.report(&in_a_mod).suspects.is_empty());
}

#[test]
fn memory_stays_within_safe_limits() {
    let m = |memory, total| Machine { memory, total, modded: true, custom_java: false };
    assert_eq!(raised_memory(m(2048, 32_768)), Some(4096));
    assert_eq!(raised_memory(m(4096, 8192)), Some(5120));
    assert_eq!(raised_memory(m(5120, 8192)), None);
    assert_eq!(raised_memory(m(2048, 4096)), None);
    assert_eq!(raised_memory(m(12_288, 65_536)), None);
    assert_eq!(lowered_memory(m(12_288, 16_384)), Some(8192));
    assert_eq!(lowered_memory(m(1024, 4096)), None);
}

#[test]
fn java_problems() {
    let args = "Unrecognized VM option 'UseFooGC'\nError: Could not create the Java Virtual Machine.\nError: A fatal exception has occurred. Program will exit.";
    let mut pack = fabric_pack();
    let d = pack.tail(args, 1);
    assert!(d.suspects.is_empty() && d.fixes.is_empty());
    assert!(d.hints[0].starts_with("Java didn't accept"));
    assert_eq!(pack.tail("Error occurred during initialization of VM\nInitial heap size set to a larger value than the maximum heap size", 1).hints, d.hints);
    pack.inst.java_path = Some("C:/java/bin/java.exe".into());
    assert_eq!(kinds(&pack.tail(args, 1)), vec!["java"]);
    let d = pack.tail("Error: LinkageError occurred while loading main class net.fabricmc.loader.impl.launch.knot.KnotClient\n\tjava.lang.UnsupportedClassVersionError: net/fabricmc/loader/impl/launch/knot/KnotClient has been compiled by a more recent version of the Java Runtime (class file version 61.0)", 1);
    assert_eq!(kinds(&d), vec!["java"]);
    let d = fabric_pack().tail("Error occurred during initialization of VM\nCould not reserve enough space for 8388608KB object heap\n", 1);
    assert_eq!(kinds(&d), vec!["memory"]);
    assert_eq!(d.fixes[0].memory_mb, Some(2560));
}

#[test]
fn a_folder_java_cannot_read_is_explained() {
    let d = fabric_pack().tail("[11:20:32] [ERROR] [FabricLoader/]: Uncaught exception in thread \"main\"\njava.nio.file.InvalidPathException: Illegal char <?> at index 9: C:/Gry/Za?ó??\n\tat java.base/sun.nio.fs.WindowsPathParser.normalize(WindowsPathParser.java:191)\n", 1);
    assert!(d.suspects.is_empty() && d.fixes.is_empty());
    assert!(d.hints[0].starts_with("Java can't read some of the letters"));
}

#[test]
fn the_debug_crash_is_recognised() {
    let text = "---- Minecraft Crash Report ----\n\nDescription: Manually triggered debug crash\n\njava.lang.Throwable: Manually triggered debug crash\n\tat net.minecraft.client.KeyboardHandler.tick(KeyboardHandler.java:1)\n\tat test.crashy.Crashy.tick(Crashy.java:1)\n";
    let d = fabric_pack().report(text);
    assert!(d.suspects.is_empty());
    assert!(d.hints[0].starts_with("This was a test crash"));
}

#[test]
fn an_error_just_before_the_end_is_only_a_maybe() {
    let log = |last: &str| format!("[12:00:00] [main/INFO]: Loading\n[12:10:00] [Render thread/ERROR]: Something broke\njava.lang.IllegalStateException: no\n\tat knot//test.crashy.Crashy.tick(Crashy.java:9)\n[{last}] [Render thread/INFO]: Bye\n");
    let d = fabric_pack().log(&log("12:10:04"));
    assert_eq!(brief(&d), vec![("Crashy Mod", Confidence::Maybe, true)]);
    assert_eq!(d.suspects[0].why, "Its code ran right before the crash.");
    assert!(fabric_pack().log(&log("12:15:00")).suspects.is_empty());
}

#[test]
fn koras_own_mod_can_be_the_cause() {
    let pack = fabric_pack();
    let jar = pack.dir.join("vitra-cosmetics.jar");
    std::fs::write(&jar, zip_bytes(&[("fabric.mod.json", fabric_mod("vitra-cosmetics", "KØRA Cosmetics", "1", &[]).as_bytes()), ("app/vitra/cosmetics/Capes.class", b"x")])).unwrap();
    std::fs::write(pack.dir.join("logs/vitra-launch.txt"), format!("KØRA\n\n-Xmx2G\n-Dfabric.addMods={}\n", jar.display())).unwrap();
    let text = "---- Minecraft Crash Report ----\n\nDescription: Rendering overlay\n\njava.lang.NullPointerException: boom\n\tat knot//app.vitra.cosmetics.Capes.render(Capes.java:12)\n\tat knot//net.minecraft.client.Minecraft.runTick(Minecraft.java:1)\n";
    let d = pack.report(text);
    assert_eq!(brief(&d), vec![("KØRA Cosmetics", Confidence::Likely, true)]);
    assert!(d.suspects[0].cosmetics);
    assert_eq!(kinds(&d), vec!["cosmetics"]);
    assert!(d.fixes[0].detail.contains("Only for this one launch"));
}

#[test]
fn a_java_the_player_picked_is_not_koras_mods_fault() {
    let mut pack = fabric_pack();
    let jar = pack.dir.join("vitra-cosmetics.jar");
    std::fs::write(&jar, zip_bytes(&[("fabric.mod.json", fabric_mod("vitra-cosmetics", "KØRA Cosmetics", "1", &[]).as_bytes())])).unwrap();
    std::fs::write(pack.dir.join("logs/vitra-launch.txt"), format!("-Dfabric.addMods={}\n", jar.display())).unwrap();
    pack.inst.java_path = Some("C:/java17/bin/java.exe".into());
    let log = "[11:44:05] [main/ERROR]: Incompatible mods found!\nnet.fabricmc.loader.impl.FormattedException: Some of your mods are incompatible with the game or each other!\nMore details:\n\t - Mod 'KØRA Cosmetics' (vitra-cosmetics) 1.6.0+26.3 requires version 25 or later of 'OpenJDK 64-Bit Server VM' (java), but only the wrong version is present: 17!\n";
    let d = pack.log(log);
    assert!(d.suspects.is_empty(), "{:?}", brief(&d));
    assert_eq!(kinds(&d), vec!["java"]);
    assert!(d.hints[0].starts_with("This instance uses a Java version you picked"));
}

#[test]
fn logs_from_older_java_versions_keep_their_letters() {
    let text = decode(b"K\xd8RA\n\xc5\xbb\xc3\xb3\xc5\x82w\nplain\n");
    assert!(text.ends_with("RA\nŻółw\nplain\n"), "{text}");
    assert_eq!(text.contains('\u{fffd}'), !cfg!(windows));
}

#[test]
fn reads_the_files_a_real_launch_leaves_behind() {
    let pack = fabric_pack().fabric("needslib-1.0.0.jar", "needslib", "Needs A Library", &["cloth-config", "modmenu"], &[]);
    let old = std::time::SystemTime::now() - Duration::from_secs(600);
    let log = pack.dir.join("logs/latest.log");
    std::fs::write(&log, fixture!("fabric-missing-log")).unwrap();
    std::fs::File::options().write(true).open(&log).unwrap().set_modified(old).unwrap();
    std::fs::write(pack.dir.join("logs/vitra-launch.txt"), "KØRA\n").unwrap();
    assert!(read_crash(&pack.dir, None, &[], Some(1)).blames.is_empty(), "a log from an earlier run must not count");
    std::fs::write(&log, fixture!("fabric-missing-log")).unwrap();
    assert_eq!(read_crash(&pack.dir, None, &[], Some(1)).blames.len(), 2);
    std::fs::write(pack.dir.join("crash-reports/crash.txt"), fixture!("fabric-entrypoint-report")).unwrap();
    let r = read_crash(&pack.dir, Some("C:\\elsewhere\\crash.txt"), &[], Some(-1));
    assert_eq!(r.blames[0].who.id.as_deref(), Some("crashy"));
    assert_eq!(read_crash(&pack.dir, Some("..\\secret.json"), &[], None).blames.len(), 2);
}

#[test]
fn signatures_tell_crashes_apart() {
    let sig = |t: &str| text::read(Some(t), None, "", Some(-1)).signature;
    let tick = fixture!("fabric-handler-report");
    assert_eq!(sig(tick), sig(&tick.replace("zza000", "bcd123").replace("2026-12-22", "2026-12-23")));
    assert_ne!(sig(tick), sig(fixture!("fabric-tick-report")));
    assert_ne!(sig(tick), sig(fixture!("fabric-entrypoint-report")));
    let vanilla = "---- Minecraft Crash Report ----\n\nDescription: Unexpected error\n\njava.lang.NullPointerException: engine is null\n\tat knot//net.minecraft.client.sounds.SoundManager.updateSource(SoundManager.java:253)\n\tat knot//net.minecraft.client.Minecraft.runTick(Minecraft.java:1267)\n\tat knot//net.minecraft.client.Minecraft.run(Minecraft.java:967)\n";
    let through = vanilla.replace("\tat knot//net.minecraft.client.Minecraft.runTick(Minecraft.java:1267)\n", "\tat knot//net.minecraft.client.Minecraft.handler$zza000$passer$onRun(Minecraft.java:9001)\n\tat knot//net.minecraft.client.Minecraft.runTick(Minecraft.java:1240)\n");
    assert_eq!(sig(vanilla), sig(&through), "a mod the crash only passed through must not change what crash it is");
    let log = |t: &str| text::read(None, Some(t), "", Some(1)).signature;
    assert_ne!(log(fixture!("fabric-missing-log")), log(fixture!("fabric-breaks-log")));
}

fn trial(key: &str, signature: &str) -> Trial {
    Trial { mods: vec![TrialMod { key: key.into(), title: key.into() }], signature: signature.into(), ..Default::default() }
}

#[test]
fn a_fix_that_worked_is_told_once() {
    let mut book = Book { trials: vec![trial("mods/a.jar", "s")], ..Default::default() };
    assert!(book.begin(5, false));
    assert!(!book.settle(5, &Outcome::Stopped));
    assert_eq!(book.trials[0].progress, Progress::Waiting);
    assert!(book.settle(5, &Outcome::Fine));
    assert!(!book.settle(5, &Outcome::Fine));
    assert_eq!(book.trials[0].progress, Progress::Worked);
    assert!(ruled_out(&book, "s").is_empty());
}

#[test]
fn a_fix_that_did_not_help_is_ruled_out() {
    let mut book = Book { trials: vec![trial("mods/a.jar", "s")], ..Default::default() };
    book.begin(5, false);
    book.settle(5, &Outcome::Crashed("s".into()));
    assert_eq!(ruled_out(&book, "s"), vec![RuledOut { mods: book.trials[0].mods.clone(), cosmetics: false, same: true, on: false }]);
    book.begin(9, false);
    book.settle(9, &Outcome::Crashed("other".into()));
    assert!(ruled_out(&book, "other").is_empty());
    assert_eq!(ruled_out(&book, "s").len(), 1);

    let mut book = Book { trials: vec![trial("mods/a.jar", "s")], ..Default::default() };
    book.begin(5, false);
    book.settle(5, &Outcome::Crashed("other".into()));
    assert!(!ruled_out(&book, "other")[0].same);
    book.begin(9, false);
    book.settle(9, &Outcome::Crashed("s".into()));
    assert!(ruled_out(&book, "s")[0].same, "the first crash coming back later settles it");
}

#[test]
fn the_same_crash_later_takes_back_the_good_news() {
    let mut book = Book { trials: vec![trial("mods/a.jar", "s")], ..Default::default() };
    book.begin(5, false);
    book.settle(5, &Outcome::Fine);
    book.trials[0].shown = true;
    book.settle(5, &Outcome::Crashed("other".into()));
    assert_eq!(book.trials[0].progress, Progress::Worked);
    book.begin(8, false);
    book.settle(8, &Outcome::Crashed("s".into()));
    assert!(ruled_out(&book, "s")[0].same);
}

#[test]
fn turning_a_mod_back_on_forgets_it() {
    let mut book = Book { trials: vec![trial("mods/a.jar", "s"), trial("mods/b.jar", "s")], ..Default::default() };
    book.tidy(|k| k == "mods/b.jar");
    assert_eq!(book.trials.len(), 1);
    assert_eq!(book.trials[0].mods[0].key, "mods/b.jar");
    let mut book = Book { trials: vec![Trial { cosmetics: true, ..Default::default() }], ..Default::default() };
    assert!(book.begin(3, true));
    assert!(!book.begin(4, false));
    assert!(book.trials.is_empty());
}

#[test]
fn cut_off_or_garbled_input_never_panics() {
    let all = [
        fixture!("fabric-breaks-log"),
        fixture!("fabric-broken-jar-log"),
        fixture!("fabric-entrypoint-report"),
        fixture!("fabric-mixin-log"),
        fixture!("fabric-tick-report"),
        fixture!("forge-loading-report"),
        fixture!("forge-missing-log"),
        fixture!("forge-suspected-report"),
        fixture!("forge-old-report"),
        fixture!("neoforge-load-report"),
        fixture!("quilt-missing-report"),
        fixture!("quilt-duplicate-report"),
    ];
    let mut seed = 7u64;
    let mut next = move |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n.max(1)
    };
    for text in all {
        let chars: Vec<char> = text.chars().collect();
        for _ in 0..60 {
            let mut c = chars.clone();
            c.truncate(next(chars.len()) + 1);
            for _ in 0..next(40) {
                let at = next(c.len());
                c[at] = ['\'', '(', ')', '[', ']', '/', '$', ' ', '\n', 'ø', '\u{fffd}', '∞', '.', ':'][next(14)];
            }
            for _ in 0..next(6) {
                let at = next(c.len());
                c.remove(at);
                if c.is_empty() {
                    c.push('x');
                }
            }
            let s: String = c.into_iter().collect();
            let _ = text::read(Some(&s), None, &s, Some(1));
            let _ = text::read(None, Some(&s), &s, None);
        }
    }
}

#[test]
fn reads_mod_metadata() {
    let open = |entries: &[(&str, &[u8])]| jars::meta(&mut zip::ZipArchive::new(std::io::Cursor::new(zip_bytes(entries))).unwrap());
    let m = open(&[("fabric.mod.json", b"{\"id\":\"a\",\"name\":\"A\nB\",\"version\":\"1\",\"provides\":[\"c\"],\"depends\":{\"x\":\"*\"},\"mixins\":[\"a.json\",{\"config\":\"b.json\"}]}")]);
    assert_eq!((m.ids, m.needs, m.configs), (vec!["a".into(), "c".into()], vec!["x".into()], vec!["a.json".into(), "b.json".into()]));
    assert_eq!(m.name.as_deref(), Some("A B"));
    let m = open(&[(
        "quilt.mod.json",
        br#"{"quilt_loader":{"id":"q","version":"2","metadata":{"name":"Q"},"depends":["quilt_loader",{"id":"g:lib","versions":"*"},{"id":"soft","optional":true}]},"mixin":"q.json"}"#,
    )]);
    assert_eq!((m.ids, m.needs, m.configs), (vec!["q".into()], vec!["quilt_loader".into(), "lib".into()], vec!["q.json".into()]));
    let toml = "[[mods]]\nmodId = 'n' # id\ndisplayName='It\"s N'\nversion=\"${file.jarVersion}\"\n[[mixins]]\nconfig=\"n.json\"\n[[dependencies.n]]\nmodId=\"need\"\ntype=\"required\"\n[[dependencies.n]]\nmodId=\"soft\"\ntype=\"optional\"\n[[dependencies.n]]\nmodId=\"old\"\nmandatory=false\n";
    let m = open(&[("META-INF/neoforge.mods.toml", toml.as_bytes()), ("META-INF/MANIFEST.MF", b"Manifest-Version: 1.0\r\nMixinConfigs: one.json,tw\r\n o.json\r\n")]);
    assert_eq!((m.ids, m.needs, m.version), (vec!["n".into()], vec!["need".into()], None));
    assert_eq!(m.configs, vec!["n.json".to_string(), "one.json".into(), "two.json".into()]);
}

#[test]
fn everything_that_depends_on_a_mod_is_found() {
    let pack = Pack::new("fabric", "26.3")
        .fabric("lib-1.0.0.jar", "lib", "Lib", &[], &["test/deeptick/Helper.class"])
        .fabric("one-1.0.0.jar", "one", "One", &["lib"], &[])
        .fabric("two-1.0.0.jar", "two", "Two", &["one"], &[])
        .fabric("off-1.0.0.jar.disabled", "off", "Off", &["lib"], &[])
        .fabric("free-1.0.0.jar", "free", "Free", &["minecraft"], &[]);
    let d = pack.report(fixture!("fabric-tick-report"));
    assert_eq!(d.suspects[0].dependents.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(), vec!["One", "Two"]);
}

#[test]
#[ignore]
fn a_big_pack_is_checked_quickly() {
    let Ok(dir) = std::env::var("KORA_BIG_PACK") else { return };
    let inst = Instance { id: "big".into(), loader: "fabric".into(), game_version: "26.3".into(), ..Default::default() };
    for name in ["fabric-tick-report", "fabric-entrypoint-report"] {
        let text = std::fs::read_to_string(format!("src/crash/fixtures/{name}.txt")).unwrap();
        let started = Instant::now();
        let reading = text::read(Some(&text), None, "", Some(-1));
        let scene = Scene { inst: &inst, game_dir: PathBuf::from(&dir), index: HashMap::new(), default_memory: 4096, total_memory: 32_768, icon: &|_| None, budget: SCAN_BUDGET, cleared: HashSet::new() };
        let d = diagnose(&scene, &reading);
        println!("{name}: {:?} {:?} dependents {:?}", started.elapsed(), brief(&d), d.suspects.first().map(|s| s.dependents.len()));
    }
}

#[test]
fn a_mod_that_starts_while_memory_runs_out_is_not_blamed() {
    let text = fixture!("fabric-entrypoint-report").replace("java.lang.IllegalStateException: Crashy could not load its config", "java.lang.OutOfMemoryError: Java heap space");
    let d = fabric_pack().report(&text);
    assert!(d.suspects.is_empty(), "{:?}", brief(&d));
    assert_eq!(kinds(&d), vec!["memory"]);
}

#[test]
fn a_harmless_mixin_error_is_not_the_cause_of_a_later_crash() {
    let log = |end: &str| format!("[12:00:00] [main/FATAL]: Mixin apply for mod crashy failed crashy.mixins.json:Extra from mod crashy -> net.minecraft.client.Minecraft: org.spongepowered.asm.mixin.injection.throwables.InvalidInjectionException Critical injection failure\norg.spongepowered.asm.mixin.injection.throwables.InvalidInjectionException: Critical injection failure in crashy.mixins.json:Extra from mod crashy\n\tat org.spongepowered.asm.mixin.X.y(X.java:1)\n[{end}] [Render thread/ERROR]: Lost it\njava.io.IOException: no\n\tat net.minecraft.Foo.bar(Foo.java:1)\n");
    let at = |end: &str, code| fabric_pack().look(&text::read(None, Some(&log(end)), "", Some(code)));
    assert!(at("14:30:00", 1).suspects.is_empty());
    assert!(at("12:00:03", -1073740791).suspects.is_empty());
    assert_eq!(brief(&at("12:00:03", 1)), vec![("Crashy Mod", Confidence::Sure, true)]);
}

#[test]
fn a_crash_report_counts_more_than_a_driver_error_on_the_way_out() {
    let earlier = "[12:00:00] [Render thread/ERROR]: Reported exception thrown!\njava.lang.IllegalStateException: no\n\tat knot//test.crashy.Crashy.tick(Crashy.java:9)\n[14:00:00] [Render thread/INFO]: playing\n";
    assert!(fabric_pack().look(&text::read(None, Some(earlier), "", Some(-1073741819))).suspects.is_empty());
    let reading = text::read(Some(fixture!("fabric-entrypoint-report")), None, "#  EXCEPTION_ACCESS_VIOLATION (0xc0000005) at pc=0x00007ff8", Some(-1073741819));
    assert_eq!(brief(&fabric_pack().look(&reading)), vec![("Crashy Mod", Confidence::Sure, true)]);
}

#[test]
fn fabric_api_is_not_blamed_for_passing_a_crash_on() {
    let module = zip_bytes(&[("fabric.mod.json", fabric_mod("fabric-lifecycle-events-v1", "Fabric Lifecycle Events (v1)", "1", &[]).as_bytes())]);
    let api = zip_bytes(&[("fabric.mod.json", fabric_mod("fabric-api", "Fabric API", "1", &[]).as_bytes()), ("META-INF/jars/fabric-lifecycle-events-v1.jar", &module)]);
    let pack = fabric_pack().raw("fabric-api-0.150.0.jar", &api);
    let text = "---- Minecraft Crash Report ----\n\nDescription: Unexpected error\n\njava.lang.NullPointerException: boom\n\tat knot//test.crashy.Crashy.tick(Crashy.java:1)\n\tat knot//net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents.lambda$static$0(ClientTickEvents.java:35)\n\tat knot//net.minecraft.client.Minecraft.handler$zkf000$fabric-lifecycle-events-v1$onStartTick(Minecraft.java:9001)\n\tat knot//net.minecraft.client.Minecraft.tick(Minecraft.java)\n";
    assert_eq!(brief(&pack.report(text)), vec![("Crashy Mod", Confidence::Likely, true)]);
    assert!(pack.report(&text.replace("\tat knot//test.crashy.Crashy.tick(Crashy.java:1)\n", "")).suspects.is_empty());
    for (id, api) in [("fabric-api", true), ("fabric_rendering_v1", true), ("fabric-transfer-api-v1", true), ("qsl", true), ("fabric-language-kotlin", false), ("fabrication", false), ("fabric-skyboxes", false)] {
        assert_eq!(text::is_api(id), api, "{id}");
    }
}

#[test]
fn odd_file_names_are_still_found() {
    let jar = |v: &str| zip_bytes(&[("META-INF/mods.toml", forge_mod("twin", "Twin", v, &[]).as_bytes())]);
    let broken = |on_disk: &str, in_log: &str| {
        let log = format!("[12:00:00] [main/ERROR] [ne.mi.fm.lo.mo.ModValidator/]: File C:\\Users\\Łukasz Żak\\gry (nowe)\\mods\\{in_log} is not a jar file\n");
        Pack::new("forge", "1.20.1").raw(on_disk, &jar("1")).log(&log).suspects.iter().map(|s| s.key.clone()).collect::<Vec<_>>()
    };
    for name in ["broken (1).jar", "[1.20.1] Broken.jar", "Zażółć gęślą.jar", "Xaero's_Minimap_24.jar", "x.jar", "broken.jar.jar", "模组.jar"] {
        assert_eq!(broken(name, name), vec![format!("mods/{name}")]);
    }
    assert!(broken("other-core-1.0.jar", "core-1.0.jar").is_empty(), "a name that only ends the same is another file");

    let log = "[12:00:00] [main/ERROR] [net.minecraftforge.fml.loading.ModDiscoverer/]: Found duplicate mods:\n\tMod ID: 'twin' from mod files: twin-1.9.jar, twin-2.0 (1).jar\n";
    let d = Pack::new("forge", "1.20.1").raw("twin-1.9.jar", &jar("1.9")).raw("twin-2.0 (1).jar", &jar("2.0")).log(log);
    assert_eq!(d.suspects.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(), vec!["mods/twin-1.9.jar"]);
    assert_eq!(d.suspects[0].evidence, "twin is in twin-1.9.jar and twin-2.0 (1).jar");
}

#[test]
fn both_copies_of_a_mod_go_off_together() {
    let copy = |v: &str| zip_bytes(&[("fabric.mod.json", fabric_mod("deeptick", "Deep Tick", v, &[]).as_bytes()), ("test/deeptick/Helper.class", b"x")]);
    let pack = fabric_pack().raw("deeptick-1.0.0.jar", &copy("1.0.0")).raw("deeptick-2.0.0.jar", &copy("2.0.0")).fabric("fan-1.0.0.jar", "fan", "Fan", &["deeptick"], &[]);
    let d = pack.report(fixture!("fabric-tick-report"));
    assert_eq!(d.suspects.iter().map(|s| (s.key.as_str(), s.suggested)).collect::<Vec<_>>(), vec![("mods/deeptick-2.0.0.jar", true), ("mods/deeptick-1.0.0.jar", true)]);
    assert_eq!(d.suspects[1].why, "It's another copy of the same mod.");
    assert_eq!(d.suspects.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), vec!["Deep Tick 2.0.0", "Deep Tick 1.0.0"]);
    assert_eq!(d.fixes[0].label, "Turn off 2 mods and relaunch");
    assert_eq!(d.suspects[0].dependents.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(), vec!["Fan"]);
}

#[test]
fn carrying_the_same_library_is_not_depending_on_each_other() {
    let lib = zip_bytes(&[("fabric.mod.json", fabric_mod("shared-lib", "Shared Lib", "1", &[]).as_bytes())]);
    let holder = |id: &str, needs: &[&str], class: &str| zip_bytes(&[("fabric.mod.json", fabric_mod(id, id, "1", needs).as_bytes()), ("META-INF/jars/shared-lib.jar", &lib), (class, b"x")]);
    let alone = fabric_pack().raw("one.jar", &holder("one", &[], "test/deeptick/Helper.class")).fabric("three-1.0.0.jar", "three", "Three", &["shared-lib"], &[]);
    let names = |p: &Pack| p.report(fixture!("fabric-tick-report")).suspects[0].dependents.iter().map(|x| x.title.clone()).collect::<Vec<_>>();
    assert_eq!(names(&alone), vec!["Three"]);
    assert!(names(&alone.raw("two.jar", &holder("two", &["shared-lib"], "b.class"))).is_empty());
}

#[test]
fn fabric_errors_in_other_languages() {
    let pack = fabric_pack()
        .fabric("hater-1.0.0.jar", "hater", "Hater", &[], &[])
        .fabric("libuser-1.0.0.jar", "libuser", "Library User", &["innocent"], &[])
        .fabric("needslib-1.0.0.jar", "needslib", "Needs A Library", &["cloth-config", "modmenu"], &[])
        .fabric("oldmc-1.2.0.jar", "oldmc", "Old Mod", &[], &[]);
    let d = pack.log(fixture!("fabric-missing-log-es"));
    let why = |d: &Diagnosis, t: &str| d.suspects.iter().find(|s| s.title == t).map(|s| (s.suggested, s.why.clone())).unwrap();
    assert_eq!(why(&d, "Hater"), (true, "It doesn't work together with Innocent Mod.".into()));
    assert_eq!(why(&d, "Library User"), (true, "It needs Innocent Mod 2.0.0 or newer.".into()));
    assert_eq!(why(&d, "Needs A Library"), (true, "It needs Cloth Config 20 or newer, which isn't installed.".into()));
    assert_eq!(why(&d, "Old Mod"), (true, "It isn't made for Minecraft 26.3.".into()));
    assert_eq!(d.fixes[0].label, "Install Cloth Config and Mod Menu");
    let d = pack.log(fixture!("fabric-missing-log-zh"));
    assert_eq!(d.suspects.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), vec!["Needs A Library", "Old Mod"]);
    assert_eq!(d.suspects[0].evidence, "模组 'Needs A Library' (needslib) 1.0.0 需要 cloth-config 的 20 及以上版本，但没有安装它！");
}

#[test]
fn a_mod_that_was_ruled_out_is_not_blamed_for_the_same_crash_again() {
    let mut pack = fabric_pack().fabric("deeptick-1.0.0.jar", "deeptick", "Deep Tick", &[], &["test/deeptick/Helper.class"]);
    let text = fixture!("fabric-tick-report").replace("Minecraft.handler$zza000$deeptick$onTick", "Minecraft.handler$zza000$innocent$onTick");
    let first = pack.report(&text);
    assert_eq!(first.suspects[0].title, "Deep Tick");
    let mut book = Book { trials: vec![trial("mods/deeptick-1.0.0.jar", &first.signature)], ..Default::default() };
    book.begin(5, false);
    book.settle(5, &Outcome::Crashed(first.signature.clone()));
    book.tidy(|_| false);
    assert!(book.trials.is_empty());
    let book: Book = serde_json::from_str(&serde_json::to_string(&book).unwrap()).unwrap();
    pack.cleared = book.cleared(&first.signature).map(|m| m.key.clone()).collect();
    assert_eq!(brief(&pack.report(&text)), vec![("Innocent Mod", Confidence::Likely, true)]);
    let back = back_on(&book, &first.signature, &pack.dir).unwrap();
    assert_eq!((back.mods.len(), back.same, back.on), (1, true, true));
    assert_eq!(back_on(&book, "another crash", &pack.dir), None);
    assert_eq!(book.cleared("another crash").count(), 0);
}
