import {brotliDecompressSync} from 'node:zlib';

const zero = n => Buffer.alloc(n);
const cat = (...parts) => Buffer.concat(parts);
const u16 = n => Buffer.from([n >>> 8, n]);
const u32 = n => cat(u16(n >>> 16), u16(n));
const tag = s => Buffer.from(s, 'latin1');
const utf = s => Buffer.from(s, 'utf16le').swap16();
const ttf = '\x00\x01\x00\x00';
const rec = (s, id=1, platform=3, encoding=1, lang=0x409) =>
  ({raw: typeof s === 'string' ? utf(s) : s, id, platform, encoding, lang});
const mac = (s, id=1) => rec(tag(s), id, 1, 0, 0);

function names(...rows) {
  let pos = 0;
  const directory = rows.map(({platform, encoding, lang, id, raw}) => {
    const entry = cat(...[platform, encoding, lang, id, raw.length, pos].map(u16));
    pos += raw.length;
    return entry;
  });
  return cat(u16(0), u16(rows.length), u16(6 + 12*rows.length), ...directory, ...rows.map(r => r.raw));
}

function style(weight, selection, size=96) {
  const b = zero(96);
  b.writeUInt16BE(4);
  b.writeUInt16BE(weight, 4);
  b.writeUInt16BE(selection, 62);
  return b.subarray(0, size);
}

// Directory order matters for duplicate tags. Allow deliberately invalid extents.
function sfnt(kind, rows, count=rows.length) {
  const power = rows.length ? 2 ** Math.floor(Math.log2(rows.length)) : 0;
  let pos = 12 + 16*rows.length;
  const payload = [];
  const entries = rows.map(([key, data, offset=pos, size=data.length]) => {
    const padded = cat(data, zero((-data.length)&3));
    let sum = 0;
    for (let i=0; i<padded.length; i+=4) sum = (sum + padded.readUInt32BE(i)) >>> 0;
    payload.push(padded);
    pos += padded.length;
    return cat(tag(key), u32(sum), u32(offset), u32(size));
  });
  return cat(tag(kind), u16(count), u16(power*16), u16(Math.log2(power || 1)),
    u16(16*(rows.length-power)), ...entries, ...payload);
}

function base(n) {
  const a = [n & 127];
  while ((n = Math.floor(n/128))) a.unshift(128 | (n & 127));
  return Buffer.from(a);
}
function woff(dir, count, data=zero(0), compressed=data.length, expanded=0) {
  const size = 48 + dir.length + data.length;
  return cat(tag('wOF2'), tag(ttf), u32(size), u16(count), u16(0), u32(expanded), u32(compressed),
    u16(1), u16(0), zero(20), dir, data);
}

