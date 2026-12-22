import { Check, Crown, Feather, Sparkles } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { Button } from "../../components/ui/Button";
import { Notice, Skeleton } from "../../components/ui/Feedback";
import { api, errorMessage } from "../../lib/api";
import { COSMETICS_VERSIONS } from "../../lib/format";
import { toast, useActiveAccount, useSelectedInstance, useSettings } from "../../lib/store";
import { HATS, hatThumb, type HatDef } from "./hats";
import { WINGS, wingsThumb } from "./wings";
import { AURAS, auraThumb } from "./auras";

type Kind = "hat" | "wings" | "aura";

const KINDS: Record<
  Kind,
  { items: HatDef[]; thumb: (def: HatDef) => Promise<string>; title: string; blurb: string; none: string; on: string; off: string; icon: ReactNode }
> = {
  hat: {
    items: HATS,
    thumb: hatThumb,
    title: "KØRA hat",
    blurb: "Sits on your head and sways as you move. Everyone playing on KØRA sees it. It hides while you wear a helmet.",
    none: "No hat",
    on: "on",
    off: "Hat off",
    icon: <Crown />,
  },
  wings: {
    items: WINGS,
    thumb: wingsThumb,
    title: "KØRA wings",
    blurb: "Flap gently while you stand, spread when you jump or fall and fold up when you sneak. Everyone on KØRA sees them. They hide while you wear an elytra.",
    none: "No wings",
    on: "on",
    off: "Wings off",
    icon: <Feather />,
  },
  aura: {
    items: AURAS,
    thumb: auraThumb,
    title: "KØRA aura",
    blurb: "Glowing rings turn under your feet, charms circle you and particles drift around you. Everyone on KØRA sees it.",
    none: "No aura",
    on: "on",
    off: "Aura off",
    icon: <Sparkles />,
  },
};

function LookThumb({ def, thumb }: { def: HatDef; thumb: (def: HatDef) => Promise<string> }) {
  const [src, setSrc] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    thumb(def).then((u) => live && setSrc(u)).catch(() => {});
    return () => {
      live = false;
    };
  }, [def, thumb]);
  return src ? <img className="hat-thumb" src={src} alt="" draggable={false} /> : <Skeleton w={44} h={44} r={10} />;
}

export function VitraLookPanel({ kind, onShow }: { kind: Kind; onShow: (def: HatDef | null) => void }) {
  const k = KINDS[kind];
  const byId = (id: string | null | undefined) => k.items.find((d) => d.id === id) ?? null;
  const account = useActiveAccount();
  const instance = useSelectedInstance();
  const enabled = useSettings((s) => s.settings?.cosmetics ?? true);
  const [applied, setApplied] = useState<string | null | undefined>(undefined);
  const [choice, setChoice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [supported, setSupported] = useState<boolean | null>(null);

  useEffect(() => {
    setApplied(undefined);
    api
      .vitraLook(kind)
      .then((now) => {
        const id = byId(now)?.id ?? null;
        setApplied(id);
        setChoice(id);
        setError(null);
        onShow(byId(id));
      })
      .catch((e) => {
        setApplied(null);
        setError(errorMessage(e));
      });
  }, [account?.uuid, kind]);

  useEffect(() => {
    setSupported(null);
    if (instance) api.cosmeticsSupported(instance.loader, instance.gameVersion).then(setSupported).catch(() => setSupported(false));
  }, [instance?.id, instance?.loader, instance?.gameVersion]);

  const pick = (id: string | null) => {
    setChoice(id);
    onShow(byId(id));
  };

  const changed = applied !== undefined && choice !== applied;

  const apply = async () => {
    setSaving(true);
    try {
      const now = await api.setVitraLook(kind, choice);
      setApplied(now);
      setChoice(now);
      toast.success(now ? `${byId(now)?.name ?? k.title} ${k.on}` : k.off, "Players on KØRA see it within a minute. Rejoin a world to see it yourself.");
    } catch (e) {
      toast.error("Couldn't change that", errorMessage(e));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="glass panel">
      <div className="panel-head">
        {k.icon}
        <h2>{k.title}</h2>
        <span className="chip chip--accent">Free</span>
      </div>
      <p className="t-faint" style={{ margin: "0 0 12px", fontSize: 12.5, lineHeight: 1.55 }}>
        {k.blurb}
      </p>

      {error && <Notice tone="warning">Couldn't reach KØRA's cosmetics server: {error}</Notice>}

      {applied === undefined ? (
        <div className="cape-row">
          {[0, ...k.items].map((_, i) => (
            <Skeleton key={i} w={60} h={60} r={12} />
          ))}
        </div>
      ) : (
        <div className="col" style={{ gap: 12 }}>
          <div className="cape-row">
            <button className="hat-choice" aria-pressed={choice === null} onClick={() => pick(null)}>
              <span className="cape-none">None</span>
              {applied === null && <span className="cape-active" />}
            </button>
            {k.items.map((d) => (
              <button key={d.id} className="hat-choice" aria-pressed={choice === d.id} onClick={() => pick(d.id)} data-tip={d.name}>
                <LookThumb def={d} thumb={k.thumb} />
                {applied === d.id && <span className="cape-active" />}
              </button>
            ))}
          </div>

          <div className="row">
            <span className="t-faint grow" style={{ fontSize: 12.5 }}>
              {choice ? byId(choice)?.name : k.none}
              {changed ? " · not applied yet" : ""}
            </span>
            <Button
              size="sm"
              variant={changed ? "primary" : "default"}
              disabled={!changed || !account}
              loading={saving}
              onClick={apply}
              icon={changed ? undefined : <Check />}
            >
              {!account ? "Sign in to wear it" : changed ? "Apply" : "Applied"}
            </Button>
          </div>

          {instance && (
            <div className={`of-ingame ${enabled && supported ? "of-ingame--on" : ""}`}>
              {enabled && supported && <Check />}
              <span className="grow">
                {!enabled ? (
                  <>Turned off in Settings → Launcher.</>
                ) : supported === null ? (
                  <>Checking {instance.name}…</>
                ) : supported ? (
                  <>
                    Shows in game in <b>{instance.name}</b>
                  </>
                ) : (
                  <>
                    KØRA {kind === "hat" ? "hats" : kind === "wings" ? "wings" : "auras"} show in <b>Fabric</b>{" "}
                    {COSMETICS_VERSIONS}. {instance.name} is{" "}
                    {instance.loader === "vanilla" ? "vanilla" : `${instance.loader} ${instance.gameVersion}`}.
                  </>
                )}
              </span>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
