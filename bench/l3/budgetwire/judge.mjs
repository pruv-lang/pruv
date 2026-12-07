import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { runInNewContext } from "node:vm";

const [seed, random] = process.argv.slice(2).map(Number);
const source = JSON.parse(readFileSync(0, "utf8"))["budget-wiring.ts"];
const lines = source.replaceAll("\r\n", "\n").split("\n");

// SHA-256 of each complete consecutive cut at 03f76602a (joined with LF).
const cuts = [
    [103,110,"2f285be264631b26c67fc3f1c280facee892e5a0a4ab83b8ac91241d5ba23660"],
    [199,217,"f920b76f5a51cc6eb210c6c6b768c7defa1a096b57ca8eb144031302944ee563"],
    [250,260,"3095dc005223dd8b904a3634233e4944597e87d477914e2a1205ed74ca9698db"],
    [265,267,"ba7f09d08b5d9b6f2b2e99ab93a4bd9dde207445e35b9afefbd5ab51391aa863"],
    [270,272,"5786cdd672e9c778e3a482385f98cd560ae3a564325d0e9cf21bbcddd0b14f7d"],
    [278,286,"c883a976b09eb8b9e675839b7e7cd46ebbaeb5710ecc87379fc02c57e0a5f838"],
    [300,303,"26b6be201d7e7cd78ae33582eb15df7c2af116ffa7b35a6effd80dbdeb9b56e3"],
    [328,340,"f66ac791d45436eab6ff800bcbd0eea1754214fbe468fc68fc755f26b2522cce"],
    [343,347,"7600a312b75fb8d62dca385ffaccefcba14bda2281c4ded20821058a43a2a01f"],
    [364,366,"691079fe16cf859c6150f8b32dcc95be7bac78302bcdcfeddc3c6ab0e30ceefb"],
    [445,455,"dd8b79879c62d30da6c8a72a380c024481e1d81c07226015cad217b6a910628d"],
    [462,465,"f7f932bc23e68f68eca7ea243b2c2958fa0ac4f1eed6c33b134ba3dcc4f8505d"],
    [468,471,"3c4176925b9f619e91f6f583f723b22ddd86557eca7d74977cc59a4baed9613a"],
    [486,491,"91b5ef5e8f3b0a5a85fac41855db9f1ae1d81d5a940135247e89ffb2400c1c0e"],
    [496,501,"d1b022591d579874436a335e829ca0468b18d7bdc6b2ba5f29a42fdccd04ac2e"],
    [507,517,"beb8acc43d2ec163bb76518658cf8c8d39d3fb0e7633145c5c13bb86c006916c"],
    [520,524,"87073bb07e64bbd12f23c5228fd41250b0e4360daec734727a983e7ccddd4b4d"],
    [541,548,"a641d9828325c812245294387c92cd73aa4cbf052d1c0cf06fe558deda2df0e5"],
    [581,585,"f7d919cbfc07957290b015390ed0de761ad3a8c433499ab8b5d4cda483634f8d"],
];
const pieces = new Map(cuts.map(([first, last, digest]) => {
    const text = lines.slice(first - 1, last).join("\n");
    assert.equal(createHash("sha256").update(text).digest("hex"), digest, `Lair lines ${first}–${last}`);
    return [first, text];
}));
const sizes = [1, 2, 4, 8, "unlimited"];
const sizeNames = ["One", "Two", "Four", "Eight", "Unlimited"];
const ref = { sessionId: "owner", budgetId: "budget" };
const cut = first => pieces.get(first);
const methods = cuts.filter(([first]) => first > 103).map(([first]) => cut(first)).join("\n");
const Oracle = runInNewContext(stripTypeScriptTypes(`
    ${cut(103)}
    class Oracle {
        ${methods}
    }
    ({ largestSize, Oracle })
`), {
    BUDGET_SIZES: sizes,
    HOLD_REASON: "HaltHeld", ENDED_REASON: "EndedHeld",
    HOLD_I18N: {}, ENDED_I18N: {},
    SEGMENT_END_CODE: "segment", segmentRefusal: () => "segment",
    cardMissing: () => "NeedCard", refusal: () => "Refusal", refusalWire: () => ({}),
    delegationBudgetRef: (_session, item) => item.resolved,
});
const make = () => Object.assign(new Oracle.Oracle(), {
    host: { save() {}, changed() {}, drain() {}, engineLanguageOf() {}, textLanguageOf() {} },
    budgets: {
        attach: (_session, origin) => origin === "user" ? "AttachUser" : "AttachRelease",
        replaceForUserMessage: () => "ReplaceForUser",
    },
    followedRef: () => undefined,
    closeAndKeep() {},
    closeIfQuiet() {},
});
const bit = value => Number(value);
const opt = (value, encode = value => value) => value === undefined ? [0] : [1, encode(value)];
const str = value => "x" + Buffer.from(value).toString("hex");
const state = value => value.toLowerCase();
const ended = value => ({ Quiet: "quiet", UserEnd: "user-end", UserMessage: "user-message" })[value];
const budget = (s, e) => s && { state: state(s), ended: e === "NotEnded" ? undefined : { how: ended(e) } };
const resultSize = value => sizeNames[sizes.indexOf(value)] ?? "Absent";
const cases = [];
function add(label, args, expected) {
    cases.push({ label, input: [label, ...args.flat(Infinity)].join(" "), expected: String(expected) });
}
function sizeCases(ai, given, slots) {
    const values = slots.map(([set, index]) => set ? sizes[index] : undefined);
    const data = [slots.length, slots.map(([set, index]) => [bit(set), sizeNames[index]])];
    add("largest_size", data, resultSize(Oracle.largestSize(values)));
    const spec = {
        budgetSize: given === undefined ? undefined : sizes[given],
        fromQueue: values.map((budgetSize, i) => ({
            budgetSize, sentFrom: ai && i === 0 ? { via: "ai" } : undefined,
        })),
        sentFrom: ai && !values.length ? { via: "ai" } : undefined,
    };
    add("start_size", [bit(ai), opt(given, i => sizeNames[i]), data], resultSize(make().startSize(spec)));
}
function quietCases(busy, recovery, id, own, others, preps) {
    const session = { id: "me", recovery, budget: id === undefined ? undefined : { id }, queue: own.map(queue) };
    const sessions = new Map([["me", session]]);
    for (const [sid] of [...others, ...preps]) {
        if (!sessions.has(sid)) sessions.set(sid, { id: sid, queue: [] });
    }
    for (const row of others) {
        if (row[0] !== "me") sessions.get(row[0]).queue.push(queue(row));
    }
    // Rows marked as our own in the flattened others vector are ignored.
    const oracle = make();
    Object.assign(oracle.host, {
        busy: () => busy, sessions: () => sessions.values(),
        preparingBudget: sid => {
            const value = preps.find(([key]) => key === sid)?.[1];
            return value === undefined ? undefined : { budgetId: value };
        },
    });
    add("is_quiet", [str(session.id), bit(busy), bit(recovery), [own.length, own.map(encodeRow)], opt(id, str),
        [others.length, others.map(encodeRow)],
        [preps.length, preps.map(([sid, bid]) => [str(sid), opt(bid, str)])]], oracle.isQuiet(session));
}
function queue([, status, bid]) {
    return { state: status.toLowerCase(), budget: bid === undefined ? undefined : { budgetId: bid } };
}
function encodeRow([sid, status, bid]) { return [str(sid), status, opt(bid, str)]; }

