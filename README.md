<p align="center">
  <img src="docs/banner.jpg" width="920" alt="KØRA, with a gas-giant Saturn as the Ø. Minecraft, launched beautifully.">
</p>

<h1 align="center">KØRA</h1>

<p align="center">
  <b>Minecraft, launched beautifully.</b><br>
  A fast, liquid-glass launcher for Minecraft: Java Edition. Every mod loader, Modrinth built in, live server status,
  performance presets, 3D skins, and free hats, wings, auras and animated capes that everyone on KØRA sees in game.
</p>

<p align="center">
  <a href="https://xan.gripe/kora/"><img alt="Website" src="https://img.shields.io/badge/website-xan.gripe%2Fkora-f3c79d?style=flat-square"></a>
  <img alt="Version 0.1.11" src="https://img.shields.io/badge/version-0.1.11-6b4fa0?style=flat-square">
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%26%2011-2f7fd8?style=flat-square">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24c8db?style=flat-square">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-backend-dea584?style=flat-square">
  <img alt="React and TypeScript" src="https://img.shields.io/badge/React-TypeScript-3178c6?style=flat-square">
</p>

<p align="center">
  <img src="docs/kora.webp" width="800" alt="KØRA in motion: hats, wings and auras on a player in 3D, then the launcher's Memories, Servers and Home screens.">
</p>

> KØRA was called Vitra until 0.1.11. Existing installs update by themselves and keep every instance, account and setting.

## Hats, wings and auras

<table>
  <tr>
    <td width="33%"><img src="docs/hats.webp" alt="A player in 3D wearing a jeweled crown"></td>
    <td width="33%"><img src="docs/wings.webp" alt="A player in 3D with red dragon wings and drifting embers"></td>
    <td width="33%"><img src="docs/auras.webp" alt="A player in 3D standing in a glowing rune circle with floating sparks"></td>
  </tr>
  <tr>
    <td align="center"><b>Hats</b>: crown, top hat, wizard, beanie, party hat, halo. They sway as you move</td>
    <td align="center"><b>Wings</b>: angel, dragon, butterfly, fairy. They flap, spread when you jump and fold when you sneak</td>
    <td align="center"><b>Auras</b>: celestial, inferno, frost, void, sakura, spirit. Rings, charms and particles</td>
  </tr>
</table>

Pick them on the Skins page. Everyone playing on KØRA sees them in Fabric instances, along with your cape and the KØRA badge.
They work on Minecraft 1.20 to 1.20.1, 1.21 to 1.21.1, 1.21.4 to 1.21.11 and 26.1 to 26.4.1.

<p align="center">
  <img src="site/kora/shots/home.webp" width="920" alt="KØRA's home screen: the selected instance with a large Play button next to your player in 3D wearing an animated cape, recent worlds, KØRA player counts and quick links.">
</p>

<table>
  <tr>
    <td width="50%"><img src="site/kora/shots/discover-1x.webp" alt="Discover: Modrinth mods, modpacks, resource packs and shaders"></td>
    <td width="50%"><img src="site/kora/shots/skins-1x.webp" alt="Skins: popular skins, free animated capes and the 3D viewer"></td>
  </tr>
  <tr>
    <td align="center"><b>Discover</b>: Modrinth mods, modpacks, packs and shaders, filtered to your instance</td>
    <td align="center"><b>Skins</b>: popular skins in 3D, hats, wings, auras, free animated capes, name changes</td>
  </tr>
  <tr>
    <td width="50%"><img src="site/kora/shots/servers-1x.webp" alt="Servers: live player counts, MOTDs and one-click join"></td>
    <td width="50%"><img src="site/kora/shots/performance-1x.webp" alt="Performance: hardware, presets and optimization mods"></td>
  </tr>
  <tr>
    <td align="center"><b>Servers</b>: live status, colored MOTDs, one-click join</td>
    <td align="center"><b>Performance</b>: tuned presets and optimization mods per instance</td>
  </tr>
