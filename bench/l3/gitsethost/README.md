# LMAP-SH Git 설정 호스트 판정

Lair 고정 커밋 `ba0065e5`의 `src/renderer/git-settings-view.ts`에서 서비스와 자격 증명 도우미 분류, 로그인과 호스트 키 확인 명령의 문자열 조합, 웹·SSH 키 등록·지문 안내 URL, 터미널 열기 판정을 옮겼다.

- `hand/gitsethost.rs`와 `root.pruv`는 같은 입력을 받는 손 Rust와 Pruv 구현이다. 손 Rust는 바이트와 위치에 `u8`과 `usize`를 사용하며 바이트를 `i64`로 넓히지 않는다(LMAPHE-S1).
- `pruv.json`은 Pruv 매니페스트다. `harness.rs`만 탭으로 구분한 패킷을 해석해 타입이 있는 함수에 전달한다.
- `judge.mjs`는 Lair 파일이 `lair-lines.json`의 각 고정 줄과 일치하는지 확인하고 해당 TypeScript 본문을 VM에서 실행한다. 잘린 `terminalOpenable` 본문은 같은 커밋의 463–465행까지 고정했다.
- `run.py`는 손 Rust, rs/rust, rs/llvm 출력을 판정기와 비교한다. LLVM 링크는 `llvm_lto.bench_link_args`를 사용한다.

`Number.isInteger(port)`는 호스트에서 평가한다. 호스트는 정수만 `Option<i64>`에 담으며 1–65535 범위 판정은 포트에서 처리한다. 호스트는 터미널 열기 함수에 폴더와 UI 상태를 `TerminalFacts`로 전달한다.

## 실행

저장소 루트에서 실행한다. `--lair-copy`는 고정 커밋의 소스 트리 경로다. 생략하면 벤치의 `_lair`나 `LAIR_REPO`가 가리키는 로컬 Git 저장소를 사용한다. 기본 로컬 저장소 경로는 `~/Projects/lair`다. Node는 `stripTypeScriptTypes`를 지원해야 한다.

```sh
python3 bench/l3/gitsethost/run.py cases --lair-copy /path/to/lair-copy
python3 bench/l3/gitsethost/run.py mutants --lair-copy /path/to/lair-copy
python3 bench/l3/gitsethost/run.py perf --rounds 5 --lair-copy /path/to/lair-copy
```

`--backend all|hand|rust|llvm`으로 비교 경로를 선택한다. 변이 검사는 rs/rust를 사용한다. `--seed`와 `--random`은 난수 생성과 반복 수를 지정한다. `PRUVC_RS`, `RUSTC`, `CLANG`으로 도구 경로를 바꿀 수 있다.

성능 스모크는 경로 순서를 라운드마다 교대하고 호출당 시간의 중앙값, 최대 RSS, 손 Rust 대비 비율을 출력한다. Linux는 `/usr/bin/time -v`, macOS는 `getrusage`로 최대 RSS를 읽는다. 셀과 검증 결과는 [work/lmapsh/NOTES.md](work/lmapsh/NOTES.md)에 있다.
