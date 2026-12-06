// @source src/desktop/browser/autofill.ts 220, 445-495, 505-517, 532-533
const SIGNATURE_LIMIT = 100_000;

/** 코드 칸 찾기 스크립트가 돌려준 meta 글을 검사해 읽는다(칸 순번은 0부터 빠짐없이). 모양이 틀리거나 서명이 너무 길면 null */
function readCodeMeta(text: string): { count: number; single: { e: number; sig: string } | null; groups: { e: number; sig: string }[][] } | null {
  try {
    const raw = JSON.parse(text) as Params | null;
    if (!raw || typeof raw !== 'object' || !Array.isArray(raw.groups) || raw.groups.length > BROWSER_FILL_LIMITS.fields) return null;
    let count = 0;
    const read = (value: unknown): { e: number; sig: string } | null => {
      const field = value as Params | null;
      if (!field || field.e !== count || typeof field.sig !== 'string' || field.sig.length > SIGNATURE_LIMIT) return null;
      count++;
      return { e: field.e, sig: field.sig };
    };
    let single: { e: number; sig: string } | null = null;
    if (raw.single !== null) {
      single = read(raw.single);
      if (!single) return null;
    }
    const groups: { e: number; sig: string }[][] = [];
    for (const group of raw.groups as unknown[]) {
      if (!Array.isArray(group) || group.length < 2 || group.length > 8) return null;
      const fields: { e: number; sig: string }[] = [];
      for (const each of group) {
        const field = read(each);
        if (!field) return null;
        fields.push(field);
      }
      groups.push(fields);
    }
    if (count > BROWSER_FILL_LIMITS.fields || (!single && !groups.length)) return null;
    return { count, single, groups };
  } catch { return null; }
}

/** 칸 서명 글에서 maxLength 를 읽는다(없으면 -1). 모양이 틀리면 null */
function maxLengthOfSig(sig: string): number | null {
  try {
    const parsed = JSON.parse(sig) as unknown;
    const max = Array.isArray(parsed) ? parsed[5] : undefined;
    return typeof max === 'number' && Number.isInteger(max) ? max : null;
  } catch { return null; }
}

/** 칸 서명 글에 든 select option 수(select 가 아니거나 모양이 틀리면 0) */
function selectOptionCount(sig: string): number {
  try {
    const parsed = JSON.parse(sig) as unknown;
    const options = Array.isArray(parsed) ? parsed[6] : undefined;
    return Array.isArray(options) ? options.length : 0;
  } catch { return 0; }
}



/**
 * 코드 자릿수를 안 뒤 쓸 칸을 정한다. 단일 칸 후보가 있고 그 maxlength 가 없거나(-1) 자릿수 이상이면 단일 칸이 먼저.
 * 아니면 칸 수가 자릿수와 같은 무리가 정확히 하나일 때 그 무리. 없거나 둘 이상이면 null(모호하면 넣지 않는다). 돌려주는 칸은 늘 계획의 후보 안에 있다.
 */
function pickCodeFields(plan: CodePlan, digits: number): SignedRef[] | null {
  if (plan.single) {
    const max = maxLengthOfSig(plan.single.sig);
    if (max !== null && (max < 0 || max >= digits)) return [plan.single];
  }
  const fits = plan.groups.filter(group => group.length === digits);
  return fits.length === 1 ? fits[0]! : null;
}

const needKinds = (field: { kind: BrowserProfileKind; conv: ProfileConv }): BrowserProfileKind[] =>
  field.conv === 'street-lines' || field.conv === 'street-join' ? ['address-line1', 'address-line2'] : [field.kind];

// @source src/shared/browser-origins.ts 50
export const BROWSER_FILL_LIMITS = { fields: 30, profiles: 20, label: 40, value: 200, street: 500 } as const;
