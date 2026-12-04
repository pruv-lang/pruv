// LMAP-CU output judge and host part. Usage: node judge.mjs <lair copy dir> <cases.json> -> one line per case:
// `<expect>\t<flat>`.
// run.py's lair copy `lair.ts` holds (asserted line by line against the Lair checkout at 17101ad5, README "Pieces"):
//   src/shared/app-update.ts l6-60 (UPDATE_WHY_PARAMS) and src/logic/update-why.ts l3-37 (MAX_DEPTH, WhyText,
//   updateWhyText, whyAt) as written. The import line of update-why.ts is not copied (the table is in the same copy).
// A case is the JSON text of the `why` value (the helper's result.json is JSON, so JSON.parse is the value domain;
// `__proto__` keys become own properties as in the real file read).
// expect: `N` for undefined, else `S` + the hex of the UTF-8 bytes of updateWhyText(why, text), where `text` is the
// fixed formatter both sides use: the key, then `|name=value` per name of UPDATE_WHY_PARAMS[code] in table order.
// flat (the host part, read by harness.rs): `<levels> <obj_ok> <codes> <has_inner> <arg_ok> <arg_vals>`; bools are
// 0/1 strings, a text list is its texts (`-` for '', else hex) joined by ','.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const PREFIX = 'settingsPanels.update.why.';
function text(key, params) {
  if (!key.startsWith(PREFIX)) throw new Error('bad key ' + key);
  const names = m.UPDATE_WHY_PARAMS[key.slice(PREFIX.length)];
  const keys = Object.keys(params ?? {});
  if (keys.length !== names.length || !names.every(n => typeof params[n] === 'string')) throw new Error('bad params ' + key);
  return key + names.map(n => `|${n}=${params[n]}`).join('');
}

// the host: walk the unknown value, at most 4 levels; level d + 1 is read only when level d has an inner
function flatten(why) {
  const obj = [], codes = [], hi = [], aok = [], avals = [];
  let v = why;
  for (let d = 0; d < 4; d++) {
    const isObj = typeof v === 'object' && v !== null && !Array.isArray(v);
    const code = isObj ? v.code : undefined;
    const inner = isObj ? v.inner : undefined;
    const args = isObj ? v.args : undefined;
    const argsObj = typeof args === 'object' && args !== null && !Array.isArray(args);
    obj.push(isObj && typeof code === 'string');
    codes.push(isObj && typeof code === 'string' ? code : '');
    hi.push(inner !== undefined);
    for (const n of ['a', 'b', 'c']) {
      const ok = argsObj && Object.hasOwn(args, n) && typeof args[n] === 'string';
      aok.push(ok);
      avals.push(ok ? args[n] : '');
    }
    if (inner === undefined) break;
    v = inner;
  }
  const bits = xs => xs.map(x => (x ? '1' : '0')).join('');
  const hx = s => Buffer.from(s, 'utf8').toString('hex') || '-';
  return [obj.length, bits(obj), codes.map(hx).join(','), bits(hi), bits(aok), avals.map(hx).join(',')].join(' ');
}

function one(json) {
  const why = JSON.parse(json);
  const r = m.updateWhyText(why, text);
  const expect = r === undefined ? 'N' : 'S' + Buffer.from(r, 'utf8').toString('hex');
  return expect + '\t' + flatten(why);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8')).cases;
process.stdout.write(cases.map(one).join('\n') + '\n');
