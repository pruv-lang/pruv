# LMAP-PU · Lair 관리 요청과 경로 판정

Lair `330f069f`의 `src/server/data-life.ts`에서 요청과 파일 상태를 판정하는 부분을 옮겼다. `hand/lifereq.rs`는 Rust 기준 구현이고, `root.pruv`와 `pruv.json`은 Pruv 구현과 매니페스트다. `lair-lines.ts`는 원문 발췌다. `judge.mjs`는 `--lair-copy`에서 같은 줄을 읽어 발췌와 대조한 뒤 Node VM에서 실제 판정 코드를 실행한다. `run.py`는 사례를 생성하고 `harness.rs`의 결과와 비교한다.

## Step 0 · 재설계

| TypeScript | 포트와 호스트의 처리 |
| --- | --- |
| `Buffer.byteLength` | `len(str)`의 UTF-8 바이트 수 |
| 한국어 메시지의 `throw new Error` | 정수 코드로 반환하고 호스트가 메시지로 매핑 |
| `Set.has` | 첫 바이트로 후보를 고르고 길이와 바이트를 비교하는 고정 이름 목록 |
| `JSON.parse`, `unknown` 및 객체 전개 | 호스트에서 파싱하고 필드별 값과 타입 플래그를 전달 |
| UTF-16 `.slice(0, 200)`, `.length <= 300` | UTF-8 바이트를 한 번 순회하며 UTF-16 단위를 계산. 절단 시 KD-PU-1 적용 |
| `lstat` 객체 | 심볼릭 링크, 디렉터리, 원래의 모드, 소유자 확인 가능 여부와 일치 여부를 개별 인자로 전달 |
| `process.platform` | `darwin` 불리언 인자 |
| 두 번의 `join` | 호스트에서 경로를 조합하고 결과 바이트를 전달 |
| `mkdirSync`, `unlinkSync`, `createServer` | 호스트에서 수행 |

hand Rust walks bytes as u8 / usize, never widened to i64 (LMAPHE-S1). Pruv도 같은 구조로 바이트와 인덱스를 순회한다. 반환 규약에 따라 길이나 단위 수를 반환할 때만 `i64`로 변환한다. 상수 엔트리는 함수로 제공한다(LMAPAL-G2).

## 엔트리와 코드

| 엔트리 | 결과 |
| --- | --- |
| `max_sock_path(darwin)` | Darwin은 104, 그 외는 108바이트 |
| `max_line()` | 131072바이트 |
| `request_line_ok(line)` | 1은 128 KiB 이하, 0은 초과 |
| `sock_path_ok(socket, darwin)` | 1은 조합된 소켓 경로가 플랫폼 제한 이하, 0은 초과 |
| `action_code(name)` | 아래 동작 코드 참조 |
| `nonce_ok(has_nonce, nonce, boot)` | 1은 문자열 플래그가 참이고 바이트가 일치, 0은 그 외 |
| `reason_cut_len(text)` | 잘린 사유 문자열의 UTF-8 접두부 바이트 수 |
| `reason_cut_split(text)` | 200번째 UTF-16 단위에서 서로게이트 쌍이 갈라지면 `true` |
| `address_units(text)` | UTF-16 단위 수. 301은 300 초과를 뜻하는 포화값 |
| `addresses_ok(is_array, count, every_string, max_units)` | 배열이고 항목 수가 16 이하이며 모두 문자열이고 최대 단위 수가 300 이하이면 1. 0이면 호스트가 필드를 생략. 빈 배열의 최대 단위 수는 0 |
| `manage_dir_code(is_symlink, is_dir, mode, has_uid, uid_match)` | 검사 순서대로 1 링크 또는 디렉터리 아님, 2 권한이 `0700` 아님, 3 소유자 불일치. 0 통과 |
| `socket_file_code(is_symlink, mode, has_uid, uid_match)` | 검사 순서대로 1 링크, 2 소켓 유형 아님, 3 권한이 `0600` 아님, 4 소유자 불일치. 0 통과 |
| `request_field_ok(has_action, action, has_boot_nonce, nonce, boot)` | 0 통과, 2 허용된 동작 문자열이 없음, 3 nonce 불일치. JSON 파싱 실패 코드 1과 크기 제한의 처리는 호스트 몫 |
| `forget_code(has, forget)` | 1 `terminal-helper`, 2 `last-cleanup`, 0 그 외 |

