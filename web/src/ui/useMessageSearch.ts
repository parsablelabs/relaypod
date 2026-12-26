import { useCallback, useEffect, useRef, useState } from "react";
import type { SearchHit, SearchMessagesInput } from "../api/index.js";
import { createSearchRequestTracker } from "./search.js";

const SEARCH_DEBOUNCE_MS = 200;
const SEARCH_RESULT_LIMIT = 50;

export interface MessageSearchState {
  readonly isOpen: boolean;
  readonly query: string;
  readonly executedQuery: string;
  readonly hits: ReadonlyArray<SearchHit>;
  readonly isLoading: boolean;
  readonly error: string | null;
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
  const [isOpen, setIsOpen] = useState(false);
  const [query, setQueryState] = useState("");
  const [executedQuery, setExecutedQuery] = useState("");
  const [hits, setHits] = useState<ReadonlyArray<SearchHit>>([]);
  const [isLoading, setIsLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const trackerRef = useRef(createSearchRequestTracker());
  const debounceTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const clearPendingTimer = useCallback(() => {
    if (debounceTimerRef.current !== null) {
      clearTimeout(debounceTimerRef.current);
      debounceTimerRef.current = null;
    }
  }, []);

  const runSearch = useCallback(
    async (rawQuery: string) => {
      const trimmed = rawQuery.trim();
      const seq = trackerRef.current.next();

      if (trimmed.length === 0) {
        setHits([]);
        setExecutedQuery("");
        setIsLoading(false);
        setError(null);
        return;
      }

      setIsLoading(true);
      setError(null);

      try {
        const results = await searchMessages({
          query: trimmed,
          include_archived: false,
          limit: SEARCH_RESULT_LIMIT,
        });
        if (!trackerRef.current.isCurrent(seq)) return;
        setHits(results);
        setExecutedQuery(trimmed);
        setIsLoading(false);
      } catch (err) {
        if (!trackerRef.current.isCurrent(seq)) return;
        setError(err instanceof Error ? err.message : "Search failed");
        setIsLoading(false);
      }
    },
    [searchMessages],
  );

  // Reset search mode cleanly when switching or disconnecting workspaces.
  useEffect(() => {
    clearPendingTimer();
    trackerRef.current.invalidate();
    setIsOpen(false);
    setQueryState("");
    setExecutedQuery("");
    setHits([]);
    setIsLoading(false);
    setError(null);
  }, [workspaceId, clearPendingTimer]);

  // Debounce queries while search mode is open.
  useEffect(() => {
    clearPendingTimer();
    if (!isOpen) return;

    const trimmed = query.trim();
    if (trimmed.length === 0) {
      trackerRef.current.invalidate();
      setHits([]);
      setExecutedQuery("");
      setIsLoading(false);
      setError(null);
      return;
    }

    setIsLoading(true);
    debounceTimerRef.current = setTimeout(() => {
      debounceTimerRef.current = null;
      void runSearch(trimmed);
    }, SEARCH_DEBOUNCE_MS);

    return clearPendingTimer;
  }, [isOpen, query, runSearch, clearPendingTimer]);

  const open = useCallback(() => {
    setIsOpen(true);
  }, []);

  const close = useCallback(() => {
    clearPendingTimer();
    trackerRef.current.invalidate();
    setIsOpen(false);
    setQueryState("");
    setExecutedQuery("");
    setHits([]);
    setIsLoading(false);
    setError(null);
  }, [clearPendingTimer]);

  const setQuery = useCallback((next: string) => {
    setQueryState(next);
  }, []);

  const submitNow = useCallback(() => {
    clearPendingTimer();
    void runSearch(query);
  }, [clearPendingTimer, query, runSearch]);

  return {
    isOpen,
    query,
    executedQuery,
    hits,
    isLoading,
    error,
    open,
    close,
    setQuery,
    submitNow,
  };
}
