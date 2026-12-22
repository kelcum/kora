import concurrent.futures
import glob
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import urllib.request
import zipfile

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
MOD = os.path.join(ROOT, "mods", "vitra-cosmetics")
OUT = os.path.join(ROOT, "src-tauri", "resources", "mods")
CACHE = os.environ.get("KORA_MC") or os.path.expanduser("~/.cache/kora-mc")
VERSION = "1.7.0"
REMAPPER = "0.15.0"
MANIFEST = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json"
FABRIC = "https://maven.fabricmc.net/"

TARGETS = {
    "26.4": {"serves": ["26.4", "26.4.1"], "java": 25, "loader": "0.18.0"},
    "26.3": {"serves": ["26.3"], "java": 25, "loader": "0.18.0"},
    "26.2": {"serves": ["26.2"], "java": 25, "loader": "0.18.0"},
    "26.1": {"serves": ["26.1", "26.1.1", "26.1.2"], "java": 25, "loader": "0.18.0"},
    "1.21.11": {"serves": ["1.21.11"], "java": 21, "loader": "0.17.0"},
    "1.21.10": {"serves": ["1.21.9", "1.21.10"], "java": 21, "loader": "0.16.0"},
    "1.21.8": {"serves": ["1.21.6", "1.21.7", "1.21.8"], "java": 21, "loader": "0.16.0"},
    "1.21.5": {"serves": ["1.21.5"], "java": 21, "loader": "0.16.0"},
    "1.21.4": {"serves": ["1.21.4"], "java": 21, "loader": "0.16.0"},
    "1.21.1": {"serves": ["1.21", "1.21.1"], "java": 21, "loader": "0.15.11"},
    "1.20.1": {"serves": ["1.20", "1.20.1"], "java": 17, "loader": "0.14.21"},
}


def get(url):
    with urllib.request.urlopen(urllib.request.Request(url, headers={"user-agent": "kora-build"}), timeout=60) as r:
        return r.read()


def digest(path):
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha1").hexdigest()


def fetch(url, path, sha1=None):
    if os.path.exists(path) and (sha1 is None or digest(path) == sha1):
        return path
    data = get(url)
    if sha1 and hashlib.sha1(data).hexdigest() != sha1:
        sys.exit(f"{url} doesn't match its published hash.")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    part = f"{path}.{os.getpid()}.part"
    with open(part, "wb") as f:
        f.write(data)
    os.replace(part, path)
    return path


def fetch_maven(coords, base=FABRIC, sha1=None):
    group, artifact, version, *classifier = coords.split(":")
    file = "-".join([artifact, version, *classifier]) + ".jar"
    path = "/".join([group.replace(".", "/"), artifact, version, file])
    dest = os.path.join(CACHE, "libraries", *path.split("/"))
    if sha1 is None and not os.path.exists(dest):
        sha1 = get(base + path + ".sha1").decode().split()[0]
    return fetch(base + path, dest, sha1)


def jdk_tool(name):
    homes = [os.environ.get("JAVA_HOME", "")] + sorted(glob.glob(os.path.expanduser("~/.cache/jdk/jdk-25*")), reverse=True)
    for home in homes:
        exe = os.path.join(home, "bin", name + (".exe" if os.name == "nt" else ""))
        if home and os.path.exists(exe):
            return exe
    sys.exit(f"No JDK with {name} found. Set JAVA_HOME to a JDK 25.")


def game_json(mc):
    path = os.path.join(CACHE, "versions", mc, f"{mc}.json")
    if not os.path.exists(path):
        entry = next((v for v in json.loads(get(MANIFEST))["versions"] if v["id"] == mc), None)
        if entry is None:
            sys.exit(f"Mojang doesn't list Minecraft {mc}.")
        fetch(entry["url"], path, entry["sha1"])
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def game_file(mc, kind, name):
    info = game_json(mc)["downloads"].get(kind)
    return info and fetch(info["url"], os.path.join(CACHE, "versions", mc, name), info["sha1"])


def game_libraries(mc):
    arts = [lib["downloads"]["artifact"] for lib in game_json(mc)["libraries"] if "artifact" in lib.get("downloads", {})]
    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        return list(pool.map(lambda a: fetch(a["url"], os.path.join(CACHE, "libraries", *a["path"].split("/")), a["sha1"]), arts))


def loader_libraries(loader):
    jar = fetch_maven(f"net.fabricmc:fabric-loader:{loader}")
    with zipfile.ZipFile(jar) as z:
        libs = json.loads(z.read("fabric-installer.json"))["libraries"]
    wanted = [(lib["name"], lib.get("url", FABRIC), lib.get("sha1")) for lib in libs["common"] + libs["client"]]
    return [jar] + [fetch_maven(*w) for w in wanted]


