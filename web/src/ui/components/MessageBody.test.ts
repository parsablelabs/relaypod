import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  copyCodeText,
  createExternalLinkHandlers,
  MessageBody,
  sanitizeHttpUrl,
  splitTrailingPlainUrlPunctuation,
} from "./MessageBody.js";

function render(body: string): string {
  return renderToStaticMarkup(React.createElement(MessageBody, { body }));
}

describe("MessageBody Markdown rendering", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("preserves plain text readability, single line breaks, extra blank lines, and multiline bold", () => {
    const singleGap = render("First line\nSecond line\n\nSecond paragraph");
    expect(singleGap).toContain("<p class=\"whitespace-pre-wrap\">First line<br/>");
    expect(singleGap).toContain("Second line</p>");
    expect(singleGap).toContain("<p class=\"whitespace-pre-wrap\">Second paragraph</p>");
    expect(singleGap).not.toContain("data-blank-lines");

    const oneBlank = render("alpha\n\nomega");
    const threeBlanks = render("alpha\n\n\n\nomega");
    expect(oneBlank).not.toContain("data-blank-lines");
    expect(threeBlanks).toContain("data-blank-lines=\"2\"");
    expect(threeBlanks).not.toEqual(oneBlank);

    const multilineBold = render("**Line 1\nLine 2**");
    expect(multilineBold).toContain("<strong class=\"font-semibold text-zinc-100\">Line 1<br/>");
    expect(multilineBold).toContain("Line 2</strong>");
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
    expect(html).toContain("text-align:left");
    expect(html).toContain("text-align:center");
    expect(html).toContain("text-align:right");
    expect(html).toContain("<code ");
    expect(html).toContain("parser</code>");
    expect(html).toContain("a|b");
    expect(html).toContain("<em ");
    expect(html).toContain("wip</em>");
    expect(html).toContain("<h2 ");
    expect(html).toContain("Summary | details | tail</h2>");
  });

  it("renders fenced and same-line triple-backtick code blocks with Copy action and preserved payload", () => {
    const writeText = vi.fn(() => Promise.resolve());
    vi.stubGlobal("navigator", { clipboard: { writeText } });

    const html = render("```sh\necho ok\n```");
    expect(html).toContain("<span class=\"font-mono\">sh</span>");
    expect(html).toContain("<span>Copy</span>");
    expect(html).toContain("<code>echo ok\n</code>");
    copyCodeText("echo ok\n");
    expect(writeText).toHaveBeenCalledWith("echo ok\n");

    const standaloneHtml = render("```echo ok```");
    expect(standaloneHtml).toContain("<span>Copy</span>");
    expect(standaloneHtml).toContain("<code>echo ok</code>");

    const proseHtml = render("Run ```echo ok``` to continue.");
    expect(proseHtml).toContain("<p class=\"whitespace-pre-wrap\">Run</p>");
    expect(proseHtml).toContain("<span>Copy</span>");
    expect(proseHtml).toContain("<code>echo ok</code>");
    expect(proseHtml).toContain("<p class=\"whitespace-pre-wrap\">to continue.</p>");

    // Quoted tilde fence containing a literal triple-backtick example stays one quoted CodeBlock
    const quotedFenceHtml = render(["> ~~~text", "> literal ```example```", "> ~~~"].join("\n"));
    expect(quotedFenceHtml.match(/<span>Copy<\/span>/g)).toHaveLength(1);
    expect(quotedFenceHtml).toContain("<blockquote ");
    expect(quotedFenceHtml).toContain("<span class=\"font-mono\">text</span>");
    expect(quotedFenceHtml).toContain("<code>literal ```example```\n</code>");
  });

  it("preserves single-parse Markdown structures across extra blank lines (lists and reference links)", () => {
    const looseListHtml = render("1. First\n\n\n1. Second");
    expect(looseListHtml.match(/<ol /g)).toHaveLength(1);
    expect(looseListHtml).toContain("First");
    expect(looseListHtml).toContain("Second");

    const refLinkHtml = render("[Docs][ref]\n\n\n[ref]: https://example.com/docs");
    expect(refLinkHtml).toContain(
      "href=\"https://example.com/docs\" target=\"_blank\" rel=\"noopener noreferrer\"",
    );
    expect(refLinkHtml).toContain(">Docs</a>");
    expect(refLinkHtml).not.toContain("data-blank-lines");
  });

  it("renders inline formatting: bold, italic, bold+italic, strikethrough, inline code, escapes", () => {
    const html = render(
      "**bold** _italic_ ***both*** **bold *inner*** ~~old~~ `` code with `tick` `` \\*literal\\*",
    );
    expect(html).toContain("<strong class=\"font-semibold text-zinc-100\">bold</strong>");
    expect(html).toContain("<em class=\"italic\">italic</em>");
    expect(html).toContain("both");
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
    expect(html).not.toContain("mailto:");
    expect(html).toContain("<span class=\"font-mono\">ts</span>");
    expect(html).toContain("<span>Copy</span>");
  });

  it("renders safe HTTP/HTTPS Markdown links, decodes escaped URLs, and neutralizes unsafe protocols and raw HTML", () => {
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
    const streamingFence = "Working on it:\n\n```rust\nfn main() {\n    println!(\"hi\");";
    const fenceHtml = render(streamingFence);
    expect(fenceHtml).toContain("<span class=\"font-mono\">rust</span>");
    expect(fenceHtml).toContain("<span>Copy</span>");
    expect(fenceHtml).toContain("fn main()");

    const streamingInline =
      "Checking **bold in progress and *italic* plus `open code and [docs](https://example.co";
    const inlineHtml = render(streamingInline);
    expect(inlineHtml).toContain("**bold in progress and ");
    expect(inlineHtml).toContain("<em class=\"italic\">italic</em>");
    expect(inlineHtml).toContain("`open code and [docs](https://example.co");
    expect(inlineHtml).not.toContain("<a ");

    const partialTable = render("| Col A | Col B |");
    expect(partialTable).not.toContain("<table");
    expect(partialTable).toContain("| Col A | Col B |");
  });

  it("autolinks plain http/https and www. URLs while keeping trailing punctuation outside", () => {
    const md = [
      "Visit https://github.com/parsablelabs/relaypod/issues/26.",
      "Also check (http://example.com/a(b)), https://example.com/q?x=1&y=2; and https://example.com/done!",
      "Read \u201chttps://example.com/path\u201d. Also \u201chttps://example.com/period.\u201d and \u2018https://example.com/single\u2019.",
      "Wrapped {https://example.com/curly}, \u00abhttps://example.com/guillemet\u00bb, https://example.com/cjk\u3002 and https://example.com/api/{id}.",
      "Bare www.example.com, [www.example.com], and \u201cwww.example.com/docs\u201d. are clickable, as is [www.example.com](https://www.example.com).",
      "Profile https://example.com/@martek/post stays a clean link.",
    ].join("\n");

    const html = render(md);
    expect(html).toContain(
      "href=\"https://github.com/parsablelabs/relaypod/issues/26\" target=\"_blank\" rel=\"noopener noreferrer\"",
    );
    expect(html).toContain(">https://github.com/parsablelabs/relaypod/issues/26</a>.");
    expect(html).toContain(
      "href=\"http://example.com/a(b)\" target=\"_blank\" rel=\"noopener noreferrer\"",
    );
    expect(html).toContain(">http://example.com/a(b)</a>),");
    expect(html).toContain(
      "href=\"https://example.com/q?x=1&amp;y=2\" target=\"_blank\" rel=\"noopener noreferrer\"",
    );
    expect(html).toContain(">https://example.com/q?x=1&amp;y=2</a>;");
    expect(html).toContain(">https://example.com/done</a>!");

    // Typographic & adjacent non-ASCII punctuation stays outside plain URL links
    expect(html).toContain(
      "href=\"https://example.com/path\" target=\"_blank\" rel=\"noopener noreferrer\"",
    );
    expect(html).toContain(">https://example.com/path</a>\u201d.");
    expect(html).not.toContain("%E2%80%9D");
    expect(html).toContain(
      "href=\"https://example.com/period\" target=\"_blank\" rel=\"noopener noreferrer\"",
    );
    expect(html).toContain(">https://example.com/period</a>.\u201d");
    expect(html).toContain(
      "href=\"https://example.com/single\" target=\"_blank\" rel=\"noopener noreferrer\"",
    );
    expect(html).toContain(">https://example.com/single</a>\u2019.");
    expect(html).toContain(">https://example.com/curly</a>},");
    expect(html).toContain(">https://example.com/guillemet</a>\u00bb,");
    expect(html).toContain(">https://example.com/cjk</a>\u3002");
    expect(html).toContain(">https://example.com/api/{id}</a>.");

    // GFM www. autolinks and explicit Markdown links are clickable with punctuation outside
    expect(html).toContain(
      "href=\"http://www.example.com/\" target=\"_blank\" rel=\"noopener noreferrer\"",
    );
    expect(html).toContain(
      "href=\"http://www.example.com/docs\" target=\"_blank\" rel=\"noopener noreferrer\"",
    );
    expect(html).toContain(">www.example.com/docs</a>\u201d.");
    expect(html).toContain(
      "href=\"https://www.example.com/\" target=\"_blank\" rel=\"noopener noreferrer\"",
    );
    expect(html.match(/>www\.example\.com<\/a>/g)).toHaveLength(3);

    expect(html).toContain(
      "href=\"https://example.com/@martek/post\" target=\"_blank\" rel=\"noopener noreferrer\"",
    );
    expect(html).toContain(">https://example.com/@martek/post</a>");
    expect(html).not.toContain(">@martek</span>");
    expect(html).toContain("focus-visible:ring-2");
  });

  it("handles long trailing punctuation and bracket suffixes in linear time", () => {
    const ellipses = "\u2026".repeat(8000);
    const parens = ")".repeat(8000);

    const splitEllipses = splitTrailingPlainUrlPunctuation(
      `https://example.com/path${ellipses}`,
    );
    expect(splitEllipses.url).toBe("https://example.com/path");
    expect(splitEllipses.trailing).toBe(ellipses);

    const splitParens = splitTrailingPlainUrlPunctuation(
      `https://example.com/a(b)${parens}`,
    );
    expect(splitParens.url).toBe("https://example.com/a(b)");
    expect(splitParens.trailing).toBe(parens);

    const start = performance.now();
    const html = render(`See https://example.com/path${ellipses}`);
    const elapsedMs = performance.now() - start;

    expect(html).toContain(
      "href=\"https://example.com/path\" target=\"_blank\" rel=\"noopener noreferrer\"",
    );
    expect(html).toContain(`>https://example.com/path</a>${ellipses}`);
    expect(elapsedMs).toBeLessThan(150);
  });

  it("routes link activation to host opener on desktop and preserves native browser tab navigation on web", () => {
    const url = "https://github.com/parsablelabs/relaypod/issues/26";

    // Desktop: preventDefault + stopPropagation + invoke opener
    const opener = vi.fn();
    const desktopHandlers = createExternalLinkHandlers(url, opener);
    const clickEvent = { preventDefault: vi.fn(), stopPropagation: vi.fn() };
    desktopHandlers.onClick(clickEvent);
    expect(clickEvent.stopPropagation).toHaveBeenCalledTimes(1);
    expect(clickEvent.preventDefault).toHaveBeenCalledTimes(1);
    expect(opener).toHaveBeenCalledWith(url);

    // Desktop middle-click opens via host opener; right-click (button 2) is ignored
    const middleClick = { button: 1, preventDefault: vi.fn(), stopPropagation: vi.fn() };
    desktopHandlers.onAuxClick(middleClick);
    expect(middleClick.preventDefault).toHaveBeenCalledTimes(1);
    expect(opener).toHaveBeenCalledTimes(2);

    const rightClick = { button: 2, preventDefault: vi.fn(), stopPropagation: vi.fn() };
    desktopHandlers.onAuxClick(rightClick);
    expect(rightClick.preventDefault).not.toHaveBeenCalled();
    expect(opener).toHaveBeenCalledTimes(2);

    // Web (opener === null): stopPropagation only, let native <a target="_blank"> handle it
    const webHandlers = createExternalLinkHandlers(url, null);
    const webClick = { preventDefault: vi.fn(), stopPropagation: vi.fn() };
    webHandlers.onClick(webClick);
    expect(webClick.stopPropagation).toHaveBeenCalledTimes(1);
    expect(webClick.preventDefault).not.toHaveBeenCalled();
  });
});
