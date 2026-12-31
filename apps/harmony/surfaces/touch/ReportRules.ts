// What a viewer says went wrong with what is playing: the website's four kinds, its words for them,
// the codes the server keeps and its line of detail (`apps/web/src/surfaces/report.rs`).
//
// A `.ts` file so it can be run by the tests and read by `ReportSheet.ets` alike.

export interface TroubleKind {
  code: string;
  label: string;
}

export const TROUBLE_KINDS: TroubleKind[] = [
  { code: 'viewer_playback', label: 'settings.playback' },
  { code: 'viewer_audio', label: 'player.audio' },
  { code: 'viewer_subtitles', label: 'player.subtitles' },
  { code: 'viewer_other', label: 'player.other' },
];

export const REPORT_HEADING: string = 'report.problem';
export const REPORT_SENT: string = 'report.sent';

export interface ReportedEpisode {
  season: number;
  episode: number;
}

/** What the player knows at that moment. It names no profile and no account. */
export function reportDetail(title: string, episode: ReportedEpisode | undefined, atMs: number, state: string): string {
  const of = episode === undefined ? '' : ` episode=${episode.season}x${episode.episode}`;
  return `title=${title}${of} at_ms=${Math.max(0, Math.round(atMs))} state=${state}`;
}

/** The server keeps reports from members only, and the flag waits for its own words. */
export function reportOffered(profiles: number, words: Record<string, string>): boolean {
  return profiles > 0 && (words[REPORT_HEADING] ?? '').length > 0 && (words[REPORT_SENT] ?? '').length > 0;
}
