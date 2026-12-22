import { useEffect, useState } from "react";
import { Logo } from "../../components/art/Logo";
import { PlayerHead } from "../../components/art/PlayerHead";
import { api } from "../../lib/api";

const sheets = import.meta.glob<string>("../../../mods/vitra-cosmetics/src/main/resources/assets/vitra/textures/font/badge_*.png", {
  eager: true,
  query: "?url",
  import: "default",
});
const SHEETS = Object.fromEntries(Object.entries(sheets).map(([path, url]) => [path.match(/badge_(\w+)\.png$/)![1], url]));
const FRAME_MS: Record<string, number> = { owner: 75 };

const heads = new Map<string, string | null>();

export function FriendHead({ uuid, size }: { uuid: string; size: number }) {
  const [src, setSrc] = useState(heads.get(uuid) ?? null);
  useEffect(() => {
    if (heads.has(uuid)) {
      setSrc(heads.get(uuid) ?? null);
      return;
    }
    let shown = true;
    api
      .friendHead(uuid)
      .then((head) => {
        if (head) heads.set(uuid, head);
        if (shown) setSrc(head);
      })
      .catch(() => {});
    return () => {
      shown = false;
    };
  }, [uuid]);
  return <PlayerHead src={src} size={size} radius={Math.round(size * 0.24)} />;
}

export function FriendBadge({ badge }: { badge: string }) {
  const sheet = SHEETS[badge];
  const label = badge === "owner" ? "Makes KØRA" : "On KØRA";
  if (!sheet) {
    return (
      <span className="friend-badge" role="img" aria-label={label} data-tip={label}>
        <Logo size={16} />
      </span>
    );
  }
  const ms = FRAME_MS[badge] ?? 110;
  return (
    <span className="friend-badge" role="img" aria-label={label} data-tip={label}>
      <i className={`friend-sheet friend-sheet--${badge}`} style={{ backgroundImage: `url(${sheet})`, animationDuration: `${ms * 4}ms, ${ms * 16}ms` }} />
    </span>
  );
}
