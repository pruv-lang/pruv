import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

// Exact lines from Lair 8bd72631.
const pinned = [
  [
    46,
    "type SearchSpot = { index: number; length: number };"
  ],
  [
    49,
    "const SNIPPET_REACH = 400;"
  ],
  [
    50,
    "/** 조각 문맥에서 지우는 태그 모양 토큰(`</invoke>`, `<parameter name=\"x\">` 같은 것, B-764). */"
  ],
  [
    51,
    "const SNIPPET_TAG = /<\\/?[A-Za-z][\\w:.-]*(?:\\s[^<>]*)?\\/?>/g;"
  ],
  [
    52,
    "/** 창 뒤끝에서 닫히지 않은 채 끝까지 가는 태그 잔여(창보다 긴 태그도 여기서 지운다, B-764). */"
  ],
  [
    53,
    "const SNIPPET_TAG_OPEN_TAIL = /<\\/?[A-Za-z][^<>]*$/;"
  ],
  [
    168,
    "    const snippet = (value: string, spot: SearchSpot): string => {"
  ],
  [
    169,
    "      // 좁은 사이드바의 두 줄 안에 일치가 보이게 앞은 짧게 둔다(docs/notes/search-2026-09-24.md 5번)."
  ],
  [
    170,
    "      // 태그 모양 토큰은 공백으로 지우되, 일치 글자는 태그 안에 있어도 남긴다(B-764)."
  ],
  [
    171,
    "      // 지운 뒤 보이는 글자로 앞 14자·뒤 70자가 되게 먼저 넓게 자른 창 안에서만 찾는다(본문 전체를 훑지 않는다)."
  ],
  [
    172,
    "      const matchEnd = spot.index + spot.length;"
  ],
  [
    173,
    "      const highAt = (text: string, at: number) => { const unit = text.charCodeAt(at); return unit >= 0xd800 && unit <= 0xdbff; };"
  ],
  [
    174,
    "      const lowAt = (text: string, at: number) => { const unit = text.charCodeAt(at); return unit >= 0xdc00 && unit <= 0xdfff; };"
  ],
  [
    175,
    "      let from = Math.max(0, spot.index - SNIPPET_REACH);"
  ],
  [
    176,
    "      let to = Math.min(value.length, matchEnd + SNIPPET_REACH);"
  ],
  [
    177,
    "      // 창 끝이 두 칸 글자를 가르지 않게 한 칸씩 넓힌다."
  ],
  [
    178,
    "      if (from > 0 && lowAt(value, from) && highAt(value, from - 1)) from--;"
  ],
  [
    179,
    "      if (to < value.length && highAt(value, to - 1) && lowAt(value, to)) to++;"
  ],
  [
    180,
    "      // 창(span). 이후 탐색은 이 창과 창 앞 최대 SNIPPET_REACH 자 안에서만 한다."
  ],
  [
    181,
    "      const span = value.slice(from, to);"
  ],
  [
    182,
    "      const matchFrom = spot.index - from;"
  ],
  [
    183,
    "      const matchTo = matchEnd - from;"
  ],
  [
    184,
    "      // 지울 글자 표시. 일치 구간 글자는 표시하지 않는다(태그 안 일치는 일치 글자만 남는다)."
  ],
  [
    185,
    "      const blank = new Uint8Array(span.length);"
  ],
  [
    186,
    "      const erase = (start: number, end: number) => {"
  ],
  [
    187,
    "        for (let at = start; at < end; at++) if (at < matchFrom || at >= matchTo) blank[at] = 1;"
  ],
  [
    188,
    "      };"
  ],
  [
    189,
    "      SNIPPET_TAG.lastIndex = 0;"
  ],
  [
    190,
    "      for (let token = SNIPPET_TAG.exec(span); token; token = SNIPPET_TAG.exec(span)) erase(token.index, token.index + token[0].length);"
  ],
  [
    191,
    "      // 창 앞끝 반쪽: 창 앞(최대 SNIPPET_REACH 자)의 마지막 '<' 가 닫히지 않은 태그 머리이고 창 안 첫 '>' 가 첫 '<' 보다 앞이면 거기까지 지운다."
  ],
  [
    192,
    "      if (from > 0) {"
  ],
  [
    193,
    "        const lead = value.slice(Math.max(0, from - SNIPPET_REACH), from);"
  ],
  [
    194,
    "        const open = lead.lastIndexOf('<');"
  ],
  [
    195,
    "        if (open >= 0 && lead.indexOf('>', open) < 0 && /^<\\/?[A-Za-z]/.test(lead.slice(open) + span.slice(0, 2))) {"
  ],
  [
    196,
    "          const close = span.indexOf('>');"
  ],
  [
    197,
    "          const next = span.indexOf('<');"
  ],
  [
    198,
    "          if (close >= 0 && (next < 0 || close < next)) erase(0, close + 1);"
  ],
  [
    199,
    "        }"
  ],
  [
    200,
    "      }"
  ],
  [
    201,
    "      // 창 뒤끝 반쪽: 창 끝까지 닫히지 않은 태그 잔여를 지운다(창보다 긴 태그도 여기서 지워진다)."
  ],
  [
    202,
    "      // 창 뒤(최대 SNIPPET_REACH 자)에서 첫 '>' 가 첫 '<' 보다 앞일 때만, 즉 태그가 창 밖에서 실제로 닫힐 때만 지운다(x<y 같은 비교식은 남긴다)."
  ],
  [
    203,
    "      if (to < value.length) {"
  ],
  [
    204,
    "        const open = SNIPPET_TAG_OPEN_TAIL.exec(span);"
  ],
  [
    205,
    "        if (open) {"
  ],
  [
    206,
    "          const trail = value.slice(to, to + SNIPPET_REACH);"
  ],
  [
    207,
    "          const close = trail.indexOf('>');"
  ],
  [
    208,
    "          const next = trail.indexOf('<');"
  ],
  [
    209,
    "          if (close >= 0 && (next < 0 || close < next)) erase(open.index, span.length);"
  ],
  [
    210,
    "        }"
  ],
  [
    211,
    "      }"
  ],
  [
    212,
    "      // 일치 위치를 잃지 않게 앞 문맥·일치·뒤 문맥을 나눠 정리한다."
  ],
  [
    213,
    "      const part = (start: number, end: number) => {"
  ],
  [
    214,
    "        let text = '';"
  ],
  [
    215,
    "        for (let at = start; at < end; at++) text += blank[at] ? ' ' : span[at];"
  ],
  [
    216,
    "        return text;"
  ],
  [
    217,
    "      };"
  ],
  [
    218,
    "      const before = part(0, matchFrom).replace(/\\s+/g, ' ');"
  ],
  [
    219,
    "      const after = part(matchTo, span.length).replace(/\\s+/g, ' ');"
  ],
  [
    220,
    "      // 자르는 자리가 두 칸 글자를 가르면 한 칸 줄인다."
  ],
  [
    221,
    "      let headStart = Math.max(0, before.length - 14);"
  ],
  [
    222,
    "      if (headStart > 0 && lowAt(before, headStart) && highAt(before, headStart - 1)) headStart++;"
  ],
  [
    223,
    "      let tailEnd = Math.min(70, after.length);"
  ],
  [
    224,
    "      if (tailEnd < after.length && highAt(after, tailEnd - 1) && lowAt(after, tailEnd)) tailEnd--;"
  ],
  [
    225,
    "      const head = before.slice(headStart);"
  ],
  [
    226,
    "      const tail = after.slice(0, tailEnd);"
  ],
  [
    227,
    "      // 원문의 앞·뒤가 더 있으면 '…'을 붙인다."
  ],
  [
    228,
    "      const cutHead = from > 0 || head.length < before.length;"
  ],
  [
    229,
    "      const cutTail = to < value.length || tail.length < after.length;"
  ],
  [
    230,
    "      const body = `${head}${value.slice(spot.index, matchEnd)}${tail}`.replace(/\\s+/g, ' ');"
  ],
  [
    231,
    "      return `${cutHead ? '…' : ''}${body}${cutTail ? '…' : ''}`;"
  ],
  [
    232,
    "    };"
  ]
];

