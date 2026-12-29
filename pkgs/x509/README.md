# x509: DER, X.509 v3 and TLS server chain verification

Certificates are read in place from the caller's bytes. The checks, the parsing and the path search are Pruv; only the
signature arithmetic is a library's (`ring`, through `adapter/`).

## Public names

```
verify_server_cert(end_entity: [u8], intermediates: Vec<Der>, anchors: Vec<Anchor>,
                   kind: NameKind, name: [u8], now: i64) -> Verdict ! alloc
anchor_from_der(der: [u8]) -> Result<Anchor, Verdict> ! alloc
```

- `Der { bytes }` is one certificate as the server sent it.
- `Anchor { subject, spki, name_constraints }` holds the contents of those DER elements, the same three fields as a
  `webpki-roots` entry.
- `NameKind::Dns` takes an ASCII host name, `NameKind::Ip` the 4 or 16 bytes of an address.
- `now` is in seconds since 1970-01-01T00:00:00Z.
- `Verdict::Ok` is the only accepting answer.

Signatures go through one function, `crate::sig::verify_signature(sig_alg, spki, message, signature) -> Signature`.
To replace the library, replace `library_verify` inside `sig.pruv`; nothing outside it changes.

## What the compiler proves about any input

| Promise | Where |
|---|---|
| No read is out of bounds and no integer overflows | every index and operation in the package is proved |
| Positions of a parsed certificate lie inside its bytes | `ensures` of `read_tlv`, `expect`, `only`, `parse` (`cert_in`) |
| Parsing allocates nothing | no function of `der.pruv`, `cert.pruv`, `names.pruv`, `path.pruv` or `sig.pruv` has `! alloc` |
| A verification keeps at most one fixed-size record per offered certificate | `ensures len(result) <= len(ders)` of `parse_offered` |
| `anchor_from_der` copies three parts of its input | its body |
| The search stops | `decreases 6 - depth` on `build`; the budgets never go below zero (`ensures`) |

## Rules

"Contract" means the compiler proves it; "code" means a person has to read the named function. The test names are the
cases of `rules()` in `tests/x509/host.rs`. All rules are also exercised by x509-limbo and the mutation runs.

### Encoding (`Verdict::BadEncoding` unless said)

| Rule | Enforced by | Test |
|---|---|---|
| Definite, minimal lengths of at most two bytes; one-byte tags | code: `read_tlv` | mutations |
| Nothing follows the certificate or a fully read element | contract: `only` ends at `end` | `trailing-byte` |
| A BOOLEAN is `FF`; a DEFAULT value is left out | code: `extension`, `basic_constraints` | `boolean-not-ff`, `default-encoded` |
| Integers, OIDs, times, bit strings and the SET OF order of names are DER | code: `integer_ok`, `oid_ok`, `time_value`, `key_usage_bits`, `name_ok` | mutations |
| A known extension appears once; empty lists are refused | code: `extension`, `parse` | `duplicate-extension` |
| Only v3 is read; v1 is read for an anchor (`UnsupportedVersion`) | code: `parse` | `v1-server`, `v1-anchor` |
| Inner and outer signature algorithm are equal (`SignatureAlgorithmMismatch`) | code: `parse` | `algorithms-differ` |

### Path (`path.pruv`)