</table>

> Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.

## Highlights

- **Every loader.** Vanilla, Fabric, Quilt, Forge and NeoForge, each instance with its own mods, settings and worlds.
- **Modrinth built in.** Search, one-click installs with dependencies resolved, update checks, a restorable trash.
- **Honest and safe.** Every file is checked against published hashes; progress bars measure real bytes.
- **Light on your PC.** A 5 MB installer, and the launcher stops animating while the game runs.
- **Skins, capes and names.** 3D viewer, popular skins, free animated KØRA capes (GIFs too), and name changes with
  close free names suggested when yours is taken.
- **Hats, wings and auras.** Eight hats, six pairs of wings and eight auras, all animated, seen by everyone on KØRA.
  Six of them unlock when Memories catches a milestone: first diamonds, the Ender Dragon, an elytra, full netherite,
  the Warden and a full-power beacon.
- **KØRA badge.** Players using KØRA see a Saturn badge next to each other's names, and each other's capes and looks, in game.
- **Friends.** Add players by their Minecraft name, see who's on and what they play, and join their server in one click.
- **Memories.** A picture, and optionally a short clip, of your big moments, like the first diamonds or beating the Ender Dragon, kept automatically
  as a timeline. Works in every version and modpack, in any game language. In Fabric, KØRA's own
  mod adds where it happened, first visits to biomes, and rare mobs.

## Status

What works today (verified end to end on Windows 11 by installing and launching real games):