| 코드 | 동작 | 코드 | 동작 |
| ---: | --- | ---: | --- |
| 1 | `status` | 11 | `address-remove` |
| 2 | `shutdown` | 12 | `address-via` |
| 3 | `pair` | 13 | `backup` |
| 4 | `password-create` | 14 | `restore` |
| 5 | `devices` | 15 | `job-status` |
| 6 | `device-rename` | 16 | `terminal-forget` |
| 7 | `device-permission` | 17 | `maintenance-start` |
| 8 | `device-revoke` | 18 | `maintenance-status` |
| 9 | `address-list` | 19 | `maintenance-cancel` |
| 10 | `address-add` | 20 | `update-restart` |
| 0 | 미등록 | | |

## 알려진 차이

KD-PU-1. `slice(0, 200)`이 4바이트 문자의 UTF-16 쌍을 자르면 JS 결과 끝에 단독 상위 서로게이트가 남는다. UTF-8 포트는 그 문자 직전까지 반환하며, 호스트는 `reason_cut_split`을 보고 필요에 따라 표시를 붙일 수 있다. 판정기는 원문과 JS 결과에서 실제로 그 쌍이 갈라졌는지 검사한 후 단독 서로게이트를 제거하고 바이트 수를 비교한다. 포트의 입력 범위는 유효한 UTF-8이다.

## 실행

저장소 루트에서 실행한다. Node의 `stripTypeScriptTypes`와 `rustc`가 필요하다.

```sh
python3 bench/l3/lifereq/run.py --lair-copy bench/l3/lifereq/_lair --hand-only
python3 bench/l3/lifereq/run.py --lair-copy bench/l3/lifereq/_lair --backend both
```

`--only cases|mutants|perf`로 검사를 선택한다. `--backend rust|llvm|both`의 기본값은 `both`이고, `--rounds`의 기본값은 5다. `--pruvc`를 생략하면 `PRUVC_RS` 또는 `pruvc-rs/target/release/pruvc`를 사용한다. LLVM은 Clang을 사용하며 `PRUV_CLANG`으로 경로를 지정할 수 있다.

판정 사례는 바이트 제한, 모드 검사 순서, 요청 플래그 조합, UTF-16 경계와 고정 시드 무작위 입력을 포함한다. `harness.rs`는 공백으로 구분한 사례 행을 읽는다. 문자열은 UTF-8을 16진수로 인코딩하고 빈 문자열은 `-`로 나타낸다. 불리언은 0 또는 1이고 출력은 사례마다 정수 한 줄이다.

## 게이트 외 검사

- 변이 11개가 경로와 요청 크기 제한, nonce, 동작 이름, 사유 절단, 주소 단위와 항목 수, 디렉터리 권한, 소켓 유형과 소유자, Darwin 제한을 검사한다.
- `reason_cut_len L`은 절단점 부근에 이모지가 있는 약 64 KiB 문자열, `action_code M`은 등록과 미등록 이름을 섞은 100만 호출을 사용한다. 라운드마다 hand와 Pruv의 실행 순서를 바꾸고 체크섬을 대조한다. 시간과 비율은 smoke 결과다.
- 이 복사본에서는 hand와 Node의 비교를 실행했다. `pruvc`가 없어 Pruv 증명, rs/rust·rs/llvm 비교, Pruv 변이 및 성능 실행은 확인하지 못했다.
