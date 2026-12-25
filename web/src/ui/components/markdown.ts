export type InlineNode =
  | { readonly type: "text"; readonly text: string }
  | { readonly type: "code"; readonly code: string }
  | { readonly type: "strong"; readonly children: readonly InlineNode[] }
  | { readonly type: "em"; readonly children: readonly InlineNode[] }
  | { readonly type: "strike"; readonly children: readonly InlineNode[] }
  | { readonly type: "link"; readonly href: string; readonly children: readonly InlineNode[] }
  | { readonly type: "mention"; readonly handle: string };

export type TableAlign = "left" | "center" | "right" | null;

export interface ListItemNode {
  readonly checked?: boolean;
  readonly blocks: readonly BlockNode[];
}

export type BlockNode =
  | { readonly type: "paragraph"; readonly children: readonly InlineNode[] }
  | {
      readonly type: "heading";
      readonly level: 1 | 2 | 3 | 4 | 5 | 6;
      readonly children: readonly InlineNode[];
    }
  | { readonly type: "code"; readonly lang: string; readonly code: string; readonly streaming: boolean }
  | { readonly type: "blockquote"; readonly blocks: readonly BlockNode[] }
  | {
      readonly type: "list";
      readonly ordered: boolean;
      readonly start: number;
      readonly items: readonly ListItemNode[];
    }
  | { readonly type: "hr" }
  | { readonly type: "spacer"; readonly lines: number }
  | {
      readonly type: "table";
      readonly headers: readonly (readonly InlineNode[])[];
      readonly alignments: readonly TableAlign[];
      readonly rows: readonly (readonly (readonly InlineNode[])[])[];
    };

const MAX_BLOCK_DEPTH = 12;
const MAX_INLINE_DEPTH = 8;

const FENCE_OPEN_RE = /^[ ]{0,3}(`{3,}|~{3,})([^\n]*)$/;
const HR_RE = /^[ ]{0,3}(?:(\*[ \t]*){3,}|(-[ \t]*){3,}|(_[ \t]*){3,})$/;
const HEADING_RE = /^[ ]{0,3}(#{1,6})[ \t]+(.+)$/;
const BLOCKQUOTE_RE = /^[ ]{0,3}>[ ]?(.*)$/;
const UL_ITEM_RE = /^([ ]*)([-*+])[ \t]+(.*)$/;
const OL_ITEM_RE = /^([ ]*)(\d{1,9})([.)])[ \t]+(.*)$/;
const TASK_PREFIX_RE = /^\[([ xX])\][ \t]+(.*)$/;
const TABLE_DELIM_CELL_RE = /^:?-{1,}:?$/;
const MENTION_RE = /^@[a-zA-Z0-9_-]+/;
const WORD_CHAR_RE = /[a-zA-Z0-9_]/;
const ASCII_PUNCT_RE = /^[!"#$%&'()*+,\-./:;<=>?@[\\\]^_`{|}~]/;

export function sanitizeHttpUrl(raw: string): string | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;
  try {
    const parsed = new URL(trimmed);
    if (parsed.protocol === "http:" || parsed.protocol === "https:") {
      return parsed.href;
    }
    return null;
  } catch {
    return null;
  }
}

export function parseMarkdown(input: string): BlockNode[] {
  const normalized = input.replace(/\r\n?/g, "\n");
  return parseBlocks(normalized.split("\n"), 0);
}

function isFenceOpen(line: string): { char: string; len: number; lang: string } | null {
  const m = FENCE_OPEN_RE.exec(line);
  if (!m) return null;
  const marker = m[1]!;
  const info = (m[2] ?? "").trim();
  const char = marker[0]!;
  // CommonMark: backtick fence info strings cannot contain backticks.
  if (char === "`" && info.includes("`")) return null;
  const lang = info.split(/\s+/)[0] ?? "";
  return { char, len: marker.length, lang };
}

function isFenceClose(line: string, char: string, minLen: number): boolean {
  const trimmed = line.trimStart();
  if (line.length - trimmed.length > 3) return false;
  let count = 0;
  while (count < trimmed.length && trimmed[count] === char) {
    count++;
  }
  return count >= minLen && trimmed.slice(count).trim() === "";
}

