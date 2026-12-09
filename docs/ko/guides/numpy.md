---
title: NumPy ndarray 직렬화 가이드
lang: ko-KR
description: NumPy 배열을 YAML 리스트로 직렬화 — 제로 복사 Rust 처리, 지원되는 dtype, 음수 처리, 성능
tags:
  - docs
status: new
---

!!! note "프리-스레디드 휠도 NumPy 지원"
    모든 휠(GIL 및 프리-스레디드 cp314t)에 NumPy 통합이 컴파일되어 있습니다. NumPy를 임포트할 수 있으면 자동으로 활성화되며, NumPy가 없으면 `numpy.ndarray`에 `safe_dump`를 호출할 때 `YamlTypeError`가 발생합니다(값이 인식된 타입이 아님).

NumPy 배열을 YAML 리스트로 직렬화합니다. 제로 복사 Rust 처리를 지원합니다.

## 기본 사용법

```python title="1차원 배열 직렬화"
import numpy as np
import pyrs_yaml as y

# 1차원 배열
arr = np.array([1, 2, 3], dtype="int32")
yaml_str = y.safe_dump(arr)
# 출력:
# - 1
# - 2
# - 3

# Python 리스트로 복원
data = y.safe_load(yaml_str)
assert data == [1, 2, 3]
```

## 다차원 배열

```python title="2차원·3차원 배열"
# 2차원 행렬
matrix = np.array([[1.0, 2.0], [3.0, 4.0]], dtype="float64")
yaml_str = y.safe_dump(matrix)
data = y.safe_load(yaml_str)
assert data == [[1.0, 2.0], [3.0, 4.0]]

# 3차원 큐브
cube = np.array([[[1, 2], [3, 4]], [[5, 6], [7, 8]]], dtype="int64")
data = y.safe_load(y.safe_dump(cube))
assert data == [[[1, 2], [3, 4]], [[5, 6], [7, 8]]]
```

## 지원되는 dtype

| NumPy dtype | YAML 출력 | 예시 |
|-------------|-----------|------|
| :material-numeric: `int8/16/32/64` | 정수 | `42` |
| :material-numeric: `uint8/16/32/64` | 정수 | `42` |
| :material-decimal: `float32/64` | 부동소수점 | `3.14` |
| :material-toggle-switch: `bool` | 불리언 | `true` / `false` |
| :material-format-text: `complex64/128` | 문자열 | `(1+2j)` |

## 특수 값

```python title="NaN과 무한대"
# NaN
arr = np.array([1.0, float("nan"), 3.0])
data = y.safe_load(y.safe_dump(arr))
assert str(data[1]) == "nan"

# 무한대
arr = np.array([float("inf"), -float("inf")])
data = y.safe_load(y.safe_dump(arr))
assert data[0] == float("inf")
assert data[1] == float("-inf")
```

## 음수 처리

YAML 1.2 사양에서는 블록 시퀀스에 `-`로 시작하는 일반 스칼라를 포함할 수 없습니다. 음수 값은 자동으로 단일 따옴표로 감싸지며, 순환 파싱 시 올바르게 파싱됩니다:

```python title="음수 값"
arr = np.array([-100, 200], dtype="int16")
data = y.safe_load(y.safe_dump(arr))
assert data == [-100, 200]  # 순환 파싱 정상 처리
```

## 0차원 스칼라 배열

0차원 배열은 래핑 리스트 없이 스칼라 값으로 직렬화됩니다:

```python title="0차원 스칼라"
scalar = np.array(42, dtype="int32")
data = y.safe_load(y.safe_dump(scalar))
assert data == 42
```

## 구조체 내 중첩

NumPy 배열은 dict나 list에 포함될 수 있습니다:

```python title="dict에 중첩"
data = {"matrix": np.array([[1, 2], [3, 4]]), "label": "test"}
yaml_str = y.safe_dump(data)
loaded = y.safe_load(yaml_str)
assert loaded["matrix"] == [[1, 2], [3, 4]]
```

!!! note "복소수"
    YAML에는 네이티브 복소수 타입이 없습니다. 복소수는 `(re+imj)` 문자열로 직렬화되며, `safe_load`는 Python `complex`가 아닌 문자열로 반환합니다.

## 지원되지 않는 타입

다음 타입은 `YamlTypeError`를 발생시킵니다:

- :material-alert: 문자열 배열
- :material-alert: 객체 배열
- :material-alert: 구조화 배열
- :material-alert: 비숫자 커스텀 dtype

## 성능

- :material-bolt: 배열당 `tobytes()` 스냅샷 한 번, GIL을 유지한 상태에서
- :material-bolt: 요소는 GIL을 놓은 뒤 Rust에서 디코딩
- :material-bolt: 전치·Fortran 순서·스트라이드 배열도 논리 순서대로 출력
- :material-bolt: 모든 차원 지원

---

### 참고 항목

- [직렬화](serialization.md) — 일반 Python 객체 직렬화
- [NumPy 기능](../features.md) — NumPy ndarray 지원 개요
- [NumPy API 참조](../api/reference.md) — 직렬화 모듈 함수
