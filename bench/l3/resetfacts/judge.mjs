import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";

const [tree, fixture, ...outputs] = process.argv.slice(2);
const source = fs.readFileSync(path.join(tree, "src/backend/reset-credit-facts.ts"), "utf8")
    .replaceAll("\r\n", "\n");
const pin = "a37cf4664cca7afda54dc129de08e2a867321c961335630dacc4af480db9ddca";
if (createHash("sha256").update(source).digest("hex") !== pin) {
    throw Error("Source differs from Lair b7af0679 reset-credit-facts.ts");
}
const lines = source.split("\n");
const windowBody = lines.slice(15, 21).join("\n")
    .replace("window: LimitWindow, ko: boolean): string", "window, ko)");
const factsBody = lines.slice(26, 62).join("\n")
    .replace("export function resetCreditFactsText(facts: ResetCreditFacts, language: EngineLanguage, withBalance: boolean, now = Date.now()): string",
        "function resetCreditFactsText(facts, language, withBalance, now = Date.now())")
    .replace("(iso: string | undefined): string", "(iso)")
    .replace(".reduce<LimitWindow | undefined>", ".reduce")
    .replace("originalReset!", "originalReset");
const oracle = new Function("Date", "resetIsNear",
    [lines[12], windowBody, factsBody, "return { windowName, resetCreditFactsText };"].join("\n"));

const now = Date.UTC(2026, 0, 1);
const formatTime = (at, locale) => new Date(at).toLocaleString(locale, { timeZone: "UTC" });
class FixtureDate {
    static parse = Date.parse;
    constructor(at) { this.at = at; }
    toLocaleString(locale) { return formatTime(this.at, locale); }
}

const iso = offset => typeof offset === "number" ? new Date(now + offset).toISOString() : offset;
const hex = value => Buffer.from(value, "utf8").toString("hex") || "-";
const cases = JSON.parse(fs.readFileSync(fixture, "utf8"));

function prepare(input) {
    const { op, ko } = input;
    if (op === "window") {
        const { window } = input;
        const { windowName } = oracle(FixtureDate, () => false);
        return {
            wire: [op, +ko, window.minutes, +(window.label != null), hex(window.label ?? ""), hex(window.id)],
            expected: windowName(window, ko),
        };
    }
    const { name, original, withBalance, near, limits } = input;
    const windows = (limits?.windows ?? []).map(row => ({ ...row, resetsAt: iso(row.reset) }));
    const resetCredits = limits?.resetCredits;
    const credits = limits?.credits;
    const facts = {
        name,
        limitResetsAt: iso(original),
        limits: limits && {
            windows,
            resetCredits: resetCredits && {
                ...resetCredits,
                earliestExpiresAt: iso(resetCredits.expiry),
            },
            credits,
        },
    };
    const isNear = (at, clock) => near && Date.parse(at) > clock;
    const { resetCreditFactsText } = oracle(FixtureDate, isNear);
    const expected = resetCreditFactsText(facts, ko ? "ko" : "en", withBalance, now);

    const locale = ko ? "ko-KR" : "en-US";
    const time = value => {
        const at = Date.parse(value);
        return Number.isFinite(at) ? formatTime(at, locale) : "";
    };
    const ordered = windows.filter(window => !window.scope)
        .sort((a, b) => b.usedPercent - a.usedPercent);
    const chosen = facts.limitResetsAt ?? ordered[0]?.resetsAt;
    const diff = Date.parse(chosen) - now;
    const balance = credits?.balance === undefined ? NaN : Number(credits.balance);
    const balanceText = Number.isFinite(balance)
        ? balance.toLocaleString(locale, { maximumFractionDigits: 0 })
        : "";
    const values = [...new Set(windows.map(row => row.usedPercent))].sort((a, b) => a - b);
    const wire = [
        op, +ko, +withBalance, +isNear(chosen, now), Number.isFinite(diff) ? diff : 0,
        hex(name), +(facts.limitResetsAt != null), hex(time(facts.limitResetsAt)),
        hex(resetCredits ? String(resetCredits.available) : ""), hex(time(iso(resetCredits?.expiry))),
        +Boolean(credits?.unlimited), +Boolean(credits?.hasCredits), hex(balanceText), windows.length,
    ];
    for (const row of windows) {
        wire.push(row.minutes, +Boolean(row.scope), values.indexOf(row.usedPercent), +(row.label != null),
            hex(row.label ?? ""), hex(row.id), hex(String(row.usedPercent)), hex(time(row.resetsAt)));
    }
    return { wire, expected };
}

const prepared = cases.map(prepare);
if (outputs[0] === "--wire") {
    fs.writeFileSync(outputs[1], prepared.map(row => row.wire.join(" ")).join("\n") + "\n");
} else {
    const reports = outputs.map(file => {
        const got = fs.readFileSync(file, "utf8").trimEnd().split("\n");
        if (got.length !== prepared.length) throw Error(file + ": unexpected number of results");
        const examples = [];
        let differences = 0;
        prepared.forEach(({ expected }, i) => {
            if (hex(expected) === got[i]) return;
            differences++;
            if (examples.length < 8) {
                const actual = got[i] === "-" ? "" : Buffer.from(got[i], "hex").toString("utf8");
                examples.push({ index: i, input: cases[i], expected, actual });
            }
        });
        return { differences, examples, knownDifferences: 0 };
    });
    console.log(JSON.stringify(reports));
}