function splitTableRow(line: string): string[] {
  let s = line.trim();
  if (s.startsWith("|")) s = s.slice(1);
  if (s.endsWith("|") && !s.endsWith("\\|")) s = s.slice(0, -1);

  const cells: string[] = [];
  let current = "";
  let inCodeTicks = 0;

  for (let i = 0; i < s.length; i++) {
    const ch = s[i]!;
    if (ch === "\\" && inCodeTicks === 0 && i + 1 < s.length) {
      if (s[i + 1] === "|") {
        current += "|";
        i++;
        continue;
      }
      current += ch + s[i + 1]!;
      i++;
      continue;
    }
    if (ch === "`") {
      let run = 1;
      while (i + run < s.length && s[i + run] === "`") run++;
      if (inCodeTicks === 0) {
        inCodeTicks = run;
      } else if (inCodeTicks === run) {
        inCodeTicks = 0;
      }
      current += s.slice(i, i + run);
      i += run - 1;
      continue;
    }
    if (ch === "|" && inCodeTicks === 0) {
      cells.push(current.trim());
      current = "";
      continue;
    }
    current += ch;
  }
  cells.push(current.trim());
  return cells;
}

function parseTableDelimiter(line: string): TableAlign[] | null {
  if (!line.includes("|")) return null;
  const cells = splitTableRow(line);
  if (cells.length === 0) return null;
  const aligns: TableAlign[] = [];
  for (const cell of cells) {
    if (!TABLE_DELIM_CELL_RE.test(cell)) return null;
    const left = cell.startsWith(":");
    const right = cell.endsWith(":");
    if (left && right) aligns.push("center");
    else if (right) aligns.push("right");
    else if (left) aligns.push("left");
    else aligns.push(null);
  }
  return aligns;
}

function isTableStart(lines: readonly string[], index: number): TableAlign[] | null {
  if (index + 1 >= lines.length) return null;
  const headerLine = lines[index]!;
  const delimLine = lines[index + 1]!;
  if (!headerLine.includes("|") || headerLine.trim() === "") return null;
  const aligns = parseTableDelimiter(delimLine);
  if (!aligns) return null;
  const headerCells = splitTableRow(headerLine);
  if (headerCells.length !== aligns.length) return null;
  return aligns;
}

interface ListMarker {
  readonly indent: number;
  readonly ordered: boolean;
  readonly start: number;
  readonly content: string;
  readonly contentIndent: number;
}

function matchListMarker(line: string): ListMarker | null {
  const ul = UL_ITEM_RE.exec(line);
  if (ul) {
    const indent = ul[1]!.length;
    const content = ul[3]!;
    return {
      indent,
      ordered: false,
      start: 1,
      content,
      contentIndent: line.length - content.length,
    };
  }
  const ol = OL_ITEM_RE.exec(line);
  if (ol) {
    const indent = ol[1]!.length;
    const content = ol[4]!;
    return {
      indent,
      ordered: true,
      start: Number.parseInt(ol[2]!, 10),
      content,
      contentIndent: line.length - content.length,
    };
  }
  return null;
}

type TripleFenceSegment =
  | { readonly kind: "text"; readonly text: string }
  | { readonly kind: "code"; readonly code: string };

function splitTripleBacktickLine(line: string): TripleFenceSegment[] | null {
  if (!line.includes("```")) return null;
  const segments: TripleFenceSegment[] = [];
  let textBuf = "";
  let foundCode = false;
  let pos = 0;

  while (pos < line.length) {
    if (line[pos] === "`") {
      let runLen = 1;
      while (pos + runLen < line.length && line[pos + runLen] === "`") runLen++;
      const closeIdx = findMatchingBackticks(line, pos + runLen, runLen);
      if (closeIdx !== -1) {
        if (runLen === 3) {
          if (textBuf.length > 0) {
            segments.push({ kind: "text", text: textBuf });
            textBuf = "";
          }
          segments.push({ kind: "code", code: line.slice(pos + 3, closeIdx) });
          foundCode = true;
        } else {
          textBuf += line.slice(pos, closeIdx + runLen);
        }
        pos = closeIdx + runLen;
        continue;
      }
      textBuf += line.slice(pos, pos + runLen);
      pos += runLen;
      continue;
    }
    textBuf += line[pos]!;
    pos++;
  }

  if (!foundCode) return null;
  if (textBuf.length > 0) {
    segments.push({ kind: "text", text: textBuf });
  }
  return segments;
}

function isBlockStart(lines: readonly string[], index: number): boolean {
  const line = lines[index]!;
  if (isFenceOpen(line)) return true;
  if (splitTripleBacktickLine(line) !== null) return true;
  if (HR_RE.test(line)) return true;
  if (HEADING_RE.test(line)) return true;
  if (BLOCKQUOTE_RE.test(line)) return true;
  if (matchListMarker(line)) return true;
  if (isTableStart(lines, index)) return true;
  return false;
}

