import { ChevronDown, Copy, FolderOpen, Gamepad2, PackagePlus, Power, ScrollText, XCircle } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import saturn from "../../assets/kora-saturn.png";
import { api, errorMessage } from "../../lib/api";
import { cx, formatDuration, listNames } from "../../lib/format";
import { play } from "../../lib/launch";
import { toast, useDialogs, useInstances, useNav } from "../../lib/store";
import type { CrashDiagnosis, CrashFix, CrashMod, CrashSuspect, GameExit, LaunchOptions } from "../../lib/types";
import { Button } from "../ui/Button";
import { ContentIcon } from "../ui/ContentIcon";
import { Notice, Skeleton } from "../ui/Feedback";
import { Modal } from "../ui/Overlay";

const CONFIDENCE = {
  sure: { chip: "Certain", tone: "chip--danger", says: "caused this crash" },
  likely: { chip: "Likely", tone: "chip--warning", says: "probably caused this crash" },
  maybe: { chip: "Maybe", tone: "", says: "might have caused this crash" },
};

const TURNS_OFF = ["disable", "duplicate", "cosmetics"];

export function CrashDialog() {
  const crash = useDialogs((s) => s.crash);
  if (!crash) return <Modal open={false} onClose={() => {}} />;
  return <Crash key={`${crash.instanceId}:${crash.crashReport}:${crash.playedSecs}`} crash={crash} />;
}

