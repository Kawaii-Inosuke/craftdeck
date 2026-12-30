// Makes the `ai` folder an installed SketchDeck carries: what connects AI apps (Claude, Codex, Cursor, ...) to the
// open window, with its own Node and Python, so a designer installs nothing else.
//
//   node packaging/ai-bridge.mjs --platform win32-x64|darwin-arm64 --out <folder>
//
//   ai/canvas-mcp/        the MCP server, its packages, the design skills and the client guides
//   ai/design-copilot/    the script agents (photos, icons, review)
//   ai/runtime-<number>/  Node, Python and Python packages. The number changes with their versions: an update never
//                         replaces a runtime an AI app is running (packaging/windows/lumen.iss).
//
// Needs npm and uv (0.13). Every download is checked: Node against the checksum below, Python by uv, the npm and
// Python packages against their lock files. Works for either platform on any computer.
import { execFileSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const NODE = "22.21.1";
const PYTHON = "3.12.15";
// Only what design-copilot imports. The PDF package lists more (AI models of 100s of MB) that it never uses.
const PACKAGES = ["numpy", "pillow", "pymupdf", "pyyaml"];
const PLATFORMS = {
  "win32-x64": {
    node: { file: "win-x64/node.exe", sha256: "471961cb355311c9a9dd8ba417eca8269ead32a2231653084112554cda52e8b3" },
    python: "windows-x86_64-none", wheels: "x86_64-pc-windows-msvc",
  },
  "darwin-arm64": {
    node: { file: `node-v${NODE}-darwin-arm64.tar.gz`, sha256: "c170d6554fba83d41d25a76cdbad85487c077e51fa73519e41ac885aa429d8af" },
    python: "macos-aarch64-none", wheels: "aarch64-apple-darwin",
  },
};

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const arg = (name) => { const i = process.argv.indexOf(`--${name}`); return i > 0 ? process.argv[i + 1] : undefined; };
const target = PLATFORMS[arg("platform")];
const out = arg("out") && path.resolve(arg("out"));
if (!target || !out) throw new Error(`usage: ai-bridge.mjs --platform ${Object.keys(PLATFORMS).join("|")} --out <folder>`);
if (fs.existsSync(out) && fs.readdirSync(out).length) throw new Error(`${out} isn't empty`);
const windows = process.platform === "win32";
const run = (cmd, args, opts = {}) => execFileSync(cmd, args, { stdio: ["ignore", "pipe", "inherit"], encoding: "utf8", maxBuffer: 1 << 28, ...opts });
/** Downloads drop now and then: up to eight tries. */
async function retry(what, fn) {
  for (let i = 1; ; i++) {
    try { return await fn(); } catch (e) {
      if (i === 8) throw e;
      console.log(`ai-bridge: ${what} didn't work (${e.message.split("\n")[0].slice(0, 120)}), trying again`);
      await new Promise((r) => setTimeout(r, 5000 * i));
    }
  }
}
const uv = (...args) => run(process.env.UV || "uv", args);
const copy = (from, to, filter) => fs.cpSync(path.join(REPO, from), path.join(out, to), { recursive: true, filter });
const remove = (...p) => fs.rmSync(path.join(...p), { recursive: true, force: true });
const step = (s) => console.log(`ai-bridge: ${s}`);

step("server, skills and client guides");
for (const p of ["src", "skills", "design-systems", "package.json", "package-lock.json"]) copy(`canvas-mcp/${p}`, `canvas-mcp/${p}`);
const npm = ["ci", "--omit=dev", "--ignore-scripts", "--no-audit", "--no-fund"];
await retry("npm", () => run(windows ? "npm.cmd" : "npm", npm, { cwd: path.join(out, "canvas-mcp"), shell: windows }));
// Type descriptions and source maps are for people writing code.
const modules = path.join(out, "canvas-mcp", "node_modules");
for (const f of fs.readdirSync(modules, { recursive: true })) if (/\.(map|d\.[cm]?ts)$/.test(f)) remove(modules, f);
copy("design-copilot/src", "design-copilot/src", (f) => !f.includes("__pycache__"));
copy("design-copilot/pyproject.toml", "design-copilot/pyproject.toml");

const lock = uv("export", "--project", path.join(REPO, "design-copilot"), "--frozen", "--no-dev", "--no-emit-project", "--no-header", "--no-annotate");
// One entry: "name==version \" and its "--hash" lines.
const entries = lock.split(/\r?\n(?=[a-z0-9])/i).filter((e) => PACKAGES.includes(e.split("==")[0].trim().toLowerCase()));
if (entries.length !== PACKAGES.length) throw new Error(`packages missing from uv.lock: found ${entries.length} of ${PACKAGES.length}`);
const versions = entries.map((e) => e.split(/[\s\\;]/)[0]);
const number = crypto.createHash("sha256").update(JSON.stringify([NODE, PYTHON, versions, 1])).digest("hex").slice(0, 8);
const runtime = path.join(out, `runtime-${number}`);
const work = path.join(out, "work");
fs.mkdirSync(runtime, { recursive: true });
fs.mkdirSync(work, { recursive: true });

step(`Node ${NODE}`);
const download = path.join(work, "node.download");
// curl goes on where a dropped download stopped.
await retry("the Node download", () => run("curl", ["-fsSL", "--connect-timeout", "30", "--speed-limit", "1000", "--speed-time", "60", "-C", "-", "-o", download,
  `https://nodejs.org/dist/v${NODE}/${target.node.file}`]));
const bytes = fs.readFileSync(download);
const sum = crypto.createHash("sha256").update(bytes).digest("hex");
if (sum !== target.node.sha256) throw new Error(`Node doesn't match its checksum (${sum})`);
if (target.node.file.endsWith(".exe")) {
  fs.writeFileSync(path.join(runtime, "node.exe"), bytes);
} else {
  fs.writeFileSync(path.join(work, "node.tgz"), bytes);
  const inside = `${path.basename(target.node.file, ".tar.gz")}/bin/node`;
  run("tar", ["-xzf", "node.tgz", inside], { cwd: work });
  fs.renameSync(path.join(work, inside), path.join(runtime, "node"));
  fs.chmodSync(path.join(runtime, "node"), 0o755);
}

step(`Python ${PYTHON}`);
const key = `cpython-${PYTHON}-${target.python}`;
await retry("the Python download", () => uv("python", "install", key, "--install-dir", path.join(work, "python"), "--no-bin", ...(windows ? ["--no-registry"] : [])));
const python = path.join(runtime, "python");
fs.renameSync(path.join(work, "python", key), python);
// Parts for building things and drawing windows, never used here.
const lib = target.python.startsWith("windows") ? path.join(python, "Lib") : path.join(python, "lib", "python3.12");
for (const p of ["test", "idlelib", "tkinter", "turtledemo", "ensurepip", "lib2to3", "site-packages", "EXTERNALLY-MANAGED"]) remove(lib, p);
for (const p of ["include", "libs", "tcl", "share", "Scripts"]) remove(python, p);
const libraries = path.join(python, target.python.startsWith("windows") ? "DLLs" : "lib");
for (const f of fs.readdirSync(libraries)) if (/^(tcl|tk|itcl|thread\d|_tkinter|libtcl|libtk|pkgconfig)/i.test(f)) remove(libraries, f);
if (!target.python.startsWith("windows")) {
  for (const f of fs.readdirSync(path.join(python, "bin"))) if (f !== "python3.12") remove(python, "bin", f);
}

step(`Python packages: ${versions.join(", ")}`);
const wanted = path.join(work, "requirements.txt");
fs.writeFileSync(wanted, entries.join("\n") + "\n");
const site = path.join(runtime, "site");
await retry("the Python packages", () => uv("pip", "install", "--target", site, "--python-platform", target.wheels, "--python-version", "3.12", "--no-deps", "--only-binary", ":all:",
  "--require-hashes", "--link-mode", "copy", "-r", wanted));
for (const p of ["bin", "Scripts", "numpy/tests", "numpy/_core/tests", "numpy/_core/include", "numpy/_core/lib", "numpy/f2py", "pymupdf/mupdf-devel", "pymupdf/layout"]) remove(site, p);
remove(work);

// The package made on its own kind of computer is tried out. (The Mac one is made on an Intel Mac, which can't run it.)
if (arg("platform") === `${process.platform}-${process.arch}`) {
  step("trying it out");
  const env = { ...process.env, PYTHONPATH: [path.join(out, "design-copilot", "src"), site].join(path.delimiter), PYTHONDONTWRITEBYTECODE: "1", PYTHONNOUSERSITE: "1" };
  const exe = windows ? path.join(python, "python.exe") : path.join(python, "bin", "python3.12");
  const logo = path.join(out, "canvas-mcp", "design-systems", "aptiva", "assets", "logo-on-light.svg");
  run(exe, ["-c", "import sys, ssl; from design_copilot import server, assets; assert assets._svg_png(sys.argv[1], 200).getvalue()", logo], { env });
  run(path.join(runtime, windows ? "node.exe" : "node"), ["--input-type=module", "-e", 'await import("@modelcontextprotocol/sdk/server/mcp.js"); await import("yaml"); await import("zod")'],
    { cwd: path.join(out, "canvas-mcp") });
}

const size = (d) => fs.readdirSync(d, { withFileTypes: true }).reduce((n, e) => n + (e.isDirectory() ? size(path.join(d, e.name)) : fs.lstatSync(path.join(d, e.name)).size), 0);
for (const d of fs.readdirSync(out)) step(`${d}: ${(size(path.join(out, d)) / 1e6).toFixed(0)} MB`);
