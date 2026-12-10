// LMAP-EC / LMAP-YA output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one line per case:
// `<harness case line>\t<expected>\t<KD row or ->`.
// run.py's lair copy `lair.ts` is a two-line stub prelude (`wire`, `browserTools`: imports of the file that l206 and
// l219's default use) and then src/backend/browser-tools.ts lines 159-271 at dc75b4738 as written, then one export line.
// `lines.json` holds the same lines by number; the regex literals the port matches alone (l176, l177, l178, l194, l195,
// l196) and the query branch (l174-178) are taken from it, so they are the Lair text too.
// Encodings (harness.rs reads the same): a text is `-` for '', else the hex of its UTF-8 bytes; an enum is its word;
// lists are `,` joined, `-` when empty. The host half (`new URL`, the JSON walk, the spec lookup) is done here and
// handed to the harness as words (H, T, G). A G case of a tool with no spec is `G none - -`: the host's lookup, no port
// call (harness.rs prints `none`).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);
const L = JSON.parse(readFileSync(join(lair, 'lines.json'), 'utf8'));

const field = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const enc = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const bytes = s => Buffer.byteLength(s, 'utf8');
const list = v => (v.length ? v.join(',') : '-');
const bit = b => (b ? '1' : '0');

// a regex literal inside a Lair line, between two marks
function literal(no, before, after) {
  const s = L[no];
  const a = s.indexOf(before) + before.length;
  const b = s.indexOf(after, a);
  if (a < before.length || b < 0) throw new Error(`no literal on line ${no}`);
  return (0, eval)(s.slice(a, b));
}
const NESTED_SLASH = literal(176, 'else if (', '.test(raw)');
const NESTED_SCHEME = literal(177, 'else if (', '.test(raw)');
const USERINFO = literal(178, '|| ', '.test(raw)');
const EVALUATE = literal(194, 'if (tool && ', '.test(tool)');
const URL_IN_TEXT = literal(195, 'text.replace(', ', found');
const TAIL = literal(196, 'const tail = ', '.exec');
if (!USERINFO.test('a:b@c') || !URL_IN_TEXT.global) throw new Error('literal');
// l174-178: one query pair, the recursive call stubbed to record its argument
const QUERY = new Function('name', 'raw', 'depth', 'language', 'urlForDisplay', 'SECRET_NAME', 'SECRET_PAIR',
  `let next = raw;\n${[174, 175, 176, 177, 178].map(n => L[n]).join('\n')}\nreturn next;`);

const OMITTED = m.OMITTED_TEXT.ko;
const OPS = ['click', 'evaluate', 'drag', 'type', 'dialog', 'fill', 'open', 'navigate', 'run'];
const KEYS = ['expression', 'from', 'to', 'text', 'html', 'value', 'values', 'fields', 'url', 'steps'];
const vtype = v => typeof v === 'string' ? 'string' : typeof v === 'number' ? 'number' : typeof v === 'boolean' ? 'boolean'
  : Array.isArray(v) ? 'array' : v !== null && typeof v === 'object' ? 'object' : 'null';
const spec = (name, op, props) => ({ name, op, inputSchema: { properties: Object.fromEntries(props.map(p => [p, {}])) } });

// the shown form of one output value (ko), README "Forms"
function form(key, v) {
  if (v === OMITTED) return 'omitted';
  if (typeof v === 'number' || typeof v === 'boolean') return 'kept';
  if (Array.isArray(v)) return v.length ? ('tool' in v[0] ? 'steps' : 'fields') : key === 'steps' ? 'steps' : 'fields';
  if (v !== null && typeof v === 'object') return 'drag';
  if (/^스크립트 \d+자$/.test(v)) return 'script';
  if (/^글 \d+자$/.test(v)) return 'text';
  if (/^\d+개$/.test(v)) return 'count';
  if (/^주소 \d+자$/.test(v)) return 'url';
  return 'plain';
}

