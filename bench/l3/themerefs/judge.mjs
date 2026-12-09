import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/logic/theme-package.ts at 9c8d6e0f8: rewriteThemePackageReferences 235-260,
// rewriteThemePackageIconSource 262-266, rebuildThemePackageLicenses 268-278; assembled and sha256-checked by run.py)
// and prints one answer per case. Stub: THEME_BG_AREAS (theme-catalog.ts:130). The refs Maps are built with Map.set in
// list order, as createThemePackageReferences callers do (a later duplicate key keeps the first place and the last value).
const [source, data] = process.argv.slice(2);
globalThis.THEME_BG_AREAS = ['window', 'sidebar', 'chat', 'panel'];
const AREAS = ['window', 'sidebar', 'chat', 'panel', 'target'];
const LICENSES = ['MIT', 'ISC', 'Apache-2.0', 'OFL-1.1', 'CC0-1.0', 'user', 'own'];

const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const opt = text => text === undefined || text === null ? '~' : hex(text);
const view = new DataView(new ArrayBuffer(8));
const bits = value => { view.setFloat64(0, value); return view.getBigUint64(0).toString(); };
const join = list => list.length ? list.join(';') : '-';

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
const api = await import('data:text/javascript;base64,' + Buffer.from(javascript).toString('base64'));

// Case data -> Lair objects.
const fontOf = f => {
  const font = { file: f.file, family: f.family, weight: f.weight, style: f.style, license: f.license, source: f.source };
  if (f.notice !== 'absent') font.notice = f.notice;
  return font;
};
const valueOf = v => v.t === 's' ? v.s : v.t === 'n' ? v.n : v.list.map(([file, name]) => file ? { file: name } : { local: name });
const mapOf = pairs => Object.fromEntries(pairs.map(([k, v]) => [k, valueOf(v)]));
const sourceOf = s => {
  const out = { license: LICENSES[s.license] };
  if (s.source !== null) out.source = s.source;
  if (s.notice !== null) out.notice = s.notice;
  return out;
};
const iconsOf = icons => ({ file: icons.file, count: icons.count, sources: icons.sources.map(sourceOf) });
const bgOf = b => {
  const bg = { image: b.image, opacity: b.opacity, fit: b.fit, position: b.position, blur: b.blur };
  if (b.range !== null) bg.range = b.range;
  return bg;
};
const themeOf = c => {
  const theme = {
    name: c.name, values: mapOf(c.values), light: mapOf(c.light), dark: mapOf(c.dark),
    backgrounds: Object.fromEntries(c.bgs.map(b => [AREAS[b.area], bgOf(b)])),
    fonts: Object.fromEntries(c.fonts.map(([id, f]) => [id, fontOf(f)])),
  };
  if (c.icons !== null) theme.icons = iconsOf(c.icons);
  return theme;
};

// Lair objects -> answer text (harness.rs prints the same shape).
const showFont = f => {
  const notice = !('notice' in f) ? 'A' : f.notice === null ? 'N' : 'I' + hex(f.notice);
  return [hex(f.file), hex(f.family), bits(f.weight), hex(f.style), hex(f.license), hex(f.source), notice].join(':');
};
const showValue = v => typeof v === 'string' ? 'T' + hex(v) : typeof v === 'number' ? 'N' + bits(v)
  : 'F' + v.map(e => 'local' in e ? 'L' + hex(e.local) : 'F' + hex(e.file)).join(',');
const showMap = map => join(Object.entries(map).map(([k, v]) => `${hex(k)}=${showValue(v)}`));
const showSource = s => `${LICENSES.indexOf(s.license)}/${opt(s.source)}/${opt(s.notice)}`;
const showIcons = icons => icons === undefined ? '~' : `${hex(icons.file)}:${icons.count}:${icons.sources.map(showSource).join(',')}`;
const showBg = ([area, b]) => {
  const extra = Object.keys(b).filter(k => !['image', 'opacity', 'fit', 'position', 'blur', 'range'].includes(k));
  if (extra.length) throw new Error('unexpected background keys ' + extra);
  return `${AREAS.indexOf(area)}:${opt(b.image)}:${bits(b.opacity)}:${b.fit}:${b.position}:${bits(b.blur)}:${b.range ? b.range.join('-') : '~'}`;
};

function run(c) {
  switch (c.op) {
    case 'R': {
      const refs = api.createThemePackageReferences();
      for (const [name, file, range] of c.images) refs.images.set(name, range === null ? { file } : { file, range });
      for (const [file, id, font] of c.refs) refs.fonts.set(file, { id, font: fontOf(font) });
      const t = api.rewriteThemePackageReferences(themeOf(c), refs);
      return [hex(t.name), showMap(t.values), showMap(t.light), showMap(t.dark), join(Object.entries(t.backgrounds).map(showBg)),
        join(Object.entries(t.fonts).map(([id, f]) => `${hex(id)}:${showFont(f)}`)), showIcons(t.icons)].join('|');
    }
    case 'I': {
      const refs = api.createThemePackageReferences();
      for (const [name, file] of c.notices) refs.iconNotices.set(name, file);
      const out = api.rewriteThemePackageIconSource(sourceOf(c.source), refs);
      const extra = Object.keys(out).filter(k => !['license', 'source', 'notice'].includes(k));
      if (extra.length) throw new Error('unexpected source keys ' + extra);
      return showSource(out);
    }
    case 'C': {
      const theme = { fonts: Object.fromEntries(c.fonts.map(([id, f]) => [id, fontOf(f)])) };
      if (c.icons !== null) theme.icons = iconsOf(c.icons);
      return join(api.rebuildThemePackageLicenses(theme).map(row =>
        `${row.kind === 'font' ? 0 : 1}:${hex(row.name)}:${'count' in row ? String(row.count) : '~'}:${hex(row.license)}:${hex(row.source)}:${opt(row.notice)}`));
    }
    default: throw new Error('op ' + c.op);
  }
}

const cases = JSON.parse(readFileSync(data, 'utf8'));
console.log(cases.map(run).join('\n'));