function holdCase(has, s, e, same, followed) {
    const oracle = make();
    oracle.budgets.current = () => budget(s, e);
    oracle.followedRef = () => followed ? ref : undefined;
    const out = oracle.deliveryHold({ id: same ? ref.sessionId : "receiver" }, { resolved: has ? ref : undefined });
    add("delivery_hold", [bit(has), opt(s), e, bit(same), bit(followed)], out?.text ?? "Deliver");
}
function pickCase(explicit, live, same, followed, recovery, continuation, hasQueue, allDelivery) {
    const oracle = make();
    oracle.budgets.current = () => budget(live, "NotEnded");
    oracle.followedRef = () => followed ? "Followed" : undefined;
    const spec = { budget: explicit ? ref : undefined, recovery };
    if (hasQueue) {
        spec.fromQueue = allDelivery && !continuation ? [] : [{ delivery: allDelivery, continuation }];
    } else if (!recovery && !explicit && continuation) {
        // A continuation implies a queue in Lair; normalize the host facts.
        continuation = false;
    }
    const out = oracle.pickRef({ id: same ? ref.sessionId : "receiver" }, spec);
    add("pick_ref", [bit(explicit), opt(live), ...[same, followed, recovery, continuation, hasQueue, allDelivery].map(bit)],
        typeof out === "object" ? "Explicit" : out);
}
function scheduleCase(found, e, s, reopened, charged) {
    const oracle = make();
    Object.assign(oracle.budgets, {
        current: () => found ? budget(s, e) : undefined,
        reopen: () => reopened,
        charge: (_ref, what) => { assert.equal(what.delegations, 1); return { ok: charged }; },
    });
    oracle.host.session = () => ({});
    const out = oracle.scheduleStart(ref);
    add("schedule_start", [bit(found), e, s, bit(reopened), bit(charged)],
        ({ ended: "EndedBlock", halted: "HaltedBlock", replaced: "Replaced" })[out.blocked] ?? "Go");
}

