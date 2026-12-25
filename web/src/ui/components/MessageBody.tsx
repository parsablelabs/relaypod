import React, { useMemo, useState } from "react";
import { Check, Copy } from "lucide-react";
import {
  parseMarkdown,
  type BlockNode,
  type InlineNode,
  type TableAlign,
} from "./markdown.js";

export function copyCodeText(code: string): void {
  void navigator.clipboard?.writeText(code);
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

function renderInlineNodes(nodes: readonly InlineNode[]): React.ReactNode[] {
  return nodes.map((node, i) => {
    switch (node.type) {
      case "text":
        return <React.Fragment key={i}>{node.text}</React.Fragment>;
      case "code":
        return (
          <code
            key={i}
            className="rounded bg-zinc-800/90 px-1.5 py-0.5 font-mono text-[12px] text-zinc-200"
          >
            {node.code}
          </code>
        );
      case "strong":
        return (
          <strong key={i} className="font-semibold text-zinc-100">
            {renderInlineNodes(node.children)}
          </strong>
        );
      case "em":
        return (
          <em key={i} className="italic">
            {renderInlineNodes(node.children)}
          </em>
        );
      case "strike":
        return (
          <del key={i} className="line-through text-zinc-400">
            {renderInlineNodes(node.children)}
          </del>
        );
      case "link":
        return (
          <a
            key={i}
            href={node.href}
            target="_blank"
            rel="noopener noreferrer"
            onClick={(e) => e.stopPropagation()}
            className="text-blue-400 underline decoration-blue-400/40 underline-offset-2 hover:text-blue-300 hover:decoration-blue-300"
          >
            {renderInlineNodes(node.children)}
          </a>
        );
      case "mention":
        return (
          <span
            key={i}
            className="rounded bg-blue-500/15 px-1 py-0.5 font-medium text-blue-300"
          >
            {node.handle}
          </span>
        );
    }
  });
}

function alignClass(align: TableAlign | undefined): string {
  if (align === "center") return "text-center";
  if (align === "right") return "text-right";
  return "text-left";
}

function renderHeading(
  key: number,
  level: 1 | 2 | 3 | 4 | 5 | 6,
  children: readonly InlineNode[],
): React.ReactNode {
  const content = renderInlineNodes(children);
  switch (level) {
    case 1:
      return (
        <h1 key={key} className="mt-3 mb-1 text-base font-semibold text-zinc-100 first:mt-0">
          {content}
        </h1>
      );
    case 2:
      return (
        <h2 key={key} className="mt-2.5 mb-1 text-[15px] font-semibold text-zinc-100 first:mt-0">
          {content}
        </h2>
      );
    case 3:
      return (
        <h3 key={key} className="mt-2 mb-0.5 text-sm font-semibold text-zinc-100 first:mt-0">
          {content}
        </h3>
      );
    case 4:
      return (
        <h4 key={key} className="mt-2 mb-0.5 text-[13.5px] font-semibold text-zinc-200 first:mt-0">
          {content}
        </h4>
      );
    case 5:
      return (
        <h5 key={key} className="mt-1.5 mb-0.5 text-xs font-semibold text-zinc-200 first:mt-0">
          {content}
        </h5>
      );
    case 6:
      return (
        <h6 key={key} className="mt-1.5 mb-0.5 text-xs font-medium text-zinc-300 first:mt-0">
          {content}
        </h6>
      );
  }
}

function renderBlocks(blocks: readonly BlockNode[]): React.ReactNode[] {
  return blocks.map((block, idx) => {
    switch (block.type) {
      case "paragraph":
        return (
          <p key={idx} className="whitespace-pre-wrap">
            {renderInlineNodes(block.children)}
          </p>
        );
      case "spacer":
        return (
          <div
            key={idx}
            aria-hidden="true"
            data-blank-lines={block.lines}
            className="whitespace-pre-wrap select-none"
          >
            {"\n".repeat(block.lines)}
          </div>
        );
      case "heading":
        return renderHeading(idx, block.level, block.children);
      case "code":
        return <CodeBlock key={idx} lang={block.lang} code={block.code} />;
      case "blockquote":
        return (
          <blockquote
            key={idx}
            className="my-1.5 space-y-1 border-l-2 border-zinc-600 pl-3 text-zinc-300"
          >
            {renderBlocks(block.blocks)}
          </blockquote>
        );
      case "hr":
        return <hr key={idx} className="my-2 border-zinc-800" />;
      case "list": {
        const allTaskItems = block.items.every((item) => item.checked !== undefined);
        const listItems = block.items.map((item, itemIdx) => (
          <li key={itemIdx} className={item.checked !== undefined ? "list-none" : undefined}>
            {item.checked !== undefined ? (
              <div className="flex items-start gap-2">
                <input
                  type="checkbox"
                  checked={item.checked}
                  readOnly
                  disabled
                  aria-label={item.checked ? "Completed task" : "Incomplete task"}
                  className="mt-1 h-3.5 w-3.5 shrink-0 accent-blue-500"
                />
                <div className="min-w-0 flex-1 space-y-1">{renderBlocks(item.blocks)}</div>
              </div>
            ) : (
              <div className="space-y-1">{renderBlocks(item.blocks)}</div>
            )}
          </li>
        ));
        if (block.ordered) {
          return (
            <ol
              key={idx}
              start={block.start !== 1 ? block.start : undefined}
              className="my-1 list-decimal space-y-0.5 pl-5"
            >
              {listItems}
            </ol>
          );
        }
        return (
          <ul
            key={idx}
            className={`my-1 space-y-0.5 ${allTaskItems ? "pl-1" : "list-disc pl-5"}`}
          >
            {listItems}
          </ul>
        );
      }
      case "table":
        return (
          <div key={idx} className="my-2 overflow-x-auto rounded-lg border border-zinc-800">
            <table className="w-full border-collapse text-xs">
              <thead className="bg-zinc-900/80 text-zinc-200">
                <tr>
                  {block.headers.map((header, colIdx) => (
                    <th
                      key={colIdx}
                      className={`border-b border-zinc-800 px-2.5 py-1.5 font-semibold ${alignClass(
                        block.alignments[colIdx],
                      )}`}
                    >
                      {renderInlineNodes(header)}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {block.rows.map((row, rowIdx) => (
                  <tr key={rowIdx} className="border-b border-zinc-800/60 last:border-b-0">
                    {row.map((cell, colIdx) => (
                      <td
                        key={colIdx}
                        className={`px-2.5 py-1.5 text-zinc-300 ${alignClass(
                          block.alignments[colIdx],
                        )}`}
                      >
                        {renderInlineNodes(cell)}
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        );
    }
  });
}

export function MessageBody({ body }: { readonly body: string }) {
  const blocks = useMemo(() => parseMarkdown(body), [body]);
  return (
    <div className="space-y-1.5 text-[13.5px] leading-relaxed text-zinc-200 break-words">
      {renderBlocks(blocks)}
    </div>
  );
}
