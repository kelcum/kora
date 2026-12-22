import type { LookKind } from "../../lib/types";
import { AURAS, auraThumb } from "./auras";
import { HATS, hatThumb } from "./hats";
import { WINGS, wingsThumb } from "./wings";

const LOOKS = {
  hat: { items: HATS, thumb: hatThumb },
  wings: { items: WINGS, thumb: wingsThumb },
  aura: { items: AURAS, thumb: auraThumb },
};

export async function lookThumb(kind: LookKind, id: string): Promise<string | undefined> {
  const def = LOOKS[kind].items.find((d) => d.id === id);
  return def && LOOKS[kind].thumb(def);
}
