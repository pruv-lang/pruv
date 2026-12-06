# LMAP-MN 워크스페이스 색인 계획

Lair `b7af0679`의 `workspace-index.ts`에서 순수 계획 로직을 Pruv와 수기 Rust로 옮겼다. 큐의 Promise, 파일 시스템 호출, 색인 갱신은 호스트가 담당한다.

| 진입점 | 반환값 |
| --- | --- |
| `merge_events` | `[rebuild, hidden, count, (src, start, end)...]`. 대기 이름부터 첫 등장 순서대로 병합하며, 서로 다른 이름이 500개를 넘으면 전체 재구축을 요청한다. |
| `classify` | 하위 3비트는 동작이다. 0 건너뛰기, 1 제외 디렉터리 제거, 2 파일 삽입, 3 디렉터리 재탐색, 4 깊이 한도 밖 디렉터리 제거, 5 사라진 항목 제거. 비트 8, 16, 32, 64는 각각 트리 제거, 방문 수 감소, 방문 수 증가, 잘림 표시다. |
| `plain_needed` | 호스트가 `isPlainPath`를 호출할 때 1. |
| `over_limit` | `visited * 10 > limit * 9`일 때 1. |
| `usable` | 폐기, 잘림, 재구축 후 한도 초과가 모두 없을 때 1. |
| `remove_tree_pick` | `[key_count, delete_count, flags...]`. 키가 상대 경로와 같거나 그 아래에 있으면 1. |
| `put_dirs` | `[count, end...]`. 조상 디렉터리 접두사의 끝 위치. 첫 바이트가 슬래시면 빈 목록을 반환한다. |

이름과 키는 줄바꿈으로 끝나며, 마지막 줄바꿈 뒤의 미완성 항목은 무시한다. 오프셋은 UTF-8 바이트 기준이다. 슬래시가 문자열 경계를 어긋나게 하지 않으므로 유효한 UTF-8 입력에서 JS 문자열 비교와 결과가 일치한다. 수기 Rust는 바이트를 `u8`, 위치를 `usize`로 다룬다. Pruv는 이 기반에서 `Vec<usize>`를 사용할 수 없어 위치에 `i64`를 사용한다(LMAPLA-G1). 접두사는 바이트 루프로 검사한다(LMAPHS-G1).

## 계약과 판정 범위

스칼라 진입점의 반환값과 분기, 병합 헤더의 값과 벡터 형태, 제거 벡터의 형태와 플래그 범위, 디렉터리 오프셋의 범위와 증가 순서를 계약에 명시했다. 병합의 정확한 중복 제거와 순서 및 오프셋, 제거 플래그의 정확한 접두사 의미와 삭제 수의 플래그 합, 디렉터리 오프셋이 가리키는 정확한 접두사는 Node 판정기로 확인한다(LMAPKF-C1 / LMAPGS-E1).

## 실행

```sh
python3 bench/l3/wsindexplan/run.py --lair-copy DIR
python3 bench/l3/wsindexplan/run.py --only cases --backend llvm --lair-copy DIR
```

`DIR/src/backend/`에 해당 커밋의 `workspace-index.ts`와 `workspace-scan.ts`를 둔다. 판정기는 주요 원본 줄을 대조하고 타입을 제거한 다음, 가짜 의존성을 주입한 실제 `WorkspaceIndex`로 참조 모델을 확인한다. `--only`는 `structure`, `cases`, `hand`, `mutants`, `perf`를 받는다. `--backend`는 `rust`, `llvm`을 받는다. 줄 단위 하네스 입력의 문자열은 16진수 UTF-8이며 빈 문자열은 `-`로 전달한다.

| 변이 | 변경 |
| --- | --- |
| `merge_cap_ge` | 이름이 500개일 때에도 재구축 |
| `hidden_dropped_on_null` | 이름 없는 사건에서 추가 숨김 수 누락 |
| `rebuild_keeps_names` | 재구축 헤더에 이름 개수 유지 |
| `over_limit_ge` | 90%와 같아도 한도 초과 |
| `prefix_no_slash` | 접두사 다음의 슬래시 검사 생략 |
| `classify_inc_only_missing` | 파일과 디렉터리 키가 함께 있는 경우 방문 수 증가 누락 |
| `put_dirs_skip_first` | 첫 조상 디렉터리 생략 |
| `plain_needed_always` | 항상 `isPlainPath` 호출 |

성능 스모크는 병합(대기 400개와 추가 300개, 150개 중복), 트리 제거(키 20,000개), 한도 비교를 측정한다. 수기 Rust와 Pruv 측정 순서를 라운드마다 바꾸고 Rust 전역 할당자가 관측한 할당과 재할당을 센다. Linux에서 `WSINDEXPLAN_PC_LINUX=1`을 설정하면 `smoke, PC Linux`로 표시한다.