function stripIndent(line: string, count: number): string {
  let removed = 0;
  let i = 0;
  while (i < line.length && removed < count) {
    if (line[i] === " ") {
      removed++;
      i++;
    } else if (line[i] === "\t") {
      removed += 2;
      i++;
    } else {
      break;
    }
  }
  return line.slice(i);
}

function parseBlocks(lines: readonly string[], depth: number): BlockNode[] {
  const blocks: BlockNode[] = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i]!;

    // Blank lines: preserve extra blank lines (2+ consecutive blank lines between blocks)
    if (line.trim() === "") {
      let blankCount = 0;
      while (i < lines.length && lines[i]!.trim() === "") {
        blankCount++;
        i++;
      }
      if (blocks.length > 0 && i < lines.length && blankCount > 1) {
        blocks.push({ type: "spacer", lines: blankCount - 1 });
      }
      continue;
    }

    // 1a. Multi-line fenced code block (handles unclosed fences gracefully for streaming)
    const fence = isFenceOpen(line);
    if (fence) {
      i++;
      const codeLines: string[] = [];
      let closed = false;
      while (i < lines.length) {
        if (isFenceClose(lines[i]!, fence.char, fence.len)) {
          closed = true;
          i++;
          break;
        }
        codeLines.push(lines[i]!);
        i++;
      }
      const code =
        closed && codeLines.length > 0
          ? `${codeLines.join("\n")}\n`
          : codeLines.join("\n");
      blocks.push({
        type: "code",
        lang: fence.lang,
        code,
        streaming: !closed,
      });
      continue;
    }

    // 1b. Same-line triple-backtick code blocks (standalone or sharing a line with prose)
    const inlineFences = splitTripleBacktickLine(line);
    if (inlineFences) {
      for (const seg of inlineFences) {
        if (seg.kind === "code") {
          blocks.push({
            type: "code",
            lang: "",
            code: seg.code,
            streaming: false,
          });
        } else {
          const trimmed = seg.text.trim();
          if (trimmed.length > 0) {
            blocks.push({
              type: "paragraph",
              children: parseInline(trimmed),
            });
          }
        }
      }
      i++;
      continue;
    }

    // 2. Horizontal rule (checked before list markers so `---` and `* * *` are HRs)
    if (HR_RE.test(line)) {
      blocks.push({ type: "hr" });
      i++;
      continue;
    }

    // 3. ATX Heading (requires whitespace + content after `#` so `#channel`, `#27`, and partial `## ` stay plain text)
    const headingMatch = HEADING_RE.exec(line);
    if (headingMatch) {
      const content = headingMatch[2]!.replace(/[ \t]+#+[ \t]*$/, "").trim();
      if (content.length > 0) {
        const level = headingMatch[1]!.length as 1 | 2 | 3 | 4 | 5 | 6;
        blocks.push({
          type: "heading",
          level,
          children: parseInline(content),
        });
        i++;
        continue;
      }
    }

    // 4. Blockquote
    if (BLOCKQUOTE_RE.test(line) && depth < MAX_BLOCK_DEPTH) {
      const quoteLines: string[] = [];
      while (i < lines.length) {
        const bm = BLOCKQUOTE_RE.exec(lines[i]!);
        if (!bm) break;
        quoteLines.push(bm[1]!);
        i++;
      }
      blocks.push({
        type: "blockquote",
        blocks: parseBlocks(quoteLines, depth + 1),
      });
      continue;
    }

    // 5. GFM Table
    const tableAligns = isTableStart(lines, i);
    if (tableAligns) {
      const headerCells = splitTableRow(lines[i]!);
      const colCount = headerCells.length;
      const headers = headerCells.map((c) => parseInline(c));
      i += 2;
      const rows: (readonly InlineNode[])[][] = [];
      while (i < lines.length) {
        const rowLine = lines[i]!;
        if (rowLine.trim() === "" || !rowLine.includes("|")) break;
        if (isBlockStart(lines, i)) break;
        const rawCells = splitTableRow(rowLine);
        const normalizedCells: (readonly InlineNode[])[] = [];
        for (let c = 0; c < colCount; c++) {
          normalizedCells.push(parseInline(rawCells[c] ?? ""));
        }
        rows.push(normalizedCells);
        i++;
      }
      blocks.push({
        type: "table",
        headers,
        alignments: tableAligns,
        rows,
      });
      continue;
    }

    // 6. Ordered / Unordered List
    const listMarker = matchListMarker(line);
    if (listMarker && depth < MAX_BLOCK_DEPTH) {
      const ordered = listMarker.ordered;
      const start = listMarker.start;
      const baseIndent = listMarker.indent;
      const items: ListItemNode[] = [];

      while (i < lines.length) {
        const curLine = lines[i]!;
        const marker = matchListMarker(curLine);
        if (!marker || marker.ordered !== ordered || marker.indent !== baseIndent) {
          break;
        }
        // Avoid swallowing a horizontal rule like `- - -`
        if (HR_RE.test(curLine)) {
          break;
        }

        let firstLineContent = marker.content;
        let checked: boolean | undefined;
        const taskMatch = TASK_PREFIX_RE.exec(firstLineContent);
        if (taskMatch) {
          checked = taskMatch[1]!.toLowerCase() === "x";
          firstLineContent = taskMatch[2]!;
        }

        const itemLines: string[] = [firstLineContent];
        const minContIndent = Math.max(baseIndent + 2, marker.contentIndent);
        i++;

        while (i < lines.length) {
          const nextLine = lines[i]!;
          if (nextLine.trim() === "") {
            // Look ahead to see if a continuation line follows the blank line
            let look = i + 1;
            while (look < lines.length && lines[look]!.trim() === "") {
              look++;
            }
            if (look >= lines.length) break;
            const afterBlank = lines[look]!;
            const afterIndent = afterBlank.length - afterBlank.trimStart().length;
            if (afterIndent > baseIndent) {
              itemLines.push("");
              i++;
              continue;
            }
            break;
          }

          const nextMarker = matchListMarker(nextLine);
          if (nextMarker && nextMarker.indent <= baseIndent) {
            break;
          }
          const nextIndent = nextLine.length - nextLine.trimStart().length;
          if (nextIndent > baseIndent) {
            itemLines.push(stripIndent(nextLine, Math.min(nextIndent, minContIndent)));
            i++;
            continue;
          }
          break;
        }

        const itemBlocks = parseBlocks(itemLines, depth + 1);
        items.push(checked !== undefined ? { checked, blocks: itemBlocks } : { blocks: itemBlocks });

        // Consume blank lines between loose list items if the next non-blank line continues the same list
        let look = i;
        while (look < lines.length && lines[look]!.trim() === "") {
          look++;
        }
        if (look > i && look < lines.length) {
          const peekMarker = matchListMarker(lines[look]!);
          if (
            peekMarker &&
            peekMarker.ordered === ordered &&
            peekMarker.indent === baseIndent &&
            !HR_RE.test(lines[look]!)
          ) {
            i = look;
          }
        }
      }

      blocks.push({
        type: "list",
        ordered,
        start,
        items,
      });
      continue;
    }

    // 7. Paragraph (parses across single line breaks so multiline inline spans like **a\nb** work)
    const paraLines: string[] = [];
    while (i < lines.length) {
      const cur = lines[i]!;
      if (cur.trim() === "") break;
      if (paraLines.length > 0 && isBlockStart(lines, i)) break;
      paraLines.push(cur);
      i++;
    }
    if (paraLines.length > 0) {
      blocks.push({ type: "paragraph", children: parseInline(paraLines.join("\n")) });
    }
  }

  return blocks;
}