function Crash({ crash }: { crash: GameExit }) {
  const set = useDialogs((s) => s.set);
  const navigate = useNav((s) => s.navigate);
  const inst = useInstances((s) => s.instances.find((i) => i.id === crash.instanceId));
  const [report, setReport] = useState<string | null>(null);
  const [found, setFound] = useState<CrashDiagnosis | null>(null);
  const [failed, setFailed] = useState(false);
  const [picked, setPicked] = useState<string[]>([]);
  const [withDependents, setWithDependents] = useState(true);
  const [backup, setBackup] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [backOn, setBackOn] = useState<string[]>([]);
  const [showLog, setShowLog] = useState(false);

  useEffect(() => {
    if (crash.crashReport) api.readCrashReport(crash.crashReport).then(setReport).catch(() => {});
    api
      .diagnoseCrash(crash)
      .then((d) => {
        setFound(d);
        setPicked(d.suspects.filter((s) => s.suggested).map((s) => s.key));
      })
      .catch(() => setFailed(true));
  }, [crash]);

  const suspects = found?.suspects ?? [];
  const chosen = suspects.filter((s) => picked.includes(s.key));
  const dependents = useMemo(() => {
    const seen = new Set(chosen.map((s) => s.key));
    return chosen.flatMap((s) => s.dependents).filter((d) => !seen.has(d.key) && seen.add(d.key));
  }, [found, picked]);
  const off: CrashMod[] = [...chosen.filter((s) => !s.cosmetics), ...(withDependents ? dependents : [])].map(({ key, title }) => ({ key, title }));
  const cosmetics = chosen.some((s) => s.cosmetics);
  const risky = [...chosen, ...(withDependents ? dependents : [])].filter((m) => m.addsContent);
  const lead = found?.fixes[0];
  const leadTurnsOff = !!lead && TURNS_OFF.includes(lead.kind);
  const others = (found?.fixes ?? []).slice(1).filter((f) => !TURNS_OFF.includes(f.kind));
  const count = off.length + (cosmetics ? 1 : 0);

  const close = () => set({ crash: null });
  const relaunch = (opts: LaunchOptions = {}) => {
    close();
    play(crash.instanceId, { ...crash.options, withoutCosmetics: false, ...opts });
  };
  const run = async (name: string, title: string, work: () => Promise<void>) => {
    setBusy(name);
    try {
      await work();
    } catch (e) {
      toast.error(title, errorMessage(e));
    } finally {
      setBusy(null);
    }
  };

  const turnOff = () =>
    run("off", "Couldn't turn it off", async () => {
      if (risky.length > 0 && backup) {
        setBusy("backup");
        await api.backupInstance(crash.instanceId);
        setBusy("off");
      }
      await api.turnOffMods(crash.instanceId, off, cosmetics, found?.signature ?? "");
      if (off.length > 0) toast.info(`${listNames(off.map((m) => m.title))} ${off.length > 1 ? "are" : "is"} off`, "KØRA tells you if that fixed it.");
      if (cosmetics) toast.info("KØRA cosmetics are off for this launch", "They come back the next time you play.");
      relaunch({ withoutCosmetics: cosmetics });
    });

  const install = (mods: { projectId: string; versionId?: string | null; title: string }[], title: string) =>
    api
      .planInstall(
        crash.instanceId,
        mods.map((m) => ({ projectId: m.projectId, versionId: m.versionId ?? null, projectType: "mod" as const, title: m.title })),
      )
      .then((plan) => set({ crash: null, plan: { plan, title, back: crash } }));

  const apply = (fix: CrashFix) =>
    run(fix.kind, "That didn't work", async () => {
      if (fix.kind === "install") {
        const hits = await api.findMissingMods(
          crash.instanceId,
          fix.mods.map((m) => m.id),
        );
        const gone = fix.mods.filter((m) => !hits.some((h) => h.id === m.id));
        if (gone.length > 0) toast.warning(`Couldn't find ${listNames(gone.map((m) => m.title))} on Modrinth`, "Look for it on the page of the mod that needs it.");
        if (hits.length > 0) await install(hits, `Install ${listNames(hits.map((h) => h.title))}`);
      } else if (fix.kind === "update") {
        const updates = (await api.checkUpdates(crash.instanceId, "mod")).filter((u) => fix.keys.includes(u.key));
        if (updates.length > 0) await install(updates, `Update ${listNames(updates.map((u) => u.title))}`);
        else toast.info("No newer version yet", "You already have the newest one for this Minecraft version.");
      } else if (fix.kind === "enable") {
        await api.turnOnMods(crash.instanceId, fix.keys);
        relaunch();
      } else if (inst) {
        await api.updateInstance({ ...inst, ...(fix.kind === "java" ? { javaPath: null } : { memoryMb: fix.memoryMb }) });
        relaunch();
      }
    });

  const turnBackOn = (mods: CrashMod[]) =>
    run("on", "Couldn't turn it back on", async () => {
      const keys = mods.map((m) => m.key);
      await api.turnOnMods(crash.instanceId, keys);
      setBackOn((cur) => [...cur, ...keys]);
    });

  const offButton = (primary: boolean) => (
    <Button variant={primary ? "primary" : "default"} icon={<Power />} loading={busy === "off" || busy === "backup"} disabled={!!busy || count === 0} onClick={turnOff}>
      {busy === "backup" ? "Backing up…" : count > 1 ? `Turn off ${count} mods and relaunch` : cosmetics && off.length === 0 ? "Turn them off and relaunch" : "Turn it off and relaunch"}
    </Button>
  );
  const excerpt = report
    ? report.split("\n").slice(0, 40).join("\n")
    : crash.tail.length
      ? crash.tail.join("\n")
      : "The game closed without writing any output.";

  return (
    <Modal
      open
      onClose={close}
      dismissable={!busy}
      icon={<XCircle />}
      iconTone="danger"
      size="wide"
      title={`${inst?.name ?? "Minecraft"} crashed`}
      description={`Exit code ${crash.code ?? "unknown"} after ${formatDuration(crash.playedSecs)}.`}
      footer={
        <>
          <Button variant={(found && !lead) || failed ? "primary" : "ghost"} icon={<Gamepad2 />} disabled={!!busy} onClick={() => relaunch()}>
            Try again
          </Button>
          {lead && !leadTurnsOff && suspects.length > 0 && offButton(false)}
          {lead &&
            (leadTurnsOff ? (
              offButton(true)
            ) : (
              <Button variant="primary" icon={lead.kind === "install" ? <PackagePlus /> : <Gamepad2 />} loading={busy === lead.kind} disabled={!!busy} onClick={() => apply(lead)}>
                {lead.label}
              </Button>
            ))}
        </>
      }
    >
      <div className="col" data-autofocus tabIndex={-1} style={{ gap: 12, outline: "none" }}>
        {found?.ruledOut.map((r, i) => <RuledOut key={i} result={r} on={r.on || (r.mods.length > 0 && r.mods.every((m) => backOn.includes(m.key)))} busy={!!busy} onTurnOn={() => turnBackOn(r.mods)} />)}
        {!found && !failed && (
          <div className="culprit glass-inset">
            <Skeleton w={48} h={48} r={12} />
            <div className="grow col" style={{ gap: 8 }}>
              <Skeleton w="46%" h={16} />
              <Skeleton w="72%" />
            </div>
          </div>
        )}
        {suspects.length > 0 && (
          <div className="culprits glass-inset">
            {suspects.map((s, i) => (
              <Culprit
                key={s.key}
                suspect={s}
                lead={i === 0}
                picked={suspects.length > 1 ? picked.includes(s.key) : undefined}
                onPick={(on) => setPicked((cur) => (on ? [...cur, s.key] : cur.filter((k) => k !== s.key)))}
              />
            ))}
          </div>
        )}
        {(failed || (found && suspects.length === 0 && found.hints.length === 0)) && (
          <Notice>KØRA couldn't tell what caused this. If you added or updated a mod recently, try turning that one off first.</Notice>
        )}
        {found?.hints.map((h, i) => (
          <Notice key={i} tone="warning">
            {h}
          </Notice>
        ))}
        {dependents.length > 0 && (
          <Notice tone="warning">
            {listNames(dependents.map((d) => d.title))} {dependents.length > 1 ? "need" : "needs"} {listNames(chosen.filter((s) => s.dependents.length > 0).map((s) => s.title))} and won't work without it.
            <Check checked={withDependents} onChange={setWithDependents}>
              Turn off {dependents.length > 1 ? `those ${dependents.length} mods` : dependents[0].title} too
            </Check>
          </Notice>
        )}
        {risky.length > 0 && (
          <Notice tone="warning">
            {listNames(risky.map((m) => m.title))} {risky.length > 1 ? "add" : "adds"} blocks or items. If you open a world while {risky.length > 1 ? "they're" : "it's"} off, they can disappear from it for good.
            <Check checked={backup} onChange={setBackup}>
              Back up this instance first
            </Check>
          </Notice>
        )}
        {others.map((f) => (
          <div key={f.kind} className="crash-fix">
            <div className="grow">
              <div className="crash-fix-title">{f.label}</div>
              <div className="t-faint">{f.detail}</div>
            </div>
            <Button size="sm" loading={busy === f.kind} disabled={!!busy} onClick={() => apply(f)}>
              {f.kind === "update" ? "Look" : f.kind === "install" ? "Find it" : "Do it"}
            </Button>
          </div>
        ))}
        {lead && !(leadTurnsOff && suspects.length > 0 && dependents.length + risky.length > 0) && <div className="t-faint crash-note">{lead.detail}</div>}
        <div className="crash-log-head">
          <button className="crash-log-toggle" aria-expanded={showLog} onClick={() => setShowLog(!showLog)}>
            <ChevronDown />
            {showLog ? "Hide the log" : "Show the log"}
          </button>
          <span className="spacer" />
          {showLog && crash.crashReport && (
            <Button size="sm" variant="ghost" icon={<FolderOpen />} onClick={() => api.openInstanceFolder(crash.instanceId, "crash-reports")}>
              Crash reports folder
            </Button>
          )}
          {showLog && (
            <Button
              size="sm"
              variant="ghost"
              icon={<Copy />}
              onClick={() => {
                navigator.clipboard.writeText(report ?? crash.tail.join("\n"));
                toast.success("Copied to clipboard");
              }}
            >
              Copy
            </Button>
          )}
          <Button
            size="sm"
            variant="ghost"
            icon={<ScrollText />}
            onClick={() => {
              close();
              navigate("instance", { id: crash.instanceId, tab: "logs" });
            }}
          >
            View logs
          </Button>
        </div>
        {showLog && <pre className="crash-log selectable">{excerpt}</pre>}
      </div>
    </Modal>
  );
}