const [mode, ...args] = process.argv.slice(2);

function oracle(lair) {
    const source = readFileSync(join(lair, "src/backend/requests/search.ts"), "utf8")
        .replaceAll("\r\n", "\n").split("\n");
    for (const [line, expected] of pinned) {
        assert.equal(source[line - 1], expected, "Pinned search.ts line " + line);
    }
    const lines = pinned.map(([line]) => source[line - 1]);
    const snippet = lines.slice(6).join("\n")
        .replace("(value: string, spot: SearchSpot): string", "(value, spot)")
        .replaceAll("text: string, at: number", "text, at")
        .replaceAll("start: number, end: number", "start, end");
    return new Function(lines.slice(1, 6).join("\n") + "\n" + snippet
        + "\nreturn { snippet, SNIPPET_TAG, SNIPPET_TAG_OPEN_TAIL };")();
}

const byteLen = s => Buffer.byteLength(s, "utf8");
const hex = s => Buffer.from(s, "utf8").toString("hex");
const high = c => c >= 0xd800 && c <= 0xdbff;
const low = c => c >= 0xdc00 && c <= 0xdfff;
const jsSpace = [
    ...Array.from({ length: 5 }, (_, i) => 9 + i), 32, 0xa0, 0x1680,
    ...Array.from({ length: 11 }, (_, i) => 0x2000 + i),
    0x2028, 0x2029, 0x202f, 0x205f, 0x3000, 0xfeff,
].map(c => String.fromCodePoint(c));

