# Pruv

Pruv는 AI가 짠 코드가 사람이 정한 조건을 항상 지킨다는 것을 컴파일러가 증명하는 언어다. 그래서 사람은 코드를 다 읽는
대신 그 조건 몇 줄만 확인하면 된다. Pruv에서는 이 조건을 약속이라고 부른다. 다른 언어나 도구에서 말하는 계약(contract)과
같은 뜻이다.

보장은 두 단계다.

- **약속을 하나도 쓰지 않아도**, 컴파일러가 받아 준 코드는 배열 밖을 읽거나 쓰지 않고, 정수가 넘치지 않고, 0으로 나누지
  않고, 반복문과 재귀 호출이 반드시 끝난다.
- **약속을 쓰면**, 코드는 거기에 적은 대로 동작한다.

증명 덕분에 필요 없어진 검사는 지워서 Rust만큼 빠르게 돌린다.

**상태: 1.0 전의 시제품.** 언어는 아직 바뀐다. AI 코딩 에이전트용 데스크톱 앱 **[Lair](https://github.com/elitekid/lair)**가
실제 제품에서 [Pruv 코드 약 83,000줄](https://github.com/elitekid/lair/tree/main/native)을 쓰고 있다.

[English](README.md) · [언어 명세](SPEC.md) · [무엇을 믿어야 하는지](docs/TRUST_MODEL.md) ·
[청사진](BLUEPRINT.md) · [토론](https://github.com/pruv-lang/pruv/discussions) (연결된 문서는 영어)

## 어떻게 생겼나

사람은 함수 이름과 `{` 사이의 약속만 쓰거나 검토한다. 본문은 AI가 써도 된다.

```rust
pub fn discount(price: i64, percent: i64) -> i64
  requires 0 <= price && price <= 1_000_000_000
  requires 0 <= percent && percent <= 100
  ensures 0 <= result && result <= price
{
  return price - price * percent / 10;
}
```

이 본문은 틀렸다. 100으로 나눠야 하는데 10으로 나눈다. 컴파일러는 프로그램을 만들지 않고, 깨진 약속과 그 약속을 깨는
입력을 JSON으로 알려 준다. 코딩 에이전트는 이걸 보고 고친다(일부 항목 생략):

```json
{"stage": "verify", "line": 6, "code": "ensures",
 "message": "cannot prove postcondition (line 4) in crate::discount",
 "counterexample": {"price": 1000000000, "percent": 100}}
```

컴파일러가 약속을 깨는 입력을 찾아 줬으니 그 입력을 넣어 보는 테스트를 미리 써 둘 필요가 없었다. 본문을 `/ 100`으로 고치면
컴파일러가 받아 준다.

반복문에는 컴파일러가 증명에 쓸 두 가지를 더 적는다. `invariant`는 반복문이 시작할 때도, 몇 번을 돈 뒤에도 참인 사실이다.
`decreases`는 0보다 작아지지 않으면서 한 번 돌 때마다 줄어드는 값이고, 반복문이 끝난다는 것을 보여 준다. 둘 다 AI가 쓰고,
맞는지는 컴파일러가 증명한다. 틀리게 쓰면 컴파일러가 거절하므로 사람이 따로 검토하지 않아도 된다.

```rust
fn sum(a: [i64]) -> i64
  requires len(a) <= 1_000_000
  requires forall k in 0..len(a): a[k] >= -1_000_000_000 && a[k] <= 1_000_000_000
{
  let mut s: i64 = 0;
  let mut i: i64 = 0;
  while i < len(a)
    invariant 0 <= i && i <= len(a)
    invariant s >= -1_000_000_000 * i && s <= 1_000_000_000 * i
    decreases len(a) - i
  {
    s = s + a[i];
    i = i + 1;
  }
  return s;
}
```

컴파일러는 `requires`와 `invariant`로 `a[i]`가 배열 범위 안에 있고 `s + a[i]`가 넘치지 않음을 증명한다. 그래서 실행할 때
반복문 안에서는 범위 검사와 넘침 검사를 하지 않는다.

Pruv 코드가 Pruv 함수를 부르면 컴파일러가 컴파일할 때 그 호출이 `requires`를 지키는지 증명한다. 실행할 때는 검사하지 않는다.

Rust나 Node처럼 Pruv 밖의 코드가 부르면 컴파일러가 부르는 쪽의 코드를 볼 수 없다. 그래서 Pruv 함수가 호출될 때마다 본문을
실행하기 전에 `requires`를 한 번 검사한다. 조건에 어긋나면 본문을 실행하지 않는다. Rust에서는 패닉이 발생하고 Node에서는
예외가 발생한다.

## 써 보기

[v0.4.0 배포판](https://github.com/pruv-lang/pruv/releases/tag/v0.4.0)에서 자기 컴퓨터에 맞는 파일을 받는다.
macOS(Apple 칩), Linux(x64, Ubuntu 24.04처럼 glibc 2.39 이상), Windows(x64,
[Visual C++ 재배포 패키지](https://aka.ms/vs/17/release/vc_redist.x64.exe) 필요)가 있다. 맥이라면:

```sh
curl -LO https://github.com/pruv-lang/pruv/releases/download/v0.4.0/pruvc-aarch64-apple-darwin.tar.gz
tar xzf pruvc-aarch64-apple-darwin.tar.gz
cd pruvc-aarch64-apple-darwin
./pruvc bad_index.pruv --emit rs -o bad.rs   # 거절, 반례를 보여 준다
./pruvc sum.pruv --emit rs -o sum.rs         # 증명되고 Rust 소스로 나온다
```

`sum.rs`는 평범한 Rust 모듈이다. [Rust](https://rustup.rs)가 있으면 바로 돌려 볼 수 있다.

```sh
echo 'mod sum; fn main() { println!("{}", sum::sum(&[1, 2, 3])); }' > main.rs
rustc -O main.rs && ./main                   # 6
```

내려받은 컴파일러는 Rust 소스, Node-API 모듈, LLVM IR 텍스트를 만든다. 오브젝트와 실행 파일을 바로 만들려면 LLVM 22를 포함해
컴파일러를 직접 빌드한다: [docs/BUILDING.md](docs/BUILDING.md).

## 버그를 얼마나 잡나

합계, 최댓값, 이진 탐색 같은 쉬운 문제 10개를 Pruv로 한 번씩 풀었다. 약속은 그대로 두고 각 풀이의 함수 본문에서 연산자나
숫자를 한 번에 하나씩 바꿨다. 바꿔도 테스트 결과가 그대로인 경우는 빼고 틀린 결과가 나온 경우만 버그로 셌다. 이렇게 센
버그가 79개였다.

컴파일러는 79개 중 73개(92%)를 프로그램 실행 전인 컴파일 단계에서 거절했다. 통과한 6개는 모두 함수가 틀린 값을 돌려주는
버그였다. 이 함수들에는 어떤 값을 돌려줘야 하는지 적은 약속이 없었다. 그 약속을 추가하자 컴파일러가 79개를 모두 거절했다.

쉬운 문제 10개에 풀이도 문제마다 하나씩만 써서 얻은 결과다. 실제 앱에서도 이 비율이 나온다는 뜻은 아니다.

내 프로그램에 같은 질문을 하려면 컴파일러로 버그를 심으면 된다.

```sh
pruvc mutants sum.pruv -o report.json        # 패키지 의존성이 있으면 --manifest pruv.json 추가
```

심는 버그는 함수 본문 코드(클로저 본문 포함)의 연산자나 상수 하나를 바꾼 것이다. 약속, 불변식, assert, 문자열, 주석은
고치지 않고, 약속이 부르는 함수도 건드리지 않는다. 내 프로그램의 모듈(`mod`, `--lib`)에는 심고, 의존 패키지에는 심지
않는다. 건너뛴 패키지는 보고서에 이름이 나온다. 보고서는 그래도 통과한 버그를 함수, 줄, 바꾼 글자, 못 잡은 `ensures` 와
함께 모두 적고, 나머지는 거절(증명 실패), 미결정(풀이기가 포기), 무효(고친 글이 프로그램이 아님)로 센다. 통과한 버그는
약속이 약하거나 결과를 바꾸지 않는 수정이다. 보고서는 둘을 가르지 못한다. `ensures` 가 없는 함수는 따로 센다
(`--include-unpromised` 로 같이 돌린다). 큰 작업은 `--function NAME`, `--jobs N`, `--timeout SECONDS` 로 줄인다.
`--sample N` 은 `ensures` 가 있는 함수에서 N개, 없는 함수에서 N개를 뽑는다. 실행이 쓰는 파일은 보고서뿐이고, 도는 동안
소스 파일이 바뀌면 실패로 끝난다.

## 벤치마크

'손으로 쓴 Rust' 열은 사람이 직접 짠 Rust 프로그램의 실행 시간(ms)이다. 이 프로그램은 Pruv 프로그램과 같은 일을 같은
알고리즘으로 한다. 'Pruv →'로 시작하는 두 열은 Pruv 실행 시간을 Rust 실행 시간으로 나눈 비율이다. 1.00보다 작으면 Pruv가
빠르다. 괄호 안은 이 비율의 95% 신뢰구간이다. 이 구간에 1.00이 들어 있으면 이번 측정으로는 어느 쪽이 빠른지 가릴 수 없다.

| 프로그램 | 손으로 쓴 Rust | Pruv → Rust 소스 | Pruv → LLVM |
|---|---:|---:|---:|
| primes | 18 ms | 0.94 (0.90–0.99) | 0.88 (0.84–0.91) |
| revcomp | 170 ms | 0.90 (0.86–0.93) | 0.89 (0.85–0.93) |
| sudoku | 1,499 ms | 0.94 (0.89–0.99) | 0.91 (0.85–0.96) |
| nqueen | 2,617 ms | 0.92 (0.88–0.96) | 0.92 (0.85–0.98) |
| bedcov | 830 ms | 0.95 (0.91–0.99) | 0.94 (0.91–0.98) |
| binarytrees | 718 ms | 1.01 (0.99–1.02) | 0.95 (0.94–0.95) |
| fannkuch | 16,916 ms | 0.96 (0.94–0.98) | 0.96 (0.93–0.98) |
| brainfuck | 1,112 ms | 1.01 (0.98–1.03) | 0.92 (0.84–1.02) |
| base64 | 533 ms | 0.99 (0.95–1.02) | 1.01 (0.96–1.06) |
| **기하평균** | | **0.95** | **0.93** |

빨라지는 까닭 가운데 하나는 증명이다. 인덱스가 범위 안이라고 증명되면 Rust에는 남는 범위 검사를 컴파일러가 없앤다.
내려받은 컴파일러로 얻는 것은 'Pruv → Rust 소스' 열이고, 'Pruv → LLVM' 열은 LLVM을 넣어 컴파일러를 직접 빌드해야 얻는다.
최대 메모리는 bedcov에서 Rust의 0.71배, primes에서 0.92배이고, 나머지는 Rust와 약 2% 안쪽으로 같다.

표에 안 보이는 것:

- **brainfuck**: 공개된 Rust 프로그램을 Pruv로 옮겼다. 원본은 열거형(enum) 값을 배열에 담는다. Pruv도 열거형을 지원하지만 그
  값을 배열에 담는 기능은 아직 없다. 그래서 표의 '손으로 쓴 Rust'에는 그런 배열 없이 Pruv와 같은 알고리즘을 쓰도록 고친
  버전을 썼다. 원본의 실행 시간은 고친 버전의 0.82배로 두 Pruv 결과(1.01, 0.92)보다도 짧다.
- **base64**: 우리 기준은 95% 신뢰구간의 위쪽 끝이 1.05를 넘지 않는 것이다. 5% 넘게 느리지 않다고 95% 신뢰도로 말할 수 있어야
  한다는 뜻이다. LLVM으로 만든 base64는 비율이 1.01이지만 구간이 0.96–1.06이다. 위쪽 끝 1.06이 1.05를 넘어서 기준에 못
  미친다.
- **컴파일 시간**이 대가다. 증명 확인에 대부분 0.1~3초, sudoku는 7초, bedcov는 13초가 걸린다. `rustc`는 모두 1초 안에
  끝난다.
- 기계 한 대에서 잰 작은 프로그램 아홉 개다. 큰 앱도 이렇다는 뜻은 아니다.

2026-12-24에 커밋 `1402dca0e`로 쟀다. Apple M4, 16 GB, macOS 26.5, rustc 1.99.1(`opt-level=3`, `codegen-units=1`,
`target-cpu=native`), 무작위 순서로 30회, 출력이 같은지 확인했다. 재는 동안 다른 데스크톱 프로그램도 켜져 있었다. 규칙은
[docs/PERF_SPEC.md](docs/PERF_SPEC.md), 프로그램은 [bench/perf](bench/perf)에 있다. 직접 재려면 LLVM을
넣어 컴파일러를 빌드한 뒤 `python3 bench/perf/run.py --pairs rs/rust,rs/llvm`.

## 지금 되는 것

| 영역 | 상태 |
|---|---|
| 약속(`requires`, `ensures`), 반복문 불변식, 종료, 오버플로·범위 증명, 반례 | 됨 |
| 구조체, 열거형, 패턴 매칭, 제네릭, 트레이트, 클로저, 모듈, 복사 없이 빌려 읽는 매개변수, 호출한 쪽 배열을 직접 고치는 매개변수(`inout`) | 됨 |
| 문자열, 바이트, `f64`, `Vec`, `HashMap`, 정렬과 검색 | 됨 |
| 파일, 자식 프로세스, TCP, 비동기 루프, 병렬 호출(`par`) | 됨 |
| Rust 라이브러리 부르기, Rust와 Node/Electron에서 부르기 | 됨. Rust 함수에 붙인 약속은 증명하지 않고 믿는다 |
| 출력: Rust 소스, LLVM IR, 오브젝트, 실행 파일 | 됨. Windows 실행 파일은 Rust 소스를 거친다 |
| 반복문 불변식 자동 찾기(`--infer`) | 일부, 기본은 꺼짐 |
| 함수에 적은 작업량 한도를 넘지 않는다는 증명(`cost`) | 일부 |
| 증명이 안 될 때 자동 테스트로 대신하기 | 아직 |
| 편집기 지원, 패키지 저장소, 디버거 연동 | 아직 |
| 문법 고정 | 아직. 1.0 전에는 언어가 바뀔 수 있다 |

표에서 '일부'나 '아직'으로 표시한 기능의 개발 계획은 [BLUEPRINT.md](BLUEPRINT.md)에 있다.

바뀐 코드는 다음과 같이 테스트한다. 문서 외의 파일을 고친 PR은 Linux에서 전체 테스트를 돌린다. 변경 사항이 프로세스, 비동기,
Node-API, Windows 빌드에 영향을 줄 수 있으면 Windows CI도 돌린다. PR을 main에 합칠 때마다 macOS에서 실행 테스트를 돌린다.
매일 밤에는 세 운영체제에서 CI 전체를 돌린다.

## 증명이 말해 주는 것과 아닌 것

- **기본으로 보장하는 네 가지 외에는 약속에 적힌 동작만 보장한다.** 컴파일러는 약속이 빠졌거나 잘못 쓰였는지 알아내지
  못한다. 그래서 사람이 약속을 읽는다.
- **증명하지 않고 믿는 부분이 있다.** Pruv의 검사기와 코드 생성, 증명을 찾는 프로그램인 Z3(SMT 솔버), rustc나 LLVM은 테스트는
  했지만 옳다고 증명하지는 않았다. Rust 라이브러리 함수에 붙인 약속은 컴파일러가 증명하지 않고 참이라고 믿고 쓴다. 그래서
  그 약속이 틀리면 잘못된 코드도 통과할 수 있다.
- **맞는 프로그램도 거절될 수 있다.** 솔버가 증명을 못 찾은 경우다. 이때는 반례 없이 솔버가 멈췄다고 알린다.
- 메모리나 스택이 모자라는 일은 막지 못한다.

믿어야 하는 부분과 알려진 빈틈은 모두 [docs/TRUST_MODEL.md](docs/TRUST_MODEL.md)에 있다.

## 비슷한 도구와 다른 점

| | 쓰는 것 | 증명하는 방법 | 결과물 |
|---|---|---|---|
| **Pruv** | 약속(계약)이 있는 작은 Rust 비슷한 언어 | Z3. 불변식과 assert로 돕는다 | Rust 소스나 LLVM, Node 모듈 |
| [Verus](https://github.com/verus-lang/verus) | Rust 일부 + 명세와 증명 | Z3. 증명 코드로 돕는다 | Rust |
| [Dafny](https://github.com/dafny-lang/dafny) | 계약이 있는 자체 언어 | SMT 솔버. 보조 정리로 돕는다 | C#, Go, Python, Java, JavaScript |
| [SPARK](https://docs.adacore.com/spark2014-docs/html/ug/) | Ada 일부 + 계약 | SMT 솔버, 필요하면 Coq | Ada, 네이티브 코드 |
| [Rattle](https://github.com/anthropics/rattle) | Rust 비슷한 언어. 계약과 증명은 증명 도우미 AnTT로 쓴다 | 직접 쓴 증명을 기계어까지 확인한다 | x86-64 Linux 프로그램 |

코드가 꼭 Rust여야 하면 Verus, 산업 현장에서 오래 쓴 도구가 필요하면 SPARK, 컴파일러의 출력까지 증명돼야 하면
Rattle(연구용 미리보기)이 맞다. Pruv는 평범한 응용 프로그램 코드를 겨냥한다. 증명은 대부분 솔버가 하고, 오류는 코딩
에이전트가 읽기 좋게 나오고, 결과물은 macOS·Linux·Windows의 기존 Rust나 Node 프로젝트에 그대로 들어간다.

새 언어라 AI가 배운 자료가 없다. 그래서 문법을 Rust와 비슷하게 두고, 나머지는 [SPEC.md](SPEC.md)와 컴파일러 오류를 보고
배우게 했다. 초기의 작은 실험에서 Pruv를 처음 본 모델이 명세만 읽고 쉬운 문제 10개 중 9개를 첫 시도에 풀었고, 나머지 하나는
오류 메시지 한 번을 보고 풀었다. 같은 문제를 Rust로는 첫 시도에 10개 모두 풀었다.

## 더 보기

- [Node와 Electron에서 쓰기](bridge/node/README.md)
- [문서 읽기와 색인](pkgs/documents/README.md): 텍스트, CSV, 스프레드시트, Word, PDF, 그림
- [해시와 키 유도](pkgs/digest/README.md): Pruv로 작성한 SHA-1, SHA-2(256, 384, 512), HMAC, HKDF, PBKDF2
- [저장된 데이터 복호화](pkgs/cipher/README.md): Pruv로 작성한 AES-CBC, AES-GCM, 3DES-CBC 복호화
- [`pruv-order`로 배포용 라이브러리의 함수 순서 정하기](docs/PRUV_ORDER.md): 한 번의 호출에 함께 쓰이는 함수들을 가까이 놓아
  메모리에 올리는 코드 페이지 수를 줄인다.
- [기여하는 법](CONTRIBUTING.md) · [보안 문제 신고](SECURITY.md)

## 라이선스

MIT와 Apache-2.0 중 골라 쓴다([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)). 다른 프로젝트에서 온 코드는
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)에 있다. 직접 빌드한 컴파일러에는 Z3(MIT)와, 기본 설정이면 LLVM(Apache-2.0 WITH
LLVM-exception)이 들어가므로 배포할 때 고지문을 함께 넣는다.
