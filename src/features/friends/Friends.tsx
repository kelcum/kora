import { AnimatePresence, motion } from "motion/react";
import { Ban, Check, CloudOff, Eye, EyeOff, Globe, House, LogIn, MoreHorizontal, Play, Plus, RefreshCw, Rocket, Server, Settings2, UserMinus, UserPlus, Users, X } from "lucide-react";
import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import { InstanceIcon } from "../../components/art/PixelIcon";
import { Button, IconButton } from "../../components/ui/Button";
import { Select, TextInput } from "../../components/ui/Controls";
import { Empty, Notice, Skeleton } from "../../components/ui/Feedback";
import { ConfirmDialog, Menu, Modal, type MenuItem } from "../../components/ui/Overlay";
import { api, errorMessage, parseError } from "../../lib/api";
import { formatDuration, LOADER_LABEL, relativeTime } from "../../lib/format";
import { play } from "../../lib/launch";
import { toast, useDialogs, useFriends, useInstances, useNav, useSettings } from "../../lib/store";
import type { Friend, FriendPerson, FriendStatus, JoinPlan } from "../../lib/types";
import { FriendBadge, FriendHead } from "./FriendArt";
import "./friends.css";

const PLACE_ICON: Record<FriendStatus["state"], ReactNode> = { server: <Server />, world: <Globe />, menu: <House />, launcher: <Rocket /> };
const PLACE_ORDER: FriendStatus["state"][] = ["server", "world", "menu", "launcher"];

function doing(s: FriendStatus) {
  if (s.state === "server") return `On ${s.serverName ?? s.server ?? "a server"}`;
  return s.state === "world" ? "In singleplayer" : s.state === "menu" ? "In the main menu" : "In the launcher";
}

function details(s: FriendStatus) {
  const secs = (Date.now() - s.since) / 1000;
  return [s.version && `Minecraft ${s.version}`, s.loader && s.loader !== "vanilla" && LOADER_LABEL[s.loader], secs < 60 ? "just now" : formatDuration(secs)].filter(Boolean).join(" · ");
}

const byName = (a: { name: string }, b: { name: string }) => a.name.localeCompare(b.name);
const byPlace = (a: Friend, b: Friend) =>
  Number(!!b.status?.server) - Number(!!a.status?.server) || PLACE_ORDER.indexOf(a.status!.state) - PLACE_ORDER.indexOf(b.status!.state) || byName(a, b);