function guards(a, b, c, d, e, s, n, owner) {
    const oracle = make();
    const turn = { id: "turn", budget: a ? ref : undefined };
    const session = { id: "me", budget: a ? budget(s ?? "Open", "NotEnded") : undefined, turns: [turn] };
    oracle.host.session = () => ({ turns: [turn] });
    Object.assign(oracle.budgets, { isHalted: () => b, current: () => b ? {} : undefined, hasCard: () => e });
    add("session_halted", [bit(a), bit(b)], oracle.sessionHalted(session));
    add("turn_halted", [bit(a), bit(b)], oracle.turnHalted(turn));
    add("sender_ref", [bit(c), bit(a)], oracle.senderRef({ via: c ? "ai" : "user", turnId: turn.id }) !== undefined);
    oracle.segments = { over: () => d, refused() {}, counted() {} };
    add("segment_ended", [bit(d)], oracle.segmentEnded(turn));

    oracle.closeAndKeep = target => { target.budget = budget(s, "NotEnded"); };
    add("schedule_fresh_busy", opt(s), oracle.scheduleFreshBusy(session));
    add("schedule_fresh", opt(s), oracle.scheduleFresh(session).blocked ? "HaltedBlock" : "Replace");
    let closedOther = false;
    oracle.closeIfQuiet = () => { closedOther = true; };
    session.turns = [{ budget: owner === undefined ? undefined : { sessionId: owner } }];
    oracle.maybeClose(session);
    add("maybe_close", [str(session.id), opt(owner, str)], closedOther);

    session.turns = [turn];
    oracle.budgets.isHalted = () => d;
    add("card_gate", [c, a, b, d, e].map(bit), oracle.cardGate(session, turn.id, c) ?? "Allow");

    let usedBudget = false;
    let counted = false;
    const realChargeBudget = oracle.chargeBudget;
    oracle.chargeBudget = () => {
        usedBudget = a;
        return e ? { refuse: "refused" } : {};
    };
    oracle.segments.counted = () => { counted = true; };
    const outcome = oracle.charge(session, turn.id, c, { delegations: n });
    add("charge_step", [bit(c), n, bit(d), bit(a)], outcome.refuseCode ? "SegmentRefuse" : usedBudget ? "Budget" : "NoBudget");
    // The count decision is used only after the segment-cut branch.
    oracle.segments.over = () => false;
    oracle.charge(session, turn.id, c, { delegations: n });
    add("count_segment", [bit(c), n, bit(e)], counted);

    oracle.chargeBudget = realChargeBudget;
    const realChargeRef = oracle.chargeRef;
    oracle.chargeRef = (_session, selected) => ({ ref: selected });
    oracle.budgets.attach = (_session, origin) => { assert.equal(origin, "direct"); return "AttachDirect"; };
    const selection = oracle.chargeBudget(session, turn.id, c, {});
    add("charge_budget", [bit(c), bit(a)], selection.ref === ref ? "TurnRef" : selection.ref ?? "NoBudget");
    oracle.chargeRef = realChargeRef;
    oracle.budgets.charge = () => ({ ok: d });
    const charged = oracle.chargeRef(session, ref, {});
    add("charge_ref", [bit(d), bit(b)], charged.ref ? "Charged" : charged.refuse === "Refusal" ? "Refusal" : "MissingBudget");

    oracle.host.session = () => a ? { delegations: b ? [{ id: "item", resolved: c ? ref : undefined }] : [] } : undefined;
    add("ref_of_delegation", [a, b, c].map(bit), oracle.refOfDelegation("me", "item") !== undefined);
}
function carryCase(owner, old, row) {
    const oracle = make();
    const item = queue(row);
    item.heldFor = "halt";
    oracle.host.sessions = () => [{ id: row[0], queue: [item], turns: [] }];
    oracle.carryHeld({ id: owner }, old, ref);
    add("carry_item", [str(owner), str(old), encodeRow(row)],
        item.budget?.budgetId !== ref.budgetId ? "Keep" : item.heldFor ? "Move" : "MoveAndRelease");
}