| Rule | Enforced by | Test |
|---|---|---|
| Issuer equals the subject above, byte for byte, up to a given anchor (`UnknownIssuer`) | code: `build`, `issued_by` | `no-intermediate` |
| Each signature verifies, from the anchor down (`BadSignature`) | code: `check_path`, `check_link` | `signature-changed` |
| Only listed algorithms (`UnsupportedSignatureAlgorithm`) | code: `algorithm` | `algorithm-unknown` |
| Valid at `now`: server and every intermediate | contract: `usable`, in `may_serve` and `may_issue` | `expired`, `not-yet-valid`, `issuer-expired` |
| An anchor's own validity and extensions are not checked, except name constraints | code: `anchor_from_der` | `root-expired`, `anchor-key-usage-not-der` |
| No unknown critical extension | contract: `usable` | `unknown-critical`, `issuer-unknown-critical`, `unknown-not-critical` |
| The server certificate is not a CA (`CaUsedAsEndEntity`) | contract: `may_serve` | `ca-as-server` |
| An issuer has `cA` (`EndEntityUsedAsCa`) | contract: `may_issue` | `server-as-ca` |
| `pathLenConstraint` holds (`PathLenExceeded`) | contract: `may_issue` | `path-length` |
| At most six intermediates (`PathLenExceeded`) | contract: `requires`/`ensures` of `build` | `six-intermediates`, `seven-intermediates` |
| An issuer's `keyUsage`, if present, has `keyCertSign` (`BadKeyUsage`) | contract: `may_issue` | `issuer-without-certsign` |
| A server's `keyUsage`, if present, has signature, key encipherment or agreement, not `keyCertSign` | contract: `may_serve` | `server-with-certsign`, `server-without-key-use` |
| `extendedKeyUsage`, if present, names `serverAuth`, on every certificate below the anchor (`BadPurpose`) | code: `allows_server` | `client-only`, `issuer-client-only`, `any-purpose`, `no-purpose-list` |
| A certificate (same subject and key) is not used twice in a path | code: `on_path` | mutations |

### Names (`names.pruv`)

| Rule | Enforced by | Test |
|---|---|---|
| The asked name is a host name or 4 or 16 bytes (`BadName`) | code: `name_usable`, `dns_id_ok` | `name-empty-label`, `name-ip-length` |
| Only `subjectAltName` is matched, never the common name (`NameMismatch`) | code: `verify_server_cert`, `covers` | `common-name-only` |
| A DNS name matches letter for letter, ignoring case and one final dot of the asked name | contract: `dns_matches` (`dns_rel`) | `name-other-case`, `name-final-dot`, `name-other` |
| `*` is a whole first label and stands for exactly one label | contract: `dns_rel`; code: `dns_id_ok` | `wildcard-one-label`, `wildcard-two-labels`, `wildcard-no-label` |
| An address matches byte for byte | contract: `find_ip` (`same_at`) | `name-ip`, `name-other-ip` |
| Name constraints of the anchor and of every intermediate bind all certificates below (`NameConstraintViolation`) | code: `check_path`, `check_below`, `name_allowed` | `constraints-kept`, `constraints-dns-outside`, `constraints-dns-excluded`, `constraints-ip-outside`, `constraints-of-anchor` |

### Limits (`BudgetExceeded`), the same numbers as webpki

| Rule | Enforced by | Test |
|---|---|---|
| 200,000 path steps | code: `build` | `too-many-paths` |
| 100 signature checks | code: `check_signature` | `too-many-signatures` |
| 250,000 name constraint comparisons | code: `name_allowed` | `too-many-comparisons` |

## Where the answer differs from webpki (rustls-webpki 0.103)

Everything accepted here is accepted by webpki on the tested inputs. This package refuses some inputs webpki accepts:

- `keyUsage` is enforced; webpki does not read it.
- Encodings that are not DER: an explicit `cA FALSE`, a `keyUsage` with a trailing zero byte, unordered SET OF in a
  name, empty name-constraint or purpose lists. An anchor's `keyUsage` is the exception, because some public roots
  (Trustwave Global ECC) have the trailing zero byte.

Same as webpki, and worth knowing: a `directoryName` or URI name constraint refuses every certificate below it that has
such a name (every certificate has a subject); self-issued intermediates count for `pathLenConstraint`.

## Not checked

Revocation (there is no CRL or OCSP input), certificate transparency, certificate policies, authority and subject key
identifiers, serial number form, the criticality of known extensions, repeated unknown extensions, public suffixes, and
the server key's type and size (the handshake that uses the key judges it). The depth limit cannot be set by the caller.

## Test

```
python3 tests/x509/check.py pruvc-rs/target/release/pruvc
```

Both back ends run x509-limbo (pinned commit, Apache-2.0; differences listed with reasons in `tests/x509/expected.txt`),
the rule cases, and two mutation runs compared with webpki. `X509_LIMBO` names a local `limbo.json`; `X509_MUTATIONS`
sets the number of mutations (default 40000).
