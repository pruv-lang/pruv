Compiler correctness review of a proof-checked programming language (wrong results, missing tests, spec mismatch). No security work.

# webheaders

Lair 커밋 `417befa1`의 `src/remote/web-auth.ts` 순수 헬퍼를 손으로 작성한 Rust와 Pruv로 옮긴 컴파일러 비교 벤치다. 아래 줄 번호는 고정 사본의 실제 줄 번호다. Node 판정기는 해당 줄의 SHA-256을 각각 확인한 뒤 타입을 제거하고 스텁을 주입해 실행한다. 이름 상수 여덟 개는 같은 커밋의 `src/remote/shared.ts:516–525`에서 가져왔다.

| 원본 | Pruv 진입점 | 결과 |
| --- | --- | --- |
| `POLLUTED_HEADERS` 145, `rejectPollutedHeaders` 166–175 | `header_dup` | 0 또는 이름 목록에서 첫 번째로 중복된 이름의 1부터 시작하는 번호 |
| `headerPresent` 147–153, `rejectMalformedHeader` 155–159, `rejectMalformedSecurityHeaders` 161–164 | `header_verdict` | 중복 번호가 우선한다. 중복이 없으면 잘못된 값의 첫 이름 번호에 1000을 더한다. 둘 다 없으면 0 |
| `headerOne` 177–189 | `header_one` | `(코드, 오프셋, 길이)`. 성공 0, 없음 1, 중복 2, 빈 값 3, 쉼표 4 |
| `websocketProtocols` 191–203 | `ws_protocols` | `[0, 오프셋, 길이, ...]`. 중복 시 `[1]` |
| `parseCookies` 205–218, 특히 `decodeURIComponent` 215 | `parse_cookies`, `pct_decode` | `[0, 키 오프셋, 키 길이, 인코딩 값 오프셋, 값 길이, ...]` 및 `[0, 디코딩된 바이트, ...]`. 실패 시 각각 `[1]` |
| `cookiePolicy` 227–231 | `cookie_policy` | 운영 0, 개발 1, SSH 2 |
| `setCookie` 233–242 | `set_cookie_text` | 생성된 Set-Cookie 값 하나 |
| `REMEMBERED_MS`, `PUBLIC_MS` 22–23, `expiryFor` 248–251, `webExpired` 253–256 | `expiry_ms`, `web_expired` | 기간(ms) 및 만료 여부 |

호스트는 헤더를 이름 줄과 값 줄이 번갈아 나오는 UTF-8 텍스트로 넘긴다. 각 줄은 LF로 끝나며 내부에 줄바꿈이 없다. 두 구현은 헤더 쌍을 앞에서부터 한 번 순회하면서 바이트 범위를 사용한다. `names`는 호스트가 넘기는 고정 이름 목록이며, 코드 구간의 크기에 맞춰 최대 1,000개를 처리한다. 응답 배열 병합, 요청·응답 객체 접근, 예외 생성, `createWebAuth`, 이름 상수 공급과 날짜 처리(ISO 및 `Date.parse`의 NaN 포함)는 호스트에서 맡는다. Max-Age는 JS에서 정밀하게 표현되는 정수 초를 사용한다. URI 인코딩 입력은 유효한 UTF-8이다.

`pct_decode`는 UTF-8 유효성을 전제하지 않고도 두 백엔드에서 결과를 소유할 수 있도록 `Vec<i64>`에 상태 코드와 바이트를 담는다. Pruv의 텍스트 위치는 `usize`이며, 공개 결과와 ABI에서 바이트 오프셋은 `i64`로 전달한다. Rust도 바이트 순회에 `u8`과 `usize`를 쓴다.

## 차이와 증명 범위

