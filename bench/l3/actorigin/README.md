# App action origin

Lair 커밋 `9045eacf`의 `src/desktop/app-action-origin.ts`에서 창 출처와 앱 동작 출처를 판정하는 두 함수를 포트했다.

## Step 0: redesign

- `window_origin_code(has_page)`는 원본 15–17행의 `windowOrigin`을 옮긴다. `pageId`가 있으면 1, 없으면 0이다.
- `origin_verdict`는 원본 31–58행의 `createAppActionOrigin` 분기 순서를 그대로 따른다. 호스트가 선택적 체인과 `revokedAt`, `personId` 등의 값을 평가하여 불리언으로 전달한다. 12개 플래그는 합치지 않고 하나의 공개 진입점에 전달한다(LMAPJE-P1/KR-P1/LG-P1).
- `doorEpochs.state()`, `remoteHost()`, `status.devices.find`와 `ctx` 구성은 호스트에서 처리한다. 호스트는 코드에 따라 거부 문구와 i18n 객체를 선택하고 `accept` 클로저가 포함된 Origin 객체를 구성한다. `createAgentBoardShot`도 호스트에 둔다.
- 반환 코드는 `i64`다. 판정 코드에 이름을 붙인 함수는 내부에서 사용한다. 각 `ensures`는 앞선 분기가 모두 성립하지 않는다는 조건까지 포함한다. 마지막 절은 0–5의 범위를 보장한다. 모든 플래그 조합에 대해 동작하므로 `requires`는 없다.
- 이 포트는 바이트 순회가 없다. hand Rust walks bytes as u8 / usize, never widened to i64 (LMAPHE-S1).

| 순서 | 조건 | 코드 |
| --- | --- | --- |
| 1 | 로컬 호출 | 0, 창 |
| 2 | 호스트 꺼짐, 상태 또는 기기 없음, 등록 기기 해제 가운데 하나 | 1, 연결되지 않음 |
| 3 | 실시간 자격이 있고 해제됨 | 1, 연결되지 않음 |
| 4 | 실시간 자격이 없고 웹 자격 증명이 있음 | 1, 연결되지 않음 |
| 5 | 실시간 자격이 없고 마지막 자격 리비전이 0 | 1, 연결되지 않음 |
| 6 | 참여자 기기 | 2, 참여자 거절 |
| 7 | 등록 권한이 전체가 아니거나, 실시간 자격이 있으면서 실시간 권한이 전체가 아님 | 3, 보기 전용 거절 |
| 8 | 실시간 자격이 있음 | 4, 실시간 `ctx` |
| 9 | 나머지 | 5, 등록부 `ctx`와 빈 `keyHash` |

## 실행

저장소 루트에서 `node:module.stripTypeScriptTypes`를 지원하는 Node와 Rust를 사용한다.

```sh
python3 bench/l3/actorigin/run.py --lair-copy bench/l3/actorigin/_lair --hand-only
python3 bench/l3/actorigin/run.py --lair-copy bench/l3/actorigin/_lair --backend both
```

`--only cases|mutants|perf`로 실행 범위를 제한한다. `--backend rust|llvm|both`의 기본값은 `both`다. `--pruvc`를 생략하면 `PRUVC_RS` 환경 변수 또는 `pruvc-rs/target/release/pruvc`를 사용한다. LLVM에는 Clang이 필요하며 `PRUV_CLANG`으로 경로를 지정할 수 있다.

`judge.mjs`는 `lair-lines.ts`의 15–17행과 31–58행 발췌를 고정된 복사본과 대조한 뒤 실제 TypeScript 함수를 실행한다. `run.py`는 `origin_verdict`의 4,096개 조합과 `window_origin_code`의 2개 입력을 전수 비교한다. `has_live=0`과 `live_full=0`이 함께 들어오는 조합도 검사한다. `harness.rs`의 `cases <file>`은 함수 이름 뒤에 공백으로 구분한 0/1 플래그를 받아 사례당 정수 한 줄을 출력한다.

## 게이트 외 검사

- 변이 8개는 웹 자격 증명과 최초 리비전 검사에서 각각 실시간 자격 가드를 제거하는 경우, 참여자와 보기 전용의 검사 순서 역전, 실시간 권한 가드 제거, 등록 기기 해제 무시, 실시간 자격 해제 무시, 두 원격 코드 교환, 호스트 상태 무시를 다룬다.
- `perf <rounds>`의 `origin_verdict M (smoke)` 셀은 플래그 튜플 200,000개를 사용한다. 각 라운드에서 측정 순서를 교대하고 체크섬을 비교한다. `--rounds`의 기본값은 5다. 소유자가 백엔드별 측정 비율을 기록한다.
