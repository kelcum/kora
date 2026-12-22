import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { create } from "zustand";
import { api, errorMessage } from "./api";
import { formatDuration, listNames } from "./format";
import type { Account, FriendNews, FriendsView, GameExit, LogLine, Memory, Settings, TaskSnapshot } from "./types";
import { toast, useAccounts, useDialogs, useFriends, useInstances, useLogs, useNav, useSettings, useTasks, useToasts } from "./store";

export const useContentVersion = create<{ v: number; bump: () => void }>((set) => ({
  v: 0,
  bump: () => set((s) => ({ v: s.v + 1 })),
}));

export const useMemoryVersion = create<{ v: number; bump: () => void }>((set) => ({
  v: 0,
  bump: () => set((s) => ({ v: s.v + 1 })),
}));

const newMemories = new Map<string, Memory[]>();

const NOTIFY_KINDS = new Set(["install", "modpack", "content", "java", "export", "copy"]);

let minimized = false;
let focused = document.hasFocus();
let lastInput = Date.now();
const INACTIVE_MS = 60_000;

function updateIdle() {
  const gameRunning = Object.keys(useInstances.getState().running).length > 0;
  const inactive = Date.now() - lastInput > INACTIVE_MS;
  const idle = gameRunning || document.hidden || minimized || !focused || inactive;
  const value = String(idle);
  if (document.documentElement.dataset.idle !== value) document.documentElement.dataset.idle = value;
}

function trackActivity() {
  const onInput = () => {
    lastInput = Date.now();
    if (document.documentElement.dataset.idle === "true") updateIdle();
  };
  for (const ev of ["pointermove", "pointerdown", "keydown", "wheel"]) {
    window.addEventListener(ev, onInput, { passive: true });
  }
  window.addEventListener("focus", () => ((focused = true), onInput(), showCrashResults()));
  window.addEventListener("blur", () => ((focused = false), updateIdle()));
  window.setInterval(updateIdle, 5000);
}

async function refreshRunning() {
  useInstances.getState().setRunning(await api.runningInstances());
  updateIdle();
}

async function showCrashResults() {
  if (minimized || document.hidden || !document.hasFocus()) return;
  for (const r of await api.takeCrashResults().catch(() => [])) {
    const names = r.mods.map((m) => m.title);
    const them = names.length > 1;
    useToasts.getState().push({
      kind: "success",
      title: `${r.instanceName} works without ${listNames(r.cosmetics ? [...names, "KØRA cosmetics"] : names)}`,
      body: names.length === 0 ? "They come back the next time you play." : `So ${them ? "one of them was" : "that was"} the problem.`,
      action:
        names.length === 0
          ? undefined
          : {
              label: them ? "Turn them back on" : "Turn it back on",
              run: () =>
                api
                  .turnOnMods(
                    r.instanceId,
                    r.mods.map((m) => m.key),
                  )
                  .then(() => toast.info(`${listNames(names)} ${them ? "are" : "is"} on again`))
                  .catch((e) => toast.error("Couldn't turn it back on", errorMessage(e))),
            },
    });
  }
}

let wired = false;

