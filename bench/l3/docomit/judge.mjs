import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { createHash } from "node:crypto";
import vm from 'node:vm';
import { createRequire } from 'node:module';

const [copy, input, pinArgument, mode] = process.argv.slice(2);
const require = createRequire(import.meta.url);
const lair = process.env.LAIR_REPO || "/Users/spica4345/Projects/lair";
const installed = process.env.DOCOMIT_TYPESCRIPT || process.env.GROK_TS_TRANSPILER;
let ts;
if (installed) ts = require(installed);
else {
  try { ts = require("typescript"); }
  catch { ts = require(join(lair, "node_modules/typescript")); }
}
const pin = "03f76602a";
if (pinArgument !== pin) throw Error("Runner and judge Lair revisions differ");
const hashes = {
  "src/backend/evidence.ts": "2c8bfcdad0dbb9076feef98b3d69dddd7f843b107969127c101a279944a99aa7",
  "src/documents/context.ts": "bfca100e9daa8ae5710de5bb356c1264ec4e8cb63bdef132a10032686592b4a3",
  "src/shared/evidence-types.ts": "0a689b95ee7744eead6443e13e6da8c1ad3f6d3b691678eaba9fbaf2ab3a01d1",
};
function source(path) {
  const contents = copy === "-" ?
    execFileSync("git", ["-C", lair, "show", pin + ":" + path]) : readFileSync(join(copy, path));
  if (createHash("sha256").update(contents).digest("hex") !== hashes[path]) {
    throw Error("Source differs from " + pin + ": " + path);
  }
  return contents.toString("utf8");
}
const evidence = source('src/backend/evidence.ts');
const body = evidence.split('\n').slice(9, 285).join('\n');
if (!body.startsWith('const HEX64') || !body.endsWith('}')) throw Error('Unexpected evidence.ts source boundaries');
const context = source('src/documents/context.ts');
const start = context.indexOf('export function joinRangeParts(');
const end = context.indexOf('\n}', start);
if (start < 0 || end < 0) throw Error('Missing joinRangeParts source');
const rangeSource = body.match(/^  const rangeText = .+$/m)?.[0];
if (!rangeSource) throw Error("Missing rangeText source");
const joinSource = context.slice(start, end + 2);
const contract = source('src/shared/evidence-types.ts').match(/^export const EVIDENCE_LIMITS = .+$/m)?.[0];
if (!contract) throw Error('Missing EVIDENCE_LIMITS');
const trace = name => (...args) => [name, ...args];
const omit = Object.fromEntries(['page', 'partialPage', 'block', 'lines', 'cells'].map(k => [k, trace(k)]));
const where = { page: trace('page'), block: trace('block'), lines: trace('lines'), image: ['image'] };
const id = "01010101-0101-0101-0101-010101010101";
const sandbox = {
  identifier: /^[a-f\d]{8}-[a-f\d]{4}-[a-f\d]{4}-[a-f\d]{4}-[a-f\d]{12}$/i,
  sizedWireText: () => false, normalizeWebEvidence: () => undefined,
  exports: {}, engineText: () => ({
    omit, where, pages: trace('Pages'), blocks: trace('Blocks'), lines: trace('Lines'),
    sheets: trace('Sheets'), imageExtent: ['Image'],
  }),
  ENGINE_TEXT: { sourceContext: {} }, wire: (key, args) => ({ key, args }), Buffer,
  wirePairsOf: (pairs, len) => Array.isArray(pairs) && pairs.length === len ? pairs : undefined,
};
const code = ts.transpileModule([contract, joinSource, body, rangeSource,
  'Object.assign(exports, { numberRanges, normalizeLoc, evidenceInt, evidenceText, evidenceStrings, HEX64, rangeText, EVIDENCE_LIMITS });'].join('\n'),
  { compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.CommonJS } });
