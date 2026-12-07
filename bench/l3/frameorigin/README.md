# Frame origin

Lair 커밋 `5f14b25b`의 `src/desktop/browser/frames.ts`에서 틀(frame)의 출처 결정과 상자 기하를 추출한 벤치마크다. 직접 작성한 Rust와 Pruv 코어는 같은 구조를 쓴다: `Vec<FrameFacts>` 안의 부모 위치(`Option` 또는 `has_parent`), `usize` 위치, `Option` 결과, enum 결과.

| 진입점 | 반환값 |
|---|---|
| `frame_key` | `targetGen`과 `frameDoc`를 합친 `u64` 키 |
| `origin_index` | 출처를 가진 틀의 위치(`Option`). about:blank·srcdoc은 부모를 따라 올라간다 |
| `contains` | `root` 틀 아래에 `target`이 있는지 |
| `axis_rect` | `Empty`, `Tilted`, `Rect` enum (f64) |

문자열(출처 텍스트)은 호스트가 만든다. 코어는 호스트가 분류한 사실 네 개(`security_http`, `security_set`, `about_blank`, `url_http`)와 부모 위치만 본다. 부모 순환은 TS가 스택 overflow로 죽는 입력이라 포트는 `None`/`false`를 돌려준다(판정기의 알려진 차이, 케이스 `Y`).

## 실행

Pruv 작업 트리 루트에서 실행한다. Node에는 `node:module.stripTypeScriptTypes`가 필요하다.

```sh
python3 bench/l3/frameorigin/run.py cases --lair-copy /path/to/pinned-lair
python3 bench/l3/frameorigin/run.py mutants --lair-copy /path/to/pinned-lair
python3 bench/l3/frameorigin/run.py perf --rounds 9 --rss
```

`--lair-copy`의 기본값은 이 폴더 아래의 `_lair`다. 복사본에는 `lair-lines.json`에 적힌 경로의 파일이 원래 줄 위치에 있어야 한다. Node 판정기는 고정한 줄을 복사본과 한 줄씩 비교하고 고정 TS를 실행한다. 사각형은 원시 좌표의 비트를 비교한다.

LLVM은 `tests/llvm_lto.py`로 링크한다. LG-26 때문에 LLVM 빌드에는 스칼라 진입점만 넣고 `axis_rect`는 hand-only로 기록한다. 성능 모드는 셀별 시간과 Rust 할당 횟수를 재고, `--rss`는 GNU time으로 최대 RSS를 기록한다.