export default function Friends() {
  const view = useFriends((s) => s.view);
  const setView = useFriends((s) => s.set);
  const settings = useSettings((s) => s.settings);
  const updateSettings = useSettings((s) => s.update);
  const instances = useInstances((s) => s.instances);
  const setDialogs = useDialogs((s) => s.set);
  const navigate = useNav((s) => s.navigate);
  const [adding, setAdding] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [asking, setAsking] = useState<{ what: "remove" | "block"; who: { uuid: string; name: string } } | null>(null);
  const [plan, setPlan] = useState<JoinPlan | null>(null);
  const [showBlocked, setShowBlocked] = useState(false);
  const closeAdd = useCallback(() => setAdding(false), []);
  const closeAsk = useCallback(() => setAsking(null), []);
  const closePlan = useCallback(() => setPlan(null), []);

  useEffect(() => {
    const watch = (open: boolean) => void api.friendsWatch(open).then(setView).catch(() => {});
    const follow = () => watch(document.documentElement.dataset.idle !== "true");
    const idle = new MutationObserver(follow);
    idle.observe(document.documentElement, { attributes: true, attributeFilter: ["data-idle"] });
    watch(true);
    follow();
    return () => {
      idle.disconnect();
      void api.friendsWatch(false).catch(() => {});
    };
  }, [setView]);

  const problem = view?.problem ?? null;
  const live = !problem;
  const online = useMemo(() => (live ? (view?.friends ?? []).filter((f) => f.status).sort(byPlace) : []), [view, live]);
  const offline = useMemo(() => (view?.friends ?? []).filter((f) => !live || !f.status).sort(byName), [view, live]);

  const refresh = async () => {
    setRefreshing(true);
    try {
      setView(await api.friendsRefresh());
    } catch (e) {
      toast.error("Couldn't refresh", errorMessage(e));
    } finally {
      setRefreshing(false);
    }
  };

  const run = async (uuid: string, work: () => Promise<unknown>, failed: string, done?: () => void) => {
    setBusy(uuid);
    try {
      await work();
      done?.();
    } catch (e) {
      const { code, message } = parseError(e);
      toast.error(failed, message);
      if (code === "SIGN_IN_AGAIN") setDialogs({ signIn: true });
    } finally {
      setBusy(null);
    }
  };

  const accept = (p: FriendPerson) => run(p.uuid, () => api.acceptFriend(p.uuid), "Couldn't accept", () => toast.success(`You and ${p.name} are friends now`));
  const decline = (p: FriendPerson) => run(p.uuid, () => api.removeFriend(p.uuid), "Couldn't decline");
  const cancel = (p: FriendPerson) => run(p.uuid, () => api.removeFriend(p.uuid), "Couldn't cancel");
  const unblock = (p: FriendPerson) => run(p.uuid, () => api.setFriendBlocked(p.uuid, false), "Couldn't unblock", () => toast.info(`${p.name} is unblocked`));

  const start = (p: JoinPlan, instanceId: string) => {
    const inst = instances.find((i) => i.id === instanceId);
    toast.info(`Joining ${p.serverName ?? p.server}`, inst ? `Starting ${inst.name}…` : undefined);
    play(instanceId, { server: p.server });
  };
  const join = (f: Friend) =>
    run(f.uuid, async () => {
      const p = await api.planFriendJoin(f.uuid);
      if (p.instanceId) start(p, p.instanceId);
      else setPlan(p);
    }, `Couldn't join ${f.name}`);

  const actions = (f: Friend): MenuItem[] => [
    { label: "Remove friend", icon: <UserMinus />, onSelect: () => setAsking({ what: "remove", who: f }) },
    { label: "Block", icon: <Ban />, danger: true, separatorBefore: true, onSelect: () => setAsking({ what: "block", who: f }) },
  ];
  const menu = (items: MenuItem[]) => (
    <Menu
      trigger={({ ref, onClick }) => (
        <IconButton ref={ref} label="More" size="sm" onClick={onClick}>
          <MoreHorizontal />
        </IconButton>
      )}
      items={items}
    />
  );

  const signedIn = !!view?.me && problem?.kind !== "notOwned";
  const nobody = !!view && !view.friends.length && !view.incoming.length && !view.outgoing.length;

  return (
    <div className="page-inner friends">
      <div className="page-head">
        <div className="grow">
          <h1 className="t-title">Friends</h1>
          <p>See who's playing and join their server in one click.</p>
        </div>
        {signedIn && (
          <>
            <IconButton label="What friends see" tipPos="bottom" onClick={() => navigate("settings", { section: "launcher" })}>
              <Settings2 />
            </IconButton>
            <IconButton label="Refresh" tipPos="bottom" disabled={refreshing} onClick={refresh}>
              <RefreshCw className={refreshing ? "friends-spin" : undefined} />
            </IconButton>
            <Button icon={<Plus />} onClick={() => setAdding(true)}>
              Add friend
            </Button>
          </>
        )}
      </div>

      {!view ? (
        <Loading />
      ) : !view.me ? (
        <div className="glass">
          <Empty
            icon={<Users />}
            title="Sign in to see your friends"
            action={
              <Button variant="primary" icon={<LogIn />} onClick={() => setDialogs({ signIn: true })}>
                Sign in with Microsoft
              </Button>
            }
          >
            Friends are tied to your Minecraft account, so KØRA needs to know who you are.
          </Empty>
        </div>
      ) : problem?.kind === "notOwned" ? (
        <div className="glass">
          <Empty icon={<Users />} title="Friends needs the full game">
            This account doesn't own Minecraft: Java Edition. Switch to one that does to add friends.
          </Empty>
        </div>
      ) : problem?.kind === "signIn" ? (
        <div className="glass">
          <Empty
            icon={<LogIn />}
            title="Sign in again to see your friends"
            action={
              <Button variant="primary" icon={<LogIn />} onClick={() => setDialogs({ signIn: true })}>
                Sign in with Microsoft
              </Button>
            }
          >
            {problem.message}
          </Empty>
        </div>
      ) : problem && !view.loaded ? (
        <div className="glass">
          <Empty
            icon={<CloudOff />}
            title={problem.kind === "offline" ? "Can't reach KØRA right now" : "Couldn't load your friends"}
            action={
              <Button icon={<RefreshCw />} loading={refreshing} onClick={refresh}>
                Try again
              </Button>
            }
          >
            {problem.kind === "offline" ? "Check your internet connection. KØRA keeps trying in the background." : problem.message}
          </Empty>
        </div>
      ) : !view.loaded ? (
        <Loading />
      ) : (
        <>
          {problem && (
            <Notice tone="warning">
              {problem.kind === "offline" ? "Can't reach KØRA right now, so you can't see who's on. It keeps trying in the background." : problem.message}
            </Notice>
          )}
          {settings && !settings.friendsOnline && (
            <Notice>
              You're hidden: friends don't see when you're on or what you play.{" "}
              <a
                href="#"
                onClick={(e) => {
                  e.preventDefault();
                  updateSettings({ friendsOnline: true });
                }}
              >
                Show me to friends
              </a>
            </Notice>
          )}

          {view.incoming.length > 0 && (
            <Section title="Friend requests" count={view.incoming.length}>
              {view.incoming.map((p) => (
                <Row key={p.uuid} who={p} text={`Asked ${relativeTime(p.created).toLowerCase()}`}>
                  {menu([{ label: "Block", icon: <Ban />, danger: true, onSelect: () => setAsking({ what: "block", who: p }) }])}
                  <Button size="sm" variant="ghost" disabled={busy === p.uuid} onClick={() => decline(p)}>
                    Decline
                  </Button>
                  <Button size="sm" variant="primary" icon={<Check />} disabled={busy === p.uuid} onClick={() => accept(p)}>
                    Accept
                  </Button>
                </Row>
              ))}
            </Section>
          )}

          {nobody && (
            <div className="glass">
              <Empty
                icon={<UserPlus />}
                title="No friends here yet"
                action={
                  <Button variant="primary" icon={<Plus />} onClick={() => setAdding(true)}>
                    Add friend
                  </Button>
                }
              >
                Add someone by their Minecraft name. Once they accept, you see when they're on, what they're playing, and can join their server.
              </Empty>
            </div>
          )}

          {online.length > 0 && (
            <Section title="Online" count={online.length} live>
              {online.map((f) => (
                <Row key={f.uuid} who={f} badge={f.badge} icon={PLACE_ICON[f.status!.state]} text={doing(f.status!)} detail={details(f.status!)} playing={f.status!.state !== "launcher"}>
                  {menu(actions(f))}
                  {f.status!.server && (
                    <Button size="sm" variant="primary" icon={<Play />} loading={busy === f.uuid} aria-label={`Join ${f.name}`} onClick={() => join(f)}>
                      Join
                    </Button>
                  )}
                </Row>
              ))}
            </Section>
          )}

          {offline.length > 0 && (
            <Section title={live ? "Offline" : "Friends"} count={offline.length} small>
              {offline.map((f) => (
                <Row key={f.uuid} who={f} badge={f.badge} off>
                  {menu(actions(f))}
                </Row>
              ))}
            </Section>
          )}

          {view.outgoing.length > 0 && (
            <Section title="Sent requests" count={view.outgoing.length} small>
              {view.outgoing.map((p) => (
                <Row key={p.uuid} who={p} text={`Sent ${relativeTime(p.created).toLowerCase()}`}>
                  <Button size="sm" variant="ghost" icon={<X />} disabled={busy === p.uuid} onClick={() => cancel(p)}>
                    Cancel
                  </Button>
                </Row>
              ))}
            </Section>
          )}

          {view.blocked.length > 0 && (
            <div className="friends-blocked">
              <button className="friends-blocked-toggle" aria-expanded={showBlocked} onClick={() => setShowBlocked((v) => !v)}>
                {showBlocked ? <EyeOff /> : <Eye />}
                {showBlocked ? "Hide" : "Show"} {view.blocked.length} blocked player{view.blocked.length === 1 ? "" : "s"}
              </button>
              <AnimatePresence initial={false}>
                {showBlocked && (
                  <motion.div
                    className="friends-blocked-list"
                    initial={{ opacity: 0, height: 0 }}
                    animate={{ opacity: 1, height: "auto" }}
                    exit={{ opacity: 0, height: 0 }}
                    transition={{ type: "spring", stiffness: 300, damping: 34 }}
                  >
                    {view.blocked.map((p) => (
                      <Row key={p.uuid} who={p} off>
                        <Button size="sm" variant="ghost" disabled={busy === p.uuid} onClick={() => unblock(p)}>
                          Unblock
                        </Button>
                      </Row>
                    ))}
                  </motion.div>
                )}
              </AnimatePresence>
            </div>
          )}
        </>
      )}

      <AddDialog open={adding} onClose={closeAdd} />
      <JoinDialog plan={plan} onClose={closePlan} onJoin={start} />
      <ConfirmDialog
        open={!!asking}
        danger
        icon={asking?.what === "block" ? <Ban /> : <UserMinus />}
        title={asking?.what === "block" ? `Block ${asking.who.name}?` : `Remove ${asking?.who.name}?`}
        description={
          asking?.what === "block"
            ? "They stop seeing your status and can't send you friend requests. They aren't told. You can unblock them at the bottom of this page."
            : "You won't see each other's status anymore. They aren't told, and you can add them again later."
        }
        confirmLabel={asking?.what === "block" ? "Block" : "Remove"}
        busy={!!asking && busy === asking.who.uuid}
        onClose={closeAsk}
        onConfirm={() => {
          if (!asking) return;
          const { what, who } = asking;
          run(who.uuid, () => (what === "block" ? api.setFriendBlocked(who.uuid, true) : api.removeFriend(who.uuid)), `Couldn't ${what} ${who.name}`, closeAsk);
        }}
      />
    </div>
  );
}

