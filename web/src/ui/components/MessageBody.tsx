import React, { createContext, useContext, useState } from "react";
import Markdown, { type Components } from "react-markdown";
import remarkBreaks from "remark-breaks";
import remarkGfm from "remark-gfm";
import { Check, Copy } from "lucide-react";

const MENTION_SCAN_RE = /@[a-zA-Z0-9_-]+/g;
const WORD_CHAR_RE = /[a-zA-Z0-9_]/;
const UNCLOSED_MD_LINK_PREFIX_RE = /\[[^\]\n]*\]\(\s*$/;
const BARE_WWW_AUTOLINK_RE = /^www\./i;
const HTTP_URL_PREFIX_RE = /^https?:\/\//i;
const TRAILING_URL_PUNCT_CHARS = new Set([
  ".",
  ",",
  ";",
  ":",
  "!",
  "?",
  "*",
  "_",
  "~",
  "\"",
  "'",
  "\u201d",
  "\u2019",
  "\u00bb",
  "\u203a",
  "\u300d",
  "\u300f",
  "\u3011",
  "\u300b",
  "\u3009",
  "\uff09",
  "\u3002",
  "\uff0c",
  "\u3001",
  "\uff01",
  "\uff1f",
  "\uff1b",
  "\uff1a",
  "\u2026",
]);

/**
 * Optional external URL opener provided by the host runtime (e.g. Tauri desktop).
 * When `null` (web client), links use native `<a target="_blank" rel="noopener noreferrer">`.
 */
export const ExternalLinkOpenerContext = createContext<
  ((url: string) => void) | null
>(null);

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

interface MdastPosition {
  start?: { line?: number; offset?: number };
  end?: { line?: number; offset?: number };
}

interface MdastNode {
  type: string;
  url?: string;
  value?: string;
  lang?: string | null;
  children?: MdastNode[];
  position?: MdastPosition;
  data?: Record<string, unknown>;
}

function getExactTripleBacktickCode(node: MdastNode, source: string): string | null {
  if (node.type !== "inlineCode") return null;
  const start = node.position?.start?.offset;
  const end = node.position?.end?.offset;
  if (typeof start !== "number" || typeof end !== "number" || end - start < 7) {
    return null;
  }
  const raw = source.slice(start, end);
  if (!raw.startsWith("```") || !raw.endsWith("```")) return null;
  if (raw.startsWith("````") || raw.endsWith("````")) return null;
  return raw.slice(3, -3);
}

function trimEdgeText(children: MdastNode[]): MdastNode[] {
  const result = children.map((child) => ({ ...child }));
  while (result.length > 0 && result[0]!.type === "text") {
    const trimmed = (result[0]!.value ?? "").replace(/^[ \t]+/, "");
    if (trimmed.length === 0) {
      result.shift();
    } else {
      result[0]!.value = trimmed;
      break;
    }
  }
  while (result.length > 0 && result[result.length - 1]!.type === "text") {
    const trimmed = (result[result.length - 1]!.value ?? "").replace(/[ \t]+$/, "");
    if (trimmed.length === 0) {
      result.pop();
    } else {
      result[result.length - 1]!.value = trimmed;
      break;
    }
  }
  return result;
}

function splitParagraphTripleBackticks(paragraph: MdastNode, source: string): MdastNode[] | null {
  const children = paragraph.children;
  if (!children || children.length === 0) return null;

  const hasTriple = children.some((child) => getExactTripleBacktickCode(child, source) !== null);
  if (!hasTriple) return null;

  const out: MdastNode[] = [];
  let pending: MdastNode[] = [];

  const flushParagraph = () => {
    const trimmed = trimEdgeText(pending);
    if (trimmed.length > 0) {
      out.push({ type: "paragraph", children: trimmed });
    }
    pending = [];
  };

  for (const child of children) {
    const tripleCode = getExactTripleBacktickCode(child, source);
    if (tripleCode !== null) {
      flushParagraph();
      out.push({
        type: "relaypodInlineCodeBlock",
        data: {
          hName: "pre",
          hChildren: [
            {
              type: "element",
              tagName: "code",
              properties: {},
              children: [{ type: "text", value: tripleCode }],
            },
          ],
        },
      });
    } else {
      pending.push(child);
    }
  }
  flushParagraph();
  return out;
}

function makeSpacerNode(extraBlankLines: number): MdastNode {
  return {
    type: "relaypodSpacer",
    data: {
      hName: "div",
      hProperties: {
        ariaHidden: "true",
        "data-blank-lines": extraBlankLines,
        className: ["whitespace-pre-wrap", "select-none"],
      },
      hChildren: [{ type: "text", value: "\n".repeat(extraBlankLines) }],
    },
  };
}

function transformMdastContainer(node: MdastNode, source: string): void {
  if (!node.children || node.children.length === 0) return;

  const insertSpacers = node.type === "root" || node.type === "blockquote";
  const nextChildren: MdastNode[] = [];
  let prevVisibleEndLine: number | undefined;

  for (const child of node.children) {
    const isInvisible = child.type === "definition";

    if (insertSpacers && !isInvisible) {
      const startLine = child.position?.start?.line;
      if (typeof prevVisibleEndLine === "number" && typeof startLine === "number") {
        const blankLines = startLine - prevVisibleEndLine - 1;
        if (blankLines > 1) {
          nextChildren.push(makeSpacerNode(blankLines - 1));
        }
      }
      const endLine = child.position?.end?.line;
      if (typeof endLine === "number") {
        prevVisibleEndLine = endLine;
      }
    }

    if (child.type === "paragraph") {
      const split = splitParagraphTripleBackticks(child, source);
      if (split) {
        nextChildren.push(...split);
        continue;
      }
    } else {
      transformMdastContainer(child, source);
    }

    nextChildren.push(child);
  }

  node.children = nextChildren;
}

function getNodeRawSource(node: MdastNode, source: string): string | null {
  const start = node.position?.start?.offset;
  const end = node.position?.end?.offset;
  if (typeof start !== "number" || typeof end !== "number" || end <= start) {
    return null;
  }
  return source.slice(start, end);
}

function getSingleTextChild(node: MdastNode): MdastNode | null {
  if (node.children?.length !== 1) return null;
  const only = node.children[0];
  if (!only || only.type !== "text" || typeof only.value !== "string") {
    return null;
  }
  return only;
}

function isGeneratedBareWwwLink(node: MdastNode, source: string): boolean {
  if (node.type !== "link") return false;
  const raw = getNodeRawSource(node, source);
  if (raw !== null) {
    return BARE_WWW_AUTOLINK_RE.test(raw);
  }
  // Synthesized GFM autolink-literal fallback nodes (e.g. `[www.example.com]`)
  // omit source positions; explicit Markdown links always have positions.
  const label = getSingleTextChild(node)?.value;
  return (
    typeof label === "string" &&
    BARE_WWW_AUTOLINK_RE.test(label) &&
    typeof node.url === "string" &&
    /^http:\/\/www\./i.test(node.url)
  );
}

function isPlainHttpAutolink(node: MdastNode, source: string): boolean {
  if (node.type !== "link" || typeof node.url !== "string") return false;
  if (!HTTP_URL_PREFIX_RE.test(node.url)) return false;
  const textChild = getSingleTextChild(node);
  if (!textChild || textChild.value !== node.url) return false;
  const raw = getNodeRawSource(node, source);
  return raw === null || HTTP_URL_PREFIX_RE.test(raw);
}

export function splitTrailingPlainUrlPunctuation(rawUrl: string): {
  readonly url: string;
  readonly trailing: string;
} {
  let end = rawUrl.length;
  if (end === 0) return { url: rawUrl, trailing: "" };

  const tailChar = rawUrl[end - 1]!;
  if (
    !TRAILING_URL_PUNCT_CHARS.has(tailChar) &&
    tailChar !== ")" &&
    tailChar !== "]" &&
    tailChar !== "}"
  ) {
    return { url: rawUrl, trailing: "" };
  }

  let bracketExcess: { ")": number; "]": number; "}": number } | null = null;
  const getBracketExcess = () => {
    if (bracketExcess === null) {
      let parens = 0;
      let squares = 0;
      let curlies = 0;
      for (let i = 0; i < end; i++) {
        switch (rawUrl[i]) {
          case "(":
            parens--;
            break;
          case ")":
            parens++;
            break;
          case "[":
            squares--;
            break;
          case "]":
            squares++;
            break;
          case "{":
            curlies--;
            break;
          case "}":
            curlies++;
            break;
        }
      }
      bracketExcess = { ")": parens, "]": squares, "}": curlies };
    }
    return bracketExcess;
  };

  while (end > 0) {
    const ch = rawUrl[end - 1]!;
    if (ch === ")" || ch === "]" || ch === "}") {
      const excess = getBracketExcess();
      if (excess[ch] <= 0) break;
      excess[ch]--;
      end--;
    } else if (TRAILING_URL_PUNCT_CHARS.has(ch)) {
      end--;
    } else {
      break;
    }
  }

  if (end === rawUrl.length) {
    return { url: rawUrl, trailing: "" };
  }

  const candidate = rawUrl.slice(0, end);
  if (!sanitizeHttpUrl(candidate)) {
    return { url: rawUrl, trailing: "" };
  }
  return {
    url: candidate,
    trailing: rawUrl.slice(end),
  };
}

function normalizeGfmAutolinks(node: MdastNode, source: string): void {
  if (!node.children || node.children.length === 0) return;

  const nextChildren: MdastNode[] = [];
  let changed = false;

  for (const child of node.children) {
    if (isGeneratedBareWwwLink(child, source)) {
      if (child.children && child.children.length > 0) {
        nextChildren.push(...child.children);
      } else {
        const raw = getNodeRawSource(child, source);
        if (raw) nextChildren.push({ type: "text", value: raw });
      }
      changed = true;
      continue;
    }

    if (isPlainHttpAutolink(child, source)) {
      const { url, trailing } = splitTrailingPlainUrlPunctuation(child.url!);
      if (trailing.length > 0) {
        const textChild = getSingleTextChild(child)!;
        nextChildren.push({
          ...child,
          url,
          children: [{ ...textChild, value: url }],
        });
        nextChildren.push({ type: "text", value: trailing });
        changed = true;
        continue;
      }
    }

    normalizeGfmAutolinks(child, source);
    nextChildren.push(child);
  }

  if (changed) {
    node.children = nextChildren;
  }
}

function remarkRelayPodCompat() {
  return (tree: MdastNode, file: { value?: unknown }) => {
    const source = typeof file.value === "string" ? file.value : String(file);
    transformMdastContainer(tree, source);
    normalizeGfmAutolinks(tree, source);
  };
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
  if (
    node.type === "element" &&
    (node.tagName === "code" || node.tagName === "pre" || node.tagName === "a")
  ) {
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

export function createExternalLinkHandlers(
  safeHref: string,
  openExternalUrl: ((url: string) => void) | null,
) {
  return {
    onClick(e: { preventDefault(): void; stopPropagation(): void }) {
      e.stopPropagation();
      if (openExternalUrl) {
        e.preventDefault();
        openExternalUrl(safeHref);
      }
    },
    onAuxClick(e: {
      button: number;
      preventDefault(): void;
      stopPropagation(): void;
    }) {
      if (e.button !== 1) return;
      e.stopPropagation();
      if (openExternalUrl) {
        e.preventDefault();
        openExternalUrl(safeHref);
      }
    },
  };
}

function ExternalLink({
  href,
  children,
}: {
  readonly href?: string;
  readonly children?: React.ReactNode;
}) {
  const openExternalUrl = useContext(ExternalLinkOpenerContext);
  const safeHref = href ? sanitizeHttpUrl(href) : null;
  if (!safeHref) {
    return <>{children}</>;
  }

  const { onClick, onAuxClick } = createExternalLinkHandlers(
    safeHref,
    openExternalUrl,
  );

  return (
    <a
      href={safeHref}
      target="_blank"
      rel="noopener noreferrer"
      onClick={onClick}
      onAuxClick={onAuxClick}
      className="rounded-sm text-blue-400 underline decoration-blue-400/40 underline-offset-2 hover:text-blue-300 hover:decoration-blue-300 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-blue-400/70"
    >
      {children}
    </a>
  );
}

const REMARK_PLUGINS = [remarkGfm, remarkBreaks, remarkRelayPodCompat];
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
    return <ExternalLink href={href}>{children}</ExternalLink>;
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

export function MessageBody({
  body,
  onOpenExternalUrl,
}: {
  readonly body: string;
  readonly onOpenExternalUrl?: (url: string) => void;
}) {
  const content = (
    <div className="space-y-1.5 text-[13.5px] leading-relaxed text-zinc-200 break-words">
      <Markdown
        remarkPlugins={REMARK_PLUGINS}
        rehypePlugins={REHYPE_PLUGINS}
        urlTransform={(url) => sanitizeHttpUrl(url) ?? ""}
        components={MARKDOWN_COMPONENTS}
      >
        {body}
      </Markdown>
    </div>
  );

  if (onOpenExternalUrl) {
    return (
      <ExternalLinkOpenerContext.Provider value={onOpenExternalUrl}>
        {content}
      </ExternalLinkOpenerContext.Provider>
    );
  }
  return content;
}