let rng = seed >>> 0;
function next(n) {
    rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
    return (rng >>> 8) % n;
}
const flags = [false, true];
const states = [undefined, "Open", "Halted", "Closed"];
const ends = ["NotEnded", "Quiet", "UserEnd", "UserMessage"];
const qstates = ["Pending", "Waiting", "Held", "Done"];
const ids = [undefined, "", "A", "한글", "other"];
const owners = [undefined, "", "me", "다른 대화"];
const counts = [0, 1, -1, 2, -9007199254740991, 9007199254740991];
const pick = values => values[next(values.length)];
const flag = () => pick(flags);
const many = (n, make) => Array.from({ length: n }, (_, i) => make(i));

sizeCases(false, undefined, []);
sizeCases(true, 4, []);
for (let i = 0; i < sizes.length; i++) {
    sizeCases(false, i, [[false, 4]]);
    for (let j = 0; j < sizes.length; j++) {
        sizeCases(false, i, [[true, j]]);
        sizeCases(false, undefined, [[true, i], [true, j]]);
    }
}
const ownRow = ["me", "Waiting", "other"];
const peerRow = ["peer", "Pending", "A"];
quietCases(false, false, "A", [], [], []);
quietCases(true, false, undefined, [], [], []);
quietCases(false, true, undefined, [], [], []);
quietCases(false, false, undefined, [ownRow], [], []);
quietCases(false, false, "A", [], [peerRow], []);
quietCases(false, false, "A", [], [["me", "Pending", "A"]], [["me", "A"]]);
quietCases(false, false, "A", [], [], [["peer", "A"]]);
quietCases(false, false, "", [], [["peer", "Pending", ""]], [["peer", ""]]);
for (const s of states) for (const e of ends) for (const a of flags)
    for (const b of flags) for (const c of flags) {
        holdCase(a, s, e, b, c);
        if (s) scheduleCase(a, e, s, b, c);
    }
for (const s of states) for (let bits = 0; bits < 128; bits++) {
    const [a, b, c, d, e, f, g] = many(7, i => Boolean(bits & (1 << i)));
    pickCase(a, s, b, c, d, e, f, g);
}
for (let bits = 0; bits < 32; bits++) {
    const [a, b, c, d, e] = many(5, i => Boolean(bits & (1 << i)));
    for (const n of counts) guards(a, b, c, d, e, states[bits % states.length], n, owners[bits % owners.length]);
}
for (const sid of ["me", "peer"]) for (const status of qstates) for (const id of ids) {
    carryCase("me", "A", [sid, status, id]);
}

for (let i = 0; i < random; i++) {
    const row = sid => [sid, pick(qstates), pick(ids)];
    const given = next(6);
    sizeCases(flag(), given === 5 ? undefined : given, many(next(65), () => [flag(), next(5)]));
    quietCases(next(8) === 0, next(8) === 0, pick(ids),
        many(next(4), () => row("me")), many(next(16), j => row(flag() ? "me" : `peer${j}`)),
        many(next(8), j => [`peer${j}`, pick(ids)]));
    holdCase(flag(), pick(states), pick(ends), flag(), flag());
    pickCase(flag(), pick(states), flag(), flag(), flag(), flag(), flag(), flag());
    scheduleCase(flag(), pick(ends), states[1 + next(3)], flag(), flag());
    guards(flag(), flag(), flag(), flag(), flag(), pick(states), pick(counts), pick(owners));
    carryCase("me", "A", row(flag() ? "me" : "peer"));
}
process.stdout.write(JSON.stringify(cases));
