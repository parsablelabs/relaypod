import React, { useMemo, useState } from "react";
import Markdown, { type Components } from "react-markdown";
import remarkBreaks from "remark-breaks";
import remarkGfm from "remark-gfm";
import { Check, Copy } from "lucide-react";

const MENTION_SCAN_RE = /@[a-zA-Z0-9_-]+/g;
const WORD_CHAR_RE = /[a-zA-Z0-9_]/;
const FENCE_OPEN_RE = /^[ ]{0,3}(`{3,}|~{3,})([^\n]*)$/;
const UNCLOSED_MD_LINK_PREFIX_RE = /\[[^\]\n]*\]\(\s*$/;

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

export function copyCodeText(code: string): void {
  void navigator.clipboard?.writeText(code);
}

type BodySegment =
  | { readonly kind: "markdown"; readonly text: string }
  | { readonly kind: "code"; readonly code: string }
  | { readonly kind: "spacer"; readonly lines: number };

function isFenceOpen(line: string): { char: string; len: number } | null {
  const m = FENCE_OPEN_RE.exec(line);
  if (!m) return null;
  const marker = m[1]!;
  const info = (m[2] ?? "").trim();
  const char = marker[0]!;
  if (char === "`" && info.includes("`")) return null;
  return { char, len: marker.length };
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

type TripleFencePart =
  | { readonly kind: "text"; readonly text: string }
  | { readonly kind: "code"; readonly code: string };

function splitTripleBacktickLine(line: string): TripleFencePart[] | null {
  if (!line.includes("```")) return null;
  const parts: TripleFencePart[] = [];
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
            parts.push({ kind: "text", text: textBuf });
            textBuf = "";
          }
          parts.push({ kind: "code", code: line.slice(pos + 3, closeIdx) });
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
    parts.push({ kind: "text", text: textBuf });
  }
  return parts;
}

function segmentMessageBody(body: string): BodySegment[] {
  const lines = body.replace(/\r\n?/g, "\n").split("\n");
  const segments: BodySegment[] = [];
  let mdBuf: string[] = [];

  const flushMd = () => {
    if (mdBuf.length > 0) {
      segments.push({ kind: "markdown", text: mdBuf.join("\n") });
      mdBuf = [];
    }
  };

  let i = 0;
  let activeFence: { char: string; len: number } | null = null;

  while (i < lines.length) {
    const line = lines[i]!;

    if (activeFence) {
      mdBuf.push(line);
      if (isFenceClose(line, activeFence.char, activeFence.len)) {
        activeFence = null;
      }
      i++;
      continue;
    }

    const fence = isFenceOpen(line);
    if (fence) {
      activeFence = fence;
      mdBuf.push(line);
      i++;
      continue;
    }

    // Preserve extra consecutive blank lines (2+ blank lines between blocks)
    if (line.trim() === "") {
      let blankCount = 0;
      while (i < lines.length && lines[i]!.trim() === "") {
        blankCount++;
        i++;
      }
      const hasBefore = mdBuf.some((l) => l.trim() !== "") || segments.length > 0;
      const hasAfter = i < lines.length;
      if (hasBefore && hasAfter && blankCount > 1) {
        flushMd();
        segments.push({ kind: "spacer", lines: blankCount - 1 });
      } else {
        for (let b = 0; b < blankCount; b++) {
          mdBuf.push("");
        }
      }
      continue;
    }

    // Preserve Copy button for same-line triple-backtick spans (standalone or sharing a line with prose)
    const inlineFences = splitTripleBacktickLine(line);
    if (inlineFences) {
      flushMd();
      for (const part of inlineFences) {
        if (part.kind === "code") {
          segments.push({ kind: "code", code: part.code });
        } else {
          const trimmed = part.text.trim();
          if (trimmed.length > 0) {
            segments.push({ kind: "markdown", text: trimmed });
          }
        }
      }
      i++;
      continue;
    }

    mdBuf.push(line);
    i++;
  }

  flushMd();
  return segments;
}

interface HastNode {
  type: string;
  tagName?: string;
  value?: string;
  properties?: Record<string, unknown>;
  children?: HastNode[];
}

function unwrapIncompleteStreamedLinks(node: HastNode): void {
  if (!node.children) return;
  const nextChildren: HastNode[] = [];
  let changed = false;

  for (let i = 0; i < node.children.length; i++) {
    const child = node.children[i]!;
    const prev = nextChildren[nextChildren.length - 1];
    // When remark-gfm autolinks a URL inside an unclosed `[label](https://...` Markdown link,
    // keep the pending destination inert as plain text until the closing `)` arrives.
    if (
      child.type === "element" &&
      child.tagName === "a" &&
      prev?.type === "text" &&
      typeof prev.value === "string" &&
      UNCLOSED_MD_LINK_PREFIX_RE.test(prev.value)
    ) {
      if (child.children && child.children.length > 0) {
        nextChildren.push(...child.children);
      }
      changed = true;
      continue;
    }
    unwrapIncompleteStreamedLinks(child);
    nextChildren.push(child);
  }

  if (changed) {
    node.children = nextChildren;
  }
}

