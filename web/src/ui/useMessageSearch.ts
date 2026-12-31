import { useCallback, useEffect, useRef, useState } from "react";
import type { SearchHit, SearchMessagesInput } from "../api/index.js";
import {
  createMessageSearchController,
  type MessageSearchController,
  type MessageSearchSnapshot,
} from "./search.js";

export interface MessageSearchState extends MessageSearchSnapshot {
  readonly open: () => void;
  readonly close: () => void;
  readonly setQuery: (query: string) => void;
  readonly submitNow: () => void;
}

interface UseMessageSearchOptions {
  readonly workspaceId: string | undefined;
  readonly searchMessages: (
    input: SearchMessagesInput,
  ) => Promise<ReadonlyArray<SearchHit>>;
}

export function useMessageSearch({
  workspaceId,
  searchMessages,
}: UseMessageSearchOptions): MessageSearchState {
  const controllerRef = useRef<MessageSearchController | null>(null);
  if (!controllerRef.current) {
    controllerRef.current = createMessageSearchController(searchMessages);
  }
  const controller = controllerRef.current;

  const [snapshot, setSnapshot] = useState<MessageSearchSnapshot>(() =>
    controller.getSnapshot(),
  );

  useEffect(() => {
    controller.setSearchMessages(searchMessages);
  }, [controller, searchMessages]);

  useEffect(() => {
    setSnapshot(controller.getSnapshot());
    return controller.subscribe(setSnapshot);
  }, [controller]);

  // Share the same reset path for workspace changes and explicit close,
  // and cancel pending work on unmount.
  useEffect(() => {
    controller.reset();
    return () => {
      controller.reset();
    };
  }, [controller, workspaceId]);

  const open = useCallback(() => controller.open(), [controller]);
  const close = useCallback(() => controller.reset(), [controller]);
  const setQuery = useCallback(
    (next: string) => controller.setQuery(next),
    [controller],
  );
  const submitNow = useCallback(() => controller.submitNow(), [controller]);

  return {
    ...snapshot,
    open,
    close,
    setQuery,
    submitNow,
  };
}
