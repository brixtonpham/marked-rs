import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { marked as upstream } from "marked";
import rsMarked, { Marked, parseBatch } from "../index.js";

describe("Differential parity vs marked 18.x", () => {
  const samples = [
    "# Heading 1\n\nParagraph with **bold**, *italic*, ~~strike~~, and `inline code`.\n",
    "## Lists\n\n- one\n- two\n\n1. first\n2. second\n",
    "> Blockquote line\n",
    "```js\nconsole.log(1 + 2);\n```\n",
    "| A | B |\n|---|---|\n| 1 | 2 |\n",
    "- [x] done\n- [ ] todo\n",
    "[link](https://example.com \"Title\") and ![img](https://example.com/a.png \"Img\")\n",
    "---\n",
  ];

  it("marked.parse matches upstream HTML tags across CommonMark + GFM", () => {
    for (const md of samples) {
      const up = upstream.parse(md);
      const rs = rsMarked.parse(md);
      for (const tag of [
        "<h1>",
        "<h2>",
        "<strong>",
        "<em>",
        "<del>",
        "<code>",
        "<ul>",
        "<ol>",
        "<blockquote>",
        "<pre>",
        "<table>",
        "<thead>",
        "<th>",
        "<td>",
        'type="checkbox"',
        "<a ",
        "<img ",
        "<hr>",
      ]) {
        if (up.includes(tag)) {
          assert.ok(rs.includes(tag), `Missing ${tag} for:\n${md}\nUP: ${up}\nRS: ${rs}`);
        }
      }
    }
  });

  it("marked(), parseInline, lexer, Marked instance, breaks, silent, custom renderer, parseBatch", () => {
    assert.equal(rsMarked("**hi**"), "<p><strong>hi</strong></p>\n");
    assert.equal(rsMarked.parseInline("**hi** `x`"), "<strong>hi</strong> <code>x</code>");

    const brOut = rsMarked.parse("a\nb", { gfm: true, breaks: true });
    assert.ok(brOut.includes("<br>"));

    const gfmOff = rsMarked.parse("~~nope~~", { gfm: false });
    assert.equal(gfmOff.includes("<del>"), false);

    const tokens = rsMarked.lexer("# Title\n\nBody **text**");
    assert.equal(tokens[0].type, "heading");
    assert.equal(tokens[0].depth, 1);
    assert.equal(tokens[1].type, "paragraph");

    const custom = new Marked({
      renderer: {
        heading: ({ depth, text }) => `<h${depth} class="custom">${text}</h${depth}>\n`,
      },
    });
    assert.equal(custom.parse("# Hi"), '<h1 class="custom">Hi</h1>\n');

    const silentOut = rsMarked.parse(null, { silent: true });
    assert.ok(silentOut.includes("An error occurred"));
    assert.throws(() => rsMarked.parse(null));

    const docs = ["# A", "## B", "**C**"];
    assert.deepEqual(
      parseBatch(docs),
      docs.map((d) => rsMarked.parse(d))
    );
  });
});