interface InlineContext {
  readonly insideLink: boolean;
}

function findMatchingBackticks(text: string, start: number, tickLen: number): number {
  let i = start;
  while (i < text.length) {
    if (text[i] === "`") {
      let run = 1;
      while (i + run < text.length && text[i + run] === "`") run++;
      if (run === tickLen) return i;
      i += run;
    } else {
      i++;
    }
  }
  return -1;
}

function findClosingDelimiter(
  text: string,
  start: number,
  delim: string,
  requireWordBoundary: boolean,
): number {
  let i = start;
  while (i <= text.length - delim.length) {
    const ch = text[i]!;
    if (ch === "\\" && i + 1 < text.length) {
      i += 2;
      continue;
    }
    if (ch === "`") {
      let run = 1;
      while (i + run < text.length && text[i + run] === "`") run++;
      const closeTick = findMatchingBackticks(text, i + run, run);
      if (closeTick !== -1) {
        i = closeTick + run;
        continue;
      }
      i += run;
      continue;
    }
    if (text.startsWith(delim, i)) {
      // If looking for `**` (or `__`) and we hit a run of 3 (`***`), shift by 1 so an inner
      // `*italic*` keeps its closing delimiter (e.g. `**bold *italic***`).
      if (
        delim.length === 2 &&
        (delim === "**" || delim === "__") &&
        text[i + 2] === delim[0]
      ) {
        const shifted = i + 1;
        const nextAfterShifted =
          shifted + delim.length < text.length ? text[shifted + delim.length]! : "";
        const boundaryOk = !requireWordBoundary || !WORD_CHAR_RE.test(nextAfterShifted);
        if (boundaryOk && shifted > start) {
          return shifted;
        }
      }
      const prev = i > 0 ? text[i - 1]! : "";
      const next = i + delim.length < text.length ? text[i + delim.length]! : "";
      const prevNotSpace = prev !== "" && !/\s/.test(prev);
      const boundaryOk = !requireWordBoundary || !WORD_CHAR_RE.test(next);
      if (prevNotSpace && boundaryOk && i > start) {
        return i;
      }
    }
    i++;
  }
  return -1;
}

