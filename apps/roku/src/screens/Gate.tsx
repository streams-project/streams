// Who's watching: TV vertical Profile Gate (`side-profiles.jpg`, `Profiles.kt`, `ProfileRow.kt`,
// `android-tv.md`): left vertical column of profiles growing from 130x130 to 194x194 in focus with
// white 4 px outline, Kids badge on kids profiles, lock icon on PIN profiles, and right full-bleed
// featured backdrop with title logo/name + gate line bottom-end.

import { For, Show, createEffect, createMemo, createSignal, onMount } from "@roku-sdk/solid";

import { ROUTE } from "../api";
import { logo, wide } from "../art";
import type { GateTitle, Profile, ProfileGate, Tile } from "../contract";
import { decodeProfileGate, decodeTile } from "../decode";
import { GATE_LAYOUT, GateFocus, PIN_KEYS, gateLineText } from "../focus";
import { ICON, icon } from "../icons";
import type { Word } from "../keys";
import { COLOUR, PAGE_EDGE, ROUND, SCREEN_HIGH, SCREEN_WIDE, across, lineStart } from "../numbers";
import { black, faceColour, white } from "../parts";
import type { Pictures, Shell } from "../ports";
import { KEY, number as localizedDigits, say } from "../words";
import { scaledFont, screenRemote } from "./remote";

