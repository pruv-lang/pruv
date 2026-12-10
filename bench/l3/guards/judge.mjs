// LMAP-A / LMAP-AAC output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one expected line per case.
// The Lair copy holds the judged ranges at dc75b4738 (run.py asserts them by number and sha256). kinds.ts and
// guest-page-number.ts run as written (Node strips the types). The speech rule and the message-box rule sit inside
// Electron / DOM code, so their ranges are run from the copy inside a stub page.
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const { guestPageNumberOf } = await import(pathToFileURL(join(lair, 'src/host/guest-page-number.ts')).href);
const { kindOf } = await import(pathToFileURL(join(lair, 'src/documents/kinds.ts')).href);
const ranges = JSON.parse(readFileSync(join(lair, 'ranges.json'), 'utf8'));

// speech/index.ts: the sample-count constant (line 33) and the audioCtx expression (line 94).
const samples = new Function(`${ranges['speech:32-33']}\nreturn FAST_WINDOW_SAMPLES;`)();
const expr = /audioCtx: (.*? : \d+)/.exec(ranges['speech:94'])[1];
const rule = new Function('fastWindow', 'pcm', 'FAST_WINDOW_SAMPLES', `return ${expr};`);
const audioCtx = (fastWindow, byteLength) => rule(fastWindow, { byteLength }, samples);

// dialog/message-box.ts: the answer latch (37-41; its closing brace on line 42 is added here), the count check (105-106), the click listener (73) inside a
// button per label, and the keydown listener with the first focus (79-94).
const page = new Function(`return ${stripTypeScriptTypes(`(function (bridge, document, start, makeButton) {
${ranges['box:37-41']}
};
const message = start;
${ranges['box:105-106']}
const nodes = start.buttons.map((label, index) => {
const button = makeButton(index);
${ranges['box:73']}
return button;
});
${ranges['box:79-94']}
return nodes;
})`)};`)();

// Each event reports what the page did: S<i> answer i sent, F<i> focus moved to i, H no answer because one went out
// (default prevented for a key), P the browser keeps the event. `at` is the focused (key) or clicked button, -1 when
// focus is outside the buttons. An `at` past the buttons cannot happen on the page; the spec answer is P.
function dialog(count, defaultId, cancelId, events) {
  let sent = null, focused = null;
  const bridge = { answer: index => { sent = index; } };
  const document = { activeElement: null, keydown: null, addEventListener(type, fn) { if (type === 'keydown') this.keydown = fn; } };
  const makeButton = index => ({ click: null, addEventListener(type, fn) { if (type === 'click') this.click = fn; }, focus() { focused = index; } });
  const start = { buttons: Array(count).fill('b'), defaultId, cancelId };
  const nodes = page(bridge, document, start, makeButton) ?? [];
  const first = focused === null ? -1 : focused;
  const acts = events.map(e => {
    sent = null;
    focused = null;
    if (nodes.length === 0 || e.at >= nodes.length) return 'P';
    if (e.click) {
      if (e.at < 0) return 'P';
      nodes[e.at].click();
      return sent === null ? 'H' : `S${sent}`;
    }
    let prevented = false;
    document.activeElement = e.at < 0 ? null : nodes[e.at];
    document.keydown({ key: e.key, shiftKey: e.shift, isComposing: e.comp, preventDefault() { prevented = true; } });
    return sent !== null ? `S${sent}` : focused !== null ? `F${focused}` : prevented ? 'H' : 'P';
  });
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
  else if (c.p === 'D') out.push(dialog(c.count, c.def, c.cancel, c.events));
  else throw new Error(`bad case ${c.p}`);
}
process.stdout.write(out.join('\n') + '\n');
