// LMAP-C / LMAP-ZR output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one expected line per case on stdout.
// The Lair files run as written at dc75b4738 (Node strips the types). run.py's copy adds `.ts` to relative imports and
// points process-id.ts's node:fs / node:child_process imports at shim.mjs, which hands back the case text instead of
// reading /proc or running ps/sysctl. process.platform is set per case so the OS branches run as on that OS.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const { listable } = await load('src/backend/workspace-scan.ts');
const { createPathMap } = await load('src/backend/project-relocate/map.ts');
const { readProcessStartId, readBootId } = await load('src/terminal/process-id.ts');

const setPlatform = value => Object.defineProperty(process, 'platform', { value, configurable: true });
const hex = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const opt = v => (v === null ? 'N' : 'S' + hex(v));

for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  let out;
  switch (c.p) {
    case 'L': setPlatform(c.win ? 'win32' : 'linux'); out = String(listable(c.name)); break;
    // map.ts reads node:path posix (the loading OS) and withinPath reads process.platform: linux, no NFC step.
    case 'M': setPlatform('linux'); out = hex(createPathMap(c.from, c.to)(c.path)); break;
    case 'S': setPlatform('linux'); globalThis.__shimText = c.text; out = opt(readProcessStartId(1)); break;
    case 'P': setPlatform('darwin'); globalThis.__shimText = c.text; out = opt(readProcessStartId(1)); break;
    case 'B': setPlatform('linux'); globalThis.__shimText = c.text; out = hex(readBootId()); break;
    case 'D': setPlatform('darwin'); globalThis.__shimText = c.text; out = hex(readBootId()); break;
    default: throw new Error(`bad case ${c.p}`);
  }
  process.stdout.write(out + '\n');
}
