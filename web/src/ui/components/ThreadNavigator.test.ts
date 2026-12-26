import { createElement, createRef } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { Message } from "../../api/index.js";
import { ThreadNavigator } from "./ThreadNavigator.js";
import { activeMessageIndex, railScrollOffset } from "./threadNavigatorPosition.js";

describe("activeMessageIndex", () => {
  const viewport = { top: 40, clientHeight: 300, scrollHeight: 600 };
  const messageBottoms = [90, 160, 260, 390, 510, 625];

  function indexAt(scrollTop: number) {
    return activeMessageIndex(
      messageBottoms.length,
      (index) => messageBottoms[index]! - scrollTop,
      { ...viewport, scrollTop },
    );
  }

  it("selects the first and last messages even when they are short and near an edge", () => {
    expect(indexAt(0)).toBe(0);
    expect(indexAt(300)).toBe(5);
    expect(indexAt(299.5)).toBe(5);
  });

  it("selects messages using their positions and the fraction scrolled", () => {
    expect(indexAt(35)).toBe(1);
    expect(indexAt(150)).toBe(3);
    expect(indexAt(225)).toBe(4);
  });

  it("handles empty, single-message, and non-scrollable threads", () => {
    expect(activeMessageIndex(0, () => 0, { ...viewport, scrollTop: 0 })).toBe(-1);
    expect(activeMessageIndex(1, () => 625, { ...viewport, scrollTop: 150 })).toBe(0);
    expect(activeMessageIndex(2, () => 150, { ...viewport, scrollHeight: 300, scrollTop: 0 })).toBe(0);
  });
});

describe("railScrollOffset", () => {
  it("scrolls only enough to reveal a marker above or below the rail", () => {
    const rail = { top: 40, bottom: 140 };
    expect(railScrollOffset(rail, { top: 35, bottom: 59 })).toBe(-5);
    expect(railScrollOffset(rail, { top: 128, bottom: 152 })).toBe(12);
    expect(railScrollOffset(rail, { top: 116.25, bottom: 140.25 })).toBe(1);
    expect(railScrollOffset(rail, { top: 116, bottom: 140 })).toBe(0);
  });
});

describe("ThreadNavigator", () => {
  it("renders human and agent markers in thread order and marks the jump target current", () => {
    const human: Message = {
      id: "root",
      channel_id: "channel",
      parent_id: null,
      author_id: "person",
      author_handle: "reader",
      author_kind: "human",
      created_at: 1,
      body: "Hello",
      reply_count: 1,
    };
    const agent: Message = {
      ...human,
      id: "reply",
      parent_id: human.id,
      author_id: "agent",
      author_handle: "worker",
      author_kind: "agent",
      reply_count: 0,
    };
    const html = renderToStaticMarkup(createElement(ThreadNavigator, {
      messages: [human, agent],
      navigatedMessageId: agent.id,
      scrollRef: createRef<HTMLDivElement>(),
      onScroll: () => {},
      onScrollInput: () => {},
      onNavigate: () => {},
      children: null,
    }));

    const markers = html.match(/<button\b.*?<\/button>/g);
    expect(markers).toHaveLength(2);
    expect(markers?.[0]).toContain('aria-label="Message 1 of 2 by @reader (human)"');
    expect(markers?.[0]).toContain("bg-teal-300");
    expect(markers?.[0]).not.toContain("aria-current");
    expect(markers?.[1]).toContain('aria-label="Message 2 of 2 by @worker (agent)"');
    expect(markers?.[1]).toContain("bg-violet-400");
    expect(markers?.[1]).toContain('aria-current="location"');
  });
});