function Loading() {
  return (
    <div className="glass panel friends-panel">
      <div className="friends-grid">
        {[0, 1, 2, 3].map((i) => (
          <div key={i} className="friend-row glass-inset">
            <Skeleton w={44} h={44} r={12} />
            <div className="grow col" style={{ gap: 8 }}>
              <Skeleton w="45%" h={13} />
              <Skeleton w="70%" h={11} />
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}

function Section({ title, count, live, small, children }: { title: string; count: number; live?: boolean; small?: boolean; children: ReactNode }) {
  return (
    <section className="glass panel friends-panel">
      <h2 className="friends-title">
        {live && <span className="friends-dot" />}
        {title}
        <span className="friends-count t-num">{count}</span>
      </h2>
      <div className={small ? "friends-grid friends-grid--small" : "friends-grid"}>{children}</div>
    </section>
  );
}

function Row({
  who,
  badge,
  icon,
  text,
  detail,
  playing,
  off,
  children,
}: {
  who: { uuid: string; name: string };
  badge?: string | null;
  icon?: ReactNode;
  text?: string;
  detail?: string;
  playing?: boolean;
  off?: boolean;
  children?: ReactNode;
}) {
  return (
    <div className={`friend-row glass-inset${playing ? " friend-row--playing" : ""}${off ? " friend-row--off" : ""}`}>
      <FriendHead uuid={who.uuid} size={off || !detail ? 34 : 44} />
      <div className="grow friend-text">
        <div className="friend-name">
          <span className="truncate selectable" title={who.name}>
            {who.name}
          </span>
          {badge && <FriendBadge badge={badge} />}
        </div>
        {text && (
          <div className="friend-doing">
            {icon}
            <span className="truncate" title={text}>
              {text}
            </span>
          </div>
        )}
        {detail && <div className="friend-detail truncate">{detail}</div>}
      </div>
      {children}
    </div>
  );
}

function AddDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const setDialogs = useDialogs((s) => s.set);
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    setName("");
    setError(null);
  }, [open]);

  const send = async () => {
    if (!name.trim() || busy) return;
    setBusy(true);
    setError(null);
    try {
      const added = await api.addFriend(name.trim());
      if (added.accepted) toast.success(`You and ${added.name} are friends now`, "They had already asked you.");
      else toast.success(`Request sent to ${added.name}`, "They see it the next time they open KØRA.");
      onClose();
    } catch (e) {
      const { code, message } = parseError(e);
      setError(message);
      if (code === "SIGN_IN_AGAIN") setDialogs({ signIn: true });
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal
      open={open}
      onClose={onClose}
      icon={<UserPlus />}
      title="Add a friend"
      description="They get a request and choose whether to accept."
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button variant="primary" loading={busy} disabled={!name.trim()} onClick={send}>
            Send request
          </Button>
        </>
      }
    >
      <div className="col" style={{ gap: 14 }}>
        <div className="col">
          <span className="t-label">Minecraft name</span>
          <TextInput value={name} onChange={setName} placeholder="Steve" maxLength={16} icon={<Users />} autoFocus onKeyDown={(e) => e.key === "Enter" && send()} />
        </div>
        {error && <Notice tone="danger">{error}</Notice>}
      </div>
    </Modal>
  );
}

function JoinDialog({ plan, onClose, onJoin }: { plan: JoinPlan | null; onClose: () => void; onJoin: (plan: JoinPlan, instanceId: string) => void }) {
  const instances = useInstances((s) => s.instances);
  const setDialogs = useDialogs((s) => s.set);
  const [picked, setPicked] = useState<string | null>(null);
  useEffect(() => setPicked(null), [plan]);
  const chosen = picked ?? instances[0]?.id ?? null;
  const where = plan?.serverName ?? plan?.server;
  const version = plan?.version;

  return (
    <Modal
      open={!!plan}
      onClose={onClose}
      icon={<Server />}
      title={version ? `You don't have a ${version} instance` : "Pick an instance"}
      description={
        version
          ? `${plan?.name} is on ${where} with Minecraft ${version}. ${instances.length ? "Make an instance for it, or join with one you have." : "Make an instance for it, then join again."}`
          : `KØRA doesn't know which Minecraft version ${plan?.name} is playing on ${where}.`
      }
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button
            icon={<Plus />}
            variant={instances.length ? "default" : "primary"}
            onClick={() => {
              onClose();
              setDialogs({ createInstance: version ? { gameVersion: version } : true });
            }}
          >
            New instance
          </Button>
          {instances.length > 0 && (
            <Button
              variant="primary"
              icon={<Play />}
              disabled={!chosen}
              onClick={() => {
                if (!plan || !chosen) return;
                onClose();
                onJoin(plan, chosen);
              }}
            >
              Join
            </Button>
          )}
        </>
      }
    >
      {instances.length > 0 && (
        <div className="col" style={{ gap: 14 }}>
          <div className="col">
            <span className="t-label">Join with</span>
            <Select
              value={chosen}
              onChange={setPicked}
              width="100%"
              options={instances.map((i) => ({ value: i.id, label: i.name, description: `${i.gameVersion} · ${LOADER_LABEL[i.loader]}` }))}
              renderValue={(o) => (
                <span className="row" style={{ gap: 8 }}>
                  <InstanceIcon icon={instances.find((i) => i.id === o.value)?.icon ?? "grass"} size={20} />
                  <span className="truncate">{o.label}</span>
                  <span className="t-faint">{instances.find((i) => i.id === o.value)?.gameVersion}</span>
                </span>
              )}
            />
          </div>
          <Notice>Many servers only let in certain versions, so another one may be turned away.</Notice>
        </div>
      )}
    </Modal>
  );
}