export function* cases() {
  const title = names(mac('Legacy'), rec('Old'), rec(' 한글🚀 ',16,3,10,0x412), mac('Later',16));
  const os = style(750, 1);
  const head = zero(54);
  head.writeUInt16BE(2, 44);
  const full = [['OS/2', os], ['head', head], ['name', title]];
  const font = sfnt(ttf, full);
  yield ['sfnt', font];
  // Pin the Brotli stream so encoder changes do not change dataLength.
  const stream = Buffer.from(
    '1bb200f82f0e6c1bc9d6697343a1214882fe5550dbbc577b281ca4a969aa419ec8d8748f2bb6b70620a8765f' +
    '5c805dc53d0db12411d8a8240b8538508ef209801824b511b374ba466b02309657474d0ba3b8c101', 'hex');
  if (!brotliDecompressSync(stream).equals(cat(os,title))) throw Error('Bad WOFF2 fixture');
  const packed = woff(cat(Buffer.of(6),base(os.length),Buffer.of(5),base(title.length)), 2,
    stream, undefined, sfnt(ttf,[full[0],full[2]]).length);
  yield ['woff2', packed, title, os];
  yield ['mac', sfnt('OTTO',[['name',names(mac('Caf\x8e'))]])];
  // WOFF1 with one uncompressed OS/2 table, rejected by sniffFont.
  const single = sfnt(ttf, [['OS/2',os]]);
  yield ['-',cat(tag('wOFF'),tag(ttf),u32(64+os.length),u16(1),u16(0),u32(single.length),
    u16(1),u16(0),zero(20),tag('OS/2'),u32(64),u32(os.length),u32(os.length),single.subarray(16,20),os)];
  // A complete 65535-entry directory ending in a name at a large decoded offset.
  const max = base(2**35-1);
  const prefix = Buffer.alloc(65534*6,cat(Buffer.of(0),max));
  yield ['-',woff(cat(prefix,Buffer.of(5),max),65535)];
  // Exact end, empty present vs absent, and a truncated record at the end.
  yield ['-',sfnt(ttf,[['OS/2',os],['name',zero(0)]])];
  yield ['-',sfnt(ttf,[['OS/2',os],['name',zero(0)]]).subarray(0,43)];
  for (const v of [0,0x80,0xa0,0xca,0xff])
    yield ['-',sfnt(ttf,[['name',names(mac(String.fromCharCode(v)+'Mac'+String.fromCharCode(v)))]])];
  for (const k of [ttf,'true','OTTO','ttcf','wOFF','wOF2','typ1','junk']) {
    yield ['-',sfnt(k,full)];
    yield ['-',sfnt(k,[])];
  }
  for (const file of [font,packed]) {
    const n = file.length;
    for (let i=0; i<=n; ++i) yield ['-',file.subarray(0,i)];
  }
  for (const weight of [0,1,100,350,400,699,900,999,1000,1001,65535])
    for (const flags of [0,1,2,64,512,65534,65535])
      for (const size of [0,5,6,62,63,64,96])
        yield ['-',sfnt('true',[['head',head],['OS/2',style(weight,flags,size)]])];
  yield ['-',sfnt(ttf,[['head',head]])];
  const named = (...r) => sfnt('OTTO',[['name',names(...r)]]);
  for (const p of [0,1,2,3,4,65535]) for (const e of [0,1,2,3,10,11,65535])
    for (const id of [0,1,2,16,17,65535]) for (const lang of [0,0x409,0x412,65535])
      yield ['-',named(mac('Mac'), rec('기본'), rec('🚀新',id,p,e,lang),mac('Last'))];
  for (const a of [mac('Mac1'),rec('First'),mac('Mac16',16),rec('Typographic',16)]) {
    for (const b of [mac('Mac2'),rec('Last'),mac('M16',16),rec('Last16',16),rec('',16),rec(' ',16)])
      yield ['-',named(a,b)];
  }
  for (const c of [9,10,11,12,13,32,133,160,5760,6158,...Array.from({length:12},(_,i)=>8192+i),
    8232,8233,8239,8287,12288,65279,0,0xd800,0xdbff,0xdc00,0xdfff,0xfffd]) {
    const ch = String.fromCharCode(c);
    yield ['-',named(rec(ch+'한'+ch+'💡'+ch))];
    yield ['-',named(rec('fallback'),rec(ch,16))];
  }
  for (const text of ['\ud800\ud800\udc00','\udfff\udbff','\udbff\udfff','\ud800\udc00',
    ' \ufeff\ud800\u3000','\ufffd\ud800\ufffd\udc00','a'.repeat(256),'a'.repeat(257),'긴'.repeat(4096)])
    yield ['-',named(rec(text))];
  yield ['-',named(mac('\xca abc\xca'))];
  yield ['-',named(rec(Buffer.from(Array.from({length:256},(_,i)=>i)),1,1,0))];
  for (let n=0;n<=514;n++)
    yield ['-',named(rec('base'),rec(Buffer.alloc(n,0x41),16))];
  // Reuse a single 512-byte span. The last record may fit exactly or exceed the budget.
  for (const p of [0,1,2]) for (const count of [127,128,129,512,1024]) {
    const row = cat(u16(p),u16(0),u16(0),u16(1),u16(512),u16(0));
    const last = cat(u16(0),u16(1),u16(0),u16(16),u16(512),u16(512));
    const table = cat(u16(0),u16(count+1),u16(6+12*(count+1)),...Array(count).fill(row),last,
      Buffer.alloc(512,65),Buffer.alloc(512,66));
    yield ['-',sfnt(ttf,[['name',table]])];
  }
  for (let i=0;i<title.length;i++) yield ['-',sfnt(ttf,[['name',title.subarray(0,i)]])];
  for (const at of [0,2,4,14,16]) for (const v of [0,1,511,512,513,65535]) {
    const t = Buffer.from(title);
    t.writeUInt16BE(v,at);
    yield ['-',sfnt(ttf,[['name',t]])];
  }
  for (const key of ['name','OS/2']) {
    const eof = sfnt(ttf,[...full,[key,zero(0)]]).length;
    for (const off of [0,12,44,eof-1,eof,eof+1,0x7fffffff,0xffffffff])
      for (const len of [0,1,4,63,64,0x80000000,0xffffffff])
        yield ['-',sfnt(ttf,[...full,[key,zero(0),off,len]])];
    yield ['-',sfnt(ttf,[...full,[key,key==='name'?names(rec('duplicate')):style(1000,0)]])];
    yield ['-',sfnt(ttf,[[key,zero(0)]],65535)];
  }
  for (let flags=0;flags<256;flags++) {
    const known = flags & 63;
    for (const t of known===63 ? ['name','OS/2','glyf','loca','abcd'] : ['']) {
      const outline = [10,11].includes(known) || ['glyf','loca'].includes(t);
      const extra = outline === (flags < 64);
      for (const size of [0,127,128,16384,0xffffffff,2**35-1]) {
        const row = cat(Buffer.of(flags),tag(t),base(size),extra ? base(257) : zero(0));
        yield ['-',woff(cat(row,Buffer.of(5,0,6,2)),3,zero(0),0xffffffff)];
        if (extra) yield ['-',woff(row.subarray(0,-1),1)];
      }
    }
  }
  for (const count of [0,1,2,65535]) for (const dir of [[],[63],[63,1,2,3],[5,128,1],
    [5,128,128,128,128,128,0],[10,0],[6,0,6,1],[5,255,255,255,255,127]]) {
    yield ['-',woff(Buffer.from(dir),count)];
  }
}
