import fs from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [dir, input, mode] = process.argv.slice(2);
const lines = fs.readFileSync(dir + '/src/shared/web-sources.ts', 'utf8').split('\n');
const take = (first, last) => lines.slice(first - 1, last).join('\n');
const cuts = [[7,7],[11,11],[14,38],[47,51],[54,54],[60,69],[72,87],[97,99],
              [229,235],[242,275],[279,279],[287,366],[331,337],[66,68]].map(([a,b]) => take(a,b));
if (mode === '--print-cuts') {
  console.log(JSON.stringify(cuts));
  process.exit();
}

const WEB_EVIDENCE_LIMITS = { searches:20, sources:60, cited:30, url:2048, title:200,
  snippet:200, query:300, error:200, bytes:32768, sites:10 };
const wire = key => key.split('.').at(-1);
const body = cuts.slice(0,-2).join('\n').replace(/^export /gm, '');
const [pick, tail] = cuts.slice(-2);
const createApi = new Function('WEB_EVIDENCE_LIMITS', 'wire', 'TextEncoder', "return " + stripTypeScriptTypes("(() => {\n" + body + `
  function tail(u) {
    ${tail}
  }
  function victim(sources, ids, maxRank) {
    const citedNow = () => new Set(ids);
    ${pick}
    return sources.indexOf(pick(maxRank));
  }
  return {checkSite, parseSites, isLocalHost, webKey, webHost, judgeCitations, fitWebEvidence, tail, victim};
})()`));
const api = createApi(WEB_EVIDENCE_LIMITS, wire, TextEncoder);
class CountOnlyEncoder {
  encode() { return {length:0}; }
}
const countApi = createApi(WEB_EVIDENCE_LIMITS, wire, CountOnlyEncoder);

const hex = s => Buffer.from(s).toString('hex') || '-';
const bool = b => Number(Boolean(b));
const open = {ok:1, failed:2, unknown:3};
const states = {opened:'Opened', 'open-failed':'OpenFailed', 'open-unknown':'OpenUnknown',
  listed:'Listed', 'same-host':'SameHost', trimmed:'Trimmed', unknown:'Unknown'};