export async function wireEvents() {
  if (wired) return;
  wired = true;

  document.addEventListener("visibilitychange", updateIdle);
  trackActivity();
  const win = getCurrentWindow();
  win.onResized(async () => {
    minimized = await win.isMinimized().catch(() => false);
    updateIdle();
    showCrashResults();
  });

  await listen<TaskSnapshot>("task://update", ({ payload: t }) => {
    useTasks.getState().upsert(t);
    const notify = useSettings.getState().settings?.notifications.downloads ?? true;
    if (t.state === "done") {
      if (["install", "modpack", "content", "copy"].includes(t.kind)) useInstances.getState().refresh();
      if (notify && NOTIFY_KINDS.has(t.kind)) toast.success(doneTitle(t));
      window.setTimeout(() => useTasks.getState().dismiss(t.id), 6000);
    } else if (t.state === "failed" && t.kind !== "launch") {
      toast.error(`${t.title} failed`, t.error ?? undefined);
    } else if (t.state === "cancelled") {
      window.setTimeout(() => useTasks.getState().dismiss(t.id), 2500);
    }
  });

  await listen<{ instanceId: string; lines: LogLine[] }>("game://log", ({ payload }) => {
    useLogs.getState().append(payload.instanceId, payload.lines);
  });

  await listen<{ instanceId: string }>("game://started", ({ payload }) => {
    useLogs.getState().clear(payload.instanceId);
    refreshRunning();
    useInstances.getState().refresh();
  });

  await listen<GameExit>("game://exited", ({ payload }) => {
    refreshRunning();
    useInstances.getState().refresh();
    const s = useSettings.getState().settings;
    const made = newMemories.get(payload.instanceId) ?? [];
    newMemories.delete(payload.instanceId);
    showCrashResults();
    if (payload.crashed) {
      if (s?.notifications.crashes ?? true) useDialogs.getState().set({ crash: payload });
    } else if (made.length > 0) {
      useToasts.getState().push({
        kind: "success",
        title: made.length === 1 ? "A new memory" : `${made.length} new memories`,
        body: made.length === 1 ? made[0].title : `${made[0].title} and ${made.length - 1} more`,
        action: { label: "View", run: () => useNav.getState().navigate("memories") },
      });
    } else if (!payload.killed && payload.playedSecs > 60) {
      toast.info("Thanks for playing", `Session length: ${formatDuration(payload.playedSecs)}`);
    }
  });

  await listen<Account>("auth://success", async ({ payload }) => {
    await useAccounts.getState().refresh();
    await useSettings.getState().load();
    useDialogs.getState().set({ signIn: false });
    toast.success(`Signed in as ${payload.name}`, payload.ownsGame ? undefined : "This account doesn't own Java Edition — you can play the demo.");
  });

  await listen<{ view: FriendsView; news: FriendNews[] }>("friends://changed", ({ payload }) => {
    useFriends.getState().set(payload.view);
    tellFriendNews(payload.news);
  });
  await listen<{ instanceId: string }>("content://changed", () => useContentVersion.getState().bump());
  await listen<Memory>("memory://added", ({ payload }) => {
    newMemories.set(payload.instanceId, [...(newMemories.get(payload.instanceId) ?? []), payload]);
    useMemoryVersion.getState().bump();
  });
  await listen<Memory>("memory://updated", () => useMemoryVersion.getState().bump());
  await listen("crash://worked", showCrashResults);
  await listen("instances://changed", () => useInstances.getState().refresh());
  await listen<Settings>("settings://changed", ({ payload }) => useSettings.getState().external(payload));

  useFriends.getState().set(await api.friendsView());
  await refreshRunning();
  showCrashResults();
  for (const t of await api.listTasks()) useTasks.getState().upsert(t);
}

function tellFriendNews(news: FriendNews[]) {
  const asked = news.filter((n) => n.kind === "request");
  const accepted = news.filter((n) => n.kind === "accepted");
  const names = (list: FriendNews[]) => (list.length > 2 ? `${list[0].name} and ${list.length - 1} others` : list.map((n) => n.name).join(" and "));
  const action = { label: "View", run: () => useNav.getState().navigate("friends") };
  if (asked.length) {
    useToasts.getState().push({
      kind: "info",
      title: asked.length === 1 ? "New friend request" : `${asked.length} new friend requests`,
      body: `${names(asked)} ${asked.length === 1 ? "wants" : "want"} to be friends.`,
      action,
    });
  }
  if (accepted.length) {
    useToasts.getState().push({
      kind: "success",
      title: `${names(accepted)} accepted your friend request`,
      body: "You can see when they're on and join their server.",
      action,
    });
  }
}

function doneTitle(t: TaskSnapshot): string {
  if (t.kind === "install") return t.title.replace(/^Installing/, "Installed").replace(/^Repairing/, "Repaired");
  if (t.kind === "modpack") return t.title.replace(/^(Installing|Importing)/, "Ready:");
  if (t.kind === "content") return t.title.replace(/^Installing/, "Installed");
  if (t.kind === "backup") return "Backup saved";
  if (t.kind === "export") return "Modpack exported";
  if (t.kind === "copy") return t.title.startsWith("Importing") ? t.title.replace(/^Importing/, "Imported") : "Instance duplicated";
  return `${t.title} — done`;
}
