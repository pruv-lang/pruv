# Reset-credit consume gate

This LMAP-MU piece ports the decision order of `consume` in Lair
`src/backend/requests/reset-credit.ts` at commit `417befa1`: the pre-send ladder (lines 46-66,
re-read at that commit; the scan said 30-91) and the post-send outcome and `limitsRead` rule
(lines 72-80). The Node judge asserts lines 30-85 against the Lair copy and runs the real
`createResetCredit(deps).consume` with fake `deps` (every `deps.*` answer is a flag or int; the
in-flight slot is made busy by holding a first call open on a pending send).

## Encoding

Outcome codes follow the `ResetCreditOutcome` order: 0 reset, 1 nothingToReset, 2 noCredit,
3 alreadyRedeemed, 4 unknown, 5 unsupported, 6 busy, 7 unavailable.

| Entry | Inputs and results |
| --- | --- |
| `consume_gate` | 13 separate params (no bit set: the call boundary is cheap and each flag stays readable in the contract): `has_sender`, `is_default`, `default_kind` (0 other, 1 api-key, 2 bedrock), `found`, `found_engine_ok`, `provider`, `provider_invalid`, `blocked`, `closing`, `locked`, `count_known`, `count`, `busy`. Result 5, 7, 2, 6, or -1 when the request goes on to the send. |
| `limits_read` | `!closing && count_known`, with the count read again after the reread. |
| `after_send` | `threw`, the send's outcome, `closing` and `count_known` after the send. Result `outcome * 3 + limits` with limits 0 absent (`unsupported`), 1 false, 2 true; a throw is `unknown`. |

`blocked` is `engineLoginRemoved` for the default account and `Boolean(accountAuthBlocked)` for
another account; the host computes it.

## Known differences (KD)

- KD-1: the host passes the count as an integer. NaN, a positive fraction and Infinity are
  passed as 1 (`count <= 0` is false for NaN) and -Infinity and a negative fraction as -1.
- The reread, the send, `randomUUID`, the abort controllers and `try`/`finally` are host.

## Contracts

Every leaf of the ladder is pinned by an `ensures`, including that an earlier leaf wins; the
all-pass case returns -1 exactly. `after_send` pins the packed value for every branch.
Contract gap LMAPKF-C1: none found for this piece.

## Running

```sh
python3 bench/l3/resetgate/run.py --lair-copy <dir holding src/backend/requests/reset-credit.ts>
python3 bench/l3/resetgate/run.py --lair-copy <dir> --perf
```

`--perf` is smoke only and tiny-call only (LMAPJE-P1 / LMAPKR-P1): `consume_gate`, `limits_read`
and `after_send`. A 100k-row batch cell would need 100k entry calls, so it is not built.
