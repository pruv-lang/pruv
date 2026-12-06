# 지연 재시작 판정 벤치마크

Lair 커밋 `509849fc`의 `src/desktop/deferred-restart.ts`를 기준으로 한다. `lair-lines.ts`는 상태와 설정 함수(8–51행), 예약과 폴링(52–107행), 재시작 게이트와 나머지 정의(109–125행)를 그대로 보관한다. 지연 계산은 84행, 폴링 판정은 68–104행, 예약 게이트는 53–56행, 재시작 게이트는 109–118행에 있다.

`root.pruv`와 `hand/deferrest.rs`는 같은 분기 순서로 판정을 계산한다. `pruv.json`은 컴파일 진입점을 지정한다. `judge.mjs`는 복제본과 원문을 줄 단위로 확인한 뒤 가짜 시계와 타이머가 있는 VM에서 실제 Lair 함수를 호출한다. `harness.rs`는 케이스와 시퀀스를 재생하고 벤치마크 체크섬을 비교한다. `run.py`는 경계·난수 케이스를 생성하고 구현과 네 가지 변이의 결과를 비교한다.

```sh
cd bench/l3/deferrest
python3 run.py --lair-copy /path/to/pinned/lair --hand-only --only cases
python3 run.py --lair-copy /path/to/pinned/lair --backend both
```

`--lair-copy`의 기본값은 `_lair`다. Node는 `stripTypeScriptTypes`를 지원해야 한다. `--only mutants`는 타임아웃 경계, 지연 상한, 저장 오류 코드, 예약 확인 순서의 변경을 검사한다. `--only perf`는 10만 개 폴링 입력과 작은 게이트·지연 반복문에서 실행 순서를 라운드마다 바꾸고 중앙값 ns/call과 Pruv/hand 비율을 출력한다.

| 진입점 | 인수 순서 | 출력 |
| --- | --- | --- |
| `next_delay` | `delay` | 지연을 두 배로 늘리고 최대 10000ms로 제한 |
| `poll_step` | `read_ok is_current failed_ms delay active delegations ending storage_error` | 0 예약 종료, 1 조회 실패 알림, 2 적용, 3 저장 오류 알림, 1000 이상 재시도 지연(ms) |
| `schedule_gate` | `has_status applying` | 0 예약 가능, 1 상태 조회 미설정, 2 적용 준비 중 |
| `restart_gate` | `kind update_ready has_restart` | 0 통과, 1 업데이트 준비 안 됨, 2 재시작 미설정 |
| `poll_trace` | 단계 수, 이후 각 단계의 `read_ok is_current now active delegations ending storage_error` | 쉼표로 연결한 단계별 판정 |

불리언은 0/1, `kind`는 재시작 0 또는 업데이트 적용 1이다. 업데이트 적용 분기는 `has_restart`를 읽지 않는다. `delegations`는 상태 필드의 truthiness를 전달한다. 첫 조회 실패의 경과 시간은 0이며 성공한 조회가 실패 시계를 초기화한다.

`poll_step`은 플래그 판정 순서를 하나로 합친 LMAPJE-P1 형태다. 두 예약 게이트는 Lair의 서로 다른 함수에 대응한다. 예약 상태, 타이머, 오류 객체, 알림과 실행 콜백은 호스트에서 관리한다. 조건식은 허용 범위에서 모든 결과를 결정하며 배율 계산의 입력 상한은 `next_delay`에서 10¹²ms, `poll_step`에서 10000ms다. `failed_ms`의 범위는 0–10¹²ms다.

**known unreached** — 실제 예약에서의 입력 지연은 1000, 2000, 4000, 8000, 10000ms다. 따라서 0, 1, 4999, 5000, 5001, 10¹² 등 그 밖의 지연 입력은 Lair와 비교할 수 없다. 1000ms에서 시작하는 실패는 경과 시간이 0이다. 음수 입력(−1 포함)은 사전조건 범위 밖이다. 허용 범위의 임의 `poll_step` 입력에서는 실패 재시도 계산이 1000보다 작을 수 있고, 지연 입력 0과 1에서는 결과가 각각 코드 0과 2와 겹친다. 사후조건은 이 경우도 정확한 수치로 고정하며 시퀀스 재생에는 실제 예약에서 도달하는 값만 사용한다.