interface ParsedLink {
  readonly label: string;
  readonly href: string;
  readonly endIndex: number;
}

function unescapeMarkdown(s: string): string {
  let out = "";
  for (let i = 0; i < s.length; i++) {
    if (s[i] === "\\" && i + 1 < s.length && ASCII_PUNCT_RE.test(s[i + 1]!)) {
      out += s[i + 1]!;
      i++;
    } else {
      out += s[i]!;
    }
  }
  return out;
}

function tryParseLink(text: string, start: number): ParsedLink | null {
  if (text[start] !== "[") return null;

  // Find matching `]`
  let i = start + 1;
  let bracketDepth = 1;
  while (i < text.length && bracketDepth > 0) {
    const ch = text[i]!;
    if (ch === "\\" && i + 1 < text.length) {
      i += 2;
      continue;
    }
    if (ch === "`") {
      let run = 1;
      while (i + run < text.length && text[i + run] === "`") run++;
      const closeTick = findMatchingBackticks(text, i + run, run);
      if (closeTick !== -1) {
        i = closeTick + run;
        continue;
      }
      i += run;
      continue;
    }
    if (ch === "[") bracketDepth++;
    else if (ch === "]") bracketDepth--;
    i++;
  }
  if (bracketDepth !== 0) return null;

  const closeBracket = i - 1;
  if (text[closeBracket + 1] !== "(") return null;

  const label = text.slice(start + 1, closeBracket);
  let p = closeBracket + 2;

  // Skip leading whitespace inside `(...)`
  while (p < text.length && (text[p] === " " || text[p] === "\t")) p++;
  if (p >= text.length) return null;

  let href = "";
  if (text[p] === "<") {
    const closeAngle = text.indexOf(">", p + 1);
    if (closeAngle === -1) return null;
    href = text.slice(p + 1, closeAngle);
    p = closeAngle + 1;
    while (p < text.length && (text[p] === " " || text[p] === "\t")) p++;
  } else {
    let parenDepth = 0;
    const hrefStart = p;
    while (p < text.length) {
      const ch = text[p]!;
      if (ch === "\\" && p + 1 < text.length) {
        p += 2;
        continue;
      }
      if (ch === "(") {
        parenDepth++;
        p++;
        continue;
      }
      if (ch === ")") {
        if (parenDepth === 0) break;
        parenDepth--;
        p++;
        continue;
      }
      if (ch === " " || ch === "\t" || ch === "\n") {
        break;
      }
      p++;
    }
    href = text.slice(hrefStart, p);
  }

  // Optional whitespace + title before closing `)`
  while (p < text.length && (text[p] === " " || text[p] === "\t")) p++;
  if (p < text.length && (text[p] === '"' || text[p] === "'")) {
    const quote = text[p]!;
    p++;
    while (p < text.length && text[p] !== quote) {
      if (text[p] === "\\" && p + 1 < text.length) p += 2;
      else p++;
    }
    if (p >= text.length) return null;
    p++; // closing quote
    while (p < text.length && (text[p] === " " || text[p] === "\t")) p++;
  }

  if (text[p] !== ")") return null;

  return {
    label,
    href: unescapeMarkdown(href),
    endIndex: p + 1,
  };
}

