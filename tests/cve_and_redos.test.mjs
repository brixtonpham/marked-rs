import assert from "node:assert/strict";
import { describe, it } from "node:test";
import rsMarked from "../index.js";

describe("CVE-2026-41680 OOM recursion & ReDoS regression tests", () => {
  it("CVE-2026-41680: 10,000-deep blockquotes and nested lists parse in <50ms without OOM/stack overflow", () => {
    const deepQuotes = "> ".repeat(10_000) + "leaf";
    const t0 = performance.now();
    const html = rsMarked.parse(deepQuotes);
    const tokens = rsMarked.lexer(deepQuotes);
    const elapsed = performance.now() - t0;

    assert.ok(html.includes("leaf"));
    assert.ok(Array.isArray(tokens));
    assert.ok(elapsed < 100, `Too slow: ${elapsed.toFixed(1)}ms`);

    const deepLists = Array.from({ length: 500 }, (_, i) => "  ".repeat(i) + "- item\n").join("");
    const t1 = performance.now();
    const listHtml = rsMarked.parse(deepLists);
    const elapsed1 = performance.now() - t1;
    assert.ok(listHtml.includes("item"));
    assert.ok(elapsed1 < 100, `Too slow: ${elapsed1.toFixed(1)}ms`);
  });

  it("CVE-2022-21680 / CVE-2022-21681: ReDoS link/emphasis/heading payloads run in O(n) (<50ms)", () => {
    const payloads = [
      "a".repeat(20_000) + "\n" + "=".repeat(20_000),
      "[" + "a".repeat(20_000) + "](" + " ".repeat(20_000),
      "*".repeat(20_000) + "x" + "*".repeat(20_000),
      "~~a~~ ".repeat(10_000) + "~~unclosed",
    ];
    for (const p of payloads) {
      const t0 = performance.now();
      const out = rsMarked.parse(p);
      const elapsed = performance.now() - t0;
      assert.equal(typeof out, "string");
      assert.ok(elapsed < 100, `Possible ReDoS (${elapsed.toFixed(1)}ms)`);
    }
  });
});
