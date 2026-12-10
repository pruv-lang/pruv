// LMAP-DS / LMAP-ZB output judge. Usage: node judge.mjs <lair copy dir> <cases.txt> -> one `<ts>|<spec>` line per case.
// run.py's lair copy `lair.ts` holds the Lair lines at dc75b4738, each range asserted by line number and sha256:
// src/shared/preview-tab.ts l255 (PREVIEW_PAGE_MENU_ITEMS) and src/desktop/browser/page-menu.ts l12, l14, l16
// (constants), l24-25 (humanBasisValid), l30-31 (sameMenuLayout), l49 (webUrl), l56-64 (pageMenuFacts), l67-80
// (pageMenuItems), plus one export line. page-menu.ts's electron / i18n imports are not copied (they serve
// popupEditMenu); Node strips the types and runs the lines as written.
// Cases (harness.rs reads the same; a text is `-` for '' else the hex of its UTF-8 bytes):
//   `C`                                      MENU_TEXT_LIMIT, HUMAN_BASIS_MS, LINK_LIMIT     -> `n,n,n`
//   `H present bdoc bgen bat doc hgen now`  humanBasisValid (present 0 = null basis)        -> T / F
//   `L ax ay aw ah bx by bw bh fa fb`        sameMenuLayout (factors as JS / Rust float text) -> T / F
//   `W text`                                 webUrl                                          -> T / F
//   `K text`                                 pageMenuFacts({ linkURL: text }).link kept       -> T / F
//   `S text`                                 pageMenuFacts({ selectionText: text }).selection -> hex, `N` for none
//   `F link src media sel`                   pageMenuFacts(..) (media is a text)             -> `link,linkWeb,image,hasImage,selection`
//   `M link src media sel back fwd dl`       pageMenuItems(pageMenuFacts(..), state)         -> item positions `c,c,..`
//     (media `I` = 'image', else 'none'; back / fwd / dl are 0 / 1)
// The spec column is the TS column except KD-1 (README): when `slice(0, MENU_TEXT_LIMIT)` cuts inside a surrogate
// pair, the TS keeps a lone high surrogate (UTF-8 `EF BF BD` once encoded); the spec drops it.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const text = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const tf = b => (b ? 'T' : 'F');
const facts = (linkURL, srcURL, mediaType, selectionText) => m.pageMenuFacts({ linkURL, srcURL, mediaType, selectionText });

// [TS, spec] of a selection: KD-1 drops a trailing lone high surrogate.
function selection(s) {
  if (s === undefined) return ['N', 'N'];
  const last = s.charCodeAt(s.length - 1);
  const spec = last >= 0xd800 && last <= 0xdbff ? s.slice(0, -1) : s;
  return [hex(s), spec ? hex(spec) : 'N'];
}

function one(line) {
  const w = line.split(' ');
  if (w[0] === 'C') {
    const v = `${m.MENU_TEXT_LIMIT},${m.HUMAN_BASIS_MS},${m.LINK_LIMIT}`;
    return `${v}|${v}`;
  }
  if (w[0] === 'H') {
    const [present, doc0, gen0, at, doc, gen, now] = w.slice(1).map(Number);
    const basis = present ? { kind: 'mouse', doc: doc0, humanGen: gen0, at } : null;
    const v = tf(m.humanBasisValid(basis, doc, gen, now));
    return `${v}|${v}`;
  }
  if (w[0] === 'L') {
    const n = w.slice(1).map(Number);
    const v = tf(m.sameMenuLayout({ x: n[0], y: n[1], width: n[2], height: n[3], factor: n[8] },
      { x: n[4], y: n[5], width: n[6], height: n[7], factor: n[9] }));
    return `${v}|${v}`;
  }
  if (w[0] === 'W') {
    const v = tf(m.webUrl(text(w[1])));
    return `${v}|${v}`;
  }
  if (w[0] === 'K') {
    const v = tf(facts(text(w[1]), '', 'none', '').link !== undefined);
    return `${v}|${v}`;
  }
  if (w[0] === 'S') {
    const [ts, spec] = selection(facts('', '', 'none', text(w[1])).selection);
    return `${ts}|${spec}`;
  }
  if (w[0] === 'F') {
    const f = facts(text(w[1]), text(w[2]), text(w[3]), text(w[4]));
    const flags = [f.link !== undefined, f.link !== undefined && m.webUrl(f.link), f.image !== undefined, f.hasImage].map(tf).join(',');
    const [ts, spec] = selection(f.selection);
    return `${flags},${ts}|${flags},${spec}`;
  }
  if (w[0] === 'M') {
    const f = facts(text(w[1]), text(w[2]), w[3] === 'I' ? 'image' : 'none', text(w[4]));
    const items = m.pageMenuItems(f, { canGoBack: w[5] === '1', canGoForward: w[6] === '1', humanDownload: w[7] === '1' });
    const v = items.map(x => m.PREVIEW_PAGE_MENU_ITEMS.indexOf(x)).join(',');
    return `${v}|${v}`;
  }
  throw new Error('bad case ' + line);
}

const cases = readFileSync(casesPath, 'utf8').split('\n').filter(Boolean);
process.stdout.write(cases.map(one).join('\n') + '\n');
