import { useState } from "react";
import { fileSrc } from "../../lib/format";
import type { ContentItem } from "../../lib/types";

export function ContentIcon({ item }: { item: Pick<ContentItem, "iconUrl" | "localIcon" | "title"> }) {
  const src = item.iconUrl ?? fileSrc(item.localIcon);
  const [failed, setFailed] = useState(false);
  if (src && !failed) return <img className="content-icon" src={src} alt="" loading="lazy" onError={() => setFailed(true)} />;
  return <div className="content-icon content-icon--empty">{item.title.slice(0, 1).toUpperCase()}</div>;
}