def descriptor(kind, classes):
    dims = kind.count("[]")
    kind = kind.replace("[]", "")
    prim = {"void": "V", "boolean": "Z", "byte": "B", "char": "C", "short": "S", "int": "I", "long": "J", "float": "F", "double": "D"}
    name = kind.replace(".", "/")
    return "[" * dims + (prim.get(kind) or f"L{classes.get(name, name)};")


def mojang_names(path):
    classes, current = {}, None
    with open(path, encoding="utf-8") as f:
        for line in f:
            line = line.rstrip()
            if line.startswith("#") or not line:
                continue
            if not line.startswith(" "):
                named, obf = line[:-1].split(" -> ")
                current = {"obf": obf.replace(".", "/"), "fields": [], "methods": []}
                classes[named.replace(".", "/")] = current
                continue
            left, obf = line.strip().split(" -> ")
            left = re.sub(r"^\d+:\d+:", "", left)
            kind, rest = left.split(" ", 1)
            if "(" in rest:
                name, args = re.sub(r"\):.*$", ")", rest)[:-1].split("(")
                if not name.startswith("<"):
                    current["methods"].append((kind, name, [a for a in args.split(",") if a], obf))
            else:
                current["fields"].append((kind, rest, obf))
    return classes


def intermediary_names(mc):
    with zipfile.ZipFile(fetch_maven(f"net.fabricmc:intermediary:{mc}:v2")) as z:
        lines = z.read("mappings/mappings.tiny").decode().splitlines()
    classes, members, current = {}, {}, None
    for line in lines[1:]:
        p = line.split("\t")
        if p[0] == "c":
            current = p[1]
            classes[current] = p[2]
        elif len(p) > 4 and p[1] in "mf":
            members[(current, p[1], p[2], p[3])] = p[4]
    return classes, members


def write_tiny(path, source, target, rows):
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(f"tiny\t2\t0\t{source}\t{target}\n")
        for a, b, members in rows:
            f.write(f"c\t{a}\t{b}\n")
            for kind, desc, x, y in members:
                f.write(f"\t{kind}\t{desc}\t{x}\t{y}\n")


def build_mappings(mc, folder, renames):
    names = mojang_names(game_file(mc, "client_mappings", "client.txt"))
    inter_classes, inter_members = intermediary_names(mc)
    missing = [k for k in renames if k.split(".")[0] not in names]
    if missing:
        sys.exit(f"Minecraft {mc} has no {', '.join(missing)}. Fix names.json in the mod's versions folder.")

    def modern(name):
        outer, _, inner = name.partition("$")
        return renames.get(name) or renames.get(outer, outer) + (f"${inner}" if inner else "")

    obf = {named: c["obf"] for named, c in names.items()}
    keep = {named: modern(named) for named in names}
    to_named, to_inter = [], []
    for named, c in names.items():
        first, second = [], []
        for kind, name, code in c["fields"]:
            desc = descriptor(kind, obf)
            label = renames.get(f"{named}.{name}", name)
            first.append(("f", desc, code, label))
            inter = inter_members.get((c["obf"], "f", desc, code))
            if inter:
                second.append(("f", descriptor(kind, keep), label, inter))
        for kind, name, args, code in c["methods"]:
            old, new = ("(" + "".join(descriptor(a, m) for a in args) + ")" + descriptor(kind, m) for m in (obf, keep))
            label = renames.get(f"{named}.{name}", name)
            first.append(("m", old, code, label))
            inter = inter_members.get((c["obf"], "m", old, code))
            if inter:
                second.append(("m", new, label, inter))
        to_named.append((c["obf"], keep[named], first))
        to_inter.append((keep[named], inter_classes.get(c["obf"], named), second))
    write_tiny(os.path.join(folder, "named.tiny"), "official", "named", to_named)
    write_tiny(os.path.join(folder, "intermediary.tiny"), "named", "intermediary", to_inter)


def remap(source, dest, tiny, names, classpath, *flags):
    tool = fetch_maven(f"net.fabricmc:tiny-remapper:{REMAPPER}:fat")
    run = subprocess.run([jdk_tool("java"), "-Xmx2G", "-jar", tool, source, dest, tiny, *names, *classpath, *flags],
                         capture_output=True, text=True)
    if run.returncode or not os.path.exists(dest):
        sys.exit(f"Remapping {os.path.basename(source)} failed:\n{run.stdout}{run.stderr}")