function splitMentionsInText(value: string): HastNode[] | null {
  MENTION_SCAN_RE.lastIndex = 0;
  const out: HastNode[] = [];
  let lastIdx = 0;
  let matched = false;

  let m: RegExpExecArray | null;
  while ((m = MENTION_SCAN_RE.exec(value)) !== null) {
    const start = m.index;
    // Avoid highlighting email addresses like `user@example.com`
    if (start > 0 && WORD_CHAR_RE.test(value[start - 1]!)) {
      continue;
    }
    if (start > lastIdx) {
      out.push({ type: "text", value: value.slice(lastIdx, start) });
    }
    out.push({
      type: "element",
      tagName: "span",
      properties: {
        className: [
          "rounded",
          "bg-blue-500/15",
          "px-1",
          "py-0.5",
          "font-medium",
          "text-blue-300",
        ],
      },
      children: [{ type: "text", value: m[0] }],
    });
    lastIdx = start + m[0].length;
    matched = true;
  }

  if (!matched) return null;
  if (lastIdx < value.length) {
    out.push({ type: "text", value: value.slice(lastIdx) });
  }
  return out;
}

function walkHastForMentions(node: HastNode): void {
  if (!node.children) return;
  if (node.type === "element" && (node.tagName === "code" || node.tagName === "pre")) {
    return;
  }
  const nextChildren: HastNode[] = [];
  let changed = false;
  for (const child of node.children) {
    if (child.type === "text" && typeof child.value === "string") {
      const replacement = splitMentionsInText(child.value);
      if (replacement) {
        nextChildren.push(...replacement);
        changed = true;
        continue;
      }
    } else {
      walkHastForMentions(child);
    }
    nextChildren.push(child);
  }
  if (changed) {
    node.children = nextChildren;
  }
}

function rehypeRelayPodChat() {
  return (tree: HastNode) => {
    unwrapIncompleteStreamedLinks(tree);
    walkHastForMentions(tree);
  };
}

function extractText(node: React.ReactNode): string {
  if (typeof node === "string" || typeof node === "number") {
    return String(node);
  }
  if (Array.isArray(node)) {
    return node.map(extractText).join("");
  }
  if (React.isValidElement<{ children?: React.ReactNode }>(node)) {
    return extractText(node.props.children);
  }
  return "";
}

interface CodeBlockProps {
  readonly lang: string;
  readonly code: string;
}

