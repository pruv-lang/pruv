# LMAP-RW 브라우저 에이전트 막대

Lair `c324aeda`의 `src/renderer/browser-agent-bar.ts`에서 동작 종류, 작업 상태 전이, 경과 시간 계산을 옮겼어.

- `done_op`과 `now_op`는 번역 키에 대응하는 열거형을 돌려줘. `op_label_for`는 동작이 현재 세션에 속할 때만 완료 동작 종류를 돌려줘.
- `agent_work`는 탭의 사실과 지난 `AgentRun`을 받아 표시 시작 시각, 단계 수, 다음 기록을 계산해. 호스트가 탭별 기록을 들고 있다가 결과에 기록이 없으면 지워. 벤치 진입점은 지난 기록에 동작 번호가 200개 이하인 입력을 받아.
- `clock`은 밀리초를 받아 초 또는 분·초로 나눠. 60초까지는 초로 표시해.
- 손 Rust는 바이트를 u8/usize로 훑는다(LMAPHE-S1). 케이스 전송과 LLVM 소유 레코드 변환은 `harness.rs`에서 처리해.

저장소 루트에서 실행해. Node의 `stripTypeScriptTypes`를 사용하고, 컴파일러 경로는 `PRUVC_RS`로 바꿀 수 있어.

```sh
cargo build --release --manifest-path pruvc-rs/Cargo.toml -p pruvc
python3 bench/l3/agentbar/run.py cases
python3 bench/l3/agentbar/run.py mutants
python3 bench/l3/agentbar/run.py perf --rounds 7 --rss
```

복사본에서는 기본으로 `.lair-delegation-notes/browser-agent-bar.ts`를 읽어. 그 파일이 없는 환경에서는 `cases`나 `mutants`에 `--lair-copy PATH`를 붙여. `PATH` 아래 `src/renderer/browser-agent-bar.ts`의 원문을 `lair-lines.json`과 줄 단위로 대조해. 작업 시퀀스마다 원본과 양쪽 구현의 탭 기록을 초기화한 뒤, 매 호출에서 반환된 기록을 같은 탭의 다음 호출에 넘겨.

`--rss`는 GNU `/usr/bin/time -v`를 사용해. 시간과 할당 횟수는 Rust 전역 할당기 기준으로 집계하고, LLVM 런타임의 직접 할당까지 비교하려면 RSS 수치를 봐.