| 행 | 처리 |
| --- | --- |
| KD-fold | ASCII fold only. HTTP 이름은 ASCII 토큰이다. Node 전용 U+212A 케이스가 JS의 Unicode 대소문자 변환을 확인한다. |
| KD-trim | ASCII 공백 여섯 개만 제거한다. 호스트가 나머지 Unicode 공백을 매핑하며 Node 전용 U+00A0과 U+2028 케이스가 JS의 동작을 확인한다. |
| LMAPFR-G2 / LMAPHA-G1 | 잘못된 `%XX` 문법은 양쪽 구현에서 실패한다. 문법상 정상이며 디코딩 결과가 잘못된 UTF-8인 네 건은 Node 전용으로 확인한다. |
| LMAPKO-G1 / LG-USIZE | 계약의 `str` 첨자와 소유 결과의 `Vec<i64>` 슬롯은 `i64`를 사용한다. 공개 문자열 뷰는 오프셋으로 전달한다(LMAPJU-G1). |
| LMAPKF-C1 | 헤더 사다리의 첫 일치와 우선순위, 성공한 단일 헤더의 내용, WS·쿠키 오프셋 열의 범위·순서 및 성공 결과, 디코딩 전체 바이트와 Set-Cookie의 정확한 텍스트는 Node가 판정한다. 계약은 코드 범위, 빈 입력, 단일 헤더 성공 범위, 한 바이트 디코딩, 출력 길이 및 정책·만료의 경계를 검증한다. |

## 실행

저장소 루트에서 실행한다. Python 3, `stripTypeScriptTypes`를 제공하는 Node, 빌드된 Rust Pruv 컴파일러, Rust 및 Clang이 필요하다. `PRUVC_RS` 및 `PRUV_CLANG`으로 도구를 지정할 수 있다.

```sh
python3 bench/l3/webheaders/run.py --lair-copy bench/l3/webheaders/.lair-copy --perf --rounds 6
```

`--seed`와 `--random`으로 난수 시드와 생성 횟수를 지정한다. 각 생성 회차는 열 가지 경로에 한 케이스씩 추가한다. 모든 텍스트 필드는 UTF-8 바이트를 16진수로 전송하며 빈 텍스트는 `-`로 표시한다. 컴파일러가 검증한 두 백엔드에서 손 Rust와 Pruv를 같은 Node 기대값과 비교한다. Rust 백엔드의 변이체 일곱 개는 `--no-verify`로 빌드해 실행 결과 차이로 판정한다.

스모크는 각 셀에서 손 Rust와 Pruv 실행 순서를 라운드마다 바꾼다. 쿠키 100개와 긴 퍼센트 인코딩을 쓰는 `parse_cookies L`, 헤더 387개를 쓰는 `header_dup M`과 `header_one M`, 불리언 세 개를 쓰는 `cookie_policy tiny`를 잰다.

## Results (PC Linux, seed 2026, random 2000)

- Cases: 20,877 per implementation; 0 mismatches for hand and Pruv on both rs/rust and rs/llvm; 6 Node-only assertions pass.
- Mutants: 7/7 killed (duplicate-on-first 2,678; header-trim-removed 168; ssh-priority-swapped 272; duplicate-cookie-accepted 360; negative-age-unclamped 266; malformed-percent-accepted 337; expiry-equality-ignored 196 mismatches).
- Smoke (Pruv/hand, 6 rounds, stable over three runs): rs/rust 0.85x parse_cookies L, 0.94x header_dup M, 1.02x header_one M, 1.00x cookie_policy tiny. rs/llvm 0.82x, 1.09x, 0.64x, and 2.05x cookie_policy tiny.
- Gap rows: cells above 1.0x are smoke only, owed to REMEAS-n (rs/rust header_one M 1.02x; rs/llvm header_dup M 1.09x).
- LMAPJE-P1-shaped: rs/llvm cookie_policy tiny is 0.85 vs 0.41 ns (about one cycle apart, three bool arguments, identical source). It reproduces across runs. The hand build folds the call away, while the Pruv LLVM build keeps a call. Owed to REMEAS-n, not a semantic gap.