function CodeBlock({ lang, code }: CodeBlockProps) {
  const [copied, setCopied] = useState(false);

  const handleCopy = (e: React.MouseEvent<HTMLButtonElement>) => {
    e.stopPropagation();
    copyCodeText(code);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  return (
    <div className="my-2 overflow-hidden rounded-lg border border-zinc-800 bg-zinc-950">
      <div className="flex items-center justify-between border-b border-zinc-800/80 px-3 py-1 text-[11px] text-zinc-400">
        <span className="font-mono">{lang || "code"}</span>
        <button
          type="button"
          onClick={handleCopy}
          className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-200"
        >
          {copied ? <Check className="h-3 w-3 text-emerald-400" /> : <Copy className="h-3 w-3" />}
          <span>{copied ? "Copied" : "Copy"}</span>
        </button>
      </div>
      <pre className="overflow-x-auto p-3 font-mono text-xs leading-relaxed text-zinc-200">
        <code>{code}</code>
      </pre>
    </div>
  );
}

const REMARK_PLUGINS = [remarkGfm, remarkBreaks];
const REHYPE_PLUGINS = [rehypeRelayPodChat];

const MARKDOWN_COMPONENTS: Components = {
  p({ children }) {
    return <p className="whitespace-pre-wrap">{children}</p>;
  },
  h1({ children }) {
    return (
      <h1 className="mt-3 mb-1 text-base font-semibold text-zinc-100 first:mt-0">
        {children}
      </h1>
    );
  },
  h2({ children }) {
    return (
      <h2 className="mt-2.5 mb-1 text-[15px] font-semibold text-zinc-100 first:mt-0">
        {children}
      </h2>
    );
  },
  h3({ children }) {
    return (
      <h3 className="mt-2 mb-0.5 text-sm font-semibold text-zinc-100 first:mt-0">
        {children}
      </h3>
    );
  },
  h4({ children }) {
    return (
      <h4 className="mt-2 mb-0.5 text-[13.5px] font-semibold text-zinc-200 first:mt-0">
        {children}
      </h4>
    );
  },
  h5({ children }) {
    return (
      <h5 className="mt-1.5 mb-0.5 text-xs font-semibold text-zinc-200 first:mt-0">
        {children}
      </h5>
    );
  },
  h6({ children }) {
    return (
      <h6 className="mt-1.5 mb-0.5 text-xs font-medium text-zinc-300 first:mt-0">
        {children}
      </h6>
    );
  },
  strong({ children }) {
    return <strong className="font-semibold text-zinc-100">{children}</strong>;
  },
  em({ children }) {
    return <em className="italic">{children}</em>;
  },
  del({ children }) {
    return <del className="line-through text-zinc-400">{children}</del>;
  },
  blockquote({ children }) {
    return (
      <blockquote className="my-1.5 space-y-1 border-l-2 border-zinc-600 pl-3 text-zinc-300">
        {children}
      </blockquote>
    );
  },
  hr() {
    return <hr className="my-2 border-zinc-800" />;
  },
  ul({ children, className }) {
    const isTaskList = className?.includes("contains-task-list");
    return (
      <ul className={`my-1 space-y-0.5 ${isTaskList ? "list-none pl-1" : "list-disc pl-5"}`}>
        {children}
      </ul>
    );
  },
  ol({ children, start }) {
    return (
      <ol start={start} className="my-1 list-decimal space-y-0.5 pl-5">
        {children}
      </ol>
    );
  },
  li({ children, className }) {
    const isTaskItem = className?.includes("task-list-item");
    return <li className={isTaskItem ? "list-none" : undefined}>{children}</li>;
  },
  input({ type, checked }) {
    if (type !== "checkbox") return null;
    return (
      <input
        type="checkbox"
        checked={Boolean(checked)}
        readOnly
        disabled
        aria-label={checked ? "Completed task" : "Incomplete task"}
        className="mr-1.5 h-3.5 w-3.5 align-middle accent-blue-500"
      />
    );
  },
  a({ href, children }) {
    const safeHref = href ? sanitizeHttpUrl(href) : null;
    if (!safeHref) {
      return <>{children}</>;
    }
    return (
      <a
        href={safeHref}
        target="_blank"
        rel="noopener noreferrer"
        onClick={(e) => e.stopPropagation()}
        className="text-blue-400 underline decoration-blue-400/40 underline-offset-2 hover:text-blue-300 hover:decoration-blue-300"
      >
        {children}
      </a>
    );
  },
  pre({ children }) {
    const child = React.Children.toArray(children)[0];
    if (React.isValidElement<{ className?: string; children?: React.ReactNode }>(child)) {
      const match = /language-([^\s]+)/.exec(child.props.className ?? "");
      const lang = match?.[1] ?? "";
      const code = extractText(child.props.children);
      return <CodeBlock lang={lang} code={code} />;
    }
    return <pre>{children}</pre>;
  },
  code({ children }) {
    return (
      <code className="rounded bg-zinc-800/90 px-1.5 py-0.5 font-mono text-[12px] text-zinc-200">
        {children}
      </code>
    );
  },
  table({ children }) {
    return (
      <div className="my-2 overflow-x-auto rounded-lg border border-zinc-800">
        <table className="w-full border-collapse text-xs">{children}</table>
      </div>
    );
  },
  thead({ children }) {
    return <thead className="bg-zinc-900/80 text-zinc-200">{children}</thead>;
  },
  tr({ children }) {
    return <tr className="border-b border-zinc-800/60 last:border-b-0">{children}</tr>;
  },
  th({ children, style }) {
    return (
      <th
        style={style}
        className="border-b border-zinc-800 px-2.5 py-1.5 text-left font-semibold"
      >
        {children}
      </th>
    );
  },
  td({ children, style }) {
    return (
      <td style={style} className="px-2.5 py-1.5 text-zinc-300">
        {children}
      </td>
    );
  },
};

export function MessageBody({ body }: { readonly body: string }) {
  const segments = useMemo(() => segmentMessageBody(body), [body]);
  return (
    <div className="space-y-1.5 text-[13.5px] leading-relaxed text-zinc-200 break-words">
      {segments.map((seg, idx) => {
        if (seg.kind === "code") {
          return <CodeBlock key={idx} lang="" code={seg.code} />;
        }
        if (seg.kind === "spacer") {
          return (
            <div
              key={idx}
              aria-hidden="true"
              data-blank-lines={seg.lines}
              className="whitespace-pre-wrap select-none"
            >
              {"\n".repeat(seg.lines)}
            </div>
          );
        }
        return (
          <Markdown
            key={idx}
            remarkPlugins={REMARK_PLUGINS}
            rehypePlugins={REHYPE_PLUGINS}
            urlTransform={(url) => sanitizeHttpUrl(url) ?? ""}
            components={MARKDOWN_COMPONENTS}
          >
            {seg.text}
          </Markdown>
        );
      })}
    </div>
  );
}