def named_game(mc, renames):
    client = game_file(mc, "client", f"{mc}.jar")
    if not game_json(mc)["downloads"].get("client_mappings"):
        return client, None
    key = hashlib.sha1(json.dumps(renames, sort_keys=True).encode()).hexdigest()[:10]
    folder = os.path.join(CACHE, "named", f"{mc}-{key}")
    jar = os.path.join(folder, "named.jar")
    if not os.path.exists(jar):
        os.makedirs(folder, exist_ok=True)
        build_mappings(mc, folder, renames)
        part = os.path.join(folder, "part.jar")
        remap(client, part, os.path.join(folder, "named.tiny"), ("official", "named"), game_libraries(mc))
        os.replace(part, jar)
    return jar, os.path.join(folder, "intermediary.tiny")


def layers(target):
    order = list(TARGETS)
    return [os.path.join(MOD, "versions", t) for t in order[:order.index(target) + 1]]


def names_for(target):
    renames = {}
    for layer in layers(target):
        path = os.path.join(layer, "names.json")
        if os.path.exists(path):
            with open(path, encoding="utf-8") as f:
                renames.update(json.load(f))
    return {old: new for old, new in renames.items() if new}


def sources_for(target):
    files = {}
    for base in [os.path.join(MOD, "src", "main", "java")] + [os.path.join(layer, "java") for layer in layers(target)]:
        for path in glob.glob(os.path.join(base, "**", "*.java"), recursive=True):
            files[os.path.relpath(path, base).replace(os.sep, "/")] = path
    return files


def pack(path, entries):
    with zipfile.ZipFile(path, "w") as z:
        for name in sorted(entries, key=lambda n: (n != "META-INF/MANIFEST.MF", n)):
            z.writestr(zipfile.ZipInfo(name, (1980, 2, 1, 0, 0, 0)), entries[name], zipfile.ZIP_DEFLATED)


def write_jar(path, classes, target, mixins):
    spec = TARGETS[target]
    res = os.path.join(MOD, "src", "main", "resources")
    entries = {"META-INF/MANIFEST.MF": b"Manifest-Version: 1.0\r\n\r\n"}
    for base in (classes, res):
        for file in sorted(glob.glob(os.path.join(base, "**", "*"), recursive=True)):
            if os.path.isfile(file):
                with open(file, "rb") as f:
                    entries[os.path.relpath(file, base).replace(os.sep, "/")] = f.read()
    mod = json.loads(entries["fabric.mod.json"])
    mod["version"] = f"{VERSION}+{target}"
    mod["depends"] = {"fabricloader": f">={spec['loader']}", "minecraft": spec["serves"], "java": f">={spec['java']}"}
    entries["fabric.mod.json"] = json.dumps(mod, ensure_ascii=False, indent=2).encode()
    config = json.loads(entries["vitra-cosmetics.mixins.json"])
    config["compatibilityLevel"] = f"JAVA_{min(spec['java'], 21)}"
    config["client"] = mixins
    entries["vitra-cosmetics.mixins.json"] = json.dumps(config, indent=2).encode()
    pack(path, entries)


def compile_java(sources, dest, classpath, java):
    os.makedirs(dest)
    run = subprocess.run([jdk_tool("javac"), "--release", str(java), "-proc:none", "-encoding", "UTF-8", "-Xlint:-options",
                          "-d", dest, "-cp", os.pathsep.join(classpath), *sources])
    if run.returncode:
        sys.exit("The mod doesn't compile.")


def build(target):
    spec = TARGETS[target]
    mc = spec["serves"][-1]
    work = os.path.join(MOD, "build", target)
    shutil.rmtree(work, ignore_errors=True)
    game, tiny = named_game(mc, names_for(target))
    classpath = [game, *game_libraries(mc), *loader_libraries(spec["loader"])]
    sources = sources_for(target)
    compile_java(sources.values(), os.path.join(work, "classes"), classpath, spec["java"])
    mixins = sorted(os.path.basename(s)[:-5] for s in sources if "/mixin/" in s)
    jar = os.path.join(work, "mod.jar")
    write_jar(jar, os.path.join(work, "classes"), target, mixins)
    if tiny:
        named, jar = jar, os.path.join(work, "remapped.jar")
        remap(named, jar, tiny, ("named", "intermediary"), classpath, "--mixin")
    os.makedirs(OUT, exist_ok=True)
    dest = os.path.join(OUT, f"vitra-cosmetics-{target}.jar")
    with zipfile.ZipFile(jar) as z:
        pack(dest, {name: z.read(name) for name in z.namelist() if not name.endswith("/")})
    print(f"built {os.path.relpath(dest, ROOT)} ({os.path.getsize(dest) // 1024} KB) for {', '.join(spec['serves'])}", flush=True)


def main():
    wanted = sys.argv[1:] or list(TARGETS)
    unknown = [t for t in wanted if t not in TARGETS]
    if unknown:
        sys.exit(f"No target called {', '.join(unknown)}. Pick from: {', '.join(TARGETS)}")
    for target in wanted:
        build(target)


if __name__ == "__main__":
    main()
