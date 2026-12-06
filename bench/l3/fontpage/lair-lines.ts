// @source src/logic/local-fonts.ts 87-99
export const fontNameKey = (name: string): string => normalizeLocalFontName(name).toLocaleLowerCase();
export const hasInstalledFont = (installed: string[], name: string): boolean => { const key = fontNameKey(name); return installed.some(family => fontNameKey(family) === key); };

/** 한 페이지만. limit 은 1~500, 기본 100. */
export async function localFontsPage(offset = 0, limit = 100): Promise<LocalFontsPage> {
  const start = Number.isInteger(offset) && offset > 0 ? offset : 0;
  const size = Math.min(500, Math.max(1, Number.isInteger(limit) ? limit : 100));
  const families = await localFontFamilies();
  if (!Array.isArray(families)) return { fonts: [], total: 0, offset: start, reason: families };
  const fonts = families.slice(start, start + size);
  const next = start + fonts.length;
  return { fonts, total: families.length, offset: start, ...(next < families.length ? { nextOffset: next } : {}) };
}
// @source src/logic/theme-values.ts 134-134
export const normalizeLocalFontName = (name: string): string => name.trim().normalize('NFC');
// @source src/logic/theme-font-check.ts 9-34
export function localNamesByKey(values: Record<string, unknown>): Map<string, string[]> {
  const wanted = new Map<string, string[]>();
  for (const [key, value] of Object.entries(values)) {
    if (themeToken(key)?.kind !== 'font' || !Array.isArray(value)) continue;
    const names = value.flatMap(entry => (typeof entry === 'object' && entry !== null && typeof (entry as { local?: unknown }).local === 'string' ? [normalizeLocalFontName((entry as { local: string }).local)] : []));
    if (names.length) wanted.set(key, names);
  }
  return wanted;
}

/**
 * font 값의 local 이름 중 설치 목록에 없는 것(키 → 없는 이름들). 목록을 읽을 수 없거나 deadline(epoch ms)을 넘기면 null(검사 못 함: 부르는 쪽이 그 키를 미확인으로 돌려준다).
 * 저장 승인이라 기억한 목록을 쓰지 않고 새로 한 번만 읽는다(방금 지운 글꼴을 승인하거나 방금 설치한 글꼴을 놓치지 않게). 이름은 대소문자·정규형을 무시하고 비교한다.
 */
export async function missingLocalFonts(values: Record<string, unknown>, deadline?: number): Promise<Map<string, string[]> | null> {
  const wanted = localNamesByKey(values);
  if (!wanted.size) return new Map();
  const installed = await localFontFamilies({ fresh: true, deadline });
  if (!Array.isArray(installed)) return null;
  const missing = new Map<string, string[]>();
  for (const [key, names] of wanted) {
    const absent = names.filter(name => !hasInstalledFont(installed, name));
    if (absent.length) missing.set(key, absent);
  }
  return missing;
}
