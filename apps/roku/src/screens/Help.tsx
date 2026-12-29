// Get Help and Help Centre for 16:9 television (`target === "screen" && screen === "help"`).
//
// Port of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/help/{GetHelp.kt,HelpPage.kt,HelpText.kt}`:
//   * Left action rail (`Back`, `Member`, `Device`, `Network`, `Help Centre`, `Settings`,
//     `Contact us`, `Check your network`, `Reload`, `Sign Out`) with live right detail panel.
//   * Help Centre sub-view reading `/v1/help`, `/v1/help/articles/{slug}`, and `/v1/help/policies/{id}`.
//   * Fully RTL-aware via `across` / `lineStart` and proportional modern rounded corners (`ROUND`).

import { For, Show, createMemo, createSignal, onMount } from "@roku-sdk/solid";

import { ROUTE } from "../api";
import {
  ADDRESS,
  type Account,
  type HelpArticle,
  type HelpHome,
  type HelpPolicy,
  type HelpSection,
} from "../contract";
import { decodeAccount, decodeHelpArticle, decodeHelpHome, decodeHelpPolicy } from "../decode";
import { ICON, icon } from "../icons";
import type { Word } from "../keys";
import {
  COLOUR,
  ROUND,
  SCREEN_HIGH,
  SCREEN_WIDE,
  SUB_EDGE,
  across,
  lineStart,
} from "../numbers";
import { black, white } from "../parts";
import type { Shell } from "../ports";
import { KEY, fill, say } from "../words";
import { Pill, pillWide } from "./Parts";
import { scaledFont, screenRemote } from "./remote";

type LineId =
  | "back"
  | "member"
  | "device"
  | "network"
  | "centre"
  | "settings"
  | "contact"
  | "check"
  | "reload"
  | "sign_out";

interface CentreEntry {
  kind: "article" | "policy";
  slugOrId: string;
  title: string;
  section: string;
}

const RAIL_WIDE = 480;
const RAIL_ROW_H = 68;
const RAIL_STEP = 76;
const PANEL_START = SUB_EDGE + RAIL_WIDE + 64;
const PANEL_WIDE = SCREEN_WIDE - PANEL_START - SUB_EDGE;

function flattenSections(sections: HelpSection[]): string[] {
  const out: string[] = [];
  for (const section of sections) {
    if (section.title) out.push(section.title);
    for (const block of section.blocks ?? []) {
      const lines = block.lines ?? [];
      lines.forEach((line, idx) => {
        const text = (line.runs ?? []).map((r) => r.text).join("");
        if (!text) return;
        if (block.kind === "steps") out.push(`${idx + 1}. ${text}`);
        else if (block.kind === "list") out.push(`• ${text}`);
        else out.push(text);
      });
    }
  }
  return out;
}

