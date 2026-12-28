// Design skills that come with the app: ../skills/<name>.md (front matter: name, description, when, order).
// Claude sees the list as soon as it connects and reads the ones it needs with read_skill; nothing to install.
// Written for this app from open skills; sources and licences: ../skills/CREDITS.txt
import fs from "node:fs";
import path from "node:path";
import YAML from "yaml";
import { ROOT } from "./app.js";

export const SKILLS_DIR = path.join(ROOT, "skills");

function load() {
  if (!fs.existsSync(SKILLS_DIR)) return [];
  const out = [];
  for (const f of fs.readdirSync(SKILLS_DIR).filter((x) => x.endsWith(".md"))) {
    try {
      const m = fs.readFileSync(path.join(SKILLS_DIR, f), "utf8").match(/^---\r?\n([\s\S]*?)\r?\n---\r?\n?([\s\S]*)$/);
      const meta = YAML.parse(m[1]);
      out.push({ name: meta.name, description: meta.description, when: meta.when, order: meta.order ?? 99, body: m[2].trim() });
    } catch (e) { console.error(`skill ${f} skipped: ${e.message}`); } // one bad file must not stop the server
  }
  return out.sort((a, b) => a.order - b.order);
}

export const SKILLS = load();

/** One line per skill, for the instructions and the tool description. */
export const catalogue = () => SKILLS.map((s) => `- ${s.name}: ${s.description}. Read when: ${s.when}`).join("\n");

const key = (n) => String(n).toLowerCase().replace(/\.md$/, "").replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");

export function read(names) {
  return names.map((n) => {
    const s = SKILLS.find((x) => x.name === key(n));
    if (!s) throw new Error(`no skill "${n}" (have: ${SKILLS.map((x) => x.name).join(", ")})`);
    return s;
  });
}
