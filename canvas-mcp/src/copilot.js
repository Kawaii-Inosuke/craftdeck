// design-copilot client: the script agents in ../design-copilot (planner, image/icon agents, colour grading,
// observer). No LLM and no API key. One Python worker is started on first use and kept warm (JSON lines).
import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { ROOT, STATE_DIR, findUp, runtimeDir } from "./app.js";

export const COPILOT_DIR = process.env.DESIGN_COPILOT_DIR || path.resolve(ROOT, "..", "design-copilot");
// Photos, icons and logs. An installed copy keeps them with the user: the app's own folder is replaced by updates.
const RUNTIME = runtimeDir();
const CACHE = process.env.DESIGN_COPILOT_CACHE || (RUNTIME ? path.join(STATE_DIR, "cache") : path.join(COPILOT_DIR, "cache"));
const KEEP_DAYS = 30;
let worker = null;
let seq = 0;
const pending = new Map();

function uvPath() {
  if (process.env.DESIGN_CANVAS_UV) return process.env.DESIGN_CANVAS_UV;
  return fs.existsSync("D:\\91Ninjas\\uv.exe") ? "D:\\91Ninjas\\uv.exe" : "uv";
}

/** Downloads not used for a month go, so the cache doesn't grow for ever. */
function trimCache() {
  const old = Date.now() - KEEP_DAYS * 86_400_000;
  for (const kind of ["images", "graded", "icons", "sheets"]) {
    const dir = path.join(CACHE, kind);
    let names = []; try { names = fs.readdirSync(dir); } catch {}
    for (const name of names) {
      try { const f = path.join(dir, name); const s = fs.statSync(f); if (s.isFile() && Math.max(s.mtimeMs, s.atimeMs) < old) fs.unlinkSync(f); } catch {}
    }
  }
}

/** The worker of an installed copy: its own Python and packages, nothing written into the app's folder. */
function startInstalled() {
  const win = process.platform === "win32";
  const python = win ? path.join(RUNTIME, "python", "python.exe") : path.join(RUNTIME, "python", "bin", "python3.12");
  const env = { ...process.env, PYTHONIOENCODING: "utf-8", PYTHONUTF8: "1", PYTHONNOUSERSITE: "1", DESIGN_COPILOT_CACHE: CACHE,
    PYTHONPATH: [path.join(COPILOT_DIR, "src"), path.join(RUNTIME, "site")].join(path.delimiter), PYTHONPYCACHEPREFIX: path.join(CACHE, "pycache") };
  delete env.PYTHONHOME;
  if (process.platform === "darwin" && fs.existsSync("/etc/ssl/cert.pem")) env.SSL_CERT_FILE ||= "/etc/ssl/cert.pem";
  fs.mkdirSync(CACHE, { recursive: true });
  trimCache();
  return spawn(python, ["-c", "from design_copilot import main; main()", "serve"], { cwd: CACHE, env, stdio: ["pipe", "pipe", "pipe"], windowsHide: true });
}

function startFromSource() {
  if (!fs.existsSync(path.join(COPILOT_DIR, "pyproject.toml"))) throw new Error(`design-copilot not found at ${COPILOT_DIR}`);
  const env = { ...process.env, PYTHONIOENCODING: "utf-8", PYTHONUTF8: "1" };
  const tc = findUp(".toolchain");
  if (tc) { env.UV_CACHE_DIR ||= path.join(tc, "uv-cache"); env.UV_PYTHON_INSTALL_DIR ||= path.join(tc, "uv-python"); }
  const tmp = findUp(".build-tmp");
  if (tmp) env.TEMP = env.TMP = tmp;
  return spawn(uvPath(), ["run", "--quiet", "design-copilot", "serve"], { cwd: COPILOT_DIR, env, stdio: ["pipe", "pipe", "pipe"], windowsHide: true });
}

function start() {
  const p = RUNTIME ? startInstalled() : startFromSource();
  p.on("error", (e) => {
    worker = null;
    for (const [, h] of pending) { clearTimeout(h.timer); h.reject(new Error(`copilot didn't start: ${e.message}`)); }
    pending.clear();
  });
  let buf = "";
  let errTail = "";
  p.stdout.setEncoding("utf8");
  p.stdout.on("data", (chunk) => {
    buf += chunk;
    let i;
    while ((i = buf.indexOf("\n")) >= 0) {
      const line = buf.slice(0, i); buf = buf.slice(i + 1);
      if (!line.trim()) continue;
      let msg; try { msg = JSON.parse(line); } catch { continue; }
      const h = pending.get(msg.id);
      if (!h) continue;
      pending.delete(msg.id); clearTimeout(h.timer);
      msg.error ? h.reject(new Error(`copilot: ${msg.error}`)) : h.resolve(msg.result);
    }
  });
  p.stderr.setEncoding("utf8");
  p.stderr.on("data", (d) => { errTail = (errTail + d).slice(-2000); });
  p.on("exit", (code) => {
    worker = null;
    for (const [, h] of pending) { clearTimeout(h.timer); h.reject(new Error(`copilot worker exited (${code}): ${errTail.trim().split("\n").slice(-3).join(" | ")}`)); }
    pending.clear();
  });
  return p;
}

/** Call a copilot method (see design-copilot/src/design_copilot/server.py METHODS). */
export function call(method, params = {}, { timeoutMs = 120_000 } = {}) {
  if (!worker) worker = start();
  const id = ++seq;
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => { pending.delete(id); reject(new Error(`copilot ${method} timed out`)); }, timeoutMs);
    pending.set(id, { resolve, reject, timer });
    worker.stdin.write(JSON.stringify({ id, method, params }) + "\n");
  });
}

export function stop() { if (worker) { worker.stdin.end(); worker = null; } }

// ── the observer's memory of what the LLM did this session ──────────────────────────────────────────
const LOG = path.join(CACHE, "session-log.jsonl");
export const session = { planned: new Set(), lastDesign: new Map(), images: new Map(), icons: new Map(), fetched: new Set(), copy: new Map(), nudged: new Set(),
  designs: new Map(), preparing: new Map() }; // designs: "doc:layer" → {ds, copy}; preparing: doc → client applied for the next design

export function log(event) {
  try {
    fs.mkdirSync(path.dirname(LOG), { recursive: true });
    fs.appendFileSync(LOG, JSON.stringify({ t: new Date().toISOString(), ...event }) + "\n");
  } catch {}
}

/** The review without the rules the user's own instructions override (their findings and fixes go). */
export function without(r, keep) {
  if (!keep?.length) return r;
  const findings = r.findings.filter((f) => !keep.includes(f.rule));
  return { ...r, findings, fix_commands: findings.flatMap((f) => f.fix || []), score: `${r.score}, not counting ${keep.join(", ")}` };
}

/** Compact observer report for a tool result: the score, the top findings, and the fixes. */
export function digest(r, max = 8) {
  return {
    observer: `${r.verdict} (score ${r.score}/100)`,
    findings: r.findings.slice(0, max).map((f) => `${f.severity.toUpperCase()} ${f.rule}${f.name ? ` [${f.name} #${f.node}]` : ""}: ${f.message}`),
    ...(r.findings.length > max ? { more: r.findings.length - max } : {}),
    ...(r.fix_commands.length ? { fix: `review_design {id: ${r.id}, fix: true} applies ${r.fix_commands.length} fix(es) in one undo step, or pass fix_commands to edit_design`, fix_commands: r.fix_commands } : {}),
  };
}
