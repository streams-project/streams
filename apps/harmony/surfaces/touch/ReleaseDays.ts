/** The day a server means by `2027-01-14`, or null for one the calendar does not hold. */
export function dayOf(day: string): Date | null {
  const parts = day.split('-');
  if (parts.length !== 3) {
    return null;
  }
  const month = Number.parseInt(parts[1]) - 1;
  const at = new Date(Date.UTC(Number.parseInt(parts[0]), month, Number.parseInt(parts[2])));
  return Number.isNaN(at.getTime()) || at.toISOString().slice(0, 10) !== day ? null : at;
}

/** Clamp the cutoff to the last day of the destination month, including leap years. */
export function needsYear(release: Date, today: Date): boolean {
  const year = today.getUTCFullYear();
  const month = today.getUTCMonth() + 11;
  const last = new Date(Date.UTC(year, month + 1, 0)).getUTCDate();
  return release.getTime() > Date.UTC(year, month, Math.min(today.getUTCDate(), last));
}
