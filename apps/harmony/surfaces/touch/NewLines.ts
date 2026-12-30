// The lines of New & Popular and whose pill is lit, as plain rules with no screen in them, so they
// are tested as they stand (`test/new_lines_test.mjs`). They are the rules of
// `apps/android/surfaces/phone/src/main/kotlin/streams/phone/browse/NewPopular.kt`.

/** A section as these rules need it. */
export interface NewPart {
  id: string;
  titles: string[];
}

/**
 * One line of the page: the name of a section (`card` is -1), or a card by its place in the
 * section's own list.
 */
export class NewLine {
  readonly key: string;
  readonly part: number;
  readonly card: number;

  constructor(key: string, part: number, card: number) {
    this.key = key;
    this.part = part;
    this.card = card;
  }
}

/**
 * The page as one list, every section after the one before. The first has no name: its pill is lit
 * straight above it. A title twice in one section is one line, because two lines may not share a key.
 */
export function newLines(parts: NewPart[]): NewLine[] {
  const lines: NewLine[] = [];
  let first = true;
  for (let at = 0; at < parts.length; at++) {
    const part = parts[at];
    if (part.titles.length === 0) {
      continue;
    }
    if (!first) {
      lines.push(new NewLine(part.id, at, -1));
    }
    first = false;
    const met = new Set<string>();
    for (let card = 0; card < part.titles.length; card++) {
      if (!met.has(part.titles[card])) {
        met.add(part.titles[card]);
        lines.push(new NewLine(part.id + '|' + part.titles[card], at, card));
      }
    }
  }
  return lines;
}

/**
 * Whose pill is lit: the section the topmost line in view belongs to. At the end of the list it is
 * the last one, which may be too short ever to reach the top. -1 while there is nothing.
 */
export function litPart(lines: NewLine[], top: number, atEnd: boolean): number {
  if (lines.length === 0) {
    return -1;
  }
  if (atEnd) {
    return lines[lines.length - 1].part;
  }
  return lines[top >= 0 && top < lines.length ? top : 0].part;
}

/**
 * The picture of a pill. A chart has a flame, titles still to come a calendar, the rest a spark.
 * Read from what the section is, never from its words.
 */
export function pillArt(kind: string, id: string): string {
  if (kind === 'ranked') {
    return 'flame';
  }
  return id.includes('coming') || id.includes('wait') ? 'calendar' : 'spark';
}