function one(line) {
  const w = line.split(' ');
  const t = w[1] === undefined ? '' : field(w[1]);
  switch (w[0]) {
    case 'N': return [line, bit(m.SECRET_NAME.test(t))];
    case 'P': return [line, bit(m.SECRET_PAIR.test(t))];
    case 'K': return [line, NESTED_SLASH.test(t) ? 'slash' : NESTED_SCHEME.test(t) ? 'scheme' : 'none'];
    case 'Q': {
      const raw = field(w[2]);
      if (raw === '***') throw new Error('Q raw *** is ambiguous');
      let called;
      const next = QUERY(t, raw, 0, 'ko', v => { called = v; return '\u0001'; }, m.SECRET_NAME, m.SECRET_PAIR);
      const word = called !== undefined ? (called === raw ? 'scheme' : 'slash') : next === '***' ? 'hide' : 'keep';
      if (word === 'slash' && called !== `https:${raw}`) throw new Error('Q call');
      return [line, word];
    }
    case 'H': {
      const depth = Number(w[2]);
      let parsed = 1, user = 0, hash = 0;
      try {
        const u = new URL(t);
        user = u.username || u.password ? 1 : 0;
        hash = u.hash ? 1 : 0;
      } catch { parsed = 0; }
      const out = m.urlForDisplay(t, depth, 'ko');
      let word;
      if (out === '***') word = 'stars';
      else if (out === `주소 ${t.length}자`) word = 'length';
      else {
        const u = new URL(out);
        word = `show:${bit(u.username === '***')}:${bit(u.hash === '#***')}`;
      }
      return [`H ${parsed} ${user} ${hash} ${depth}`, word];
    }
    case 'E': {
      const shown = m.browserResultForDisplay('abc', t, 'ko');
      if (bit(EVALUATE.test(t)) !== bit(shown === '결과 3자')) throw new Error('E');
      return [line, bit(shown === '결과 3자')];
    }
    case 'U': {
      const spans = [];
      let shown = '', last = 0;
      t.replace(URL_IN_TEXT, (found, at) => {
        const tail = TAIL.exec(found)?.[0] ?? '';
        const end = at + found.length - tail.length;
        spans.push(bytes(t.slice(0, at)), bytes(t.slice(0, end)));
        shown += t.slice(last, at) + m.urlForDisplay(t.slice(at, end), 0, 'ko');
        last = end;
        return found;
      });
      shown += t.slice(last);
      if (shown !== m.browserResultForDisplay(t, 'browser_read', 'ko')) throw new Error('U splice ' + line);
      return [line, list(spans)];
    }
    case 'Z': {
      const n = Number(w[1]);
      const out = m.browserInputForDisplay('browser_run', { steps: Array.from({ length: n }, () => ({})) }, 'ko',
        [spec('browser_run', 'run', ['steps'])]);
      return [line, String(out.steps.length)];
    }
    case 'S': return [line, String(bytes(t) - bytes(m.browserToolShortName(t)))];
    case 'C': return [line, bit(m.chars(Number(w[1])).endsWith(' chars'))];
    case 'O': return [line, enc(m.OMITTED_TEXT[w[1]])];
    case 'I': return [line, bit(m.browserDetailI18n(t, field(w[2])) !== undefined)];
    case 'L': return [line, String(t.length)];
    case 'X': {
      const out = m.browserInputForDisplay('browser_x', { v: t }, 'ko', [spec('browser_x', 'click', ['v'])]).v;
      if (out === t) return [line, '-', '-'];
      if (!out.endsWith('…') || out.length !== 301 || !t.startsWith(out.slice(0, 300))) throw new Error('X');
      const cut = out.slice(0, 300);
      const hi = cut.charCodeAt(299);
      // KD-1: TS keeps a lone high surrogate; the port (UTF-8 str) ends before the pair
      if (hi >= 0xd800 && hi < 0xdc00) return [line, String(bytes(cut.slice(0, 299))), 'KD-1'];
      return [line, String(bytes(cut)), '-'];
    }
    case 'R': {
      const out = m.browserInputForDisplay('browser_drag', { from: { ref: t, selector: t } }, 'ko',
        [spec('browser_drag', 'drag', ['from'])]).from;
      return [line, `${bit(out.ref === t)} ${bit(out.selector === t)}`];
    }
    case 'T': {
      const step = JSON.parse(t);
      const tool = step.tool;
      if (tool === OMITTED) throw new Error('T tool is the omitted text');
      const specs = [spec('browser_run', 'run', ['steps'])];
      if (typeof tool === 'string' && m.browserToolShortName(tool) !== 'browser_run') {
        specs.push(spec(m.browserToolShortName(tool), 'click', ['a']));
      }
      const got = m.browserInputForDisplay('browser_run', { steps: [step] }, 'ko', specs).steps[0];
      const word = 'args' in got ? 'args' : got.tool === OMITTED ? 'omitted' : 'noargs';
      const isStr = typeof tool === 'string';
      return [`T ${bit(isStr)} ${isStr ? enc(tool) : '-'} ${vtype(step.args)}`, word];
    }
    case 'G': {
      const g = JSON.parse(t);
      const specs = g.op === null ? [] : [spec(m.browserToolShortName(g.name), g.op, g.props)];
      const out = m.browserInputForDisplay(g.name, g.input, 'ko', specs);
      if (out === undefined) { if (g.op !== null) throw new Error('G spec'); return ['G none - -', 'none']; }
      const keys = [], types = [], forms = [];
      let dropped = 0;
      for (const [k, v] of Object.entries(g.input)) {
        const allowed = g.props.includes(k);
        keys.push(allowed ? (KEYS.includes(k) ? k : 'other') : 'unlisted');
        types.push(vtype(v));
        if (!allowed) { dropped++; forms.push('dropped'); if (k in out && k !== '다른 칸') throw new Error('G drop'); continue; }
        forms.push(form(k, out[k]));
      }
      const shownDropped = out['다른 칸'] === undefined ? 0 : Number(out['다른 칸'].slice(0, -1));
      if (shownDropped !== dropped) throw new Error('G dropped');
      if (!OPS.includes(g.op)) throw new Error('G op');
      return [`G ${g.op} ${list(keys)} ${list(types)}`, `${list(forms)}|${dropped}`];
    }
    default: throw new Error('bad case ' + line);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8')).cases;
process.stdout.write(cases.map(c => { const r = one(c); return `${r[0]}\t${r[1]}\t${r[2] ?? '-'}`; }).join('\n') + '\n');
