# oidcclaims (LMAP-NC)

Lair `417befa1`의 `src/remote/oidc.ts` 순수 판정을 손 Rust와 Pruv로 옮겼다. 커밋의 원본과 고정 사본을 바이트 단위로 대조했다. Node 판정기는 사용할 원본 줄의 SHA-256을 줄마다 확인하고 TypeScript 타입을 제거한 뒤 스텁과 함께 실행한다.

| 고정 원본의 실제 줄 | 진입점 | 판정 |
| --- | --- | --- |
| 245–251 | `token_shape` | 0 통과, 1 토큰 크기 또는 점 개수, 2 알고리즘, 3 kid 종류 또는 길이 |
| 232–239 중 233 | `segment_alphabet_ok` | base64url 문자 집합. 빈 세그먼트의 디코딩 실패는 호스트에서 처리 |
| 28, 267–285 | `claims_verdict` | 0 통과, 4 iss, 5 aud, 6 azp, 7 exp, 8 iat, 9 nonce, 10 sub, 11 도메인 |
| 280 | `email_clean` | JS 정규식의 ASCII 제어 문자, DEL, 고정 공백 집합 검사 |
| 281–283 | `email_domain_ok` | 마지막 @ 뒤의 도메인을 ASCII 소문자로 접어 LF 구분 목록에서 찾음. @가 없으면 전체 문자열 사용 |
| 29, 42–50 중 46–49 | `url_policy` | 0 허용, 12 자격 증명 포함, 13 HTTPS 정책 |

호스트는 `String.length`의 UTF-16 코드 유닛 수를 넘긴다. URL 스킴은 HTTPS=1, HTTP=2, 그 외=0이며 알고리즘은 RS256=1, ES256=2, 그 외=0이다. kid는 없음=0, 문자열=1, 다른 종류=2다. 이메일 부적격은 도메인 제한이 걸렸을 때 실패 코드에 반영한다. 통과 시 subject와 nullable email 반환 객체는 호스트가 조립한다. 점 분리, base64url·JSON 디코딩, URL 파싱, 키 조회·서명, 네트워크, 현재 시각 공급, 오류 메시지 구성도 호스트가 담당한다. 문자열 결과는 이 번들의 스칼라 판정 ABI에 포함되지 않는다.

## KD 및 갭

| 행 | 적용 범위 |
| --- | --- |
| KD-time / LG-26 | `exp`/`iat`는 절댓값 8×10¹² 이하의 정수 초만 종류 1로 전달하며, 현재 시각은 절댓값 8×10¹⁵ 이하의 정수 밀리초다. 종류 0은 시간 비교에서 거부한다. 275–276의 JS는 일부 소수와 무한대를 허용한다. 소수 두 건과 무한대 두 건에서 원본 통과와 이식 명세의 거부 코드 양쪽을 검사한다. NaN과 문자열도 거부 케이스에 포함한다. |
| KD-fold | 282의 Unicode 소문자 변환 중 ASCII 접기를 구현했다. 비ASCII 도메인 변환이 필요한 입력은 호스트 경로에 속한다. Node 전용 검사는 켈빈 기호와 Ä의 원본 변환을 확인한다. |
| KD-UTF16 / LMAPKJ-C1 | 길이는 UTF-16 기준이며 보조 평면 문자의 kid·sub 경계를 대조한다. 짝 없는 서로게이트에 대한 UTF-8 텍스트 진입점 동작은 검증 범위 밖이다. |
| LMAPCF-G1 | Unicode 범주 질의 없이 280의 JS 공백 집합을 UTF-8 바이트로 열거한다. U+0085, U+180E, U+200B도 공백으로 취급하지 않는 원본과 대조한다. |
| LMAPBE-G1 / LMAPBC-G1 | WHATWG URL 파싱은 호스트가 담당한다. 잘못된 URL은 Node 전용 검사, 호스트 정규화 후 정책은 양 백엔드 비교에 포함한다. |
| LMAPKF-C1 | 계약은 코드 범위와 대표 성공·실패 경계를 고정한다. 도메인의 실제 일치와 마지막 @, 문자 집합 전체, 사다리 전체의 우선순위는 차등 검사로 확인한다. 도메인 진입점의 빈 입력 계약만으로는 항상 false인 구현을 배제할 수 없다. |
| LMAPIZ-P1 / LMAPHS-G1 | 도메인 목록은 LF 구분 UTF-8 텍스트로 빌려 읽는다. 양쪽 구현이 `u8`과 `usize`로 같은 바이트 범위를 순회한다. |
| LMAPJE-P1 / LMAPKR-P1 | `claims_verdict tiny`를 교차 객체 호출의 스모크 셀로 기록한다. 측정 결과는 아래 Results에 있다. |

## 실행

저장소 루트에서 Python 3, `stripTypeScriptTypes` 지원 Node, 빌드된 Rust Pruv 컴파일러, Rust와 Clang을 사용한다. 필요하면 `PRUVC_RS`와 `PRUV_CLANG`을 지정한다.

```sh
python3 bench/l3/oidcclaims/run.py --lair-copy bench/l3/oidcclaims/.lair-copy --perf --rounds 6
```

`--seed`와 `--random`은 시드와 경로별 무작위 사례 수를 정한다. 각 백엔드에서 손 Rust 및 검증된 Pruv를 같은 Node 기대값과 대조하며, 변이체 여섯 개는 rs/rust에서 `--no-verify`로 빌드한다. 스모크는 `claims_verdict tiny`, 도메인 384개 중 마지막에서 일치하는 `email_domain_ok M`, kid가 200인 `token_shape tiny`에서 손 Rust와 Pruv 순서를 교대한다.

## Results (PC Linux, seed 2026, two runs)

- Cases: 12,178 per implementation (token 2,011; segment 2,008; email chars 2,028; domain 2,030; URL 2,020; claims 2,081); 0 mismatches for hand and Pruv on rs/rust and rs/llvm.
- Mutants: 6/6 killed.
- Smoke (Pruv/hand): rs/rust claims_verdict tiny 1.30x, email_domain_ok M 1.17-1.21x, token_shape tiny 1.00x. rs/llvm claims_verdict tiny 2.7-3.0x (8.4 vs 2.8 ns), email_domain_ok M 0.85x, token_shape tiny 0.89-0.90x.
- Cause of the rs/llvm claims_verdict tiny gap: LMAPJE-P1 / LMAPKR-P1 shape (19 widened scalar args on a cross-object entry call; the hand build inlines the call, the Pruv build keeps it). The worker measured 1.09x on macOS when hand inlining was blocked, which supports the inlining cause. Owed to REMEAS-n; not a semantic gap.
- Other cells above 1.0x (rs/rust claims_verdict tiny 1.30x, email_domain_ok M 1.2x): smoke only, owed to REMEAS-n.
