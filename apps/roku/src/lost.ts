// What a screen with no answer says, and the hole underneath it.
//
// A MIRROR of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/app/Lost.kt:80-86`, which is
// four days old and was written for a measured defect: on 2026-11-13 a signed-in television whose
// server had gone drew 9 nodes, 0 focusable and 0 words, held across 8 probes and across a
// force-stop and cold start (`Lost.kt:39-42`). There was no number to be too long or too short,
// because nothing was ever drawn.
//
// **This family had the same hole, closed on 2026-12-30 by `built-in.ts`, and has one more of its
// own.** Every other word this app draws arrives from `GET /v1/strings/{lang}`. The hole Roku adds is
// at the other end of the run: this family has no address screen (`src/door.ts`), so a device that
// was never handed an address has no server to name either, and `src/host.ts` leaves `refused`
// holding the address it would not take.
//
// So the rule this file carries is the one `Lost.kt:114-115` found: the address is the one thing
// on the screen that did not have to be fetched to be known, and with no strings it is the whole
// of what a person is handed. It is therefore last and never missing, which is also what keeps
// the sentence from being empty - an empty sentence leaves the only focusable node on the screen
// unnamed.

import { BUILT_IN_WORDS } from "./built-in";
import { KEY, say, sayBoth } from "./words";

/**
 * The words this screen reads: the ones the server sent, and until any have come the two the app
 * carries inside it, in the language last heard or English. (`Lost.kt`, `offlineWords`)
 */
export function lostWords(words: Record<string, string>, language: string): Record<string, string> {
  const carried = BUILT_IN_WORDS[language] ?? BUILT_IN_WORDS[language.slice(0, 2)] ?? BUILT_IN_WORDS["en"] ?? {};
  return { ...carried, ...words };
}

/**
 * What the remote is on, said when the screen opens and again whenever it changes.
 *
 * Never the empty string as long as there is an address, which is the point of the order.
 * (`Lost.kt:83-86`)
 */
export function lostSays(words: Record<string, string>, server: string): string {
  return sayBoth(sayBoth(say(words, KEY.errorNoServer), tryAgainWord(words)), server);
}

/**
 * The word on the one control this screen has, or nothing.
 *
 * Nothing is drawn rather than an empty shape when the word has not arrived, which is the rule
 * `parts/Pill.kt` states from the other end - a pill with no word draws nothing rather than an
 * empty white shape - but the control itself stays, because this screen exists for the case where
 * the words did not arrive. (`Lost.kt:123-126`)
 */
export function tryAgainWord(words: Record<string, string>): string {
  return say(words, KEY.sayTryAgain) || say(words, KEY.problemRetry);
}

/**
 * The sentence above the address, or nothing. Separate from [lostSays] because one is read aloud
 * and the other is drawn: a screen reader is handed the whole thing, and the page draws only the
 * parts it has. (`Lost.kt:105-113`)
 */
export function lostTrouble(words: Record<string, string>): string {
  return say(words, KEY.errorNoServer);
}
