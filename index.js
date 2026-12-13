"use strict";

const native = require("./native.js");

function getDefaults() {
  return {
    gfm: true,
    breaks: false,
    pedantic: false,
    silent: false,
    renderer: null,
  };
}

function serializeOpts(opts) {
  if (!opts || typeof opts !== "object") return null;
  const clean = {};
  if (opts.gfm !== undefined) clean.gfm = Boolean(opts.gfm);
  if (opts.breaks !== undefined) clean.breaks = Boolean(opts.breaks);
  if (opts.pedantic !== undefined) clean.pedantic = Boolean(opts.pedantic);
  return Object.keys(clean).length > 0 ? JSON.stringify(clean) : null;
}

function escapeHtml(str) {
  return String(str)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function escapeHref(url) {
  let out = "";
  const s = String(url);
  for (let i = 0; i < s.length; i++) {
    const code = s.charCodeAt(i);
    if (code <= 0x1f || code === 0x7f) {
      out += "%" + code.toString(16).toUpperCase().padStart(2, "0");
    } else if (code === 0x26) {
      out += "&amp;";
    } else if (code === 0x22) {
      out += "&quot;";
    } else if (code === 0x3c) {
      out += "%3C";
    } else if (code === 0x3e) {
      out += "%3E";
    } else if (code === 0x20) {
      out += "%20";
    } else if (code === 0x27) {
      out += "%27";
    } else {
      out += s[i];
    }
  }
  return out;
}

function extractPlainText(tokens) {
  if (!Array.isArray(tokens)) return "";
  let out = "";
  for (const tok of tokens) {
    if (tok.type === "text" || tok.type === "codespan") {
      out += tok.text || "";
    } else if (tok.type === "br") {
      out += " ";
    } else if (Array.isArray(tok.tokens)) {
      out += extractPlainText(tok.tokens);
    }
  }
  return out;
}

function renderTokensWithCustomRenderer(tokens, renderer) {
  let out = "";
  for (const tok of tokens) {
    const hasChildTokens = Array.isArray(tok.tokens) && tok.tokens.length > 0;
    const inner = hasChildTokens ? renderTokensWithCustomRenderer(tok.tokens, renderer) : "";
    switch (tok.type) {
      case "heading": {
        const content = hasChildTokens ? inner : escapeHtml(tok.text || "");
        if (typeof renderer.heading === "function") {
          out += renderer.heading({ ...tok, text: content });
        } else {
          out += `<h${tok.depth}>${content}</h${tok.depth}>\n`;
        }
        break;
      }
      case "paragraph":
        if (typeof renderer.paragraph === "function") {
          out += renderer.paragraph({ ...tok, text: inner });
        } else {
          out += `<p>${inner}</p>\n`;
        }
        break;
      case "code":
        if (typeof renderer.code === "function") {
          out += renderer.code(tok);
        } else {
          const cls = tok.lang ? ` class="language-${escapeHtml(tok.lang)}"` : "";
          out += `<pre><code${cls}>${escapeHtml(tok.text || "")}</code></pre>\n`;
        }
        break;
      case "blockquote":
        if (typeof renderer.blockquote === "function") {
          out += renderer.blockquote({ ...tok, text: inner });
        } else {
          out += `<blockquote>\n${inner}</blockquote>\n`;
        }
        break;
      case "list": {
        const body = tok.items ? renderTokensWithCustomRenderer(tok.items, renderer) : "";
        if (typeof renderer.list === "function") {
          out += renderer.list({ ...tok, body });
        } else {
          const tag = tok.ordered ? "ol" : "ul";
          const startAttr = tok.ordered && tok.start && tok.start !== 1 ? ` start="${tok.start}"` : "";
          out += `<${tag}${startAttr}>\n${body}</${tag}>\n`;
        }
        break;
      }
      case "list_item":
        if (typeof renderer.listitem === "function") {
          out += renderer.listitem({ ...tok, text: inner });
        } else {
          const box =
            tok.checked === true
              ? '<input checked="" disabled="" type="checkbox"> '
              : tok.checked === false
                ? '<input disabled="" type="checkbox"> '
                : "";
          out += `<li>${box}${inner}</li>\n`;
        }
        break;
      case "table": {
        let headerHtml = "";
        let bodyHtml = "";
        for (const child of tok.tokens || []) {
          if (child.type === "table_head") {
            const cells = renderTokensWithCustomRenderer(child.tokens || [], renderer);
            headerHtml +=
              typeof renderer.tablerow === "function"
                ? renderer.tablerow({ text: cells })
                : `<tr>\n${cells}</tr>\n`;
          } else if (child.type === "table_row") {
            const cells = renderTokensWithCustomRenderer(child.tokens || [], renderer);
            bodyHtml +=
              typeof renderer.tablerow === "function"
                ? renderer.tablerow({ text: cells })
                : `<tr>\n${cells}</tr>\n`;
          }
        }
        if (typeof renderer.table === "function") {
          out += renderer.table({ ...tok, header: headerHtml, body: bodyHtml });
        } else {
          const tbody = bodyHtml ? `<tbody>\n${bodyHtml}</tbody>\n` : "";
          out += `<table>\n<thead>\n${headerHtml}</thead>\n${tbody}</table>\n`;
        }
        break;
      }
      case "table_head":
      case "table_row":
        if (typeof renderer.tablerow === "function") {
          out += renderer.tablerow({ ...tok, text: inner });
        } else {
          out += `<tr>\n${inner}</tr>\n`;
        }
        break;
      case "table_cell": {
        if (typeof renderer.tablecell === "function") {
          out += renderer.tablecell({ ...tok, text: inner });
        } else {
          const tag = tok.header ? "th" : "td";
          const alignAttr = tok.align ? ` align="${tok.align}"` : "";
          out += `<${tag}${alignAttr}>${inner}</${tag}>\n`;
        }
        break;
      }
      case "strong":
        out += typeof renderer.strong === "function" ? renderer.strong({ ...tok, text: inner }) : `<strong>${inner}</strong>`;
        break;
      case "em":
        out += typeof renderer.em === "function" ? renderer.em({ ...tok, text: inner }) : `<em>${inner}</em>`;
        break;
      case "del":
        out += typeof renderer.del === "function" ? renderer.del({ ...tok, text: inner }) : `<del>${inner}</del>`;
        break;
      case "codespan":
        out +=
          typeof renderer.codespan === "function"
            ? renderer.codespan(tok)
            : `<code>${escapeHtml(tok.text || "")}</code>`;
        break;
      case "link":
        if (typeof renderer.link === "function") {
          out += renderer.link({ ...tok, text: inner });
        } else {
          const titleAttr = tok.title ? ` title="${escapeHtml(tok.title)}"` : "";
          out += `<a href="${escapeHref(tok.href || "")}"${titleAttr}>${inner}</a>`;
        }
        break;
      case "image": {
        const altPlain = extractPlainText(tok.tokens);
        if (typeof renderer.image === "function") {
          out += renderer.image({ ...tok, text: altPlain });
        } else {
          const titleAttr = tok.title ? ` title="${escapeHtml(tok.title)}"` : "";
          out += `<img src="${escapeHref(tok.href || "")}" alt="${escapeHtml(altPlain)}"${titleAttr}>`;
        }
        break;
      }
      case "hr":
        out += typeof renderer.hr === "function" ? renderer.hr(tok) : "<hr>\n";
        break;
      case "br":
        out += typeof renderer.br === "function" ? renderer.br(tok) : "<br>";
        break;
      case "html":
        out += typeof renderer.html === "function" ? renderer.html(tok) : tok.text || "";
        break;
      case "text":
        out += typeof renderer.text === "function" ? renderer.text(tok) : escapeHtml(tok.text || "");
        break;
      default:
        out += inner;
        break;
    }
  }
  return out;
}

class Marked {
  constructor(options = {}) {
    this.defaults = { ...getDefaults(), ...(options || {}) };
  }

  setOptions(options) {
    if (options && typeof options === "object") {
      Object.assign(this.defaults, options);
    }
    return this;
  }

  use(...extensions) {
    for (const ext of extensions) {
      if (ext && typeof ext === "object") {
        if (ext.renderer === null) {
          this.defaults.renderer = null;
        } else if (ext.renderer && typeof ext.renderer === "object") {
          this.defaults.renderer = { ...(this.defaults.renderer || {}), ...ext.renderer };
        }
        for (const key of ["gfm", "breaks", "pedantic", "silent"]) {
          if (ext[key] !== undefined) this.defaults[key] = ext[key];
        }
      }
    }
    return this;
  }

  _mergeOpts(options) {
    if (!options || typeof options !== "object") return this.defaults;
    return { ...this.defaults, ...options };
  }

  parse(src, options) {
    const opts = this._mergeOpts(options);
    try {
      if (src == null) throw new Error("marked(): input parameter is undefined or null");
      if (typeof src !== "string") {
        throw new Error(`marked(): input parameter is of type ${typeof src}, string expected`);
      }
      if (opts.renderer && typeof opts.renderer === "object") {
        const tokens = this.lexer(src, opts);
        return renderTokensWithCustomRenderer(tokens, opts.renderer);
      }
      return native.parseHtmlNative(src, serializeOpts(opts));
    } catch (err) {
      if (opts.silent) {
        return `<p>An error occurred:</p><pre>${escapeHtml(String(err.message || err))}</pre>`;
      }
      throw err;
    }
  }

  parseInline(src, options) {
    const opts = this._mergeOpts(options);
    try {
      if (src == null) throw new Error("marked.parseInline(): input parameter is undefined or null");
      if (typeof src !== "string") {
        throw new Error(`marked.parseInline(): input parameter is of type ${typeof src}, string expected`);
      }
      if (opts.renderer && typeof opts.renderer === "object") {
        const SENTINEL = "\uE000";
        const guarded = src
          .split("\n")
          .map((line) => SENTINEL + line)
          .join("\n");
        const tokens = this.lexer(guarded, opts);
        const inlineTokens =
          tokens.length === 1 && tokens[0].type === "paragraph" && Array.isArray(tokens[0].tokens)
            ? tokens[0].tokens
            : tokens;
        return renderTokensWithCustomRenderer(inlineTokens, opts.renderer).replaceAll(SENTINEL, "");
      }
      return native.parseInlineHtmlNative(src, serializeOpts(opts));
    } catch (err) {
      if (opts.silent) {
        return `<p>An error occurred:</p><pre>${escapeHtml(String(err.message || err))}</pre>`;
      }
      throw err;
    }
  }

  lexer(src, options) {
    const opts = this._mergeOpts(options);
    try {
      if (src == null) throw new Error("marked.lexer(): input parameter is undefined or null");
      if (typeof src !== "string") {
        throw new Error(`marked.lexer(): input parameter is of type ${typeof src}, string expected`);
      }
      const jsonStr = native.lexToJsonNative(src, serializeOpts(opts));
      return JSON.parse(jsonStr);
    } catch (err) {
      if (opts.silent) {
        return [];
      }
      throw err;
    }
  }

  parseBatch(inputs, options) {
    const opts = this._mergeOpts(options);
    try {
      if (!Array.isArray(inputs)) {
        throw new TypeError("parseBatch expects an array of Markdown strings");
      }
      for (let i = 0; i < inputs.length; i++) {
        if (typeof inputs[i] !== "string") {
          throw new Error(`marked.parseBatch(): element at index ${i} is of type ${typeof inputs[i]}, string expected`);
        }
      }
      if (opts.renderer && typeof opts.renderer === "object") {
        return inputs.map((s) => this.parse(s, opts));
      }
      return native.parseBatchHtmlNative(inputs, serializeOpts(opts));
    } catch (err) {
      if (opts.silent) {
        return [];
      }
      throw err;
    }
  }
}

const defaultInstance = new Marked();

function marked(src, options) {
  return defaultInstance.parse(src, options);
}

marked.parse = (src, options) => defaultInstance.parse(src, options);
marked.parseInline = (src, options) => defaultInstance.parseInline(src, options);
marked.lexer = (src, options) => defaultInstance.lexer(src, options);
marked.parseBatch = (inputs, options) => defaultInstance.parseBatch(inputs, options);
marked.setOptions = (options) => {
  defaultInstance.setOptions(options);
  return marked;
};
marked.use = (...extensions) => {
  defaultInstance.use(...extensions);
  return marked;
};
marked.getDefaults = getDefaults;
Object.defineProperty(marked, "defaults", {
  enumerable: true,
  get() {
    return defaultInstance.defaults;
  },
  set(v) {
    defaultInstance.defaults = v;
  },
});
marked.Marked = Marked;

module.exports = marked;
module.exports.marked = marked;
module.exports.Marked = Marked;
module.exports.parse = marked.parse;
module.exports.parseInline = marked.parseInline;
module.exports.lexer = marked.lexer;
module.exports.parseBatch = marked.parseBatch;
module.exports.setOptions = marked.setOptions;
module.exports.use = marked.use;
module.exports.getDefaults = getDefaults;
