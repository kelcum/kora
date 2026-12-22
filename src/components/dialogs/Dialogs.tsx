import { AnimatePresence, motion } from "motion/react";
import { UpdateDialog } from "./UpdateDialog";
import { AlertTriangle, CheckCircle2, Info, LogIn, PackagePlus, XCircle } from "lucide-react";
import { useEffect, useState } from "react";
import { api, errorMessage } from "../../lib/api";
import { formatBytes } from "../../lib/format";
import { play } from "../../lib/launch";
import { toast, useDialogs, useToasts } from "../../lib/store";
import { Button } from "../ui/Button";
import { Notice } from "../ui/Feedback";
import { Modal } from "../ui/Overlay";
import { CrashDialog } from "./CrashDialog";
import { CreateInstanceDialog } from "./CreateInstanceDialog";
import { SignInDialog } from "./SignInDialog";
import "./dialogs.css";

export function Dialogs() {
  return (
    <>
      <SignInDialog />
      <CreateInstanceDialog />
      <PlanDialog />
      <CrashDialog />
      <DemoPrompt />
      <UpdateDialog />
      <Toasts />
    </>
  );
}

function PlanDialog() {
  const plan = useDialogs((s) => s.plan);
  const set = useDialogs((s) => s.set);
  const [ack, setAck] = useState(false);
  const [busy, setBusy] = useState(false);
  useEffect(() => setAck(false), [plan]);
  if (!plan) return <Modal open={false} onClose={() => {}} />;
  const p = plan.plan;
  const total = p.files.reduce((a, f) => a + f.size, 0);
  const nothing = p.files.length === 0;
  const close = () => set({ plan: null, crash: plan.back ?? null });

  const confirm = async () => {
    setBusy(true);
    try {
      await api.applyPlan(p);
      set({ plan: null });
    } catch (e) {
      toast.error("Couldn't start the install", errorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal
      open
      onClose={close}
      icon={<PackagePlus />}
      title={plan.title}
      description={nothing ? undefined : `${p.files.length} file${p.files.length === 1 ? "" : "s"} · ${formatBytes(total)}`}
      footer={
        <>
          <Button variant="ghost" onClick={close}>
            {nothing ? "Close" : "Cancel"}
          </Button>
          {!nothing && (
            <Button variant="primary" loading={busy} disabled={p.conflicts.length > 0 && !ack} onClick={confirm}>
              Install
            </Button>
          )}
        </>
      }
    >
      <div className="col" style={{ gap: 12 }}>
        {p.conflicts.map((c, i) => (
          <Notice key={`c${i}`} tone="danger">
            {c}
          </Notice>
        ))}
        {p.conflicts.length > 0 && (
          <label className="row" style={{ gap: 10, fontSize: 13 }}>
            <input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} />
            I understand — install anyway
          </label>
        )}
        {p.warnings.map((w, i) => (
          <Notice key={`w${i}`} tone="warning">
            {w}
          </Notice>
        ))}
        {p.skipped.map((s, i) => (
          <Notice key={`s${i}`}>{s}</Notice>
        ))}
        {!nothing && (
          <div className="plan-list glass-inset">
            {p.files.map((f) => (
              <div key={f.projectId} className="plan-row">
                {f.iconUrl ? <img src={f.iconUrl} alt="" /> : <div className="plan-icon-fallback" />}
                <div className="grow">
                  <div className="truncate" style={{ fontWeight: 600 }}>
                    {f.title}
                  </div>
                  <div className="t-faint truncate" style={{ fontSize: 12 }}>
                    {f.versionNumber} · {formatBytes(f.size)}
                  </div>
                </div>
                <span className={`chip ${f.reason === "requested" ? "chip--accent" : f.reason === "update" ? "chip--success" : ""}`}>
                  {f.reason === "requested" ? "Selected" : f.reason === "update" ? "Update" : `Needed by ${f.requiredBy ?? "a mod"}`}
                </span>
              </div>
            ))}
          </div>
        )}
      </div>
    </Modal>
  );
}

function DemoPrompt() {
  const prompt = useDialogs((s) => s.demoPrompt);
  const set = useDialogs((s) => s.set);
  return (
    <Modal
      open={!!prompt}
      onClose={() => set({ demoPrompt: null })}
      icon={<LogIn />}
      title="Sign in to play"
      description={prompt?.reason}
      footer={
        <>
          <Button
            variant="ghost"
            onClick={() => {
              const p = prompt;
              set({ demoPrompt: null });
              if (p) play(p.instanceId, { world: p.world, demo: true });
            }}
          >
            Play the demo
          </Button>
          <Button variant="primary" icon={<LogIn />} onClick={() => set({ demoPrompt: null, signIn: true })}>
            Sign in with Microsoft
          </Button>
        </>
      }
    >
      <p className="t-muted" style={{ margin: 0 }}>
        {prompt?.server
          ? `Joining ${prompt.server} needs a Microsoft account that owns Minecraft: Java Edition. The free demo can only play its own single-player world.`
          : "Minecraft: Java Edition requires a Microsoft account that owns the game. Without one you can still try the official demo — a 100-minute world with the full game otherwise intact."}
      </p>
    </Modal>
  );
}

function Toasts() {
  const toasts = useToasts((s) => s.toasts);
  const dismiss = useToasts((s) => s.dismiss);
  return (
    <div className="toasts" aria-live="polite">
      <AnimatePresence initial={false}>
        {toasts.map((t) => {
          const Icon = t.kind === "success" ? CheckCircle2 : t.kind === "error" ? XCircle : t.kind === "warning" ? AlertTriangle : Info;
          return (
            <motion.div
              key={t.id}
              layout
              className={`toast glass toast--${t.kind}`}
              initial={{ opacity: 0, x: 40, scale: 0.96 }}
              animate={{ opacity: 1, x: 0, scale: 1 }}
              exit={{ opacity: 0, x: 40, scale: 0.96, transition: { duration: 0.18 } }}
              transition={{ type: "spring", stiffness: 420, damping: 32 }}
              onClick={() => dismiss(t.id)}
            >
              {t.image ? <img className="toast-look" src={t.image} alt="" draggable={false} /> : <Icon className="toast-icon" />}
              <div className="grow">
                <div className="toast-title">{t.title}</div>
                {t.body && <div className="toast-body">{t.body}</div>}
                {t.action && (
                  <button
                    className="toast-action"
                    onClick={(e) => {
                      e.stopPropagation();
                      t.action?.run();
                      dismiss(t.id);
                    }}
                  >
                    {t.action.label}
                  </button>
                )}
              </div>
            </motion.div>
          );
        })}
      </AnimatePresence>
    </div>
  );
}
