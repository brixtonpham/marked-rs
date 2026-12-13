export interface MarkedRenderer {
  heading?(token: MarkedToken): string;
  paragraph?(token: MarkedToken): string;
  code?(token: MarkedToken): string;
  blockquote?(token: MarkedToken): string;
  list?(token: MarkedToken & { body: string }): string;
  listitem?(token: MarkedToken): string;
  table?(token: MarkedToken & { header: string; body: string }): string;
  tablerow?(token: { text: string }): string;
  tablecell?(token: MarkedToken): string;
  strong?(token: MarkedToken): string;
  em?(token: MarkedToken): string;
  del?(token: MarkedToken): string;
  codespan?(token: MarkedToken): string;
  link?(token: MarkedToken): string;
  image?(token: MarkedToken): string;
  hr?(token: MarkedToken): string;
  br?(token: MarkedToken): string;
  html?(token: MarkedToken): string;
  text?(token: MarkedToken): string;
}

export interface MarkedOptions {
  gfm?: boolean;
  breaks?: boolean;
  pedantic?: boolean;
  silent?: boolean;
  renderer?: MarkedRenderer | null;
}

export interface MarkedToken {
  type: string;
  raw?: string;
  text?: string;
  depth?: number;
  lang?: string;
  ordered?: boolean;
  start?: number;
  href?: string;
  title?: string;
  checked?: boolean;
  align?: "left" | "center" | "right";
  header?: boolean;
  tokens?: MarkedToken[];
  items?: MarkedToken[];
}

export class Marked {
  defaults: MarkedOptions;
  constructor(options?: MarkedOptions);
  setOptions(options: MarkedOptions): this;
  use(...extensions: Array<Partial<MarkedOptions>>): this;
  parse(src: string, options?: MarkedOptions): string;
  parseInline(src: string, options?: MarkedOptions): string;
  lexer(src: string, options?: MarkedOptions): MarkedToken[];
  parseBatch(inputs: string[], options?: MarkedOptions): string[];
}

export function marked(src: string, options?: MarkedOptions): string;
export namespace marked {
  export function parse(src: string, options?: MarkedOptions): string;
  export function parseInline(src: string, options?: MarkedOptions): string;
  export function lexer(src: string, options?: MarkedOptions): MarkedToken[];
  export function parseBatch(inputs: string[], options?: MarkedOptions): string[];
  export function setOptions(options: MarkedOptions): typeof marked;
  export function use(...extensions: Array<Partial<MarkedOptions>>): typeof marked;
  export function getDefaults(): MarkedOptions;
  export const defaults: MarkedOptions;
  export { Marked };
}

export const parse: typeof marked.parse;
export const parseInline: typeof marked.parseInline;
export const lexer: typeof marked.lexer;
export const parseBatch: typeof marked.parseBatch;
export const setOptions: typeof marked.setOptions;
export const use: typeof marked.use;
export const getDefaults: typeof marked.getDefaults;
export default marked;