| Area | State |
| --- | --- |
| Vanilla install & launch | ✅ Version manifest, client jar, libraries, natives, assets (5,200+ files, SHA-1 verified), logging config, Quick Play into worlds (1.20+) |
| Java | ✅ Mojang's official runtimes per version (Java 8/17/21/25), downloaded & verified per file; system Java detection; custom Java per instance |
| Fabric / Quilt | ✅ Loader profiles from the official meta APIs. Verified: Fabric 0.19.5 on 26.3 with Sodium + Iris + Lithium (Quilt uses the same code path, not separately launched yet) |
| Forge / NeoForge | ✅ Runs the official installer's processors (client side) and verifies their output hashes. Verified: NeoForge 26.3.0.43-beta, Forge 52.1.0 (1.21.1) and Forge 47.4.10 (1.20.1) reach the title screen |
| Modrinth | ✅ Search, filters, categories, project pages (safe Markdown), version lists, one-click install, required-dependency resolution, incompatibility warnings, update checks, enable/disable, remove → restorable trash |
| Modpacks | ✅ `.mrpack` install from Modrinth, import from file, export (Modrinth files referenced, others bundled). Import/export not yet tested with a large pack |
| Resource packs / shaders | ✅ Pack icons & descriptions, enable + drag-to-reorder (writes `options.txt`), version-compatibility check, Iris shader selection |
| Accounts | ✅ Microsoft device-code sign-in → Xbox Live → XSTS → Minecraft; tokens encrypted with a key held in the OS credential store. Uses KØRA's built-in Azure app, approved by Mojang. Verified with a real account: sign-in, signed-in launch, Quick Play into Hypixel |
| Skins & capes | ✅ 3D viewer (rotate, zoom, views, slim/classic, animations, elytra preview), skin library, **Popular** skins (well-known players, live from Mojang), **Find** any player's skin by name or link, upload to account, Mojang cape selection, OptiFine cape preview + signed-in editor link + in-game check (Capes mod) |
| Name changes | ✅ Checks names with Mojang, suggests the closest free ones when a name is taken, explains the 30-day limit and changes it in one click. Screens tested with stand-in data; the live Mojang calls need a signed-in account |
| KØRA cosmetics | ✅ Free capes (five animated presets, or any picture/GIF turned into a cape with matching elytra), animated hats (8), wings (6) and auras (8) with particles, previewed in 3D on the Skins page (six of them unlock from Memories milestones; the server only lets a player wear what they unlocked, and trusts the launcher about what that is), and a Saturn KØRA badge (a spinning 3D Saturn for the owner) shown in game to other KØRA players. Fabric 1.20 to 1.20.1, 1.21 to 1.21.1, 1.21.4 to 1.21.11 and 26.1 to 26.4.1, each launched for real; the mod ships inside KØRA, one build per version line, and is added at launch, so mods folders stay untouched. Players can delete their data from Settings |
| Discord status | ✅ Built-in Rich Presence (no plugin): KØRA version, in the launcher / main menu / singleplayer / on a server with its name and live player count, a small badge for where you are, and a "Get KØRA" button. Follows the game through its log; clears when turned off or when KØRA closes |
| Friends | ✅ Requests by Minecraft name, accept/decline, remove, block; friends see each other's place (launcher, main menu, singleplayer, server), version and loader. Sent about once a minute and on every change, only to accepted friends, only once there is one, and gone when KØRA closes. Home-network addresses are never shared. Join picks an instance with the friend's version, or asks. Two settings: be visible at all, and share the server. Tested with stand-in players against a local copy of the server; a real sign-in and a real join need a signed-in account |
| Memories | ✅ Reads advancement announcements from the game log (formats and titles from the game's own translations, so any language), keeps hand-picked milestones, every challenge and optionally every advancement, and takes a picture of the game window (Windows Graphics Capture, client area only) as the toast appears. Timeline page with filters, search, favorites, viewer, delete. Verified on 26.3 (English and German) with injected log lines; a minimized game gets a memory without a picture. In Fabric, on every version KØRA cosmetics support, the KØRA mod (added for Memories even with badges and capes off, then offline) reports every finished advancement with its id (also where servers hide announcements), first-ever biome visits from the game's own Adventuring Time / Hot Tourist Destinations progress, rare mobs in sight (first sighting per world kept by KØRA), and the exact spot for each. Verified in a real 26.3 demo world: biome firsts with coordinates and pictures. Optional clips (off by default): while the game runs, the game window is recorded with Windows Graphics Capture, cropped and scaled to NV12 on the GPU (D3D11 video processor) and encoded to H.264 by Media Foundation (hardware encoder when present) in 2-second MP4 pieces; a moment joins the pieces around it into one MP4 without re-encoding. 10/20/30 s, 720p/1080p, a space limit that removes the oldest clips first and never favorites; video only. Verified: a 21.8 s clip from a real 26.3 game plays to the end in the viewer, the recorder used about 7% of one core in a debug build |
| Performance | ✅ Hardware detection, 3 presets (writes real `options.txt` values + installs optimization mods + GC preset), optimization-mod picker, render/simulation distance, FPS cap, VSync, memory recommendations |
| Instances | ✅ Create, duplicate, back up (zip), delete, rename, icons, cover pictures from your screenshots, per-instance Java/memory/JVM args/window size/game folder, repair (full re-verify) |
| Import | ✅ Prism Launcher / PolyMC / MultiMC, CurseForge, Modrinth App, ATLauncher, GDLauncher and the official launcher, plus any plain `.minecraft` folder (auto-detected or pick a folder): version, loader, memory, play time, then a verified copy of mods, config, packs, shaders and worlds. The source is never modified |
| Servers | ✅ Curated list of large servers plus your own; live status over the vanilla Server List Ping (SRV lookup, MOTD with colors, favicon, players, version, latency); hide/unhide, edit, remove; one-click join via Quick Play (1.20+) or `--server` on older versions |
| Logs | ✅ Live console (parsed Log4j XML), log & crash-report viewer, crash dialog that names the mod behind a crash (Fabric, Quilt, Forge and NeoForge errors, mixin configs, stack frames matched to the jars), says how sure it is and why, and offers the fix: turn it off and relaunch (with the mods that need it, and a backup first when it adds blocks or items), install what's missing, more memory. Afterwards it tells you if the fix worked, or that the mod wasn't the cause. Verified in real 26.3 demo runs on Fabric and NeoForge |
| Updates | ✅ Signed auto-updates (Tauri updater) served from xan.gripe |
| UI | ✅ Top navigation pill, liquid-glass surfaces with light-catching rims, your player in 3D on the home screen, dark/light/system themes, accent colors (contrast-safe) or "match background", glass intensity/blur/transparency, backgrounds (liquid: your latest screenshot melted into color, aurora, title-screen panorama, latest screenshot, custom image), reduced motion, UI scale |

Measured on the release build (Windows 11, i7-14700F, RTX 5060 Ti):

| Metric | Result |
| --- | --- |
| Installer | 5.2 MB (NSIS, includes the KØRA Cosmetics mod) |
| Rust backend memory | ~10 MB private |
| Whole app incl. WebView2 | ~280–310 MB private, most of it the GPU compositor for the glass blur |
| CPU, window focused with animated background | ~9 % of one core (background drift throttled to ~10 updates/s) |
| CPU, unfocused / idle 60 s / minimized / game running | ~0 % (ambient motion and the 3D player pause) |
| Vanilla 26.3 first install | 105 MB Java 25 runtime + 613 MB game files (5,223 files), ≈ 90 s on this connection |

Not done yet:

- **CurseForge** (needs a CurseForge API key and per-mod distribution permissions). CurseForge `.zip` packs are detected and explained, not installed.
- **macOS/Linux** builds. The cross-platform code paths exist, but a few features (GPU detection, launcher import, system Java search) are Windows-only and nothing has been tested on a Mac.
- In-game FPS overlay (use <kbd>F3</kbd>; KØRA doesn't show invented numbers) and automated FPS benchmarking.
- KØRA cosmetics on Quilt, Forge and NeoForge, and on Minecraft versions not listed above (each needs its own build of the mod).

## Repository layout

```
src/                     React UI (no direct filesystem/network access)
  lib/api.ts             typed wrappers for every backend command (the whole IPC surface)
  lib/store.ts           zustand stores: settings, nav, instances, tasks, accounts, logs, toasts, dialogs
  lib/events.ts          backend events → stores (task progress, game logs, exits, auth)
  styles/tokens.css      design tokens: color, glass, radius, motion, type (dark + light)
  components/ui/         design-system primitives (Button, Select, Slider, Modal, Tabs, …)
  features/<page>/       Home, Library, Instance, Memories, Discover, Servers, Friends, Skins, Performance, Settings, Boot
src-tauri/src/           Rust backend
  net.rs                 parallel downloader: retries, resume (HTTP Range), SHA-1 verification
  tasks.rs               progress reporting (atomic counters, throttled events, honest progress)
  minecraft/             manifest + rules, install, Fabric/Quilt, Forge/NeoForge processors, launch
  java.rs                Mojang runtimes + system Java detection
  auth.rs                Microsoft/Xbox/Minecraft auth, encrypted token storage
  modrinth.rs content.rs Modrinth API, install plans, content index, updates, trash
  modpack.rs packs.rs    .mrpack import/export; resource packs, shaders, options.txt
  skins.rs               skins, capes and name changes (Mojang profile API)
  cosmetics.rs           KØRA badges and capes: ownership proof, game token, launch arguments, data deletion
  unlocks.rs             looks earned from Memories: what opens what, and telling the server once
  presence.rs discord.rs Discord Rich Presence: what to show, and a small client for Discord's local IPC
  friends.rs             Friends: list, requests, sending your status, which address may be shared, joining
  memories.rs capture.rs Memories: advancements from the game log, pictures of the game window, storage
  system.rs              system info, news, panorama, logs, storage
mods/vitra-cosmetics/    the Fabric mod that draws badges and capes in game (plain javac, no Gradle)
services/vitra-api/      api.xan.gripe: Cloudflare Worker + D1 for cosmetics (who uses KØRA, capes) and friends
site/                    the xan.gripe pages: /kora/ (download, privacy, terms), /vitra/ (redirects and the update feed) and /k3/
scripts/                 release manifest, cosmetics mod build, cape art, site preview
```

## Development

Requirements: Node 20+, Rust (stable), and on Windows the MSVC build tools + Windows SDK.

```bash
npm install
npm run tauri dev      # run the app with hot reload
npm run tauri build    # release build + NSIS installer in src-tauri/target/release/bundle
```

Checks:

```bash
npm run typecheck              # TypeScript
cd src-tauri && cargo test     # Rust unit tests (rules, args, log parsing, path safety, …)
```

The cosmetics mod is prebuilt at `src-tauri/resources/mods/`. To rebuild it you need Python 3.11+ and a JDK 25 (`JAVA_HOME`,
or one in `~/.cache/jdk`): `python scripts/build-cosmetics-mod.py` builds every version, `… 26.4` just one. The script downloads
Minecraft, Mojang's mappings and Fabric's tools from their official servers into `~/.cache/kora-mc` (`KORA_MC` moves it), checks
their hashes, and needs no Gradle. The shared code is in `mods/vitra-cosmetics/src`. A folder in `mods/vitra-cosmetics/versions`
holds only what differs from that version downwards: `java/` replaces shared files, `names.json` maps old class names to today's.
A new Minecraft version needs a line in `TARGETS` in the script and in `src-tauri/src/cosmetics.rs`, and a real launch before it ships.

Windows note: if the project lives in a very deep folder, the MSVC linker can hit the 260-character path limit.
Set `CARGO_TARGET_DIR` to a short path (e.g. `C:\vt`) if you see `LNK1104`.

### Releasing

1. Bump the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`.
2. Build with the updater signing key set (`TAURI_SIGNING_PRIVATE_KEY`); the key itself never goes in the repo.
3. `node scripts/update-manifest.mjs <notes.txt> <site>/kora/updates/latest.json` writes the update manifest; copy it to `<site>/vitra/updates/latest.json` too, which is where installs from before 0.1.11 look.
4. Publish the installer, `latest.json` and the updated `site/` pages to xan.gripe. Installed copies update themselves.

## Microsoft sign-in setup

Minecraft's authentication API only accepts Azure applications that Mojang has approved. KØRA ships with its
own app built in (`builtin_client_id` in `src-tauri/src/auth.rs`, masked so it isn't a plain string in the
binary; a client ID isn't a secret), so players just click **Sign in**.

To use your own app instead (for development):

1. In the [Azure portal](https://portal.azure.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade),
   register an application for **personal Microsoft accounts** and enable **Allow public client flows**.
2. Request Minecraft API access for its Application ID via Mojang's app review form (<https://aka.ms/mce-reviewappid>).
3. Paste the Application (client) ID in **Settings → Accounts → Advanced**.

Without an account you can still create instances, install mods and launch the official **demo**.

## Design principles

- **Honest progress.** Progress bars are byte- or file-accurate; when nothing can be measured the UI shows an
  indeterminate animation instead of a made-up percentage.
- **Security.** Downloads are verified against published hashes; modpack paths are checked for traversal and
  hosts are restricted to the `.mrpack` allow-list; remote HTML/Markdown is never injected (rendered as React
  elements, images limited to Modrinth's CDN by CSP); only `https` links open externally; the app never runs
  downloaded executables other than the Mojang Java runtime and Forge's own installer processors. The Minecraft
  access token only ever goes to Microsoft and Mojang; KØRA's own service gets a signature, never the token.
- **Performance.** Only top-level surfaces use `backdrop-filter`; ambient animation and the 3D player pause while
  the game runs or the window is hidden; heavy code (the three.js skin viewer) loads on demand.
- **Never all the RAM.** Memory defaults to a recommendation (≤ half of physical memory) and is validated.
