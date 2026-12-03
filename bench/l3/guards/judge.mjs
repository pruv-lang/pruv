// LMAP-A output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one expected line per case on stdout.
// kinds.ts and guest-page-number.ts run as written (Node strips the types); the speech window rule and the
// message-box answer rule sit inside Electron/DOM code, so they are transcribed here with line citations (657ef63e).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const { guestPageNumberOf } = await import(pathToFileURL(join(lair, 'src/host/guest-page-number.ts')).href);
const { kindOf } = await import(pathToFileURL(join(lair, 'src/documents/kinds.ts')).href);

// src/speech/index.ts:29 and :72
const FAST_WINDOW_SAMPLES = 14 * 16_000;
const audioCtx = (fastWindow, byteLength) => (fastWindow && byteLength / 2 <= FAST_WINDOW_SAMPLES ? 750 : 0);

// src/dialog/message-box.ts:37-41 (answer latch), :79-91 (keydown), :73 (click), :94 (first focus), :105-106 (start).
// Each event reports what the page did: S<i> answer i sent, F<i> focus moved to i, H default prevented with no answer,
// P the browser keeps the key. `at` is the index of document.activeElement in nodes (-1 outside).
function dialog(buttons, defaultId, cancelId, events) {
  const count = Array.isArray(buttons) ? buttons.length : 0;
  if (count === 0) return 'none';
  const nodes = buttons.map((_, i) => i);
  let answered = false;
  let sent = null;
  const answer = index => { if (answered) return; answered = true; sent = index; };
  const first = nodes[defaultId] !== undefined ? defaultId : -1;
  const acts = [];
  for (const e of events) {
    sent = null;
    if (e.click) { answer(e.at); acts.push(sent === null ? 'H' : `S${sent}`); continue; }
    let prevented = false, focused = null;
    const event = { key: e.key, shiftKey: e.shift, isComposing: e.comp, preventDefault() { prevented = true; } };
    const activeIndex = e.at;
    (() => {
      if (event.key === 'Escape') { event.preventDefault(); answer(cancelId); return; }
      if (event.key === 'Tab' && nodes.length > 0) {
        const at = activeIndex;
        const next = event.shiftKey ? (at <= 0 ? nodes.length - 1 : at - 1) : (at < 0 || at === nodes.length - 1 ? 0 : at + 1);
        event.preventDefault();
        focused = nodes[next];
        return;
      }
      if ((event.key === 'Enter' || event.key === ' ') && !event.isComposing && activeIndex < 0) {
        event.preventDefault();
        answer(defaultId);
      }
    })();
    acts.push(sent !== null ? `S${sent}` : focused !== null ? `F${focused}` : prevented ? 'H' : 'P');
  }
  return `${first} ${acts.join(',')}`;
}

function jsValue(v) {
  switch (v.t) {
    case 'num': return v.v;
    case 'nan': return NaN;
    case 'inf': return v.neg ? -Infinity : Infinity;
    case 'neg0': return -0;
    case 'big': return Number(BigInt(v.v)); // integer-valued numbers past 2^53, as JSON.parse gives them
    case 'str': return v.v;
    case 'null': return null;
    case 'undef': return undefined;
    case 'bool': return v.v;
    default: throw new Error(`bad value ${JSON.stringify(v)}`);
  }
}

const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  if (c.p === 'G') { const r = guestPageNumberOf(jsValue(c.v)); out.push(r === undefined ? 'none' : String(r)); }
  else if (c.p === 'A') out.push(String(audioCtx(c.fw, c.bytes)));
  else if (c.p === 'K') out.push(kindOf(c.name));
  else if (c.p === 'D') out.push(dialog(Array(c.count).fill('b'), c.def, c.cancel, c.events));
  else throw new Error(`bad case ${c.p}`);
}
process.stdout.write(out.join('\n') + '\n');