function* samples(seed, random) {
    yield ["", "", ""];
    yield ["", "", "맨 앞"];
    yield ["맨 뒤", "", ""];
    yield ["", "🌙 한글", ""];
    yield ["<invoke name='", "한글", "'>x</invoke>"];
    yield ["<b>", "", "</b>"];
    yield ["x<y ", "x<y", " x<y" + "z".repeat(500) + "<stop>"];
    yield ["a".repeat(410) + "<<", "x", "y".repeat(450) + "<next>>"];
    yield ["<start " + "a".repeat(650), "hit", "b".repeat(650) + ">"];
    yield ["</" + "a".repeat(800), "hit", "b".repeat(800) + ">"];
    yield ["A<" + " ".repeat(399), "hit", " ".repeat(399) + ">B"];
    yield ["<", "a" + "x".repeat(398), ">"];
    yield ["<" + "a".repeat(400), "hit", ">"];
    yield ["</" + "a".repeat(399), "hit", ">"];
    yield ["<a", "hit", "b".repeat(400) + ">"];
    yield ["</a" + "x".repeat(398), "hit", ">"];
    yield ["</a" + "x".repeat(399), "hit", ">"];
    yield ["<a" + "x".repeat(399), "hit", ">"];
    yield ["😀" + "a".repeat(13), "hit", "a".repeat(69) + "😀"];
    yield ["😀" + "a".repeat(12), "hit", "a".repeat(68) + "😀"];
    yield ["α<ns:a-1.2_/> <", "hit", "> <é/> <aé> <a b='>'>"];
    yield ["a".repeat(500) + "<no>", "hit", "x<y" + "a".repeat(420)];
    for (const n of [13, 14, 15, 68, 69, 70, 398, 399, 400, 401, 798, 799, 800, 801]) {
        yield ["<a " + "😀" + "x".repeat(n), "hit", "z".repeat(n) + "😀>"];
        yield [">" + "😀" + "한".repeat(n), "", "한".repeat(n) + "😀<a"];
        yield ["<a " + "x".repeat(n) + "😀" + "x".repeat(399), "🌙",
            "x".repeat(399) + "😀" + "x".repeat(n) + ">"];
    }
    // Split at each outer lead/trail edge, with both delimiter kinds nearby.
    for (const edge of ["<", ">", "</a", "x<y"]) {
        yield [edge + "😀" + "x".repeat(799), "hit", "x".repeat(799) + "😀" + edge];
        yield [edge + "😀" + "x".repeat(399) + ">", "hit", "<a" + "x".repeat(398) + "😀" + edge];
    }
    for (const space of [...jsSpace, "\u0085", "\u180e", "\u200b", "\u2060"]) {
        yield ["before<x" + space + "k='😀'>\t", space + "hit\n \t" + space,
            " \t</x" + space + ">after"];
        yield ["<a" + space + "a<x/>", "", "<a" + space + "<b>>"];
    }
    const pick = n => {
        seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
        return Math.floor(seed / 4294967296 * n);
    };
    const atoms = ["한글", "😀", "\0", "abc", "x<y", "<", ">", "/", "<q", "</", "<δ>",
        "<tag a='😀'>", "<b/>", "</ns:a-1.2_>", "<b/a>", ">", "\u0085", ...jsSpace];
    for (let k = 0; k < random; k++) {
        const n = pick(k % 3 === 0 ? 1000 : 96);
        const chars = Array.from(Array.from({ length: n }, () => atoms[pick(atoms.length)]).join(""));
        const start = pick(chars.length + 1);
        const end = start + pick(chars.length - start + 1);
        yield [chars.slice(0, start).join(""), chars.slice(start, end).join(""), chars.slice(end).join("")];
    }
}