function Check({ checked, onChange, children }: { checked: boolean; onChange: (v: boolean) => void; children: React.ReactNode }) {
  return (
    <label className="row crash-check">
      <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} />
      {children}
    </label>
  );
}

function Culprit({ suspect: s, lead, picked, onPick }: { suspect: CrashSuspect; lead: boolean; picked?: boolean; onPick: (on: boolean) => void }) {
  const c = CONFIDENCE[s.confidence];
  const body = (
    <>
      {picked !== undefined && <input type="checkbox" checked={picked} aria-label={`Turn off ${s.title}`} onChange={(e) => onPick(e.target.checked)} />}
      <ContentIcon item={s.cosmetics ? { ...s, iconUrl: saturn } : s} />
      <div className="grow">
        <div className="row">
          <span className="culprit-title truncate">
            {s.title}
            {lead && <span className="culprit-says"> {c.says}</span>}
          </span>
          <span className={cx("chip", c.tone)}>{c.chip}</span>
        </div>
        <div className="culprit-why">{s.why}</div>
        {lead && (
          <div className="culprit-evidence clamp-2 selectable" title={s.evidence}>
            {s.evidence}
          </div>
        )}
      </div>
    </>
  );
  return picked === undefined ? <div className="culprit culprit--lead">{body}</div> : <label className={cx("culprit", lead && "culprit--lead")}>{body}</label>;
}

function RuledOut({ result, on, busy, onTurnOn }: { result: CrashDiagnosis["ruledOut"][number]; on: boolean; busy: boolean; onTurnOn: () => void }) {
  const many = result.mods.length > 1;
  const names = listNames([...result.mods.map((m) => m.title), ...(result.cosmetics ? ["KØRA cosmetics"] : [])]);
  const plural = many || result.cosmetics;
  return (
    <Notice>
      <div className="row" style={{ gap: 12 }}>
        <span className="grow">
          {result.same
            ? `${names} ${plural ? "weren't" : "wasn't"} the cause. The same crash happened without ${plural ? "them" : "it"}.`
            : `It still crashed without ${names}, but with a different error.`}
          {result.mods.length > 0 && on && !result.on && ` ${many ? "They're" : "It's"} on again.`}
          {result.mods.length === 0 && !result.on && " They come back the next time you play."}
        </span>
        {result.mods.length > 0 && !on && (
          <Button size="sm" disabled={busy} onClick={onTurnOn}>
            Turn {many ? "them" : "it"} back on
          </Button>
        )}
      </div>
    </Notice>
  );
}
