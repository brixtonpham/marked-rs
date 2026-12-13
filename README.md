# marked-rs

Fast, O(n), CVE-2026-41680-hardened Rust drop-in replacement for [`markedjs/marked`](https://github.com/markedjs/marked) backed by [`pulldown-cmark`](https://docs.rs/pulldown-cmark), [`rayon`](https://docs.rs/rayon), and NAPI-RS (`#![forbid(unsafe_code)]` core, zero runtime npm dependencies).

## Features

- **Drop-in `marked` API**: `marked(src, opts)`, `marked.parse(src, opts)`, `marked.parseInline(src, opts)`, `marked.lexer(src, opts)`, `new Marked(opts)`, `marked.setOptions`, `marked.use`, custom `renderer` overrides, and `silent` mode.
- **Multi-core Rayon `parseBatch(docs)`**: parallel Markdown-to-HTML rendering across CPU cores in a single FFI crossing.
- **CVE-2026-41680 & ReDoS hardened**: strict linear-time CommonMark/GFM parsing with explicit nesting depth cap (`MAX_NESTING_DEPTH = 128`) and zero backtracking regexes.

## Benchmarks

Measured on Apple Silicon (`npm run bench`, `marked 18.4.1` vs `marked-rs 0.1.0`, Node v26.13.1, warmed-up median latency):

| Workload | `marked` (ms) | `marked-rs` (ms) | Speedup |
| --- | ---: | ---: | ---: |
| Single 5 KB doc | 0.369 | 0.036 | **10.3x** |
| Single 100 KB doc | 5.007 | 0.669 | **7.5x** |
| Single 500 KB doc | 23.175 | 3.260 | **7.1x** |
| Batch (200 × 5 KB, Rayon) | 50.181 | 1.264 | **39.7x** |

## Installation

```bash
npm install marked-rs
```

## Quick Start

```js
const { marked, parseBatch } = require("marked-rs");

console.log(marked.parse("# Hello **world**\n\n- [x] Ship fast Markdown"));
console.log(parseBatch(["# Doc 1", "# Doc 2", "# Doc 3"]));
```

## License

MIT
