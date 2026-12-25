import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, describe, expect, it, vi } from "vitest";
import { copyCodeText, MessageBody } from "./MessageBody.js";
import { parseMarkdown, sanitizeHttpUrl } from "./markdown.js";

function render(body: string): string {
  return renderToStaticMarkup(React.createElement(MessageBody, { body }));
}

describe("MessageBody Markdown rendering", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("preserves plain text readability, single line breaks, extra blank lines, and multiline bold", () => {
    const singleGap = render("First line\nSecond line\n\nSecond paragraph");
    expect(singleGap).toContain("<p class=\"whitespace-pre-wrap\">First line\nSecond line</p>");
    expect(singleGap).toContain("<p class=\"whitespace-pre-wrap\">Second paragraph</p>");
    expect(singleGap).not.toContain("data-blank-lines");

    const doubleGap = render("First paragraph\n\n\nSecond paragraph");
    expect(doubleGap).toContain("data-blank-lines=\"1\"");
    expect(doubleGap).not.toEqual(singleGap);

    const multilineBold = render("**Line 1\nLine 2**");
    expect(multilineBold).toContain(
      "<strong class=\"font-semibold text-zinc-100\">Line 1\nLine 2</strong>",
    );
    expect(multilineBold).not.toContain("**");
  });

  it("does not misparse #channel, #27, snake_case, or math expressions as Markdown", () => {
    const html = render("Check #relaypod-dev and #27 for my_var_name and 2 * 3 * 4.");
    expect(html).not.toContain("<h1");
    expect(html).not.toContain("<em");
    expect(html).not.toContain("<strong");
    expect(html).toContain("#relaypod-dev");
    expect(html).toContain("#27");
    expect(html).toContain("my_var_name");
    expect(html).toContain("2 * 3 * 4.");
  });

  it("renders headings, lists (unordered, ordered, nested, task), blockquotes, and horizontal rules", () => {
    const md = [
      "# Main Heading",
      "## Subheading ##",
      "",
      "> Quoted line",
      "> > Nested quote with **bold**",
      "",
      "- First item",
      "  - Nested bullet",
      "- Second item",
      "",
      "3. Third ordered",
      "4. Fourth ordered",
      "",
      "- [x] Done task",
      "- [ ] Open task",
      "",
      "---",
    ].join("\n");

    const html = render(md);
    expect(html).toContain("<h1 ");
    expect(html).toContain("Main Heading</h1>");
    expect(html).toContain("<h2 ");
    expect(html).toContain("Subheading</h2>");
    expect(html).toContain("<blockquote ");
    expect(html).toContain("Quoted line");
    expect(html).toContain("<strong ");
    expect(html).toContain("bold</strong>");
    expect(html).toContain("<ul ");
    expect(html).toContain("First item");
    expect(html).toContain("Nested bullet");
    expect(html).toContain("<ol start=\"3\"");
    expect(html).toContain("Third ordered");
    expect(html).toContain("checked=\"\"");
    expect(html).toContain("Done task");
    expect(html).toContain("Open task");
    expect(html).toContain("<hr ");
  });

  it("renders GFM tables with alignments, inline formatting, and stops before headings with pipes", () => {
    const md = [
      "| Name | Status | Score |",
      "| :--- | :---: | ---: |",
      "| `parser` | **ready** | 100 |",
      "| a\\|b | *wip* | 50 |",
      "## Summary | details | tail",
    ].join("\n");

    const html = render(md);
    expect(html).toContain("<table ");
    expect(html).toContain("text-left");
    expect(html).toContain("text-center");
    expect(html).toContain("text-right");
    expect(html).toContain("<code ");
    expect(html).toContain("parser</code>");
    expect(html).toContain("a|b");
    expect(html).toContain("<em ");
    expect(html).toContain("wip</em>");
    expect(html).toContain("<h2 ");
    expect(html).toContain("Summary | details | tail</h2>");
  });

  it("preserves fenced-code clipboard payload and same-line triple-backtick Copy action", () => {
    const writeText = vi.fn(() => Promise.resolve());
    vi.stubGlobal("navigator", { clipboard: { writeText } });

    const closedBlocks = parseMarkdown("```sh\necho ok\n```");
    expect(closedBlocks).toEqual([
      { type: "code", lang: "sh", code: "echo ok\n", streaming: false },
    ]);
    if (closedBlocks[0]?.type === "code") {
      copyCodeText(closedBlocks[0].code);
    }
    expect(writeText).toHaveBeenCalledWith("echo ok\n");

    const sameLineBlocks = parseMarkdown("```echo ok```");
    expect(sameLineBlocks).toEqual([
      { type: "code", lang: "", code: "echo ok", streaming: false },
    ]);
    const sameLineHtml = render("```echo ok```");
    expect(sameLineHtml).toContain("<span>Copy</span>");
    expect(sameLineHtml).toContain("<code>echo ok</code>");
    if (sameLineBlocks[0]?.type === "code") {
      copyCodeText(sameLineBlocks[0].code);
    }
    expect(writeText).toHaveBeenCalledWith("echo ok");

    const proseWithFence = "Run ```echo ok``` to continue.";
    const proseBlocks = parseMarkdown(proseWithFence);
    expect(proseBlocks).toEqual([
      { type: "paragraph", children: [{ type: "text", text: "Run" }] },
      { type: "code", lang: "", code: "echo ok", streaming: false },
      { type: "paragraph", children: [{ type: "text", text: "to continue." }] },
    ]);
    const proseHtml = render(proseWithFence);
    expect(proseHtml).toContain("<p class=\"whitespace-pre-wrap\">Run</p>");
    expect(proseHtml).toContain("<span>Copy</span>");
    expect(proseHtml).toContain("<code>echo ok</code>");
    expect(proseHtml).toContain("<p class=\"whitespace-pre-wrap\">to continue.</p>");
    if (proseBlocks[1]?.type === "code") {
      copyCodeText(proseBlocks[1].code);
    }
    expect(writeText).toHaveBeenLastCalledWith("echo ok");
  });

  it("renders inline formatting: bold, italic, bold+italic, strikethrough, inline code, escapes", () => {
    const html = render(
      "**bold** _italic_ ***both*** **bold *inner*** ~~old~~ `` code with `tick` `` \\*literal\\*",
    );
    expect(html).toContain("<strong class=\"font-semibold text-zinc-100\">bold</strong>");
    expect(html).toContain("<em class=\"italic\">italic</em>");
    expect(html).toContain(
      "<strong class=\"font-semibold text-zinc-100\"><em class=\"italic\">both</em></strong>",
    );
    expect(html).toContain(
      "<strong class=\"font-semibold text-zinc-100\">bold <em class=\"italic\">inner</em></strong>",
    );
    expect(html).toContain("<del class=\"line-through text-zinc-400\">old</del>");
    expect(html).toContain("code with `tick`</code>");
    expect(html).toContain("*literal*");
  });

  it("preserves @mention highlighting across Markdown blocks while skipping code and emails", () => {
    const md = [
      "## Hey @martek",
      "",
      "- Review with **@zygfryd**",
      "- Email user@example.com",
      "- Inline `@not_a_mention`",
      "",
      "```ts",
      "// @also_not_a_mention",
      "const x = 1;",
      "```",
    ].join("\n");

    const html = render(md);
    expect(html).toContain("bg-blue-500/15 px-1 py-0.5 font-medium text-blue-300\">@martek</span>");
    expect(html).toContain("bg-blue-500/15 px-1 py-0.5 font-medium text-blue-300\">@zygfryd</span>");
    expect(html).not.toContain(">@example</span>");
    expect(html).not.toContain(">@not_a_mention</span>");
    expect(html).not.toContain(">@also_not_a_mention</span>");
    expect(html).toContain("user@example.com");
    // Fenced code block preserves language label and Copy button
    expect(html).toContain("<span class=\"font-mono\">ts</span>");
    expect(html).toContain("<span>Copy</span>");
  });

  it("renders safe HTTP/HTTPS Markdown links and neutralizes unsafe protocols and raw HTML", () => {
    expect(sanitizeHttpUrl("https://github.com/parsablelabs/relaypod/issues/27")).toBe(
      "https://github.com/parsablelabs/relaypod/issues/27",
    );
    expect(sanitizeHttpUrl("http://localhost:5173/test")).toBe("http://localhost:5173/test");
    expect(sanitizeHttpUrl("javascript:alert(1)")).toBeNull();
    expect(sanitizeHttpUrl("data:text/html,<script>alert(1)</script>")).toBeNull();
    expect(sanitizeHttpUrl("vbscript:msgbox(1)")).toBeNull();
    expect(sanitizeHttpUrl("file:///etc/passwd")).toBeNull();

    const md = [
      "See [RelayPod **#27**](https://github.com/parsablelabs/relaypod/issues/27), [Wiki](https://en.wikipedia.org/wiki/Rust_(programming_language)), and [RFC](https://example.com/RFC_\\(draft\\)).",
      "Bad: [click](javascript:alert(1)) and [data](data:text/html,hi).",
      "Raw HTML: <script>alert(1)</script> <img src=x onerror=alert(1)> <a href=\"javascript:void(0)\">nope</a>",
    ].join("\n");

    const html = render(md);
    expect(html).toContain(
      "href=\"https://github.com/parsablelabs/relaypod/issues/27\" target=\"_blank\" rel=\"noopener noreferrer\"",
    );
    expect(html).toContain(
      "href=\"https://en.wikipedia.org/wiki/Rust_(programming_language)\" target=\"_blank\" rel=\"noopener noreferrer\"",
    );
    expect(html).toContain(
      "href=\"https://example.com/RFC_(draft)\" target=\"_blank\" rel=\"noopener noreferrer\"",
    );
    expect(html).not.toContain("href=\"javascript:");
    expect(html).not.toContain("javascript:alert(1)");
    expect(html).not.toContain("data:text/html");
    expect(html).not.toContain("<script>");
    expect(html).not.toContain("<img ");
    expect(html).toContain("&lt;script&gt;alert(1)&lt;/script&gt;");
    expect(html).toContain("&lt;img src=x onerror=alert(1)&gt;");
    expect(html).toContain("&lt;a href=&quot;javascript:void(0)&quot;&gt;nope&lt;/a&gt;");
    expect(html).toContain("click");
  });

  it("keeps partial/incomplete Markdown readable during streaming", () => {
    // Unclosed fenced code block still renders as a code block with copy button
    const streamingFence = "Working on it:\n\n```rust\nfn main() {\n    println!(\"hi\");";
    const blocks = parseMarkdown(streamingFence);
    expect(blocks).toHaveLength(2);
    expect(blocks[1]).toEqual({
      type: "code",
      lang: "rust",
      code: "fn main() {\n    println!(\"hi\");",
      streaming: true,
    });
    const fenceHtml = render(streamingFence);
    expect(fenceHtml).toContain("<span class=\"font-mono\">rust</span>");
    expect(fenceHtml).toContain("<span>Copy</span>");
    expect(fenceHtml).toContain("fn main()");

    // Unclosed inline syntax stays literal and readable without corrupting surrounding text
    const streamingInline =
      "Checking **bold in progress and *italic* plus `open code and [docs](https://example.co";
    const inlineHtml = render(streamingInline);
    expect(inlineHtml).toContain("**bold in progress and ");
    expect(inlineHtml).toContain("<em class=\"italic\">italic</em>");
    expect(inlineHtml).toContain("`open code and [docs](https://example.co");
    expect(inlineHtml).not.toContain("<a ");

    // Incomplete heading prefix and table header before delimiter stay plain text
    const partialBlocks = render("## \n\n| Col A | Col B |");
    expect(partialBlocks).not.toContain("<h2");
    expect(partialBlocks).not.toContain("<table");
    expect(partialBlocks).toContain("| Col A | Col B |");
  });
});
