// An installed copy, as a designer has it: the person opens the app, clicks Connect in the Agent panel, and an AI app
// then designs in that same window with the Node and Python that came with the app. Uses a made-up home folder, so
// nothing on this computer's own AI apps changes.
//   node test/installed-live.js <folder with lumen.exe and ai\> <empty work folder>
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";
import { spawn } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { Control } from "../src/control.js";

const [, , app, work] = process.argv.map((p) => path.resolve(p));
const PORT = 17979, token = crypto.randomBytes(32).toString("hex");
let failed = 0;
const check = (name, good, more = "") => { console.log(`${good ? "ok  " : "FAIL"} ${name}${good ? "" : `  ${more}`}`); if (!good) failed++; };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const home = path.join(work, "home"), data = path.join(home, "AppData", "Roaming");
for (const d of ["Claude", "Cursor", "Code/User"]) fs.mkdirSync(path.join(data, d), { recursive: true });
for (const d of [".codex", ".design-canvas"]) fs.mkdirSync(path.join(home, d), { recursive: true });
const claude = path.join(data, "Claude", "claude_desktop_config.json"), codex = path.join(home, ".codex", "config.toml");
fs.writeFileSync(claude, JSON.stringify({ theme: "dark", mcpServers: { other: { command: "x" } } }));
fs.writeFileSync(codex, 'model = "m"\n');
fs.writeFileSync(path.join(home, ".design-canvas", "control.json"), JSON.stringify({ token, port: PORT }));
const sys = process.env.SystemRoot;
const env = { ...process.env, USERPROFILE: home, HOME: home, APPDATA: data, LOCALAPPDATA: path.join(home, "AppData", "Local"),
  LUMEN_CONFIG_DIR: path.join(work, "settings"), PATH: `${sys}\\System32;${sys}` };
for (const k of Object.keys(env)) if (/^(DESIGN_|UV_|PYTHON|LUMEN_CONTROL)/.test(k)) delete env[k];

const exe = path.join(app, "lumen.exe");
const window1 = spawn(exe, ["--fresh"], { env, stdio: "ignore" });
const c = new Control({ port: PORT, token });
try {
  let up = false;
  for (let i = 0; i < 40 && !up; i++) { await sleep(700); try { await c.request("window.list", {}); up = true; } catch { c.close?.(); } }
  check("a window the person opened answers", up);

  // Home, with the Agent panel at the right: click the first Connect (Claude), then the next.
  // (A connected card is taller: the next button moves down.)
  await c.request("ui.set", { home: true });
  await sleep(6000);
  const shot = async (name) => {
    const s = await c.request("ui.screenshot", {});
    const b = s.png || s.data || s.base64;
    if (b) fs.writeFileSync(path.join(work, `${name}.png`), Buffer.from(b, "base64")); else console.log("screenshot:", Object.keys(s), s.path || "");
  };
  await shot("home");
  const size = (await c.request("ui.screenshot", {})), scale = Number(process.env.SCALE || 1.25);
  const click = async (x, y) => { for (const k of ["move", "down", "up"]) await c.request("ui.input", { events: [{ [k]: [x, y] }] }); await sleep(1500); };
  const x = size.width / scale - 55;
  for (const y of [138, 218]) { await click(x, y); }
  await shot("connected");
  const conf = JSON.parse(fs.readFileSync(claude, "utf8")), toml = fs.readFileSync(codex, "utf8"), entry = conf.mcpServers["design-canvas"];
  check("Connect wrote Claude's settings and kept the rest", entry && conf.theme === "dark" && conf.mcpServers.other?.command === "x", JSON.stringify(conf));
  check("...and Codex's", toml.startsWith('model = "m"') && toml.includes("[mcp_servers.design-canvas]"), toml);
  check("with a backup", fs.existsSync(`${claude}.bak`) && fs.existsSync(`${codex}.bak`));
  check("they run the Node that came with the app", entry?.command.startsWith(path.join(app, "ai", "runtime-")), entry?.command);

  // The AI app starts it, with nothing but Windows on the PATH.
  const start = async () => {
    const client = new Client({ name: "codex-mcp-client", version: "0" });
    await client.connect(new StdioClientTransport({ command: entry.command, args: entry.args, env, stderr: "inherit" }));
    const call = async (action, args = {}) => {
      const r = await client.callTool({ name: "design", arguments: { action, args } }, undefined, { timeout: 120_000 });
      return { bad: r.isError, text: r.content.filter((p) => p.type === "text").map((p) => p.text).join("\n"), images: r.content.filter((p) => p.type === "image") };
    };
    return { client, call };
  };
  let ai = await start();
  const step = async (name, action, args, good = () => true) => { const r = await ai.call(action, args); check(name, !r.bad && good(r), r.text.slice(0, 400)); return r; };
  await step("the client guides came along", "list_design_systems", {}, (r) => /aptiva/.test(r.text) && /fcc/.test(r.text));
  await step("the skills came along", "read_skill", { names: ["understand-the-brief"] });
  await step("the Python helper plans", "plan_design", { brief: "square post about a book fair" });
  await step("it finds icons", "find_icons", { query: "book" });
  await step("it draws", "create_design", { name: "Post", width: 1080, height: 1080, props: { fill: "#163D70" },
    children: [{ type: "text", name: "Headline", text: "Book fair", x: 90, y: 400, props: { fontSize: 120, textFills: "#FFFFFF" } }] }, (r) => r.images.length > 0);
  const list = await c.request("engine.execute", { command: "doc.list", params: {} });
  check("in the window that was open", list?.length > 0 || list?.docs?.length > 0 || list?.documents?.length > 0, JSON.stringify(list));
  await c.request("ui.set", { home: false, leftTab: "agent" });
  await sleep(1500);
  await shot("agent-tab");
  check("nothing was written into the app's folder", !fs.existsSync(path.join(app, "ai", "design-copilot", "cache")));

  // The window closed: the next request opens the app again.
  c.close?.(); window1.kill(); await sleep(2500);
  await step("a closed app is opened again", "current_file", {});
  await ai.client.close();
} finally {
  if (process.argv.includes("--stop")) window1.kill();
}
console.log(failed ? `${failed} FAILED` : "ALL PASSED");
process.exit(failed ? 1 : 0);
