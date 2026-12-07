# Suspend block

Lair 커밋 `5f14b25b`의 `src/desktop/browser/tab-revive.ts`에서 `suspendBlock`(127–150행)을 추출한 벤치마크다. 탭이 정지해도 되는지, 안 된다면 첫 번째 이유가 무엇인지 정한다. 직접 작성한 Rust와 Pruv 코어는 같은 구조다: `TabFacts` 구조체를 값으로 받고 `Option<SuspendBlock>` enum을 돌려준다.

| 진입점 | 반환값 |
|---|---|
| `suspend_block` | `Gone` / `Visible` / `Opening` / `AgentCall` / `HumanTurn` / `RemoteLease` / `Capture` / `PageBusy` / `Input`, 막을 이유가 없으면 `None` |

검사 순서가 곧 의미다. TS의 `||` 묶음 아홉 개를 그 순서 그대로 두고, 묶음 안의 피연산자도 TS 순서대로 필드로 둔다. `TabFacts`의 값(bool 33개(`has_typed` 포함), 개수·문서 번호 `u32` 8개)은 호스트가 탭과 `WebContents`를 읽어 만든다. `tab.reviving`·`tab.opening`처럼 truthy로 읽는 칸은 bool 하나로 줄이고, `typedDoc === doc`은 `has_typed`, `typed_doc`, `doc`으로 넘겨 코어가 비교한다. 파괴된 뷰(`webContents`가 undefined이거나 `isDestroyed()`)는 `contents_gone` 하나다.

`idle_enough`는 이 파일에 없다(유휴 한도는 `tab-suspend.ts`)라서 이식하지 않았다. `RETIRE_WAIT_MS`는 비동기 복원 쪽에서만 쓴다. 손 Rust는 바이트를 훑는 코드가 없고 개수는 `u32`다(레코드 안 `usize`는 Pruv 진입점이 받지 않는다).

## 실행

Pruv 작업 트리 루트에서 실행한다. Node에는 `node:module.stripTypeScriptTypes`가 필요하다.

```sh
python3 bench/l3/suspendblock/run.py cases --lair-copy /path/to/pinned-lair
python3 bench/l3/suspendblock/run.py mutants --lair-copy /path/to/pinned-lair
python3 bench/l3/suspendblock/run.py perf --rounds 9 --rss
```

`--lair-copy`의 기본값은 이 폴더 아래의 `_lair`다. 판정기는 `lair-lines.json`의 줄을 복사본과 한 줄씩 비교하고, 고정한 `suspendBlock`을 호스트 객체(가짜 탭, `WebContents`, deps)와 함께 그대로 실행한다. 케이스는 모두 거짓, 사실 하나씩, 모든 사실 쌍(검사 순서 바꿈이 드러나는 곳), 무작위 집합이다. 변이는 인접한 묶음 순서 맞바꿈 8개와 피연산자 변이 14개다.

LLVM은 `tests/llvm_lto.py`로 링크한다. 성능 모드는 셀별 시간과 Rust 할당 횟수를 재고, `--rss`는 GNU time으로 최대 RSS를 기록한다. 셀은 `suspend_block`(사유가 골고루 섞인 256개 집합, 1M 호출)과 `gone_tiny`(첫 검사에서 바로 나오는 집합, 1M 호출)다.
