// url_parts and url_parse against `new URL` over a generated corpus. tests/iod/fs.py runs
// `gen`, then the Rust probe (urls.hex to urls.out), then `check`.
"use strict";
const fs = require("fs");

let state = 0x9e3779b9;
const pick = (list) => {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return list[(state >>> 0) % list.length];
};

const schemes = ["http", "HTTPS", "ws", "ftp", "file", "data", "mailto", "a", "web+demo", "blob", "git+ssh", "1a", ""];
const slashes = [":", ":/", "://", ":///", ":////", ":\\\\", ":\\/", ""];
const users = ["", "", "", "@", ":@", "u@", "u:p@", ":p@", "u:@", "@@", "u@v@", "\u00fc:\u00f1@", "%40 :\"@"];
const hosts = [
  "", "", "h", "Ex.COM", "localhost", "[::1]", "[1:0::ffff:1.2.3.4]", "[x]", "1.2.3.4", "0x7f.1", "999.999.999.999",
  "4294967296", "09", "1.2.3.4.", "\ud55c\uad6d.kr", "xn--3e0b707e", "xn--a", "xn--", "a%41", "%zz", "%00", "a b",
  "a..b", ".", "C:", "c|", "a_b", "*", "-a-.com", "ab--c", "fa\u00df.de", "\u00df", "\u200d", "a\u200cb", "a\u00adb",
  "\uff41\uff42.com", "\u3002", "a\u3002b", "\u0660.com", "\u05d0a", "\u03a3\u03c2", "\ud83d\ude00", "a<b", "a^b", "a|b", "xn--xn--http",
  // Right-to-left domains: the bidi rule.
  "3com.xn--4dbc.com", "_dmarc.xn--4dbc.com", "1.xn--4dbc.com", "a-.\u05d0", "_\u05d0", "1\u05d0", "-\u05d0", "a\u05d0",
  "a\u05d0b", "\u05d0_", "\u05d01\u0661", "1\u05d0\u0661", "\u0627\u0661.a", "a\u0661", "xn--a-0hc", "xn--_-0hc",
  "\u0628\u200c\u0628_", "a\u094d\u200c\u200c", "\u0c5c\u05d0", "\u0628a\u200c\u0628", "\u07ca\u200c\u07ca",
  "\u0915\u094d\u200c\u0915\u094d\u200c\u0915",
];
const ports = ["", "", "", ":", ":80", ":443", ":21", ":8080", ":0", ":65535", ":65536", ":8a", ":00080"];
const paths = [
  "", "/", "//", "/a/b", "//a//", "/..", "/./", "/a/..//x", "/%2e%2E/x", "\\b", "C:/..", "/C:/..", "/C|/x",
  "/C:/../x", "C|", "..", ".", " ", "a ", "a  ", "a b", "%", "%zz", "%41", "\u00e9", "\"<>`{}", "|^", "'", "[]",
  "a\u0000b", "\u007f", ".//p", "/..//x",
];
const queries = ["", "", "?", "?q", "? ", "? x", "?\u00e9'\"<>", "?a b#", "?%zz"];
const fragments = ["", "", "#", "#f", "# ", "#\u00e9`\"<>", "##", "#?"];
const tokens = [
  ":", ":", "/", "/", "/", "\\", "@", "?", "#", ".", "..", " ", " ", "%", "[", "]", "a", "h", "C", "|", "\u00e9",
  "\t", "\n", "\u0000", "\u001f", "0", "1", "x", "file", "http", "data", "a:", "file:", "%2e", "xn--", "\u3002",
  "localhost", "80", "\u00a0", "\ufeff",
];

function corpus() {
  const out = [
    "file:////foo", "data:a ?x", "data:a  #x", "a://:@/x", "a://@", "a://@?q", "sc://:@#f", "file://localhost//a//../..",
    "http://a/C:/..", "not a url",
  ];
  // Every scheme with every slash form, then every value of each part.
  for (const s of schemes) for (const sl of slashes) for (const h of ["h", "", "C:"]) out.push(s + sl + h + "/p q ?q#f");
  for (const s of schemes) {
    for (const u of users) for (const h of hosts) out.push(s + "://" + u + h + "/x");
    for (const h of ["h", ""]) for (const p of ports) out.push(s + "://" + h + p + "/x");
    for (const p of paths) {
      out.push(s + ":" + p, s + "://h" + p, s + ":///" + p);
      for (const q of queries) out.push(s + ":" + p + q);
      for (const f of fragments) out.push(s + ":" + p + f);
    }
  }
  for (let i = 0; i < 40000; i++) {
    let text = pick(schemes) + pick(slashes) + pick(users) + pick(hosts) + pick(ports) + pick(paths)
      + pick(queries) + pick(fragments);
    if (i % 4 === 0) {
      const at = pick([...Array(text.length + 1).keys()]);
      text = text.slice(0, at) + pick(["\t", "\n", "\r", " ", "\\", "@", ":", "/"]) + text.slice(at);
    }
    if (i % 7 === 0) text = pick([" ", "\u0000 ", "\t"]) + text + pick([" ", "  \u001f", "\n"]);
    out.push(text);
  }
  for (let i = 0; i < 60000; i++) {
    let text = pick(["", "", "http:", "file:", "a:", "data:", "a://", "file://"]);
    for (let n = pick([1, 2, 3, 4, 6, 8, 12]); n > 0; n--) text += pick(tokens);
    out.push(text);
  }
  // A lone surrogate from a cut pair is no UTF-8, so Pruv cannot receive it.
  return [...new Set(out.map((t) => Buffer.from(t).toString()))];
}

