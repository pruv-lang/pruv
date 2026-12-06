
# Import job (LMAP-QJ)

Lair `5f14b25b`의 `src/desktop/browser/import/job.ts`에서 가져오기 작업의 순수 판정을 포팅했다. 아래 행 번호는 동봉한 고정본 기준이다. `judge.mjs`는 각 선택 행의 원문을 검사한 뒤 타입을 제거해 실제 Lair 함수와 함수 내부에서 발췌한 판정을 실행한다.

| Lair 행 | 진입점 | 결과 |
| --- | --- | --- |
| 66–68 | `skip_add`, `add_skip` | 양수 증가량만 더한다. 사유별 갱신은 선택한 한 칸에만 적용한다. |
| 70–76 | `blank_result`, `requested_cookies` | 완료 상태, 초기 카운터 0, 입력의 비밀번호 요청 값, 브라우저일 때만 쿠키 요청 값 |
| 78–81 | `failed_result` | 초기 결과에서 상태를 실패로 설정하고 오류 코드를 채운다. |
| 83–101 | `login_code`, `login_batch` | 0 유지, 1 비밀번호 없음, 2 미지원 origin, 3 유지하되 OTP 오류. 배치는 행 순서의 코드와 세 사유의 카운터를 반환한다. |
| 41, 175–178 | `progress_delay`, `progress_due` | 200ms에서 경과 시간을 뺀 값을 0으로 하한 처리한다. 지연이 0이면 `due`다. |
| 42, 150 | `cookie_batch` | `min(16, total)` |
| 40, 323 | `sources_timeout_ms` | 15,000ms |
| 261–265 | `part_failed` | 요청한 부분이 완료되지 않았고 현재 오류가 없을 때 기본 실패를 설정할지 판정한다. 취소나 치명 오류가 있으면 건너뛴다. |
| 261, 268 | `save_passwords` | 중단 없이 비밀번호가 요청되었고 읽은 로그인이 있는지 판정한다. |
| 282–285 | `save_error_code` | 0 취소, 1 키링 없음, 2 금고 손상, 3 기타 저장 실패 |
| 288–289 | `final_status` | 0 완료, 1 치명 오류, 2 커밋 전 취소 |
| 358–359 | `start_code` | 0 진행, 1 다른 작업 실행 중, 2 전환 중. 둘 다 참이면 1이다. |

`JobResult.error`의 초기값은 0이고, `failed_result`의 오류는 1 파일 없음, 2 작업 실행 중, 3 전환 중, 4 일반 실패다. 호스트는 초기 사유 맵 두 개를 빈 상태로 생성한다. `add_skip`의 슬롯 0–5는 각각 `no-password`, `unsupported-origin`, `bad-otp`, `rejected`, `full`, `too-long`이다. 호스트는 작업자 이벤트 사유를 해당 슬롯에 연결하고, 다른 작업자 사유에는 `skip_add`를 적용한다. 배치 플래그 열은 같은 길이의 100,000행 이하 슬라이스이며 0은 거짓, 그 외 값은 참이다.

## 호스트 경계와 알려진 차이

- **KD-1 (의도, 83–101행).** 호스트는 WHATWG URL 파서에서 얻은 origin 텍스트와 `origin_storable` 및 `otp_ok`를 제공한다. Pruv는 스칼라 플래그로 판정하며 호스트가 원래 사용자 이름과 비밀번호, 파싱된 OTP 설정으로 저장 항목을 만든다. 판정 기준은 실제 `toEntries`의 분기 순서와 유지 여부다. 오라클은 정상화된 HTTPS, 포트 있는 HTTP, 미지원 FTP, 불투명 origin, URL 예외로 인한 `"null"`을 실행하며 두 호스트 검증 함수는 픽스처의 결과를 사용한다.
- **KD-2 (의도, 66–76·177행).** 호스트는 정수 개수와 정수 밀리초를 전달한다. 음수·0 증가량의 무시, 시계 역행, 199/200/201ms, 최대 쿠키 수는 실제 Lair 산술식으로 판정한다. 빈 사유 맵과 오류 문자열은 호스트에서 API 형태로 직렬화한다.
- 호스트는 Electron API, 세션 쿠키 기본 만료와 속성 구성, 파일 선택·경로·토큰·파일 동일성 검사, 임시 파일 정리, 작업자·IPC·ACK·Promise, 금고 저장·취소·커밋의 실제 상태, 진행 집계·단계 변경·타이머 수명, 소스 목록 요청·타임아웃 시 빈 목록 처리, 시스템 플랫폼과 환경을 맡는다. 판정에 넘기는 플래그는 해당 호스트 상태에서 계산한다.

Hand Rust는 바이트를 순회할 때 `u8`과 `usize`를 사용하며 `i64`로 확장하지 않는다(LMAPHE-S1). 이 모듈의 루프는 바이트 대신 빌린 플래그 열을 `usize`로 순회한다.

## 실행

```sh
python3 bench/l3/importjob/run.py --lair-copy bench/l3/importjob/_lair --seed 1 --random 400 --bench 9
```

Node.js의 `stripTypeScriptTypes`, Python 3, Rust, LLVM 링크용 Clang이 필요하다. 기본값은 두 백엔드이며 `--backend rust|llvm`으로 하나를 고를 수 있다. `--lair-copy` 생략 시 동봉한 `_lair`를 사용하고, 없으면 `LAIR_REPO` 또는 `~/Projects/lair`의 고정 커밋을 읽는다. `PRUVC_RS`, `CLANG`, `RUSTC`로 실행 파일을 지정할 수 있다. rs/llvm 링크는 `tests/llvm_lto.py`의 `bench_link_args`를 사용한다.

`--bench ROUNDS`는 100,000행 배치와 두 스칼라 진입점을 독립 프로세스에서 순서를 번갈아 가며 측정한다. 배치 입력 구성은 타이밍과 힙 계수 전에 끝낸다. 시간 비율은 라운드별 Pruv/hand의 중앙값이다. 할당 횟수는 재할당을 포함한 프로세스 측정 구간 합계이고, 최대 힙은 입력 준비 이후 늘어난 라이브 바이트다. 최대 RSS는 프로세스 전체를 포함한다.
