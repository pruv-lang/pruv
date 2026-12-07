# Login origin

Lair 커밋 `5f14b25b`의 `src/desktop/browser/login-capture.ts`에서 순수한 부분(207–243행)과 `vault.ts`의 `isStorableOrigin`(99–106행), `RATE_LIMIT`(18행)을 추출한 벤치마크다. 로그인 저장 제안이 쓰는 틀 출처 판정, 문맥 틀들의 출처 목록(중복 없음, 정렬), 목록이 바뀌었는지 보는 키, 탭당 초당 알림 한도를 다룬다. 직접 작성한 Rust와 Pruv 코어는 같은 구조다.

| 진입점 | 입력 → 반환값 |
|---|---|
| `concrete` | 출처 문자열과 호스트 사실 `reparsed_same` → `bool` (빈 값·`'null'`이면 거짓) |
| `own_origin` | 같은 입력 → 실제 origin이면 그 문자열, 아니면 빈 `String` |
| `origins_in` | 틀마다 `own_origin`을 거친 `Vec<String>` → http/https 출처만, 정렬·중복 제거한 `Vec<String>` |
| `sync_key` | `Vec<String>` → `\n`으로 이은 `String` |
| `allowed_rate` | `at`, `count`, `now` → `RateStep { at, count, allowed }` (1000 ms 창, 한도 5) |

호스트가 하는 일: `new URL(origin).origin === origin` 한 가지 사실(LMAPBE-G1, 이식하지 않는다), 틀·문맥 맵 읽기, `Date.now`, 키 비교와 알림. `isStorableOrigin`은 실제 origin(이미 `concrete`)에 대해 스킴이 `http`나 `https`인지만 보므로 `http://`·`https://` 접두 검사로 옮겼다. `syncOrigins`의 키 비교(`key === state.originsKey`)는 문자열 같음이라 호스트에 둔다.

Pruv에는 `Vec<String>`을 정렬하거나 바꿔 치는 수단이 없다(`sort_by`는 P19-2, `swap`은 `Vec<i64>`/`Vec<bool>`만). 그래서 `origins_in`은 "지금까지 낸 것보다 큰 가장 작은 저장 가능 출처"를 라운드마다 뽑는 선택 방식이고(`str_cmp`, 중복은 자연히 사라진다), 손 Rust는 `filter` 뒤 `sort()`와 `dedup()`이다. 비교 순서는 바이트 순서이고 JS `sort()`는 UTF-16 단위 순서다. 저장 가능 출처는 항상 `URL.origin`에서 나오므로 ASCII이고 그 둘은 같다. 판정기는 모든 `O` 결과가 ASCII이고 바이트 정렬과 같은 순서인지 매번 확인한다.

손 Rust는 바이트를 `u8`/`usize`로 훑는다(LMAPHE-S1). `sync_key`에는 Pruv 쪽의 실행 시간 길이 보호(결과 2^39바이트 상한, LMAPEZ-C1 방식)를 손 Rust에도 똑같이 넣었다. 판정 범위보다 훨씬 위라 닿지 않는다. 시간 차이는 `now - at >= 1000`을 `now >= at && now - at >= 1000`으로 옮겼다(`u64`, 시계가 뒤로 가면 JS도 거짓).

## 실행

Pruv 작업 트리 루트에서 실행한다. Node에는 `node:module.stripTypeScriptTypes`가 필요하다.

```sh
python3 bench/l3/loginorigin/run.py cases --lair-copy /path/to/pinned-lair
python3 bench/l3/loginorigin/run.py mutants --lair-copy /path/to/pinned-lair
python3 bench/l3/loginorigin/run.py perf --rounds 9 --rss
```

`--lair-copy`의 기본값은 이 폴더 아래의 `_lair`다. 판정기는 `lair-lines.json`의 줄(`login-capture.ts` 18, 207–243행과 `vault.ts` 98–106행)을 복사본과 한 줄씩 비교하고, 고정한 `concrete` / `ownOrigin` / `originsIn` / `syncOrigins` / `allowedRate`를 가짜 상태·`Date.now`와 함께 그대로 실행한다. 케이스는 출처 문자열 47개(정규화되는 포트·대문자·경로, 다른 스킴, `null`, 빈 값, 비 ASCII 등)의 단독·쌍·무작위 목록(0~64개, 중복 포함), 호스트가 `reparsed_same`을 강제로 참·거짓이라 말하는 경우(실제 `URL`은 `''`와 `'null'`을 던지므로 그 보호는 이렇게만 닿는다), 1000 ms 경계 주변·한도 주변·시계가 뒤로 간 경우·큰 시각의 속도 제한이다.

변이 26개는 `concrete`·`own_origin`·스킴 접두·정렬·중복·키 구분자·창과 한도를 하나씩 바꾼다.

LLVM은 `tests/llvm_lto.py`로 링크한다. 성능 모드는 셀별 시간과 Rust 할당 횟수를 재고, `--rss`는 GNU time으로 최대 RSS를 기록한다. 셀은 `origins_in`(0~64개 목록 65종, 100k 호출), `sync_key`(같은 목록의 결과, 100k 호출), `allowed_rate`(1M), `concrete`(1M)이다.
