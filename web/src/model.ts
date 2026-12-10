// Shape of `eqloom dump` output (docs/SPEC.md §8).

export interface ENodeJson {
  op: string;
  children: number[];
}

export interface EClassJson {
  id: number;
  nodes: ENodeJson[];
}

export interface DumpJson {
  workload: "arith" | "circuit" | "tensor";
  root: number;
  classCount: number;
  nodeCount: number;
  classes: EClassJson[];
}

export function parseDump(text: string): DumpJson {
  const raw: unknown = JSON.parse(text);
  if (typeof raw !== "object" || raw === null) throw new Error("dump is not an object");
  const d = raw as Partial<DumpJson>;
  if (!Array.isArray(d.classes) || typeof d.root !== "number" || typeof d.workload !== "string") {
    throw new Error("dump is missing workload, root or classes");
  }
  for (const c of d.classes) {
    if (typeof c.id !== "number" || !Array.isArray(c.nodes)) throw new Error("malformed class entry");
  }
  return d as DumpJson;
}
