# Browser give-back timer

이 벤치마크는 Lair 커밋 `509849fc`의 브라우저 자동 반환 판단을 옮긴다.
`root.pruv`에는 Pruv 구현과 계약, `hand/givebk.rs`에는 동일한 분기 순서와 지역 변수를 쓰는 Rust 참조 구현을 둔다.
`harness.rs`는 두 구현의 케이스 실행과 성능 측정을 담당한다.

`lair-lines.ts`는 `src/shared/browser-wait.ts` 37행과 `src/desktop/browser/give-back.ts` 2–84행을 보관한다.
반환 유휴 시간은 공유 파일 37행에, 게시 간격은 타이머 파일 7행에 있다.
초기 마감 계산은 42–46행, 타이머 판단은 47–62행, 입력 판단은 67–77행, 종료 처리는 79–84행이다.
`judge.mjs`는 고정 소스의 각 행을 대조한 뒤 타입을 제거하고, 공유 상수를 VM에 정의해 실제 Lair 함수를 가짜 시계와 타이머로 실행한다.

## 실행

저장소 루트에서 Python 3, Node.js 22.13 이상, Rust와 빌드된 Pruv 컴파일러를 사용한다.
`--lair-copy`에 커밋 `509849fc`에서 추출한 두 파일을 원래 상대 경로대로 둔 디렉터리를 전달한다.

```sh
python3 bench/l3/givebk/run.py --lair-copy bench/l3/givebk/_lair
python3 bench/l3/givebk/run.py --lair-copy bench/l3/givebk/_lair --hand-only
```

`--only cases|mutants|perf`, `--backend rust|llvm|both`, `--random`, `--seed`, `--rounds`로 실행 범위를 지정할 수 있다.
컴파일러 기본값은 `pruvc-rs/target/release/pruvc`이며 `PRUVC_RS` 또는 `--pruvc`로 바꿀 수 있다.
LLVM 경로는 clang을 사용하며 `PRUV_CLANG`으로 지정할 수 있다. 생성물은 벤치마크의 `work/`에 둔다.

## 항목과 인코딩

| 항목 | 입력 | 결과 |
| --- | --- | --- |
| `idle_ms` | 없음 | 시작 타이머 지연 120000 |
| `publish_step_ms` | 없음 | 입력으로 늘어난 마감 시각을 게시하는 최소 차이 5000 |
| `due_at` | `last` | `last + 120000` |
| `rearm_after` | `last now` | `last + 120000 - now` |
| `fire_step` | `is_current closed last now has_published published touched` | 0 변경 없음, 1 닫힌 탭의 타이머 종료, 2 재설정만, 3 재설정 및 새 마감 시각 게시, 4 `idle` 반환, 5 `untouched` 반환 |
| `input_verdict` | `has_published published last` | 0 변경 없음, 1 새 마감 시각 게시 |

케이스 파일은 한 줄마다 항목 이름 뒤에 인수를 공백으로 구분한다. 불리언은 0/1로, 밀리초 입력과 결과는 정수로 기록한다.
`has_published`가 0이면 Lair 탭의 `giveBackAt` 속성을 지운다.
출력은 케이스당 한 줄이며, Pruv를 포함하면 `hand|pruv` 형식이다.

## 범위와 계약

- `fire_step`은 이전의 `fire_verdict`, `fire_auto`, 게시 확인을 하나의 결정으로 합친다.
- WeakMap과 타이머 수명, 실제 시각 조회, 입력에 따른 `touched` 갱신, 콜백은 호스트에서 처리한다.
- 시각 입력은 0부터 10조 밀리초까지다. 계약은 모든 분기의 결과 코드를 고정한다.
  `rearm_after`의 계약은 전체 입력 범위에서 부호 있는 차이를 정의한다. 호스트는 `fire_step` 결과가 2 또는 3일 때 호출하므로 판정기는 실제 재설정이 일어나는 양수 지연을 대조한다.
- 판정기는 실제 입력 콜백이 발생하는 최소 차이로 게시 간격을 구한다. 경계 격자는 마감 전후 1ms, 게시 간격 전후 1ms, 시각 입력의 양 끝과 상태 플래그를 다룬다. 네 변이는 선택한 첫 백엔드에서 검사한다.
- 성능 측정은 `fire_step`과 `input_verdict`에 각각 10만 입력을 사용하고, 짧은 루프에서 `due_at`과 `rearm_after`를 호출한다. 라운드마다 실행 순서를 바꾸고 체크섬을 대조한 뒤 호출당 나노초 중앙값과 Pruv/Rust 비율을 출력한다.
