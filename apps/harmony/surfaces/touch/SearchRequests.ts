type SearchReply = (status: number, body: ArrayBuffer) => void;
type Ask = (path: string, reply: SearchReply) => void;

export const SEARCH_RECOMMENDATIONS_PATH = '/v1/screens/search';

export type RecommendationStatus = 'ready' | 'unavailable' | 'failed';

/** Each edit owns its response. Typing, clearing or leaving invalidates older replies. */
export class SearchRequests {
  private generation = 0;

  invalidate(): void {
    this.generation++;
  }

  send(ask: Ask, path: string, reply: SearchReply): void {
    const generation = this.generation;
    ask(path, (status, body) => {
      if (generation === this.generation) {
        reply(status, body);
      }
    });
  }
}

/** A server without `/v1/screens/search` answers 404; omit recommendations without falling back to Home. */
export function recommendStatus(status: number, hasScreen: boolean): RecommendationStatus {
  if (status === 404) {
    return 'unavailable';
  }
  if (status >= 200 && status <= 299 && hasScreen) {
    return 'ready';
  }
  return 'failed';
}

/** Prefer the server's `recommended` section; otherwise take the first section. */
export function pickRecommendedIndex(sectionIds: string[]): number {
  const named = sectionIds.indexOf('recommended');
  if (named >= 0) {
    return named;
  }
  return sectionIds.length > 0 ? 0 : -1;
}

/** Keep the server's exact tile order while deduplicating repeated title keys. */
export function dedupeOrder(keys: string[]): number[] {
  const seen = new Set<string>();
  const kept: number[] = [];
  for (let i = 0; i < keys.length; i++) {
    const key = keys[i];
    if (!seen.has(key)) {
      seen.add(key);
      kept.push(i);
    }
  }
  return kept;
}

/** Keep the server-written section title when present. */
export function recommendationTitle(serverTitle: string | undefined, fallback: string): string {
  const trimmed = serverTitle === undefined ? '' : serverTitle.trim();
  return trimmed.length > 0 ? trimmed : fallback;
}
