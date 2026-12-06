# Step 0

- UTF-16 문자열과 문자열 조합은 호스트에 둔다. 코어에서 문자열 길이나 위치를 다루지 않는다.
- 문자열 유니언은 승인 상태, 범위, 단위 및 표시 종류 enum으로 옮긴다.
- JSON 객체는 Rect와 스칼라로 옮긴다. 호스트가 remember의 부재와 타입, kinds의 공백 여부, section의 truthiness를 추출한다.
- i18n은 호스트에서 enum을 라벨로 바꾼다.
- 정렬 비교자와 Date.now는 이 결정 경로에 등장하지 않는다.

## 동작 분류와 알려진 차이

- 의도. accepted와 agent가 함께 있을 때만 Agent다. once와 project는 전용 라벨을 선택한다. remember는 불리언 true일 때만 참이다.
- 의도. 코드 채우기는 구역과 개수를 생략한다. kinds가 비면 code/login 기본 라벨을 쓰며 profile의 기본 라벨도 login이다.
- 의도. 0은 0B다. 단위는 반올림 전 바이트 수로 고르므로 1048575는 1024KB다. 비유한 좌표와 음의 0은 양의 0으로 정규화한다.
- 판정 범위에서 별도로 재정의한 동작은 없다.

## 크기 반올림

bytes < 2^53이면 binary64에 정확히 들어간다. TS의 연속적인 1024 나눗셈은 이 범위에서 가수 비트를 버리거나 언더플로하지 않으므로, binary64 나눗셈 결과는 정확한 유리수 bytes / 2^k다. 따라서 toFixed가 정확한 값에 적용하는 반올림을 (bytes * scale + divisor / 2) / divisor로 계산한다. scale은 KB에서 1, MB와 GB에서 10이다. 분자는 u64 범위 안에 있고 정확한 절반은 위로 간다. 중간에 binary64로 10을 곱할 때 생길 수 있는 추가 반올림을 피한다. B와 KB는 정수, MB와 GB는 10배 정수를 Size.value에 담는다.

## 컴파일러 항목

- LG-26. rs/llvm에서 f64 사각형은 hand-only로 판정한다. rs/rust는 같은 Rect를 값으로 주고받는다.
- LMAPJE-P1 / LMAPJP-P1. remember_of와 fill_summary는 작은 호출의 비용을 포함한다.
- R-6p-21. 호스트에 남는 kinds 배열과 선택적 section에서 사실만 전달하므로 Vec<enum> 또는 Vec 레코드 내부 Option 입력은 필요 없다.

## 로컬 검증

Mac arm64에서 Lair `5f14b25b`의 고정 파일을 벤치마크 내부에 임시로 복사해 검사했다. LLVM 스칼라 빌드는 LLVM 23 ThinLTO로 링크했다.

| 백엔드 | Hand | Pruv | Hand-only | 설명되지 않은 차이 |
|---|---:|---:|---:|---:|
| rs/rust | 1,538 | 1,538 | 0 | 0 |
| rs/llvm | 1,538 | 1,186 | 352 | 0 |

`mutants`는 rs/rust에서 변이 16개를 모두 케이스로 잡았다. 전체 소스의 LLVM IR 및 Rust 바인딩 생성도 로컬 컴파일러에서 성공했다. LG-26은 이 코드 생성 단계에서 재현되지 않았으며, 브리프에 맞춰 LLVM 사각형 링크와 실행은 생략했다. `file_size` 원래 이름은 `type/reserved` 오류(`file_size is a builtin name`)가 발생해 양쪽에서 `approval_file_size`로 바꿨다.

### 성능 스모크

7라운드, 라운드당 100만 호출. 비율은 Pruv/hand이며 할당 횟수는 두 쪽 모두 0회다.

| 셀 | rs/rust 시간 비율 | rs/llvm 시간 비율 |
|---|---:|---:|
| file_size M | 0.877x | 0.850x |
| clamp_rect M | 0.453x | hand-only, 10.853 ms |
| remember_of tiny | 1.014x | 0.619x |
| fill_summary tiny | 1.013x | 1.003x |

`perf --backend llvm --cell clamp_rect --lane hand --rounds 1`도 실행했다. Linux PC의 `linuxrun.sh`와 GNU `/usr/bin/time -v` 최대 RSS는 확인하지 않았다.
