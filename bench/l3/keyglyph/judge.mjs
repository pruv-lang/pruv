import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';
import { stripTypeScriptTypes } from 'node:module';

const [source, casesPath] = process.argv.slice(2);
const original = fs.readFileSync(source, 'utf8');
const pinnedLines = [
  "const MAC_KEY_GLYPHS: Record<string, string> = { Return: '↩', Enter: '↩', Up: '↑', Down: '↓', Left: '←', Right: '→', Tab: '⇥', Backspace: '⌫', Delete: '⌦', Escape: '⎋' };",
  "function formatParts(accelerator: string, mac: boolean): string {",
  "  const mods = new Set<'ctrl' | 'alt' | 'shift' | 'cmd'>();",
  "  let key = '';",
  "  for (const raw of accelerator.split('+')) {",
  "    const part = raw.trim();",
  "    const low = part.toLowerCase();",
  "    if (!part) continue;",
  "    if (low === 'commandorcontrol' || low === 'commandorctrl' || low === 'cmdorctrl' || low === 'cmdorcontrol') mods.add(mac ? 'cmd' : 'ctrl');",
  "    else if (low === 'command' || low === 'cmd' || low === 'super' || low === 'meta') mods.add('cmd');",
  "    else if (low === 'control' || low === 'ctrl') mods.add('ctrl');",
  "    else if (low === 'alt' || low === 'option') mods.add('alt');",
  "    else if (low === 'shift') mods.add('shift');",
  "    else key = part;",
  "  }",
  "  if (mac) {",
  "    const glyph = { ctrl: '⌃', alt: '⌥', shift: '⇧', cmd: '⌘' };",
  "    const shown = (['ctrl', 'alt', 'shift', 'cmd'] as const).filter(name => mods.has(name)).map(name => glyph[name]).join('');",
  "    return shown + (MAC_KEY_GLYPHS[key] ?? (key.length === 1 ? key.toUpperCase() : key));",
  "  }",
  "  const names = { ctrl: 'Ctrl', alt: 'Alt', shift: 'Shift', cmd: 'Super' };",
  "  const shown = (['ctrl', 'alt', 'shift', 'cmd'] as const).filter(name => mods.has(name)).map(name => names[name]);",
  "  return [...shown, key.length === 1 ? key.toUpperCase() : key].join('+');",
  "export function formatAccelerator(accelerator: string, platform: string): string {",
  "  return formatParts(accelerator, platform === 'darwin');",
  "export function formatKey(key: string, mac: boolean): string {",
  "  return formatParts(key, mac);",
  "export function formatKeys(keys: readonly string[], mac: boolean): string {",
  "  return keys.map(key => formatKey(key, mac)).join(' / ');"
];
for (const line of pinnedLines) {
  assert(original.split(/\r?\n/).includes(line), `Missing pinned line: ${line}`);
}
const ts = vm.runInNewContext(
  stripTypeScriptTypes(original.replace(/^export /gm, ''), { mode: 'strip' })
  + '\n({formatKey, formatAccelerator, formatKeys})'
);

const aliases = [
  ['control', 'ctrl'], ['alt', 'option'], ['shift'], ['command', 'cmd', 'super', 'meta'],
];
const either = /^(?:command|cmd)or(?:control|ctrl)$/i;
const glyphs = new Map([
  ['Return', '↩'], ['Enter', '↩'], ['Up', '↑'], ['Down', '↓'], ['Left', '←'],
  ['Right', '→'], ['Tab', '⇥'], ['Backspace', '⌫'], ['Delete', '⌦'], ['Escape', '⎋'],
]);
const prototypeKeys = new Set(Object.getOwnPropertyNames(Object.prototype));

function spec(accelerator, mac, kinds) {
  const modifiers = new Set();
  let key = '';
  for (const raw of accelerator.split('+')) {
    const part = raw.trim();
    if (!part) continue;
    const ascii = part.replace(/[A-Z]/g, c => c.toLowerCase());
    const index = either.test(ascii) ? (mac ? 3 : 0) : aliases.findIndex(names => names.includes(ascii));
    if (index < 0) key = part;
    else modifiers.add(index);
  }
  if (/^[^\x00-\x7f]$/u.test(key) && key.length === 1) kinds.add('Unicode');
  if (mac && prototypeKeys.has(key)) kinds.add('prototype');
  const prefix = (mac ? ['⌃', '⌥', '⇧', '⌘'] : ['Ctrl+', 'Alt+', 'Shift+', 'Super+'])
    .filter((_, i) => modifiers.has(i)).join('');
  const shown = /^[a-z]$/.test(key) ? key.toUpperCase() : key;
  return prefix + ((mac ? glyphs.get(key) : undefined) ?? shown);
}

const counts = { Unicode: 0, prototype: 0 };
let kdRows = 0;
for (const [entry, arg, mode] of JSON.parse(fs.readFileSync(casesPath, 'utf8'))) {
  const kinds = new Set();
  const mac = entry === 'formatAccelerator' ? mode === 'darwin' : mode;
  const expected = entry === 'formatKeys'
    ? arg.map(key => spec(key, mac, kinds)).join(' / ')
    : spec(arg, mac, kinds);
  const actual = ts[entry](arg, mode);
  if (!kinds.size) assert.equal(expected, actual, JSON.stringify([entry, arg, mode]));
  // Some single-unit keys already have the same casing in JS.
  if (actual !== expected) {
    kdRows++;
    for (const kind of kinds) counts[kind]++;
  }
  console.log(Buffer.from(kinds.size ? expected : actual, 'utf8').toString('hex') || '-');
}
console.error(`Lair 8bd72631: ${kdRows} KD rows (class coverage among differing rows: Unicode ${counts.Unicode}, prototype ${counts.prototype})`);
