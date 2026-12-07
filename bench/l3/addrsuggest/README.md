# 주소창 추천 묶음 · LMAP-RV

Lair `c324aeda`의 `src/renderer/browser-suggest.ts`에서 순수 판정 세 가지를 옮겼어.

- `candidate_groups`는 감지 → 포트 → 최근 순서로 URL을 골라. 검색어가 있으면 URL에 포함되는지 확인하고, 검색어와 같은 URL은 빼. 앞에서 채택한 URL과 빈 묶음도 걸러.
- `suggest_groups`는 열린 탭 → 북마크 → 방문 기록 → 로컬 후보 순으로 추천해. 로컬의 감지·포트·최근 목록에는 각각 묶음당 5개 제한이 적용돼. 전체에서 최대 12개를 반환하고, URL 중복은 원문 그대로 비교해.
- `contains_ci`는 검색 대상의 ASCII 대문자만 접어서 호스트가 정규화한 입력을 찾아. 손 Rust는 바이트를 u8/usize로 훑는다(LMAPHE-S1).

호스트가 표시 중인 탭을 표시하고, 북마크를 열 수 없거나 검색어에 대한 기록 응답이 유효하지 않으면 해당 목록을 비워서 넘겨. 빈 입력의 북마크는 최근순 목록의 앞 5개가 대상이야. 추천 결과의 `source`는 원본 목록의 0부터 시작하는 인덱스야. 로컬은 감지·포트·최근의 **필터링 전** URL 목록을 순서대로 이어 붙인 인덱스를 써. 제목, UI, IPC는 호스트에 남아.

`hand/addrsuggest.rs`와 `root.pruv`가 구현이고, `harness.rs`는 양쪽 타입에 같은 입력을 넣어. `judge.mjs`는 `lair-lines.json`에 고정한 TS를 실행하고 ASCII 명세도 독립적으로 판정해. JS Unicode 소문자화와 결과가 달라지는 6개 행은 LMAPRB-P2로 표시해.

    (cd pruvc-rs && cargo build --release)
    python3 bench/l3/addrsuggest/run.py cases
    python3 bench/l3/addrsuggest/run.py mutants
    python3 bench/l3/addrsuggest/run.py perf --rounds 7 --rss

Node의 `stripTypeScriptTypes`가 필요해(Node 22.13 이상). 기본 비교 소스는 위임에 동봉된 `.lair-delegation-notes/browser-suggest.ts`야. 다른 환경에서는 `--lair-copy PATH`에 Lair 체크아웃 또는 고정한 TS 파일을 넘겨. 별도 컴파일러는 `PRUVC_RS`, Clang은 `CLANG`으로 지정할 수 있어. `--rss`는 Linux의 GNU `/usr/bin/time -v`를 사용해.