function prepare(lair, work, seed, random) {
    const { snippet, SNIPPET_TAG, SNIPPET_TAG_OPEN_TAIL } = oracle(lair);
    const inputs = [], expected = [];
    let splitLead = 0, splitTrail = 0;
    const angles = s => [s.indexOf("<"), s.indexOf(">"), s.lastIndexOf("<"), s.lastIndexOf(">")];
    for (const [before, match, after] of samples(seed, random)) {
        const value = before + match + after;
        const end = before.length + match.length;
        let from = Math.max(0, before.length - 400);
        let to = Math.min(value.length, end + 400);
        if (low(value.charCodeAt(from)) && high(value.charCodeAt(from - 1))) from--;
        if (high(value.charCodeAt(to - 1)) && low(value.charCodeAt(to))) to++;

        const lead = value.slice(Math.max(0, from - 400), from);
        const trail = value.slice(to, to + 400);
        if (low(lead.charCodeAt(0))) {
            splitLead++;
            assert.deepEqual(angles(lead).map(n => n < 0 ? -1 : n - 1), angles(lead.slice(1)));
        }
        if (high(trail.charCodeAt(trail.length - 1))) {
            splitTrail++;
            assert.deepEqual(angles(trail), angles(trail.slice(0, -1)));
        }

        inputs.push(["snippet", hex(value) || "-", byteLen(before), byteLen(before + match)].join(" "));
        expected.push(hex(snippet(value, { index: before.length, length: match.length })));

        const span = value.slice(from, to);
        const byteAt = index => byteLen(span.slice(0, index));
        SNIPPET_TAG.lastIndex = 0;
        const tokens = Array.from(span.matchAll(SNIPPET_TAG),
            m => byteAt(m.index) + ":" + byteAt(m.index + m[0].length) + ",").join("");
        const open = SNIPPET_TAG_OPEN_TAIL.exec(span);
        inputs.push("scan " + (hex(span) || "-"));
        expected.push(tokens + "/" + (open ? byteAt(open.index) : byteLen(span)));
    }
    assert(splitLead > 0 && splitTrail > 0, "Both raw slices must split surrogate pairs");
    writeFileSync(join(work, "inputs.txt"), inputs.join("\n") + "\n");
    writeFileSync(join(work, "expected.json"), JSON.stringify(expected));
    console.log((inputs.length / 2) + " snippets and scanner windows, split lead/trail "
        + splitLead + "/" + splitTrail);
}

function check(work, file, lane) {
    const expected = JSON.parse(readFileSync(join(work, "expected.json"), "utf8"));
    const actual = readFileSync(file, "utf8").trimEnd().split("\n");
    assert.equal(actual.length, expected.length, "Answer count");
    const bad = [0, 0];
    for (let i = 0; i < expected.length; i++) {
        const row = actual[i].split("|");
        assert.equal(row.length, 2, "Answer columns");
        if (row[lane] !== expected[i]) {
            if (bad[0] + bad[1] < 4) {
                console.error("Case", Math.floor(i / 2), i % 2 ? "scan" : "snippet",
                    "expected", expected[i], "got", row[lane]);
            }
            bad[i % 2]++;
        }
    }
    console.log("differences: snippets " + bad[0] + ", scanner windows " + bad[1]);
    if (bad[0] + bad[1] !== 0) process.exitCode = 1;
}

if (mode === "prepare") prepare(args[0], args[1], Number(args[2]), Number(args[3]));
else if (mode === "check") check(args[0], args[1], Number(args[2]));
else throw new Error("Unknown judge mode");
