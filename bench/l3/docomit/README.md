# LMAP-TJ · 문서 근거 판정

Lair `03f76602a`의 `src/backend/evidence.ts`를 기준으로 한다. Node 판정기는 고정 리비전의 소스 조각을 실행한다. 비교 구현은 `hand/docomit.rs`, Pruv 구현은 `root.pruv`에 있다.

| 조각 | 구현 범위 |
| --- | --- |
| `numberRanges`, `omittedText` | 번호·블록·줄 병합, 페이지 전부/일부 누락, 셀 이름 앞 5개와 나머지 개수, 범위 문자열 |
| `extentText`, `normalizeLoc`, `locLabel` | 길이 우선순위, 위치별 수치 검증 및 표시용 종류와 값 |
| `evidenceInt`, `evidenceText`, `evidenceStrings`, `HEX64` | 안전 정수, NUL 제거, UTF-16 상한, 문자열 배열 상한과 원본 인덱스, 소문자 16진수 |
| `pickExcerpt` | UTF-16 후보 오프셋과 줄 머리 정렬, 서로 다른 일치 단어의 개수 비교, 동점 처리 |
| `normalizeEvidence` | 출처 필드 검사, 출처·조각·인용·미확인 번호의 참조와 중복 확인, 목록 상한 및 초과 개수, skipped/budget 채택과 64 KiB 축소 순서 |

호스트는 원시 객체 필드와 타입을 읽고 이전 요청 ID 및 wire 쌍을 전달하며 선택 결과로 최종 객체와 엔진 문구를 만든다. 64 KiB 축소에서는 호스트가 현재 JSON 바이트 수를 계산하고 `trim_action`이 고른 변경을 적용한 뒤 다시 계산한다. Node의 축소 단계는 별도의 규칙 사례로 판정한다. 최종 JSON 직렬화와 축소를 합친 통합 실행은 이 벤치에 없다.

발췌의 Unicode 단어 분류·소문자 변환과 선택된 오프셋에서 글·줄 번호를 만드는 작업은 호스트에서 처리한다. Node의 wire 축약에는 `src/documents/context.ts`의 고정 리비전 `joinRangeParts`를 쓴다. Pruv 엔트리에서는 호스트 포맷으로 넘긴다. `pickExcerpt`는 준비한 문장을 받으므로 `sentenceBefore`를 호출하지 않는다.

UTF-16 상한이 서로게이트 쌍 중간을 자르면 UTF-8 결과에는 완전한 문자까지만 남는다. 그 경계는 별도 규칙 사례로 판정한다. 직접 Rust 구현은 바이트를 `u8`, 텍스트 위치를 `usize`로 읽는다. Pruv Sheets 페이로드는 `i64`다 (LMAPRC-G1, 재현 tj2/tj2b).

```sh
python3 run.py --only cases
python3 run.py --only mutants
python3 run.py --only structure
python3 run.py --only perf --rounds 9
```

`LAIR_REPO`는 Lair 체크아웃을 지정한다. 체크아웃이 없다면 고정 리비전의 `src/backend/evidence.ts`, `src/documents/context.ts`, `src/shared/evidence-types.ts`를 담은 디렉터리를 `--lair-copy DIR`로 넘긴다. 판정기는 Node와 TypeScript를 사용한다. 필요하면 `DOCOMIT_TYPESCRIPT`에 TypeScript 패키지 위치를 지정한다. 컴파일러는 `PRUVC_RS`, LLVM 링커용 clang은 `PRUV_CLANG`으로 지정할 수 있다. 스모크는 시간, 프로세스 최대 RSS, Rust 할당자 호출 수를 수집한다.