export function parseInline(
  text: string,
  depth = 0,
  ctx: InlineContext = { insideLink: false },
): InlineNode[] {
  if (depth >= MAX_INLINE_DEPTH || text.length === 0) {
    return text.length > 0 ? [{ type: "text", text }] : [];
  }

  const nodes: InlineNode[] = [];
  let textBuf = "";

  const flushText = () => {
    if (textBuf.length > 0) {
      nodes.push({ type: "text", text: textBuf });
      textBuf = "";
    }
  };

  let pos = 0;
  while (pos < text.length) {
    const ch = text[pos]!;

    // 1. Backslash escape for ASCII punctuation
    if (ch === "\\" && pos + 1 < text.length && ASCII_PUNCT_RE.test(text[pos + 1]!)) {
      textBuf += text[pos + 1]!;
      pos += 2;
      continue;
    }

    // 2. Inline code span
    if (ch === "`") {
      let tickLen = 1;
      while (pos + tickLen < text.length && text[pos + tickLen] === "`") tickLen++;
      const closeIdx = findMatchingBackticks(text, pos + tickLen, tickLen);
      if (closeIdx !== -1) {
        let code = text.slice(pos + tickLen, closeIdx);
        if (code.length >= 2 && code.startsWith(" ") && code.endsWith(" ") && code.trim().length > 0) {
          code = code.slice(1, -1);
        }
        flushText();
        nodes.push({ type: "code", code });
        pos = closeIdx + tickLen;
        continue;
      }
      // Unclosed backticks (e.g. streaming): emit literally
      textBuf += text.slice(pos, pos + tickLen);
      pos += tickLen;
      continue;
    }

    // 3. Markdown labeled link `[label](url)`
    if (ch === "[" && !ctx.insideLink) {
      const link = tryParseLink(text, pos);
      if (link) {
        const safeHref = sanitizeHttpUrl(link.href);
        const labelNodes =
          link.label.length > 0
            ? parseInline(link.label, depth + 1, { insideLink: true })
            : [{ type: "text" as const, text: link.href }];
        flushText();
        if (safeHref) {
          nodes.push({ type: "link", href: safeHref, children: labelNodes });
        } else {
          // Unsafe or non-HTTP(S) URL: keep label text inert, no clickable link
          nodes.push(...labelNodes);
        }
        pos = link.endIndex;
        continue;
      }
    }

    // 4. Emphasis / Strong / Strikethrough
    if (ch === "*" || ch === "_" || ch === "~") {
      let runLen = 1;
      while (pos + runLen < text.length && text[pos + runLen] === ch) runLen++;

      const prev = pos > 0 ? text[pos - 1]! : "";
      const isUnderscore = ch === "_";
      const startBoundaryOk = !isUnderscore || !WORD_CHAR_RE.test(prev);

      if (startBoundaryOk) {
        const delim =
          ch === "~"
            ? runLen === 2
              ? "~~"
              : null
            : runLen <= 3
              ? ch.repeat(runLen)
              : null;

        if (delim) {
          const afterOpen = text[pos + delim.length];
          if (afterOpen && !/\s/.test(afterOpen)) {
            const closeIdx = findClosingDelimiter(
              text,
              pos + delim.length,
              delim,
              isUnderscore,
            );
            if (closeIdx !== -1) {
              const inner = text.slice(pos + delim.length, closeIdx);
              const children = parseInline(inner, depth + 1, ctx);
              flushText();

              if (delim === "~~") {
                nodes.push({ type: "strike", children });
              } else if (delim.length === 3) {
                nodes.push({
                  type: "strong",
                  children: [{ type: "em", children }],
                });
              } else if (delim.length === 2) {
                nodes.push({ type: "strong", children });
              } else {
                nodes.push({ type: "em", children });
              }

              pos = closeIdx + delim.length;
              continue;
            }
          }
        }
      }

      // Unclosed or invalid delimiter run: emit the full run literally so streaming stays clean
      textBuf += text.slice(pos, pos + runLen);
      pos += runLen;
      continue;
    }

    // 5. @mention (skip email addresses like `user@example.com`)
    if (ch === "@" && (pos === 0 || !WORD_CHAR_RE.test(text[pos - 1]!))) {
      const m = MENTION_RE.exec(text.slice(pos));
      if (m) {
        flushText();
        nodes.push({ type: "mention", handle: m[0] });
        pos += m[0].length;
        continue;
      }
    }

    textBuf += ch;
    pos++;
  }

  flushText();
  return nodes;
}
