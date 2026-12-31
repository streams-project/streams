// Who's watching: TV vertical Profile Gate (`side-profiles.jpg`, `Profiles.kt`, `ProfileRow.kt`,
// `android-tv.md`): left vertical column of profiles growing from 130x130 to 194x194 in focus with
// white 4 px outline, Kids badge on kids profiles, lock icon on PIN profiles, and right full-bleed
// featured backdrop with title logo/name + gate line bottom-end.

import { For, Show, createEffect, createMemo, createSignal, onMount } from "@roku-sdk/solid";

import { ROUTE } from "../api";
import { logo, wide } from "../art";
import type { GateTitle, Profile, ProfileGate, Tile } from "../contract";
import { decodeHello, decodeProfileGate, decodeTile } from "../decode";
import { GATE_LAYOUT, GateFocus, gateColumn, gateLineText, type GateDid, type GateRow } from "../focus";
import { ICON, icon } from "../icons";
import type { Word } from "../keys";
import { COLOUR, PAGE_EDGE, ROUND, SCREEN_HIGH, SCREEN_WIDE, across, lineStart } from "../numbers";
import { black, faceRound, kidsPlateWide, white } from "../parts";
import type { Pictures, Shell } from "../ports";
import { KEY, say, sayBoth } from "../words";
import { EditProfile, PinPage } from "./EditProfile";
import { ProfileFace } from "./Parts";
import { scaledFont } from "./TypeFace";
import { screenRemote } from "./remote";
import { PROFILE_LIMITS, PinCheck, ProfileEditor } from "./saved";

/** What stands over the column: the PIN of a locked profile, or the pages that add or change one. */
type Over = { page: "pin"; check: PinCheck } | { page: "edit"; editor: ProfileEditor };

export function Gate(props: { shell: Shell; pictures?: Pictures | undefined }) {
  const focus = new GateFocus();
  const [over, setOver] = createSignal<Over | null>(null);
  const [tick, setTick] = createSignal(0);
  const bump = (): void => {
    setTick((n) => n + 1);
  };
  const [limits, setLimits] = createSignal(PROFILE_LIMITS);

  onMount(() => {
    props.shell.ask(ROUTE.hello(), (status, body) => {
      if (status < 200 || status > 299) return;
      try {
        setLimits(decodeHello(body).limits);
      } catch {
        // The numbers in PROFILE_LIMITS stand.
      }
    });
  });

  function edit(person: Profile | null): void {
    const editor = new ProfileEditor(props.shell, person, limits(), {
      changed: bump,
      leave: (created) => {
        const list = props.shell.seen().profiles;
        const made = list.findIndex((one) => one.id === created);
        if (made >= 0) focus.at = made;
        focus.pencil = false;
        focus.hold(list.length, list.length < limits().profiles_max);
        bump();
        setOver(null);
      },
    });
    setOver({ page: "edit", editor });
  }

  function enter(person: Profile, pin?: string): void {
    props.shell.speak(person.language ?? null);
    props.shell.act(
      pin !== undefined
        ? { action: "enter_profile", profile: person.id, pin }
        : { action: "enter_profile", profile: person.id },
    );
  }

  function askPin(person: Profile, toEdit: boolean): void {
    const check = new PinCheck(props.shell, person, limits().pin_digits, {
      changed: bump,
      unlocked: (pin) => {
        if (toEdit) {
          edit(person);
        } else {
          setOver(null);
          enter(person, pin);
        }
      },
      leave: () => setOver(null),
    });
    setOver({ page: "pin", check });
  }

  function chosen(did: GateDid): void {
    switch (did.kind) {
      case "enter":
        return enter(did.person);
      case "pin":
        return askPin(did.person, did.edit);
      case "edit":
        return edit(did.person);
      case "add":
        return edit(null);
      case "back":
        return props.shell.back();
      default:
        return;
    }
  }

  return (
    <Show
      when={over()}
      keyed
      fallback={
        <Column
          shell={props.shell}
          pictures={props.pictures}
          focus={focus}
          tick={tick}
          bump={bump}
          most={limits().profiles_max}
          chosen={chosen}
        />
      }
    >
      {(now: Over) =>
        now.page === "pin" ? (
          <PinPage shell={props.shell} pictures={props.pictures} tick={tick} check={now.check} />
        ) : (
          <EditProfile shell={props.shell} pictures={props.pictures} tick={tick} editor={now.editor} />
        )
      }
    </Show>
  );
}

