// Values only: Pruv owns the cursor, captures and substitution grammar.
function encode(s) {
  const b = Buffer.from(s, 'utf16le');
  return new Uint16Array(b.buffer, b.byteOffset, b.length / 2);
}
function check(rows) {
  if (rows[0] === 3) throw new SyntaxError('Invalid pattern or flags');
  if (rows[0] > 1) throw Object.assign(new Error(['', '', 'Backtrack budget exhausted', '', 'Cancelled', 'Invalid search result'][rows[0]]), {status: rows[0]});
}
function decode(rows, text) {
  check(rows);
  const matches = [];
  for (let p = 2; p < rows.length;) {
    const match = [], n = rows[p++];
    match.index = rows[p];
    match.input = text;
    match.indices = [];
    match.groups = match.indices.groups = undefined;
    for (let j = 0; j < n; j++) {
      const a = rows[p++], b = rows[p++], size = rows[p++];
      match.push(a < 0 ? undefined : text.slice(a,b));
      match.indices.push(a < 0 ? undefined : [a,b]);
      if (size) {
        let name = '';
        for (let k = 0; k < size; k++) name += String.fromCharCode(rows[p++]);
        match.groups ??= Object.create(null);
        match.indices.groups ??= Object.create(null);
        match.groups[name] ??= match[j];
        match.indices.groups[name] ??= match.indices[j];
      }
    }
    matches.push(match);
  }
  return matches;
}
function join(rows, text, tpl) {
  check(rows);
  let result = '';
  for (let j = 1; j < rows.length; j += 3)
    result += (rows[j] ? tpl : text).slice(rows[j+1], rows[j+2]);
  return result;
}
function bind(native, budget = 1000000) {
  const args = (p,f,t,i) => [encode(p), encode(f), encode(t), i, budget];
  function exec(p,f,t,i=0) {
    const rows = native.exec(...args(p,f,t,i));
    return {match:decode(rows,t)[0] ?? null, lastIndex:rows[1]};
  }
  const matchAll = (p,f,t,i=0) => decode(native.matchAll(...args(p,f,t,i)), t);
  const replace = (p,f,t,tpl,i=0) => join(native.replaceText(...args(p,f,t,i),encode(tpl)),t,tpl);
  return {exec, matchAll, replace,
    test(p,f,t,i=0) {
      const {match,lastIndex} = exec(p,f,t,i);
      return {matched:match !== null,lastIndex};
    },
    match(p,f,t,i=0) {
      if (!f.includes('g')) return exec(p,f,t,i).match;
      const all = matchAll(p,f,t).map(m=>m[0]);
      return all.length ? all : null;
    },
    replaceAll(p,f,t,tpl) {
      if (!f.includes('g')) throw new TypeError('replaceAll requires g');
      return replace(p,f,t,tpl);
    },
    async matchAllCancel(flag,p,f,t,i=0) {
      return decode(await native.matchAllCancel(flag,...args(p,f,t,i)), t);
    },
    async replaceCancel(flag,p,f,t,tpl,i=0) {
      return join(await native.replaceCancel(flag,...args(p,f,t,i),encode(tpl)),t,tpl);
    }
  };
}
module.exports = {bind,encode,decode,join};
