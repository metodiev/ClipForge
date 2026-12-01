import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { listEntries } from "../lib/backend";
import { EMPTY_FEED, mergePage, removeEntry as removeFromFeed, upsertEntry, type FeedState } from "../lib/feed";
import type { ClipboardEntry } from "../lib/types";
import { buildQuery, viewKey, type View } from "../lib/view";

interface UseEntryFeedOptions {
  view: View;
  search: string;
  enabled: boolean;
  /** Bumping this value reloads the first page (used by capture events). */
  refreshToken: number;
}

export interface EntryFeed {
  entries: ClipboardEntry[];
  loading: boolean;
  loadingMore: boolean;
  hasMore: boolean;
  error: string | null;
  refresh: () => void;
  loadMore: () => void;
  replace: (entry: ClipboardEntry) => void;
  remove: (id: number) => void;
  retain: (keep: (entry: ClipboardEntry) => boolean) => void;
}

/**
 * Page-infinite feed with debounced search, view filters and live refresh.
 *
 * Requests are tagged with a token so a slow response for a previous view can
 * never overwrite the current one (the classic stale-search bug).
 */
export function useEntryFeed({
  view,
  search,
  enabled,
  refreshToken,
}: UseEntryFeedOptions): EntryFeed {
  const [debounced, setDebounced] = useState(search);
  const [feed, setFeed] = useState<FeedState>(EMPTY_FEED);
  const [loading, setLoading] = useState(false);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [localRefresh, setLocalRefresh] = useState(0);
  const requestToken = useRef(0);
  const cursor = useRef(feed.cursor);
  cursor.current = feed.cursor;

  useEffect(() => {
    const timer = window.setTimeout(() => setDebounced(search), 150);
    return () => window.clearTimeout(timer);
  }, [search]);

  const key = viewKey(view);
  // The query object is rebuilt per attempt so a stale closure cannot reuse an
  // old cursor; `buildQuery` is cheap and pure.
  const firstPageQuery = useMemo(() => buildQuery(view, debounced), [key, debounced]);

  useEffect(() => {
    if (!enabled) {
      setFeed(EMPTY_FEED);
      setLoading(false);
      setError(null);
      return;
    }
    const token = ++requestToken.current;
    setLoading(true);
    setError(null);
    listEntries(firstPageQuery)
      .then((page) => {
        if (token !== requestToken.current) return;
        setFeed(mergePage(EMPTY_FEED, page));
      })
      .catch((cause: unknown) => {
        if (token !== requestToken.current) return;
        setError(cause instanceof Error ? cause.message : String(cause));
        setFeed(EMPTY_FEED);
      })
      .finally(() => {
        if (token === requestToken.current) setLoading(false);
      });
  }, [enabled, firstPageQuery, refreshToken, localRefresh]);

  const loadMore = useCallback(() => {
    const activeCursor = cursor.current;
    if (!enabled || loadingMore || !activeCursor) return;
    const token = requestToken.current;
    setLoadingMore(true);
    listEntries(buildQuery(view, debounced, activeCursor))
      .then((page) => {
        // Discard if the view or search changed while paging.
        if (token !== requestToken.current) return;
        setFeed((current) => mergePage(current, page));
      })
      .catch((cause: unknown) =>
        setError(cause instanceof Error ? cause.message : String(cause)),
      )
      .finally(() => setLoadingMore(false));
  }, [enabled, loadingMore, view, debounced]);

  const replace = useCallback((entry: ClipboardEntry) => {
    setFeed((current) => ({ ...current, entries: upsertEntry(current.entries, entry) }));
  }, []);

  const remove = useCallback((id: number) => {
    setFeed((current) => ({ ...current, entries: removeFromFeed(current.entries, id) }));
  }, []);

  const retain = useCallback((keep: (entry: ClipboardEntry) => boolean) => {
    setFeed((current) => ({ ...current, entries: current.entries.filter(keep) }));
  }, []);

  const refresh = useCallback(() => setLocalRefresh((value) => value + 1), []);

  return {
    entries: feed.entries,
    loading,
    loadingMore,
    hasMore: feed.cursor !== null,
    error,
    refresh,
    loadMore,
    replace,
    remove,
    retain,
  };
}
