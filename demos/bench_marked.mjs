import fs from "node:fs";
import { marked as upstream } from "marked";
import rsMarked, { parseBatch } from "../index.js";

const upVer = JSON.parse(
  fs.readFileSync(new URL("../node_modules/marked/package.json", import.meta.url), "utf8")
).version;
const rsVer = JSON.parse(
  fs.readFileSync(new URL("../package.json", import.meta.url), "utf8")
).version;

function median(arr) {
  const s = [...arr].sort((a, b) => a - b);
  const mid = Math.floor(s.length / 2);
  return s.length % 2 ? s[mid] : (s[mid - 1] + s[mid]) / 2;
}

function benchMs(fn, rounds = 15, warmup = 3) {
  for (let i = 0; i < warmup; i++) fn();
  const times = [];
  for (let i = 0; i < rounds; i++) {
    const t0 = performance.now();
    fn();
    times.push(performance.now() - t0);
  }
  return median(times);
}

const SECTION = `# Systems Architecture Overview

This section covers **high-throughput** Markdown rendering for *documentation sites*,
~~regex parsers~~, and \`pulldown-cmark\` state-machine pipelines.

- Linear-time O(n) parsing
- GFM tables, task lists, and https://example.com/docs?ref=bench
- Safe against [CVE-2026-41680](https://example.com/security "Security")

| Metric | Value | Notes |
| --- | ---: | --- |
| Throughput | 500 MB/s | Native Rust |
| Batch | Rayon | Multi-core |

> Note: Warmed-up median latency over identical inputs.

\`\`\`js
const html = marked.parse(src);
\`\`\`
`;

const makeDoc = (bytes) => (SECTION + "\n").repeat(Math.max(1, Math.ceil(bytes / SECTION.length)));
const doc5kb = makeDoc(5_000);
const doc100kb = makeDoc(100_000);
const doc500kb = makeDoc(500_000);
const batch200 = Array.from({ length: 200 }, () => makeDoc(5_000));

const cases = [
  ["Single 5 KB doc", () => upstream.parse(doc5kb), () => rsMarked.parse(doc5kb), 30],
  ["Single 100 KB doc", () => upstream.parse(doc100kb), () => rsMarked.parse(doc100kb), 15],
  ["Single 500 KB doc", () => upstream.parse(doc500kb), () => rsMarked.parse(doc500kb), 7],
  ["Batch (200 x 5 KB, Rayon)", () => batch200.map((d) => upstream.parse(d)), () => parseBatch(batch200), 7],
];

console.log(`marked ${upVer} vs marked-rs ${rsVer} (Node ${process.version})`);
console.log(`${"Workload".padEnd(30)} ${"marked (ms)".padStart(14)} ${"marked-rs (ms)".padStart(16)} ${"Speedup".padStart(10)}`);
console.log("-".repeat(74));
for (const [name, upFn, rsFn, rounds] of cases) {
  const upMs = benchMs(upFn, rounds);
  const rsMs = benchMs(rsFn, rounds);
  console.log(`${name.padEnd(30)} ${upMs.toFixed(3).padStart(14)} ${rsMs.toFixed(3).padStart(16)} ${((upMs / rsMs).toFixed(1) + "x").padStart(10)}`);
}