export function Gate(props: { shell: Shell; pictures?: Pictures | undefined }) {
  const seen = () => props.shell.seen();
  const pictureOf = (url: string | null | undefined): string | null =>
    props.pictures !== undefined ? props.pictures.of(url) : (url ?? null);

  const focus = new GateFocus();
  const [tick, setTick] = createSignal(0);
  const bump = (): void => {
    setTick((n) => n + 1);
  };

  const [gate, setGate] = createSignal<ProfileGate | null>(null);
  const [features, setFeatures] = createSignal<Record<string, Tile>>({});

  onMount(() => {
    props.shell.ask(ROUTE.profileGate(), (status, body) => {
      if (status < 200 || status > 299) return;
      try {
        setGate(decodeProfileGate(body));
      } catch {
        setGate(null);
      }
    });
  });

  // Fetch per-profile featured tile from `/v1/profiles/{id}/feature` as focus moves (`ProfileFeature.kt`).
  createEffect(() => {
    void tick();
    const list = seen().profiles;
    const person = list[focus.at];
    if (person === undefined) return;
    if (features()[person.id] !== undefined) return;
    props.shell.ask(ROUTE.profileFeature(person.id), (status, body) => {
      if (status < 200 || status > 299) return;
      try {
        const tile = decodeTile(body);
        setFeatures((prev) => ({ ...prev, [person.id]: tile }));
      } catch {
        // Fallback to `/v1/profiles/gate` below.
      }
    });
  });

  function read(word: Word): boolean {
    const did = focus.press(word, seen().profiles, seen().active !== null);
    bump();
    switch (did.kind) {
      case "enter":
        props.shell.speak(did.person.language ?? null);
        props.shell.act(
          did.pin !== undefined
            ? { action: "enter_profile", profile: did.person.id, pin: did.pin }
            : { action: "enter_profile", profile: did.person.id },
        );
        return true;
      case "back":
        props.shell.back();
        return true;
      default:
        return true;
    }
  }

  function says(): string {
    void tick();
    const words = seen().words;
    if (focus.locked !== null) {
      if (focus.pinKeyAt < 10) return PIN_KEYS[focus.pinKeyAt] ?? "";
      return say(words, focus.pinKeyAt === 10 ? KEY.sayDelete : KEY.cancel);
    }
    const person = seen().profiles[focus.at];
    if (person === undefined) return say(words, KEY.profilesChoose);
    return person.kids ? `${person.name}\n${say(words, KEY.profileBadgeKids)}` : person.name;
  }

  const { ref } = screenRemote({ read, rtl: () => seen().rtl, says });

  const rtl = (): boolean => seen().rtl;
  const scale = (): string => seen().words[KEY.textScale] ?? "1";
  const digits = (): string => seen().words[KEY.digits] ?? "latn";

  const activeIndex = (): number => {
    void tick();
    const list = seen().profiles;
    return Math.max(0, Math.min(focus.at, Math.max(0, list.length - 1)));
  };

  const currentGateEntry = (): GateTitle | null => {
    const titles = gate()?.titles ?? [];
    if (titles.length === 0) return null;
    return titles[activeIndex() % titles.length] ?? titles[0] ?? null;
  };

  const activeFeature = (): { tile: Tile; line: string } | null => {
    const person = seen().profiles[activeIndex()];
    const perProfile = person !== undefined ? features()[person.id] : undefined;
    const entry = currentGateEntry();
    const tile = perProfile ?? entry?.tile ?? null;
    if (tile === null) return null;
    const line = gateLineText(entry?.line, tile.title, seen().words, seen().language);
    return { tile, line };
  };

  const visibleProfiles = createMemo((): Profile[] => {
    const list = seen().profiles;
    const cur = activeIndex();
    const maxStart = Math.max(0, list.length - GATE_LAYOUT.visibleRows);
    const start = Math.max(0, Math.min(cur - 1, maxStart));
    return list.slice(start, start + GATE_LAYOUT.visibleRows);
  });

  const rowLayout = createMemo(() => {
    const list = seen().profiles;
    const cur = activeIndex();
    const maxStart = Math.max(0, list.length - GATE_LAYOUT.visibleRows);
    const start = Math.max(0, Math.min(cur - 1, maxStart));
    const end = Math.min(list.length, start + GATE_LAYOUT.visibleRows);
    const map = new Map<Profile, { index: number; y: number; focused: boolean }>();
    let y = GATE_LAYOUT.columnY;
    for (let i = start; i < end; i++) {
      const focused = i === cur;
      map.set(list[i]!, { index: i, y, focused });
      y += (focused ? GATE_LAYOUT.faceLarge : GATE_LAYOUT.faceSmall) + GATE_LAYOUT.rowGap;
    }
    return map;
  });

  const lockedPerson = (): Profile | null => {
    void tick();
    return focus.locked;
  };

  return (
    <group ref={ref}>
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={COLOUR.background} />

      {/* Right 2/3 full-bleed featured backdrop (`side-profiles.jpg`, `ProfileFeature.kt`). */}
      <Show when={activeFeature()} keyed>
        {(feat: { tile: Tile; line: string }) => (
          <group>
            <Show when={pictureOf(wide(feat.tile.images, SCREEN_WIDE - GATE_LAYOUT.backdropX))} keyed>
              {(url: string) => (
                <poster
                  translation={[across(GATE_LAYOUT.backdropX, SCREEN_WIDE - GATE_LAYOUT.backdropX, rtl(), SCREEN_WIDE), 0]}
                  width={SCREEN_WIDE - GATE_LAYOUT.backdropX}
                  height={SCREEN_HIGH}
                  loadWidth={SCREEN_WIDE - GATE_LAYOUT.backdropX}
                  loadHeight={SCREEN_HIGH}
                  loadDisplayMode="scaleToZoom"
                  uri={url}
                />
              )}
            </Show>
            {/* Leading dark fade merging column into backdrop + foot fade for title/tag legibility. */}
            <rectangle
              translation={[across(GATE_LAYOUT.backdropX - 60, 720, rtl(), SCREEN_WIDE), 0]}
              width={720}
              height={SCREEN_HIGH}
              color={COLOUR.none}
              effect={
                <effect
                  gradientStyle="linear"
                  gradientAngle={rtl() ? 180 : 0}
                  gradientColors={["0x141414ff", "0x141414d9", "0x14141400"]}
                  gradientStops={[0, 0.45, 1]}
                />
              }
            />
            <rectangle
              translation={[0, SCREEN_HIGH - 340]}
              width={SCREEN_WIDE}
              height={340}
              color={COLOUR.none}
              effect={
                <effect
                  gradientStyle="linear"
                  gradientAngle={90}
                  gradientColors={["0x00000000", black(78)]}
                />
              }
            />
            {/* Featured title logo/name + gate line at bottom trailing corner. */}
            <Show
              when={pictureOf(logo(feat.tile.images))}
              keyed
              fallback={
                <label
                  text={feat.tile.name}
                  translation={[
                    across(SCREEN_WIDE - PAGE_EDGE - 640, 640, rtl(), SCREEN_WIDE),
                    SCREEN_HIGH - (feat.line !== "" ? 168 : 124),
                  ]}
                  width={640}
                  horizAlign={rtl() ? "left" : "right"}
                  maxLines={2}
                  wrap={true}
                  font={scaledFont("xlarge", true, scale())}
                  color={COLOUR.text}
                />
              }
            >
              {(logoUrl: string) => (
                <poster
                  translation={[
                    across(SCREEN_WIDE - PAGE_EDGE - 420, 420, rtl(), SCREEN_WIDE),
                    SCREEN_HIGH - (feat.line !== "" ? 228 : 184),
                  ]}
                  width={420}
                  height={130}
                  loadWidth={420}
                  loadHeight={130}
                  loadDisplayMode="scaleToFit"
                  audioGuideText={feat.tile.name}
                  uri={logoUrl}
                />
              )}
            </Show>
            <Show when={feat.line !== ""}>
              <label
                text={feat.line}
                translation={[
                  across(SCREEN_WIDE - PAGE_EDGE - 640, 640, rtl(), SCREEN_WIDE),
                  SCREEN_HIGH - 86,
                ]}
                width={640}
                horizAlign={rtl() ? "left" : "right"}
                maxLines={1}
                font={scaledFont("medium", true, scale())}
                color={white(85)}
              />
            </Show>
          </group>
        )}
      </Show>

      {/* Top-left brand mark + Choose a Profile heading (`Profiles.kt:149-157`). */}
      <group
        translation={[
          across(GATE_LAYOUT.markX - 30, GATE_LAYOUT.headWide, rtl(), SCREEN_WIDE),
          GATE_LAYOUT.markY,
        ]}
      >
        <poster
          uri={`${seen().server}/mark.png`}
          width={GATE_LAYOUT.markSize}
          height={GATE_LAYOUT.markSize}
          loadWidth={GATE_LAYOUT.markSize}
          loadHeight={GATE_LAYOUT.markSize}
          translation={[Math.round((GATE_LAYOUT.headWide - GATE_LAYOUT.markSize) / 2), 0]}
        />
        <label
          text={say(seen().words, KEY.profilesChoose)}
          translation={[0, GATE_LAYOUT.markSize + 8]}
          width={GATE_LAYOUT.headWide}
          horizAlign="center"
          maxLines={1}
          font={scaledFont("small", true, scale())}
          color={COLOUR.text}
        />
      </group>

      {/* Error / PIN wrong notice if set */}
      <Show when={seen().notice} keyed>
        {(msg: string) => (
          <label
            text={msg}
            translation={[across(GATE_LAYOUT.nameX, 760, rtl(), SCREEN_WIDE), 68]}
            width={760}
            horizAlign={lineStart(rtl())}
            maxLines={2}
            wrap={true}
            font={scaledFont("medium", true, scale())}
            color={COLOUR.join}
          />
        )}
      </Show>

      {/* Left vertical column of profiles (`ProfileRow.kt`). */}
      <For each={visibleProfiles()}>
        {(person: Profile) => {
          const entry = () => rowLayout().get(person) ?? { index: 0, y: GATE_LAYOUT.columnY, focused: false };
          const size = () => (entry().focused ? GATE_LAYOUT.faceLarge : GATE_LAYOUT.faceSmall);
          const rawX = () => (entry().focused ? GATE_LAYOUT.faceLargeX : GATE_LAYOUT.faceSmallX);
          const faceRadius = () => Math.round(size() * 0.16);
          const swatch = () => faceColour(person);
          const avatarUrl = () => pictureOf(person.avatar);
          const kidsWide = () => Math.round(size() * 0.56);
          return (
            <group translation={[0, entry().y]}>
              <group translation={[across(rawX(), size(), rtl(), SCREEN_WIDE), 0]}>
                <rectangle
                  width={size()}
                  height={size()}
                  color={swatch()}
                  effect={<effect borderRadius={faceRadius()} />}
                />
                <Show
                  when={avatarUrl()}
                  keyed
                  fallback={
                    <label
                      text={(person.name || "•").slice(0, 1).toUpperCase()}
                      width={size()}
                      height={size()}
                      horizAlign="center"
                      vertAlign="center"
                      font={scaledFont(entry().focused ? "xlarge" : "large", true, scale())}
                      color={COLOUR.text}
                    />
                  }
                >
                  {(url: string) => (
                    <poster
                      width={size()}
                      height={size()}
                      loadWidth={GATE_LAYOUT.faceLarge}
                      loadHeight={GATE_LAYOUT.faceLarge}
                      loadDisplayMode="scaleToZoom"
                      shaderCompatible={true}
                      effect={<effect borderRadius={faceRadius()} />}
                      uri={url}
                    />
                  )}
                </Show>
                <Show when={person.kids}>
                  <group
                    translation={[
                      across(size() - kidsWide() - 10, kidsWide(), rtl(), size()),
                      size() - 36,
                    ]}
                  >
                    <rectangle
                      width={kidsWide()}
                      height={28}
                      color={black(78)}
                      effect={<effect borderRadius={ROUND.chip} />}
                    />
                    <label
                      text={say(seen().words, KEY.profileBadgeKids)}
                      width={kidsWide()}
                      height={28}
                      horizAlign="center"
                      vertAlign="center"
                      maxLines={1}
                      font={scaledFont("small", true, scale())}
                      color={COLOUR.text}
                    />
                  </group>
                </Show>
                <Show when={entry().focused && lockedPerson() === null}>
                  <rectangle
                    width={size()}
                    height={size()}
                    color={COLOUR.none}
                    effect={<effect borderRadius={faceRadius()} borderWidth={4} borderColor={COLOUR.focus} />}
                  />
                </Show>
              </group>

              {/* Profile name + lock icon beside the focused avatar (`ProfileRow.kt:64-82`). */}
              <Show when={entry().focused}>
                <group translation={[across(GATE_LAYOUT.nameX, 460, rtl(), SCREEN_WIDE), GATE_LAYOUT.nameY]}>
                  <label
                    text={person.name}
                    width={person.has_pin ? 404 : 460}
                    horizAlign={lineStart(rtl())}
                    maxLines={1}
                    font={scaledFont("large", true, scale())}
                    color={COLOUR.text}
                  />
                  <Show when={person.has_pin}>
                    <poster
                      width={32}
                      height={32}
                      translation={[across(416, 32, rtl(), 460), 10]}
                      blendColor={COLOUR.muted}
                      uri={icon(ICON.locked)}
                    />
                  </Show>
                </group>
              </Show>
            </group>
          );
        }}
      </For>

      {/* 4-digit PIN entry modal for locked profiles (`PinPanel.kt`). */}
      <Show when={lockedPerson()} keyed>
        {(person: Profile) => (
          <group>
            <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={black(84)} />
            <group translation={[410, 220]}>
              <rectangle
                width={1100}
                height={620}
                color={COLOUR.surface}
                effect={<effect borderRadius={ROUND.panel} borderWidth={1} borderColor={white(16)} />}
              />
              <label
                text={person.name}
                translation={[80, 64]}
                width={940}
                horizAlign="center"
                font={scaledFont("large", true, scale())}
                color={COLOUR.text}
              />
              <label
                text={say(seen().words, KEY.profilePinEnter)}
                translation={[80, 132]}
                width={940}
                horizAlign="center"
                font={scaledFont("medium", false, scale())}
                color={COLOUR.muted}
              />
              <For each={[0, 1, 2, 3]}>
                {(slot: number) => {
                  const filled = () => (tick(), focus.pin.length > slot);
                  const current = () => (tick(), focus.pin.length === slot);
                  return (
                    <group translation={[354 + slot * 104, 224]}>
                      <rectangle
                        width={84}
                        height={96}
                        color={current() ? white(24) : COLOUR.raised}
                        effect={
                          <effect
                            borderRadius={ROUND.field}
                            borderWidth={current() ? 2 : 0}
                            borderColor={COLOUR.focus}
                          />
                        }
                      />
                      <label
                        text={filled() ? "•" : ""}
                        width={84}
                        height={96}
                        horizAlign="center"
                        vertAlign="center"
                        font={scaledFont("xlarge", true, scale())}
                        color={COLOUR.text}
                      />
                    </group>
                  );
                }}
              </For>
              <For each={[...PIN_KEYS]}>
                {(digit: string, kIdx: () => number) => {
                  const focused = () => (tick(), focus.pinKeyAt === kIdx());
                  return (
                    <group translation={[86 + kIdx() * 76, 396]}>
                      <rectangle
                        width={68}
                        height={68}
                        color={focused() ? COLOUR.focus : COLOUR.raised}
                        effect={<effect borderRadius={ROUND.key} />}
                      />
                      <label
                        text={localizedDigits(digit, digits())}
                        width={68}
                        height={68}
                        horizAlign="center"
                        vertAlign="center"
                        font={scaledFont("medium", true, scale())}
                        color={focused() ? COLOUR.background : COLOUR.text}
                      />
                    </group>
                  );
                }}
              </For>
              {/* Erase key with icon */}
              <group translation={[854, 396]}>
                <rectangle
                  width={164}
                  height={68}
                  color={(tick(), focus.pinKeyAt === 10) ? COLOUR.focus : COLOUR.tabHere}
                  effect={<effect borderRadius={ROUND.button(68)} />}
                />
                <poster
                  width={34}
                  height={34}
                  translation={[65, 17]}
                  blendColor={(tick(), focus.pinKeyAt === 10) ? COLOUR.background : COLOUR.text}
                  uri={icon(ICON.erase)}
                />
              </group>
              {/* Cancel pill */}
              <group translation={[430, 500]}>
                <rectangle
                  width={240}
                  height={68}
                  color={(tick(), focus.pinKeyAt === 11) ? COLOUR.focus : COLOUR.tabHere}
                  effect={<effect borderRadius={ROUND.button(68)} />}
                />
                <label
                  text={say(seen().words, KEY.cancel)}
                  width={240}
                  height={68}
                  horizAlign="center"
                  vertAlign="center"
                  font={scaledFont("small", true, scale())}
                  color={(tick(), focus.pinKeyAt === 11) ? COLOUR.background : COLOUR.text}
                />
              </group>
            </group>
          </group>
        )}
      </Show>
    </group>
  );
}
