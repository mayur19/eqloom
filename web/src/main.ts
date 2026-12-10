import { parseDump, type DumpJson } from "./model.js";
import { layoutByDepth, type Placed } from "./layout.js";

const canvas = document.getElementById("view") as HTMLCanvasElement;
const detail = document.getElementById("detail") as HTMLElement;
const summary = document.getElementById("summary") as HTMLElement;
const fileInput = document.getElementById("file") as HTMLInputElement;

let dump: DumpJson | null = null;
let placed: Placed[] = [];

function draw(): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  canvas.width = canvas.clientWidth * devicePixelRatio;
  canvas.height = canvas.clientHeight * devicePixelRatio;
  ctx.scale(devicePixelRatio, devicePixelRatio);
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  if (!dump) return;
  const at = new Map(placed.map((p) => [p.id, p]));
  ctx.strokeStyle = "#bbb";
  for (const c of dump.classes) {
    const from = at.get(c.id);
    if (!from) continue;
    for (const n of c.nodes) {
      for (const ch of n.children) {
        const to = at.get(ch);
        if (!to) continue;
        ctx.beginPath();
        ctx.moveTo(from.x + from.w / 2, from.y + from.h);
        ctx.lineTo(to.x + to.w / 2, to.y);
        ctx.stroke();
      }
    }
  }
  ctx.font = "11px system-ui";
  for (const p of placed) {
    const c = dump.classes.find((k) => k.id === p.id);
    ctx.fillStyle = p.id === dump.root ? "#ffe7b3" : "#e6eefc";
    ctx.fillRect(p.x, p.y, p.w, p.h);
    ctx.strokeStyle = "#5577aa";
    ctx.strokeRect(p.x, p.y, p.w, p.h);
    ctx.fillStyle = "#222";
    const label = c ? c.nodes.map((n) => n.op).join(" | ") : String(p.id);
    ctx.fillText(label.slice(0, Math.floor(p.w / 6)), p.x + 3, p.y + 18);
  }
}

function showClass(id: number): void {
  const c = dump?.classes.find((k) => k.id === id);
  if (!c) return;
  detail.replaceChildren();
  const h = document.createElement("h3");
  h.textContent = `class ${c.id} (${c.nodes.length} nodes)`;
  detail.append(h);
  for (const n of c.nodes) {
    const p = document.createElement("p");
    const code = document.createElement("code");
    code.textContent = n.children.length ? `(${n.op} ${n.children.map((x) => "c" + x).join(" ")})` : n.op;
    p.append(code);
    detail.append(p);
  }
}

canvas.addEventListener("click", (ev) => {
  const r = canvas.getBoundingClientRect();
  const x = ev.clientX - r.left;
  const y = ev.clientY - r.top;
  const hit = placed.find((p) => x >= p.x && x <= p.x + p.w && y >= p.y && y <= p.y + p.h);
  if (hit) showClass(hit.id);
});

fileInput.addEventListener("change", async () => {
  const f = fileInput.files?.[0];
  if (!f) return;
  try {
    dump = parseDump(await f.text());
    placed = layoutByDepth(dump, canvas.clientWidth);
    const shown = dump.classes.length < dump.classCount ? ` (showing ${dump.classes.length})` : "";
    summary.textContent = `${dump.workload}: ${dump.classCount} classes, ${dump.nodeCount} nodes${shown}`;
    draw();
  } catch (e) {
    summary.textContent = `Could not read dump: ${(e as Error).message}`;
  }
});

window.addEventListener("resize", draw);