export function Help(props: { shell: Shell }) {
  const seen = () => props.shell.seen();
  const rtl = () => seen().rtl;
  const words = () => seen().words;
  const scale = () => words()[KEY.textScale] ?? "1";
  const brand = () => seen().brand;

  const person = createMemo(() => {
    const all = seen().profiles;
    return all.find((p) => p.id === seen().active) ?? null;
  });
  const signedIn = createMemo(() => seen().profiles.length > 0);

  const lines = createMemo<LineId[]>(() => {
    const out: LineId[] = ["back"];
    if (person()?.kids === false) out.push("member");
    out.push("device", "network", "centre");
    if (person()?.kids === false) out.push("settings");
    out.push("contact", "check", "reload");
    if (signedIn()) out.push("sign_out");
    return out;
  });

  const [at, setAt] = createSignal(1);
  const [account, setAccount] = createSignal<Account | null>(null);
  const [checked, setChecked] = createSignal<string | null>(null);
  const [askSignOut, setAskSignOut] = createSignal(false);
  const [signOutChoice, setSignOutChoice] = createSignal<0 | 1>(1);

  // Help Centre two-column sub-view state (`/v1/help` -> topics left, grouped articles/policies right)
  const [inCentre, setInCentre] = createSignal(false);
  const [helpLoading, setHelpLoading] = createSignal(false);
  const [helpHome, setHelpHome] = createSignal<HelpHome | null>(null);
  const [helpFailed, setHelpFailed] = createSignal(false);
  const [centreInRight, setCentreInRight] = createSignal(false);
  const [topicAt, setTopicAt] = createSignal(0);
  const [articleAt, setArticleAt] = createSignal(0);
  const [docTitle, setDocTitle] = createSignal<string | null>(null);
  const [docLines, setDocLines] = createSignal<string[]>([]);
  const [docScroll, setDocScroll] = createSignal(0);

  onMount(() => {
    if (person()?.kids === false) {
      props.shell.ask(ROUTE.account(), (status, body) => {
        if (status >= 200 && status <= 299) {
          try {
            setAccount(decodeAccount(body));
          } catch {
            // Keep null on malformed account payload.
          }
        }
      });
    }
  });

  const centreTopics = createMemo<{ title: string; entries: CentreEntry[] }[]>(() => {
    const home = helpHome();
    if (!home) return [];
    const out: { title: string; entries: CentreEntry[] }[] = [];
    const popular = (home.popular ?? []).map((pop) => ({
      kind: "article" as const,
      slugOrId: pop.slug,
      title: pop.title,
      section: say(words(), KEY.helpCentre),
    }));
    if (popular.length > 0) out.push({ title: say(words(), KEY.helpCentre), entries: popular });
    for (const topic of home.topics ?? []) {
      const entries: CentreEntry[] = [];
      for (const group of topic.groups ?? []) {
        for (const art of group.articles ?? []) {
          entries.push({ kind: "article", slugOrId: art.slug, title: art.title, section: topic.title });
        }
      }
      if (entries.length > 0) out.push({ title: topic.title, entries });
    }
    const policyLabel = say(words(), KEY.helpPolicies);
    const policies = (home.policies ?? []).map((pol) => ({
      kind: "policy" as const,
      slugOrId: pol.id,
      title: pol.title,
      section: policyLabel,
    }));
    if (policies.length > 0) out.push({ title: policyLabel, entries: policies });
    return out;
  });

  const centreEntries = createMemo<CentreEntry[]>(() => {
    const topics = centreTopics();
    return topics[Math.min(topicAt(), Math.max(0, topics.length - 1))]?.entries ?? [];
  });

  function openCentre(): void {
    setInCentre(true);
    setCentreInRight(false);
    setTopicAt(0);
    setArticleAt(0);
    setDocTitle(null);
    setDocLines([]);
    setDocScroll(0);
    setHelpFailed(false);
    setHelpLoading(true);
    props.shell.ask(ROUTE.help(), (status, body) => {
      setHelpLoading(false);
      if (status >= 200 && status <= 299) {
        try {
          setHelpHome(decodeHelpHome(body));
          return;
        } catch {
          // Fall through to helpFailed.
        }
      }
      setHelpFailed(true);
    });
  }

  function openEntry(entry: CentreEntry): void {
    setDocTitle(entry.title);
    setDocLines([]);
    setDocScroll(0);
    const path = entry.kind === "article" ? ROUTE.helpArticle(entry.slugOrId) : ROUTE.helpPolicy(entry.slugOrId);
    props.shell.ask(path, (status, body) => {
      if (status < 200 || status > 299) return;
      try {
        if (entry.kind === "article") {
          const art: HelpArticle = decodeHelpArticle(body);
          setDocTitle(art.title);
          setDocLines(flattenSections(art.sections ?? []));
        } else {
          const pol: HelpPolicy = decodeHelpPolicy(body);
          setDocTitle(pol.title);
          setDocLines(flattenSections(pol.sections ?? []));
        }
      } catch {
        // Leave empty lines on decode failure.
      }
    });
  }

  function runNetworkCheck(): void {
    const started = Date.now();
    props.shell.ask(ROUTE.ready(), (status) => {
      const elapsed = Math.max(1, Date.now() - started);
      if (status >= 200 && status <= 299) {
        const msg = fill(fill(say(words(), KEY.helpCheckOk), "brand", brand()), "ms", elapsed);
        setChecked(msg);
      } else {
        setChecked(fill(say(words(), KEY.helpCheckFail), "brand", brand()));
      }
    });
  }

  function lineLabel(id: LineId): string {
    const w = words();
    switch (id) {
      case "back":
        return say(w, KEY.helpBack);
      case "member":
        return say(w, KEY.helpMember);
      case "device":
        return say(w, KEY.helpDevice);
      case "network":
        return say(w, KEY.helpNetwork);
      case "centre":
        return say(w, KEY.helpCentre);
      case "settings":
        return say(w, KEY.helpSettings);
      case "contact":
        return say(w, KEY.helpContact);
      case "check":
        return say(w, KEY.helpCheck);
      case "reload":
        return fill(say(w, KEY.helpReload), "brand", brand());
      case "sign_out":
        return say(w, KEY.menuSignOut);
    }
  }

  function activateLine(id: LineId): void {
    switch (id) {
      case "back":
        props.shell.back();
        return;
      case "centre":
        openCentre();
        return;
      case "settings":
        props.shell.go(ADDRESS.SETTINGS);
        return;
      case "check":
        runNetworkCheck();
        return;
      case "reload":
        props.shell.retry();
        return;
      case "sign_out":
        setSignOutChoice(1);
        setAskSignOut(true);
        return;
      default:
        return;
    }
  }

  function read(word: Word): boolean {
    if (askSignOut()) {
      if (word === "back") {
        setAskSignOut(false);
        return true;
      }
      if (word === "left") setSignOutChoice(0);
      else if (word === "right") setSignOutChoice(1);
      else if (word === "ok") {
        const pick = signOutChoice();
        setAskSignOut(false);
        if (pick === 0) props.shell.act({ action: "sign_out", everywhere: false });
      }
      return true;
    }

    if (inCentre()) {
      if (docTitle() !== null) {
        if (word === "back" || word === "left") {
          setDocTitle(null);
          return true;
        }
        if (word === "down" && docScroll() + 1 < docLines().length) setDocScroll(docScroll() + 1);
        else if (word === "up" && docScroll() > 0) setDocScroll(docScroll() - 1);
        return true;
      }
      const topics = centreTopics();
      const entries = centreEntries();
      if (centreInRight()) {
        if (word === "back" || word === "left") {
          setCentreInRight(false);
          return true;
        }
        if (word === "up" && articleAt() > 0) setArticleAt(articleAt() - 1);
        else if (word === "down" && articleAt() + 1 < entries.length) setArticleAt(articleAt() + 1);
        else if (word === "ok") {
          const picked = entries[articleAt()];
          if (picked) openEntry(picked);
        }
        return true;
      }
      if (word === "back" || word === "left") {
        setInCentre(false);
        return true;
      }
      if (word === "up" && topicAt() > 0) {
        setTopicAt(topicAt() - 1);
        setArticleAt(0);
      } else if (word === "down" && topicAt() + 1 < topics.length) {
        setTopicAt(topicAt() + 1);
        setArticleAt(0);
      } else if ((word === "right" || word === "ok") && entries.length > 0) {
        setArticleAt(0);
        setCentreInRight(true);
      }
      return true;
    }

    const list = lines();
    const cur = Math.min(at(), list.length - 1);
    switch (word) {
      case "back":
      case "left":
        props.shell.back();
        return true;
      case "up":
        if (cur > 0) setAt(cur - 1);
        return true;
      case "down":
        if (cur + 1 < list.length) setAt(cur + 1);
        return true;
      case "ok":
        activateLine(list[cur]!);
        return true;
      default:
        return false;
    }
  }

  function says(): string {
    if (askSignOut()) {
      return say(words(), signOutChoice() === 0 ? KEY.menuSignOut : KEY.cancel);
    }
    if (inCentre()) {
      if (docTitle() !== null) return docTitle() ?? "";
      if (centreInRight()) return centreEntries()[articleAt()]?.title ?? "";
      return centreTopics()[topicAt()]?.title ?? say(words(), KEY.helpCentre);
    }
    const list = lines();
    return lineLabel(list[Math.min(at(), list.length - 1)] ?? "back");
  }

  const { ref } = screenRemote({ read, rtl, says });
  const currentLine = () => lines()[Math.min(at(), lines().length - 1)] ?? "back";

  const panelBody = createMemo<{ heading: string; lines: string[] }>(() => {
    const w = words();
    const id = currentLine();
    switch (id) {
      case "member": {
        const rows: string[] = [];
        if (account()?.email) rows.push(`${say(w, KEY.helpAccountEmail)}: ${account()!.email}`);
        if (person()?.name) rows.push(`${say(w, KEY.helpProfileName)}: ${person()!.name}`);
        return { heading: say(w, KEY.helpMember), lines: rows };
      }
      case "device":
        return {
          heading: say(w, KEY.helpDevice),
          lines: [
            `${say(w, KEY.helpAppVersion)}: 1.0`,
            `${say(w, KEY.helpLanguage)}: ${seen().language || "en"}`,
          ],
        };
      case "network":
        return {
          heading: say(w, KEY.helpNetwork),
          lines: [`${say(w, KEY.helpServer)}: ${seen().server}`],
        };
      case "centre":
        return { heading: say(w, KEY.helpCentre), lines: [say(w, KEY.helpCentreHint)] };
      case "settings":
        return { heading: say(w, KEY.helpSettings), lines: [say(w, KEY.helpSettingsHint)] };
      case "contact":
        return {
          heading: say(w, KEY.helpContact),
          lines: [fill(say(w, KEY.helpContactHint), "brand", brand()), say(w, KEY.helpContactNone)],
        };
      case "check":
        return {
          heading: say(w, KEY.helpCheck),
          lines: [checked() ?? say(w, KEY.helpCheckHint)],
        };
      case "reload":
        return {
          heading: fill(say(w, KEY.helpReload), "brand", brand()),
          lines: [fill(say(w, KEY.helpReloadHint), "brand", brand())],
        };
      case "sign_out":
        return {
          heading: say(w, KEY.menuSignOut),
          lines: [fill(say(w, KEY.helpSignOutHint), "brand", brand())],
        };
      default:
        return { heading: say(w, KEY.helpTitle), lines: [] };
    }
  });

  const visibleCentre = createMemo(() => {
    const list = centreEntries();
    const start = Math.max(0, Math.min(articleAt() - 3, Math.max(0, list.length - 8)));
    return list.slice(start, start + 8).map((entry, idx) => ({ entry, realIndex: start + idx }));
  });

  return (
    <group ref={ref}>
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={COLOUR.background} />

      {/* Page heading (`178-tv-screen-spec`: x 130, y 80, bold) */}
      <label
        text={inCentre() ? (docTitle() ?? say(words(), KEY.helpCentre)) : say(words(), KEY.helpTitle)}
        translation={[SUB_EDGE, 78]}
        width={SCREEN_WIDE - SUB_EDGE * 2}
        horizAlign={lineStart(rtl())}
        font={scaledFont("large", true, scale())}
        color={COLOUR.text}
      />

      <Show
        when={!inCentre()}
        fallback={
          <Show
            when={docTitle() === null}
            fallback={
              <group translation={[SUB_EDGE, 180]}>
                <rectangle
                  width={SCREEN_WIDE - SUB_EDGE * 2}
                  height={810}
                  color={COLOUR.surface}
                  effect={<effect borderRadius={ROUND.panel} />}
                />
                <For each={docLines().slice(docScroll(), docScroll() + 10)}>
                  {(text: string, idx: () => number) => (
                    <label
                      text={text}
                      translation={[40, 36 + idx() * 72]}
                      width={SCREEN_WIDE - SUB_EDGE * 2 - 80}
                      maxLines={2}
                      wrap={true}
                      horizAlign={lineStart(rtl())}
                      font={scaledFont("small", false, scale())}
                      color={COLOUR.text}
                    />
                  )}
                </For>
              </group>
            }
          >
            <Show when={!helpLoading()}>
              <Show
                when={!helpFailed() && centreTopics().length > 0}
                fallback={
                  <label
                    text={say(words(), KEY.helpOff)}
                    translation={[SUB_EDGE, 220]}
                    width={SCREEN_WIDE - SUB_EDGE * 2}
                    horizAlign={lineStart(rtl())}
                    font={scaledFont("medium", false, scale())}
                    color={COLOUR.muted}
                  />
                }
              >
                {/* Two-column Help Centre: topics left, articles/policies right (`HelpPage.kt`) */}
                <group>
                  <group translation={[across(SUB_EDGE, RAIL_WIDE, rtl()), 180]}>
                    <For each={centreTopics()}>
                      {(topic: { title: string; entries: CentreEntry[] }, idx: () => number) => {
                        const active = () => idx() === topicAt();
                        const focused = () => active() && !centreInRight();
                        return (
                          <group translation={[0, idx() * RAIL_STEP]}>
                            <rectangle
                              width={RAIL_WIDE}
                              height={RAIL_ROW_H}
                              color={focused() ? COLOUR.focus : active() ? COLOUR.tabHere : COLOUR.surface}
                              effect={<effect borderRadius={ROUND.field} />}
                            />
                            <label
                              text={topic.title}
                              translation={[28, 0]}
                              width={RAIL_WIDE - 56}
                              height={RAIL_ROW_H}
                              horizAlign={lineStart(rtl())}
                              vertAlign="center"
                              maxLines={1}
                              font={scaledFont("small", focused() || active(), scale())}
                              color={focused() ? COLOUR.background : COLOUR.text}
                            />
                          </group>
                        );
                      }}
                    </For>
                  </group>
                  <group translation={[across(PANEL_START, PANEL_WIDE, rtl()), 180]}>
                    <For each={visibleCentre()}>
                      {(row: { entry: CentreEntry; realIndex: number }, idx: () => number) => {
                        const focused = () => centreInRight() && row.realIndex === articleAt();
                        return (
                          <group translation={[0, idx() * 88]}>
                            <rectangle
                              width={PANEL_WIDE}
                              height={76}
                              color={focused() ? COLOUR.focus : COLOUR.surface}
                              effect={<effect borderRadius={ROUND.field} />}
                            />
                            <label
                              text={row.entry.title}
                              translation={[32, 0]}
                              width={PANEL_WIDE - 64}
                              height={76}
                              horizAlign={lineStart(rtl())}
                              vertAlign="center"
                              maxLines={1}
                              font={scaledFont("medium", focused(), scale())}
                              color={focused() ? COLOUR.background : COLOUR.text}
                            />
                          </group>
                        );
                      }}
                    </For>
                  </group>
                </group>
              </Show>
            </Show>
          </Show>
        }
      >
        {/* Left action rail */}
        <group translation={[across(SUB_EDGE, RAIL_WIDE, rtl()), 180]}>
          <For each={lines()}>
            {(id: LineId, idx: () => number) => {
              const focused = () => idx() === Math.min(at(), lines().length - 1);
              return (
                <group translation={[0, idx() * RAIL_STEP]}>
                  <rectangle
                    width={RAIL_WIDE}
                    height={RAIL_ROW_H}
                    color={focused() ? COLOUR.focus : COLOUR.surface}
                    effect={<effect borderRadius={ROUND.field} />}
                  />
                  <Show when={id === "back"}>
                    <poster
                      width={28}
                      height={28}
                      translation={[across(24, 28, rtl(), RAIL_WIDE), Math.round((RAIL_ROW_H - 28) / 2)]}
                      blendColor={focused() ? COLOUR.background : COLOUR.text}
                      uri={icon(ICON.back)}
                    />
                  </Show>
                  <label
                    text={lineLabel(id)}
                    translation={[
                      across(id === "back" ? 64 : 28, RAIL_WIDE - (id === "back" ? 92 : 56), rtl(), RAIL_WIDE),
                      0,
                    ]}
                    width={RAIL_WIDE - (id === "back" ? 92 : 56)}
                    height={RAIL_ROW_H}
                    horizAlign={lineStart(rtl())}
                    vertAlign="center"
                    maxLines={1}
                    font={scaledFont("small", focused(), scale())}
                    color={focused() ? COLOUR.background : COLOUR.text}
                  />
                </group>
              );
            }}
          </For>
        </group>

        {/* Right detail panel */}
        <group translation={[across(PANEL_START, PANEL_WIDE, rtl()), 180]}>
          <rectangle
            width={PANEL_WIDE}
            height={520}
            color={COLOUR.surface}
            effect={<effect borderRadius={ROUND.panel} />}
          />
          <label
            text={panelBody().heading}
            translation={[44, 44]}
            width={PANEL_WIDE - 88}
            horizAlign={lineStart(rtl())}
            font={scaledFont("medium", true, scale())}
            color={COLOUR.text}
          />
          <For each={panelBody().lines}>
            {(text: string, idx: () => number) => (
              <label
                text={text}
                translation={[44, 124 + idx() * 76]}
                width={PANEL_WIDE - 88}
                maxLines={2}
                wrap={true}
                horizAlign={lineStart(rtl())}
                font={scaledFont("small", false, scale())}
                color={COLOUR.muted}
              />
            )}
          </For>
        </group>
      </Show>

      {/* Sign-out confirmation modal */}
      <Show when={askSignOut()}>
        <group>
          <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={black(76)} />
          <group translation={[Math.round((SCREEN_WIDE - 840) / 2), 340]}>
            <rectangle
              width={840}
              height={320}
              color={COLOUR.surface}
              effect={<effect borderRadius={ROUND.panel} borderWidth={2} borderColor={white(22)} />}
            />
            <label
              text={say(words(), KEY.menuSignOutAsk)}
              translation={[48, 56]}
              width={744}
              horizAlign="center"
              wrap={true}
              maxLines={2}
              font={scaledFont("medium", true, scale())}
              color={COLOUR.text}
            />
            {(() => {
              const yesWord = say(words(), KEY.menuSignOut);
              const cancelWord = say(words(), KEY.cancel);
              const yesW = pillWide(yesWord, null, scale());
              const cancelW = pillWide(cancelWord, null, scale());
              const startX = Math.round((840 - (yesW + 32 + cancelW)) / 2);
              return (
                <>
                  <Pill
                    word={yesWord}
                    on={signOutChoice() === 0}
                    fillOn={COLOUR.join}
                    inkOn={COLOUR.text}
                    x={startX}
                    y={192}
                    scale={scale()}
                    rtl={rtl()}
                  />
                  <Pill
                    word={cancelWord}
                    on={signOutChoice() === 1}
                    x={startX + yesW + 32}
                    y={192}
                    scale={scale()}
                    rtl={rtl()}
                  />
                </>
              );
            })()}
          </group>
        </group>
      </Show>
    </group>
  );
}