vm.runInNewContext(code.outputText, sandbox);
const e = sandbox.exports;
const hex = text => Buffer.from(text).toString('hex') || '_';
const spans = pairs => pairs.map(([a, b]) => a + ':' + b).join(',');
const format = (pairs, sep) => e.rangeText(pairs).map(part => part.replace("~", () => sep)).join(', ');
function evidenceCase(sources, items, cited, itemsDropped, citedDropped, unknown = []) {
  const prior = new Set([id]);
  const makeRef = ([s, c, valid, scope], index) => ({
    s, c, loc: { kind: "page", page: valid ? index + 1 : 0 }, chars: 0,
    ...(scope === "prior" ? { turnId: id } : scope === "invalid" ? { turnId: "bad" } : {}),
  });
  const raw = {
    sources: sources.map(([n, valid], index) => ({
      n, name: valid ? String(index) : "", kind: "pdf", origin: "request", mode: "full",
      sourceVersion: "0".repeat(64), version: "0".repeat(64), included: 1, total: 1, attachmentId: id,
    })),
    items: items.map(makeRef), cited: cited.map(makeRef), itemsDropped, citedDropped, unknown,
  };
  const out = e.normalizeEvidence(raw, prior);
  const result = [
    ...(out?.sources ?? []).map(source => "Source:" + source.name),
    ...(out?.items ?? []).map(item => "Item:" + (item.loc.page - 1)),
    ...(out?.cited ?? []).map(cite => "Cite:" + (cite.loc.page - 1)),
    ...(out?.unknown ?? []).map(value => "Unknown:" + unknown.indexOf(value)),
    "ItemsDropped:" + (out?.itemsDropped ?? 0),
    "CitedDropped:" + (out?.citedDropped ?? 0),
  ];
  return result.join("|");
}
function judge([op, ...args]) {
  switch (op) {
    case 'number': return spans(e.numberRanges(args[0]));
    case 'omit': return e.omittedText(args[0], new Set(args[1]), 'en').text
      .filter(([k]) => k !== 'cells').map(([k, range]) => k + '=' + range.replaceAll('~', ':')
        .split(', ').map(s => s.includes(':') ? s : s + ':' + s).join(',')).join('|');
    case 'cells': {
      const cell = e.omittedText(args[0], new Set(args[1]), 'en').text.find(([k]) => k === 'cells');
      return cell ? hex(cell[1]) + ':' + cell[2] : '_:0';
    }
    case 'range': return hex(format(args[0], args[1]));
    case 'extent': {
      const [pages, blocks, lines, sheets, image] = args;
      const value = e.extentText({ pages, blocks, lines, sheets: Array(sheets), locKind: image ? 'image' : '' }, 'en');
      return value ? value.join(':') : 'Empty';
    }
    case "strings": {
      const [list, max, each] = args;
      const value = e.evidenceStrings(list, list.map((_, index) => index), max, each);
      return value.list.map((text, index) => value.i18n[index] + ":" + hex(text)).join("|");
    }
    case "split-surrogate": {
      const result = e.evidenceText(args[0], args[1]);
      if (!/[\uD800-\uDBFF]$/.test(result)) throw Error("Expected a split surrogate");
      return hex(result.slice(0, -1));
    }
    case 'int': return String(e.evidenceInt(args[0], args[1]) ?? '_');
    case 'text': return hex(e.evidenceText(args[0], args[1]));
    case 'hex': return String(e.HEX64.test(args[0]));
    case "label": {
      const label = e.locLabel(args[0], "en");
      return typeof label === "string" ? "cells:" + hex(label) : label.join(":");
    }
    case "source": {
      const [name, kind, origin, mode, sourceVersion, version, included, total, attachment, project, source] = args;
      const raw = { sources: [{ n: 1, name, kind, origin, mode, sourceVersion, version, included, total,
        attachmentId: attachment ? id : null, projectId: project ? id : null, sourceId: source ? id : null }] };
      return String(e.normalizeEvidence(raw, new Set())?.sources[0]?.total ?? "_");
    }
    case "skipped": {
      const skipped = args[0].map(([name, reason, origin], index) => ({
        name, reason: reason && reason + ":" + index, origin,
      }));
      const out = e.normalizeEvidence({ skipped }, new Set());
      return (out?.skipped ?? []).map(row => row.reason.split(":").at(-1)).join(",");
    }
    case "budget": {
      const [chars, known, note] = args;
      const out = e.normalizeEvidence({ unknown: ["S1-1"], budget: { chars, known, note } }, new Set());
      return String(out.budget?.chars ?? "_");
    }
    case "trim": {
      const [bytes, nItems, nCites, nSources, excerpts, skipped, shortNotes, clearNotes] = args;
      if (bytes <= e.EVIDENCE_LIMITS.bytes) return "Done";
      return [
        [nItems > 0, "CutItems:" + Math.max(1, Math.floor(nItems / 4))],
        [!excerpts, "DropExcerpts"], [nCites > 0, "DropCite"], [!skipped, "DropSkipped"],
        [!shortNotes, "ShortenNotes"], [!clearNotes, "ClearNotes"], [nSources > 0, "DropSource"],
        [true, "Done"],
      ].find(([present]) => present)[1];
    }
    case "evidence": return evidenceCase(...args);
    case "loc": {
      const loc = e.normalizeLoc(args[0]);
      if (!loc) return "_";
      const name = loc.kind[0].toUpperCase() + loc.kind.slice(1);
      if (loc.kind === "image") return name;
      if (loc.kind === "page") return [name, loc.page].join(":");
      if (loc.kind === "cells") return [name, loc.row1, loc.row2, loc.col1, loc.col2].join(":");
      return [name, loc.from, loc.to].join(":");
    }
    case "excerpt": {
      const result = e.pickExcerpt(...args);
      return [hex(result.excerpt), result.excerptAt?.offset ?? "_", result.excerptAt?.line ?? "_"].join(":");
    }
    default: throw Error('Unknown operation ' + op);
  }
}
function packExcerpt([, chunk, sentence, loc]) {
  const ids = new Map();
  const words = value => (value.toLowerCase().match(/[\p{L}\p{N}]+/gu) ?? [])
    .filter(word => word.length >= 2).map(word => {
      if (!ids.has(word)) ids.set(word, ids.size);
      return ids.get(word);
    });
  const wanted = words(sentence);
  const units = Array.from({ length: chunk.length }, (_, i) => chunk.charCodeAt(i));
  const starts = new Set([0]);
  for (let i = 100; i < units.length; i += 100) starts.add(i);
  for (let i = 0; i < units.length; i++) if (units[i] === 10) starts.add(i + 1);
  return ["excerpt", units.length, ...units, loc.kind === "lines" ? loc.from : "_",
    wanted.length, ...wanted, starts.size, ...[...starts].sort((a, b) => a - b).flatMap(offset => {
    const tokens = words(chunk.slice(offset, offset + 400));
    return [offset, tokens.length, ...tokens];
  })].join(" ");
}
for (const line of readFileSync(input, "utf8").trimEnd().split("\n")) {
  const item = JSON.parse(line);
  console.log(mode === "--pack" ? (item[0] === "excerpt" ? packExcerpt(item) : "") : judge(item));
}