/** The column of profiles on the left, and a title chosen for the one in focus. */
function Column(props: {
  shell: Shell;
  pictures?: Pictures | undefined;
  focus: GateFocus;
  tick: () => number;
  bump: () => void;
  /** How many profiles an account may have. */
  most: number;
  chosen: (did: GateDid) => void;
}) {
  const { focus, tick, bump } = props;
  const seen = () => props.shell.seen();
  const pictureOf = (url: string | null | undefined): string | null =>
    props.pictures !== undefined ? props.pictures.of(url) : (url ?? null);

  const canAdd = () => seen().profiles.length < props.most;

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
    focus.hold(seen().profiles.length, canAdd());
    const did = focus.press(word, seen().profiles, seen().active !== null, canAdd());
    bump();
    props.chosen(did);
    return true;
  }

  function says(): string {
    void tick();
    const words = seen().words;
    const person = seen().profiles[focus.at];
    if (person === undefined) return say(words, canAdd() ? KEY.profileAdd : KEY.profilesChoose);
    if (focus.pencil) return sayBoth(person.name, say(words, KEY.profileEdit));
    return person.kids ? `${person.name}\n${say(words, KEY.profileBadgeKids)}` : person.name;
  }

  const { ref } = screenRemote({ read, rtl: () => seen().rtl, says });

  const rtl = (): boolean => seen().rtl;
  const scale = (): string => seen().words[KEY.textScale] ?? "1";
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

  /** Where the remote is. On Add Profile it is past the last of them. */
  const at = (): number => {
    void tick();
    return Math.max(0, Math.min(focus.at, canAdd() ? seen().profiles.length : seen().profiles.length - 1));
  };
  const pencil = (): boolean => (tick(), focus.pencil);

  const places = createMemo(() => {
    const map = new Map<number, GateRow>();
    for (const row of gateColumn(seen().profiles.length + (canAdd() ? 1 : 0), at())) map.set(row.index, row);
    return map;
  });
  const visible = createMemo(() => seen().profiles.filter((_, index) => places().has(index)));
  const addRow = (): GateRow | null => (canAdd() ? (places().get(seen().profiles.length) ?? null) : null);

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
      <For each={visible()}>
        {(person: Profile) => {
          const entry = () => places().get(seen().profiles.indexOf(person)) ?? { index: 0, y: GATE_LAYOUT.columnY, focused: false };
          const size = () => (entry().focused ? GATE_LAYOUT.faceLarge : GATE_LAYOUT.faceSmall);
          const rawX = () => (entry().focused ? GATE_LAYOUT.faceLargeX : GATE_LAYOUT.faceSmallX);
          const kidsWord = () => say(seen().words, KEY.profileBadgeKids).toUpperCase();
          const kidsWide = () => kidsPlateWide(kidsWord(), size());
          return (
            <group translation={[0, entry().y]}>
              {/* The pencil, to the left of the face in focus (`ProfileRow.kt`). */}
              <Show when={entry().focused}>
                <group translation={[across(GATE_LAYOUT.pencilX, GATE_LAYOUT.pencil, rtl()), GATE_LAYOUT.pencilY]}>
                  <Show when={pencil()}>
                    <rectangle
                      width={GATE_LAYOUT.pencil}
                      height={GATE_LAYOUT.pencil}
                      color={COLOUR.focus}
                      effect={<effect borderRadius={GATE_LAYOUT.pencil / 2} />}
                    />
                  </Show>
                  <poster
                    width={30}
                    height={30}
                    translation={[(GATE_LAYOUT.pencil - 30) / 2, (GATE_LAYOUT.pencil - 30) / 2]}
                    blendColor={pencil() ? COLOUR.background : COLOUR.muted}
                    uri={icon(ICON.pencil)}
                  />
                </group>
              </Show>
              <group translation={[across(rawX(), size(), rtl(), SCREEN_WIDE), 0]}>
                <ProfileFace person={person} size={size()} pictureOf={pictureOf} scale={scale()} />
                <Show when={person.kids}>
                  <group
                    translation={[
                      across(size() - kidsWide() - Math.min(8, (size() - kidsWide()) / 2), kidsWide(), rtl(), size()),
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
                      text={kidsWord()}
                      width={kidsWide()}
                      height={28}
                      horizAlign="center"
                      vertAlign="center"
                      maxLines={1}
                      font={scaledFont("small", true)}
                      color={COLOUR.text}
                    />
                  </group>
                </Show>
                <Show when={entry().focused && !pencil()}>
                  <rectangle
                    width={size()}
                    height={size()}
                    color={COLOUR.none}
                    effect={<effect borderRadius={faceRound(size())} borderWidth={4} borderColor={COLOUR.focus} />}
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

      {/* Add Profile, under the last one (`AddProfileRow`). */}
      <Show when={addRow() !== null}>
        {(() => {
          const on = () => addRow()?.focused === true;
          const size = () => (on() ? GATE_LAYOUT.faceLarge : GATE_LAYOUT.faceSmall);
          const mark = () => (on() ? 64 : 44);
          return (
            <group translation={[0, addRow()?.y ?? GATE_LAYOUT.columnY]}>
              <group
                translation={[across(on() ? GATE_LAYOUT.faceLargeX : GATE_LAYOUT.faceSmallX, size(), rtl(), SCREEN_WIDE), 0]}
              >
                <rectangle
                  width={size()}
                  height={size()}
                  color={COLOUR.raised}
                  effect={
                    <effect
                      borderRadius={faceRound(size())}
                      borderWidth={on() ? 4 : 0}
                      borderColor={COLOUR.focus}
                    />
                  }
                />
                <poster
                  width={mark()}
                  height={mark()}
                  translation={[(size() - mark()) / 2, (size() - mark()) / 2]}
                  blendColor={COLOUR.text}
                  uri={icon(ICON.plus)}
                />
              </group>
              <Show when={on()}>
                <label
                  text={say(seen().words, KEY.profileAdd)}
                  translation={[across(GATE_LAYOUT.nameX, 460, rtl(), SCREEN_WIDE), GATE_LAYOUT.nameY]}
                  width={460}
                  horizAlign={lineStart(rtl())}
                  maxLines={1}
                  font={scaledFont("large", true, scale())}
                  color={COLOUR.text}
                />
              </Show>
            </group>
          );
        })()}
      </Show>
    </group>
  );
}
