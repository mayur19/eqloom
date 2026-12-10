// Class placement. Today: classes in rows by depth from the root, which
// is readable for a few hundred classes and useless beyond that.
// Layered layout with crossing reduction is EQ-702; clustering large
// graphs into expandable groups is EQ-704.

import type { DumpJson } from "./model.js";

export interface Placed {
  id: number;
  x: number;
  y: number;
  w: number;
  h: number;
}

export function layoutByDepth(d: DumpJson, width: number): Placed[] {
  const byId = new Map(d.classes.map((c) => [c.id, c]));
  const depth = new Map<number, number>([[d.root, 0]]);
  const queue = [d.root];
  while (queue.length > 0) {
    const id = queue.shift()!;
    const c = byId.get(id);
    if (!c) continue;
    for (const n of c.nodes) {
      for (const ch of n.children) {
        if (!depth.has(ch)) {
          depth.set(ch, depth.get(id)! + 1);
          queue.push(ch);
        }
      }
    }
  }
  const rows = new Map<number, number[]>();
  for (const c of d.classes) {
    const k = depth.get(c.id) ?? -1;
    if (!rows.has(k)) rows.set(k, []);
    rows.get(k)!.push(c.id);
  }
  const out: Placed[] = [];
  const keys = [...rows.keys()].sort((a, b) => a - b);
  keys.forEach((k, row) => {
    const ids = rows.get(k)!;
    const w = Math.max(24, Math.min(90, (width - 20) / ids.length - 6));
    ids.forEach((id, i) => out.push({ id, x: 10 + i * (w + 6), y: 10 + row * 50, w, h: 30 }));
  });
  return out;
}
