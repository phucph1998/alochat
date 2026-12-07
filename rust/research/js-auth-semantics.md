# JavaScript auth primitives: semantic traps for the Rust port

Research date: 2026-12-03. Scope: ECMAScript built-ins and Rust/serde_json representations for three proposed auth primitives. No project source was explored and no product code was changed. The examples below were checked with synthetic Node.js built-in probes; they are not a replay against the packaged Zalo client.

## Primary sources

1. [ECMAScript: encodeURIComponent](https://tc39.es/ecma262/multipage/global-object.html#sec-encodeuricomponent-uricomponent) and [Encode](https://tc39.es/ecma262/multipage/global-object.html#sec-encode): ToString, UTF-8 percent encoding, uppercase hex, URIError for unpaired UTF-16 surrogates.
2. [ECMAScript: ToString](https://tc39.es/ecma262/multipage/abstract-operations.html#sec-tostring), [ToPrimitive / OrdinaryToPrimitive](https://tc39.es/ecma262/multipage/abstract-operations.html#sec-toprimitive), and [ToBoolean](https://tc39.es/ecma262/multipage/abstract-operations.html#sec-toboolean).
3. [ECMAScript: OrdinaryOwnPropertyKeys](https://tc39.es/ecma262/multipage/ordinary-and-exotic-objects-behaviours.html#sec-ordinaryownpropertykeys), [EnumerateObjectProperties](https://tc39.es/ecma262/multipage/ecmascript-language-statements-and-declarations.html#sec-enumerate-object-properties), [ForIn/OfHeadEvaluation](https://tc39.es/ecma262/multipage/ecmascript-language-statements-and-declarations.html#sec-runtime-semantics-forinofheadevaluation), and [%ForInIteratorPrototype%.next](https://tc39.es/ecma262/multipage/ecmascript-language-statements-and-declarations.html#sec-%foriniteratorprototype%.next).
4. [ECMAScript: String.prototype[Symbol.iterator]](https://tc39.es/ecma262/multipage/text-processing.html#sec-string.prototype-%symbol.iterator%) and [String type](https://tc39.es/ecma262/multipage/ecmascript-data-types-and-values.html#sec-ecmascript-language-types-string-type).
5. [ECMAScript: Array.prototype.join](https://tc39.es/ecma262/multipage/indexed-collections.html#sec-array.prototype.join) and [Array.prototype.toString](https://tc39.es/ecma262/multipage/indexed-collections.html#sec-array.prototype.tostring); [Number::toString](https://tc39.es/ecma262/multipage/ecmascript-data-types-and-values.html#sec-numeric-types-number-tostring).
6. [Rust char](https://doc.rust-lang.org/std/primitive.char.html) and [String::from_utf16](https://doc.rust-lang.org/std/string/struct.String.html#method.from_utf16): Rust char excludes surrogate code points; a Rust String requires valid UTF-8.
7. [serde_json::Value](https://docs.rs/serde_json/latest/serde_json/enum.Value.html), [serde_json::Map](https://docs.rs/serde_json/latest/serde_json/struct.Map.html), and [Map implementation](https://docs.rs/serde_json/latest/src/serde_json/map.rs.html): JSON values are a narrower domain than arbitrary JavaScript values; map ordering requires explicit care. The fetched docs identify serde_json 1.0.154.

## 1. URL parameter serialization

### Enumeration and key order

For ordinary objects whose property/prototype structure is not mutated during iteration:

- `for...in` visits enumerable string keys, including inherited properties. A separate own-property test removes inherited keys. Symbols are never emitted.
- Own array-index keys are visited in numeric ascending order, then other own string keys in property-creation order. This is not lexicographic order and not pure insertion order.
- `"01"`, `"-0"`, `"1.0"`, and `"4294967295"` are not array indices. `"0"` and `"4294967294"` are array indices.
- Example creation order `b, 10, 2, 01, 4294967295, a` enumerates as `2, 10, b, 01, 4294967295, a`.
- `for...in` over null/undefined performs no body iterations. Non-null primitives are wrapped using ToObject; strings expose enumerable UTF-16 character indices. Do not assume a top-level non-object necessarily throws.
- Proxies, getters, mutation during enumeration, non-enumerable properties, and prototype objects need separate cases if the port's supported input contract includes them. JSON-only recordings cannot represent all of these.

Enable `serde_json/preserve_order` or use an equivalent insertion-preserving representation. Then explicitly emit canonical array-index keys numerically first. Default sorted-map iteration cannot preserve JavaScript insertion order. `preserve_order` alone does not reproduce the integer-index rule. Map removal can also change order: serde_json documents `remove` as swap removal with preserve_order; use `shift_remove` if relative order must be retained.

If the original calls the input's own `.hasOwnProperty(...)`, preserve its failures: an own `hasOwnProperty` property can shadow the method, and a null-prototype object has no inherited method. Substituting a safer own-property check would be a behavior change; obtain the actual baseline result rather than silently fixing it.

If the original encodes only values, leave keys unencoded too. A key containing `&` or `=` must retain the original behavior even if that serialization looks unusual.

### ToString is not JSON serialization

`encodeURIComponent(value)` first performs the abstract ToString operation, not JSON.stringify and not Rust Value::to_string. Important results:

| Input value | String before URI encoding | Encoded value |
|---|---|---|
| null | `null` | `null` |
| undefined | `undefined` | `undefined` |
| false | `false` | `false` |
| negative zero | `0` | `0` |
| ordinary empty object | `[object Object]` | `%5Bobject%20Object%5D` |
| empty array | empty string | empty string |
| `[1, null, undefined, [2, 3]]` | `1,,,2,3` | `1%2C%2C%2C2%2C3` |
| `1e21` | `1e+21` | `1e%2B21` |
| Symbol | throws TypeError | no output |

Array coercion uses join semantics: null, undefined, and holes contribute empty elements. Objects use ToPrimitive with the string hint, which may invoke custom methods and throw; `{}` is only the ordinary default case. Do not implement every object as JSON text.

Number formatting matters: `1e-7` becomes `1e-7`, `1e-6` becomes `0.000001`, NaN becomes `NaN`, and Infinity becomes `Infinity`. Use the bridge's JavaScript-compatible formatter rather than Rust's default display.

### Exact escaping and error class

Unescaped ASCII characters are letters, digits, and `-_.!~*'()`. Spaces use `%20`, plus uses `%2B`, slash uses `%2F`. Hex digits are uppercase. This differs from application/x-www-form-urlencoded encoders that use `+` for spaces, and from percent-encoding sets that escape `!`, apostrophe, or parentheses.

`encodeURIComponent("a b+c/!~*'()")` is `a%20b%2Bc%2F!~*'()`.

A valid supplementary character becomes its UTF-8 byte escapes, e.g. U+1F600 becomes `%F0%9F%98%80`. An unpaired high or low UTF-16 surrogate throws URIError. Never replace it with U+FFFD and produce a successful encoding. The Rust result must return an error that the bridge exposes as URIError; a panic or a generic Error is not equivalent.

## 2. String splitting via spread / iteration

String spread uses the String iterator, which returns one string per Unicode code point. It consumes a valid surrogate pair together, while yielding an unpaired surrogate unchanged as a one-code-unit string. It does not segment grapheme clusters and does not normalize text.

For an alternating even/odd split over iterator positions:

| Input | Even positions | Odd positions |
|---|---|---|
| `A😀B` | `["A", "B"]` | `["😀"]` |
| `😀😀` | `["😀"]` | `["😀"]` |
| `a` followed by U+0301 | `["a"]` | `[U+0301]` |
| flag 🇻🇳 | `[U+1F1FB]` | `[U+1F1F3]` |
| `A`, lone U+D800, `B` | `["A", "B"]` | `[lone U+D800]` |

Rust `.chars()` is suitable for the valid-Unicode-scalar subset, but Rust char/String cannot represent the lone-surrogate rows. If these inputs are admitted, preserve UTF-16 units with the bridge's supported representation and pair only adjacent high/low surrogate units. Verify the bridge's real marker schema instead of inventing one. `from_utf16_lossy` is not equivalent because it replaces invalid units.

If the original guard treats the empty string or non-string values specially, preserve that guard. A generic iterator producing two empty arrays is not automatically equivalent to a result with null fields. Capture null, undefined, false, zero, empty string, arrays, and objects in the original's corpus.

## 3. Error-code extraction and JavaScript truthiness

ToBoolean returns false for undefined, null, positive/negative zero, NaN, 0n, false, and the empty string. Ordinary objects and arrays are truthy, including empty ones. `"0"`, `"false"`, and an object wrapping false are truthy. Browser document.all has a special host-defined falsiness rule and is outside ordinary JSON data.

Preserve the original field priority and raw result type. A present falsy field is different from a truthy field, so checking only property presence or Rust Option is insufficient. Likewise, accepting only numeric error codes silently drops string/object codes that JavaScript returns.

For the supplied priority rule (truthy `code`; otherwise a raw number; otherwise truthy `error_code`; otherwise truthy `errorCode`; otherwise null), required examples include:

| Input | Expected result |
|---|---|
| null / undefined | null |
| raw numeric 0 | numeric 0 |
| raw numeric -0 | negative zero, if the recording distinguishes it |
| raw numeric NaN | NaN, through the bridge's numeric representation |
| `{code: 0, error_code: 12}` | numeric 12 |
| `{code: "0", error_code: 12}` | string `"0"` |
| `{code: false, error_code: 0, errorCode: 9}` | numeric 9 |
| `{code: [], error_code: 12}` | empty array |
| `{code: {}, error_code: 12}` | empty object |
| `{code: "", error_code: 0, errorCode: false}` | null |
| raw string `"12"` | null |

Dynamic getters can change values between repeated property reads or throw. JSON data covers neither accessor side effects nor prototype semantics. Do not describe JSON-only diff results as full equivalence for arbitrary JavaScript objects.

## Recommended characterization corpus

1. Plain objects with integer-like keys mixed with insertion-order keys; non-ASCII/emoji keys; reserved URI characters in both keys and values; inherited and non-enumerable keys where representable; a shadowed hasOwnProperty.
2. Empty/null/undefined input, primitive strings, booleans, raw numbers; values containing null/undefined, arrays with nested arrays/holes, ordinary objects, Symbol/BigInt where supported; very small/large numbers, negative zero, NaN and infinities.
3. ASCII, Vietnamese NFC and NFD forms, supplementary characters, combining marks, emoji with variation selectors, regional indicators, ZWJ sequences, lone high/low surrogates, and valid pairs adjacent to lone units.
4. Every error-code field combination with null, missing, false, zero, empty string, truthy strings, arrays, and objects; verify priority and returned type, not just the numeric value.
5. Negative cases must compare the original error class: URIError for malformed UTF-16, TypeError for Symbol coercion or invalid callable property. Compare messages only under the selected recording policy.

Use original-module recordings as the truth. serde_json::Value has no native undefined, Symbol, BigInt, non-finite number, cyclic object, accessor, or lone-surrogate String variant. Inspect and use Rust-Anything's generated transport markers where available. If an input family cannot cross the bridge, report the uncovered family explicitly; do not silently shrink the corpus, replace values, or weaken a passing gate.

## Verification performed

Fetched the primary pages above and checked their normative algorithms/documentation. Synthetic built-in probes passed for integer-key ordering, the exact URI unescaped set, array/object coercion, URIError on lone U+D800, TypeError on Symbol, supplementary-character iteration, preservation of a lone surrogate by String iteration, and object/array/string truthiness. These probes validate this research note, not Zalo interoperability or the Rust implementation.
