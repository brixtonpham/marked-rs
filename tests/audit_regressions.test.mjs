import assert from "node:assert/strict";
import { describe, it } from "node:test";
import rsMarked, { Marked } from "../index.js";

describe("P0 audit regressions", () => {
  it("P0-1: emit_text trailing ')' runs in O(n) on 50,000 closing parens (<50ms)", () => {
    const payload = "https://a" + ")".repeat(50_000);
    const t0 = performance.now();
    const out = rsMarked.parse(payload);
    const elapsed = performance.now() - t0;
    assert.ok(out.includes('href="https://a"'));
    assert.ok(elapsed < 50, `Quadratic regression: ${elapsed.toFixed(1)}ms`);
  });

  it("P0-3: parseInline never triggers block syntax and honors custom renderer", () => {
    assert.equal(rsMarked.parseInline("# Heading"), "# Heading");
    assert.equal(rsMarked.parseInline("> quote"), "&gt; quote");
    assert.equal(rsMarked.parseInline("- item"), "- item");
    assert.equal(rsMarked.parseInline("a\n\nb"), "a\n\nb");
    assert.equal(rsMarked.parseInline("**bold** `x`"), "<strong>bold</strong> <code>x</code>");

    const custom = new Marked({ renderer: { strong: ({ text }) => `<b>${text}</b>` } });
    assert.equal(custom.parseInline("**hi**"), "<b>hi</b>");
  });

  it("P0-4: custom renderer preserves GFM table markup & column alignments", () => {
    const custom = new Marked({ renderer: { hr: () => "<hr/>" } });
    const out = custom.parse("| A | B |\n|:---|---:|\n| 1 | 2 |\n");
    assert.ok(out.includes("<table>"));
    assert.ok(out.includes("<thead>"));
    assert.ok(out.includes('<th align="left">A</th>'));
    assert.ok(out.includes('<td align="right">2</td>'));
  });

  it("P0-5: lex_to_json preserves SoftBreak newline when breaks=false", () => {
    const custom = new Marked({ renderer: { hr: () => "<hr/>" } });
    assert.equal(custom.parse("hello\nworld"), "<p>hello\nworld</p>\n");
  });

  it("P0-6: custom renderer image alt extracts plain text without double-escaping or HTML tags", () => {
    const custom = new Marked({ renderer: { hr: () => "<hr/>" } });
    const out = custom.parse("![a & b *em* `c`](https://x.com/a.png)");
    assert.equal(out, '<p><img src="https://x.com/a.png" alt="a &amp; b em c"></p>\n');
  });

  it("P0-7: marked.setOptions keeps marked.defaults synchronized", () => {
    try {
      rsMarked.setOptions({ breaks: true });
      assert.equal(rsMarked.defaults.breaks, true);
    } finally {
      rsMarked.setOptions({ breaks: false });
      assert.equal(rsMarked.defaults.breaks, false);
    }
  });
});

describe("P1 & P2 audit regressions", () => {
  it("P1-1: custom renderer uses escapeHref on link href and image src", () => {
    const custom = new Marked({ renderer: { hr: () => "<hr/>" } });
    const out = custom.parse('[x](<https://x.com/a b\'c> "t")');
    assert.ok(out.includes('href="https://x.com/a%20b%27c"'));
  });

  it("P1-2: header-only tables and depth-capped tables never emit stray </tbody>", () => {
    const headerOnly = rsMarked.parse("| A | B |\n|---|---|\n");
    assert.equal(headerOnly.includes("<tbody>"), false);
    assert.equal(headerOnly.includes("</tbody>"), false);

    const deepTable =
      "> ".repeat(127) +
      "| A | B |\n" +
      "> ".repeat(127) +
      "|---|---|\n" +
      "> ".repeat(127) +
      "| 1 | 2 |\n";
    const out = rsMarked.parse(deepTable);
    assert.equal(out.includes("</tbody>"), false);
  });

  it("P1-3: lexer and parseBatch validate inputs consistently and honor silent=true", () => {
    assert.throws(() => rsMarked.lexer(null));
    assert.deepEqual(rsMarked.lexer(null, { silent: true }), []);
    assert.throws(() => rsMarked.parseBatch([null]));
    assert.deepEqual(rsMarked.parseBatch([null], { silent: true }), []);
    assert.deepEqual(rsMarked.parseBatch(null, { silent: true }), []);
  });

  it("P1-4: custom renderer path preserves GFM bare-URL autolinking", () => {
    const custom = new Marked({ renderer: { hr: () => "<hr/>" } });
    assert.equal(
      custom.parse("Visit https://example.com today"),
      '<p>Visit <a href="https://example.com">https://example.com</a> today</p>\n'
    );
  });

  it("P1-5: heading custom renderer respects empty string from renderer.text", () => {
    const custom = new Marked({ renderer: { text: () => "" } });
    assert.equal(custom.parse("# Hello"), "<h1></h1>\n");
  });

  it("P2-1 & P2-2: 8-char http://a autolinks and use({ renderer: null }) clears renderer", () => {
    assert.ok(rsMarked.parse("http://a").includes('href="http://a"'));
    const m = new Marked({ renderer: { heading: () => "X" } });
    assert.equal(m.parse("# Hi"), "X");
    m.use({ renderer: null });
    assert.equal(m.parse("# Hi"), "<h1>Hi</h1>\n");
  });
});