// The three values the probe prints for one input, as `new URL` gives them.
function expected(text) {
  let u;
  try {
    u = new URL(text);
  } catch {
    return { parts: "", href: null, fields: "" };
  }
  const scheme = u.protocol.slice(0, -1);
  const query = u.search.slice(1);
  const fragment = u.hash.slice(1);
  return {
    parts: [scheme, u.host, u.hostname, u.pathname, query, fragment].join("\n"),
    href: u.href,
    fields: [scheme, u.username, u.password, u.hostname, u.port, u.pathname, query, fragment].join("\n"),
  };
}

// The URL parser drops tabs and newlines, so a host is looked for without them.
const untabbed = (text) => text.replace(/[\t\n\r]/g, "");

// Differences that SPEC.md R-6d-13a lists, by name. A difference outside them fails.
const dotDot = (text) => /(\.|%2e){2}/i.test(untabbed(text));
const known = {
  // Kept by url_parse, removed by new URL: a drive-letter segment before `..` outside the first segment of a
  // file path (`http://a/C:/..`).
  "drive letter kept": (text, got, want) => got.href !== null && want.href !== null && got.href !== want.href
    && dotDot(text)
    && /\/[A-Za-z][:|]([/\\?#]|$)/.test(got.href),
  // Kept by new URL, removed by url_parse: a first file segment that only starts like a drive letter
  // (`file:///a:b/..`). The URL Standard removes it.
  "file a:b segment": (text, got, want) => got.href !== null && want.href !== null && dotDot(text)
    && /^file:\/\/[^/]*\/[A-Za-z]:[^/?#]/.test(want.href) && got.href.length < want.href.length,
  // Host names: the IDNA tables differ, and Node's joiner check is shorter. url_parse rejects
  // `http://a\u094d\u200c\u200c` and `http://\u0628a\u200c\u0628` and accepts `http://xn--xn--http`,
  // `http://\u0c5c\u05d0` and `http://\u07ca\u200c\u07ca`; new URL does the opposite.
  "idna rejected": (text, got, want) => got.href === null && want.href !== null
    && /\u200c\u200c|\u0628a\u200c\u0628/.test(untabbed(text)),
  "idna accepted": (text, got, want) => got.href !== null && want.href === null
    && (/xn--xn--|xn--4db564a/.test(got.href) || untabbed(text).includes("\u07ca\u200c\u07ca")),
};

const unhex = (text) => Buffer.from(text, "hex").toString();

if (process.argv[2] === "gen") {
  fs.writeFileSync("urls.hex", corpus().map((t) => Buffer.from(t).toString("hex") + "\n").join(""));
} else {
  // Every line ends in a newline, and its last fields may be empty.
  const lines = fs.readFileSync("urls.out", "utf8").split("\n").slice(0, -1);
  const total = corpus().length;
  if (lines.length !== total) throw new Error(`${lines.length} results for ${total} inputs`);
  const seen = {};
  const unknown = [];
  for (const line of lines) {
    const [input, parts, href, fields] = line.split("\t");
    const text = unhex(input);
    const got = { parts: unhex(parts), href: href === "-" ? null : unhex(href), fields: unhex(fields) };
    const want = expected(text);
    if (got.parts === want.parts && got.href === want.href && got.fields === want.fields) continue;
    const name = Object.keys(known).find((n) => known[n](text, got, want));
    if (name) seen[name] = (seen[name] || 0) + 1;
    else unknown.push({ text, got: got.href, want: want.href, fields: got.href === want.href ? [got, want] : undefined });
  }
  console.log(`urls: ${total} inputs against new URL, known differences ${JSON.stringify(seen)}`);
  const missing = Object.keys(known).filter((n) => !seen[n]);
  if (unknown.length || missing.length) {
    for (const u of unknown.slice(0, 40)) console.log(JSON.stringify(u));
    if (process.env.URL_DIFF_OUT) fs.writeFileSync(process.env.URL_DIFF_OUT, JSON.stringify(unknown));
    throw new Error(`urls: ${unknown.length} unlisted differences; listed ones not seen: ${missing}`);
  }
}
