interface ThreadViewport {
  readonly top: number;
  readonly clientHeight: number;
  readonly scrollHeight: number;
  readonly scrollTop: number;
}

export function activeMessageIndex(
  messageCount: number,
  bottomAt: (index: number) => number,
  { top, clientHeight, scrollHeight, scrollTop }: ThreadViewport,
): number {
  if (messageCount === 0) return -1;
  if (scrollTop <= 0 || scrollHeight <= clientHeight) return 0;

  const maxScroll = scrollHeight - clientHeight;
  // The height measurements are rounded, but scrollTop can be fractional.
  if (maxScroll - scrollTop <= 1) return messageCount - 1;

  const anchor = top + (scrollTop / maxScroll) * clientHeight;
  let first = 0;
  let last = messageCount - 1;
  // Message bottoms are ordered vertically. Find the first one below the anchor.
  while (first < last) {
    const middle = Math.floor((first + last) / 2);
    if (bottomAt(middle) <= anchor) first = middle + 1;
    else last = middle;
  }
  return first;
}

interface VerticalBounds {
  readonly top: number;
  readonly bottom: number;
}

export function railScrollOffset(rail: VerticalBounds, marker: VerticalBounds): number {
  if (marker.top < rail.top) return Math.floor(marker.top - rail.top);
  if (marker.bottom > rail.bottom) return Math.ceil(marker.bottom - rail.bottom);
  return 0;
}