const verdict = {notText:'NotText', empty:'Empty', tooLong:'TooLong', notHost:'NotHost', badName:'BadName', ip:'Ip'};
const ascii = s => typeof s === 'string' ? s.replace(/[A-Z]/g, c => c.toLowerCase()) : s;
const space = c => c === 32 || (c >= 9 && c <= 13);
function specSite(value) {
  if (typeof value !== 'string') return api.checkSite(value);
  let lo = 0, hi = value.length;
  while (lo < hi && space(value.charCodeAt(lo))) lo++;
  while (hi > lo && space(value.charCodeAt(hi - 1))) hi--;
  const site = ascii(value.slice(lo,hi));
  if (!site) return {error:'empty'};
  if (Buffer.byteLength(site) > 253) return {error:'tooLong'};
  if (/[/:?#@* \x09-\x0d]/.test(site)) return {error:'notHost'};
  if (site.split('.').some(label => !/^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/.test(label))) return {error:'badName'};
  if (/^\d+(?:\.\d+)*$/.test(site)) return {error:'ip'};
  return {site};
}
function sitesAnswer(items, spec) {
  const check = spec ? specSite : api.checkSite;
  const i = Array.isArray(items) ? items.findIndex(item => check(item).error) : -1;
  if (i >= 0) {
    const error = spec ? check(items[i]).error : api.parseSites(items).error;
    return 'Bad ' + i + ' ' + verdict[error];
  }
  const result = api.parseSites(spec && Array.isArray(items) ? items.map(item => check(item).site) : items);
  if (result.error) return result.error === 'tooMany' ? 'TooMany' : 'NotList';
  return result.sites ? 'Good ' + result.sites.map(hex).join(' ') : 'Absent';
}
const encodeSite = item => typeof item === 'string' ? '1 ' + hex(item) : '0';
const src = (row, turn) => [turn, row.n, hex(api.webKey(row.url)),
  ...[0,1].map(i => row.alias?.[i] ? '+' + hex(api.webKey(row.alias[i])) : '-'),
  hex(row.host), open[row.open] ?? 0].filter(x => x !== undefined);
const source = (n, url, status, alias) => ({n, url, host:api.webHost(url), open:status ?? undefined, alias, from:[]});

function evaluate(c) {
  const [kind, a, b, d, e, f] = c;
  const equal = (answer, packet) => [answer, answer, [kind, ...packet].join(' ')];
  if (kind === 'site') {
    const render = r => r.error ? verdict[r.error] : 'Good ' + hex(r.site);
    return [render(specSite(a)), render(api.checkSite(a)), kind + ' ' + encodeSite(a)];
  }
  if (kind === 'sites') {
    const packet = a == null ? ['absent'] : !Array.isArray(a) ? ['notlist'] : [a.length, ...a.map(encodeSite)];
    return [sitesAnswer(a,true), sitesAnswer(a,false), [kind,...packet].join(' ')];
  }
  if (kind === 'local') return equal(String(bool(api.isLocalHost(a))), [hex(a)]);
  if (kind === 'tail') return equal(hex(api.tail({protocol:'', host:'', pathname:'', search:a, hash:b}).slice(2)), [hex(a),hex(b)]);
  if (kind === 'cite') {
    const urls = a.filter(url => api.webKey(url) !== undefined);
    const current = b.map(row => source(...row));
    const prior = d.map((rows, i) => ({turnId:String(i+1), web:{sources:rows.map(row => source(...row))}}));
    if (c[6] && prior.length) prior[0].web.dropped = {searches:1};
    const anyTrimmed = e || (c[6] && prior.length > 0);
    const answer = api.judgeCitations(a,{sources:current,trimmed:e},prior,f).map(cite =>
      [states[cite.state], cite.ref?.turnId ?? 0, cite.ref?.n ?? 0, bool(cite.outOfScope)].join(' ')).join(';');
    const earlier = prior.slice().reverse().flatMap(p => p.web.sources.map(row => src(row,p.turnId)));
    return equal(answer, [urls.length, ...urls.flatMap(url => [hex(api.webKey(url)),hex(api.webHost(url))]),
      current.length, ...current.flatMap(row => src(row)), earlier.length, ...earlier.flat(), bool(anyTrimmed), f.length, ...f.map(hex)]);
  }
  if (kind === 'next') {
    const [rows, citations, searches, bytes, snippets] = c.slice(1);
    const sources = rows.map(([status,,,snippet], i) => ({
      ...source(i+1,'https://x/' + i,status), snippet: snippets && snippet ? 'snippet' : undefined,
    }));
    const ids = rows.flatMap(([,cited],j) => cited ? [j+1] : []);
    const web = {policy:{}, sources,
      searches:Array.from({length:searches},(_,i) => ({i:i+1,q:'',status:'ok'})),
      cited:Array.from({length:citations},(_,i) => {
        const n = ids[i];
        return {url:'https://x/z',state:'listed',ref:n === undefined ? undefined : {n}};
      })};
    // Drive the pinned byte-limit loop for one change. Subsequent probes fit.
    const signature = value => JSON.stringify([value.sources.map(s => [s.n,s.snippet]),value.cited.length,value.searches.length]);
    const before = signature(web);
    class FirstChangeEncoder {
      encode(json) { return {length: signature(JSON.parse(json)) === before ? bytes : 0}; }
    }
    const output = createApi(WEB_EVIDENCE_LIMITS, wire, FirstChangeEncoder).fitWebEvidence(web);
    const dropped = sources.findIndex(s => !output.sources.some(row => row.n === s.n));
    const edited = sources.findIndex(s => s.snippet !== undefined && output.sources.some(row => row.n === s.n && row.snippet === undefined));
    const answer = dropped >= 0 ? 'DropSource '+dropped : edited >= 0 ? 'DropSnippet '+edited :
      citations > output.cited.length ? 'DropCite' : searches > output.searches.length ? 'DropSearch' : 'Keep';
    return equal(answer, [rows.length,...rows.flatMap(([status,cited,length,snippet]) =>
      [open[status] ?? 0,bool(cited),length,bool(snippet)]),citations,searches,bytes,bool(snippets)]);
  }
  if (kind === 'pick' || kind === 'counts') {
    const sources = a.map(([status,,length],i) => source(i+1,'https://x/' + 'a'.repeat(length - 10),status));
    const ids = a.flatMap(([,cited],i) => cited ? [i+1] : []);
    const packet = [a.length, ...a.flatMap(([status,cited,length]) => [open[status] ?? 0,bool(cited),length])];
    if (kind === 'pick') {
      const at = api.victim(sources,ids,b);
      return equal(String(at), [...packet,b]);
    }
    const web = countApi.fitWebEvidence({policy:{}, sources,
      searches:Array.from({length:b},(_,i) => ({i:i+1,q:'',status:'ok'})),
      cited:Array.from({length:d},() => ({url:'https://x/a',state:'unknown'}))});
    return equal([web.searches.length,web.sources.length,web.cited.length].join(' '), [...packet,b,d]);
  }
  throw new Error('Unknown case ' + kind);
}
for (const c of JSON.parse(fs.readFileSync(input,'utf8'))) console.log(JSON.stringify(evaluate(c)));
