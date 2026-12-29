// Anchored Profile Menu overlay opened from the top bar avatar (`ProfileMenu.kt`, `android-tv.md`).
//
// Shows a dimmed backdrop scrim + 470 px rounded surface card positioned over the top-bar avatar:
// current profile + "Switch Profiles", other profiles, Settings (non-kids), and Get Help.
// Honest Roku limit: RSG 2.0 has no programmatic channel exit API (`Activity.finish()`), so Exit
// is omitted rather than drawn as a dead row.

import { For, Show, createSignal } from "@roku-sdk/solid";

import { ADDRESS, type Profile } from "../contract";
import {
  PROFILE_MENU_LAYOUT,
  ProfileMenuFocus,
  type ProfileMenuPick,
} from "../focus";
import { ICON, icon } from "../icons";
import type { Word } from "../keys";
import { COLOUR, ROUND, SCREEN_HIGH, SCREEN_WIDE, across, lineStart } from "../numbers";
import { black, white } from "../parts";
import type { Shell } from "../ports";
import { KEY, say, sayBoth } from "../words";
import { scaledFont, screenRemote } from "./remote";

const AVATAR_SWATCHES = [
  "0x5f28ebff",
  "0x2b6cb0ff",
  "0x2f855aff",
  "0xb7791fff",
  "0x9b2c2cff",
] as const;

function AvatarBox(props: {
  person: Profile | null;
  server: string;
  swatch: string;
  on: boolean;
  scale?: string;
}) {
  const size = PROFILE_MENU_LAYOUT.face;
  const radius = Math.round(size * 0.16);
  const url = (): string | null => {
    const raw = props.person?.avatar;
    if (!raw) return null;
    if (raw.startsWith("http")) return raw;
    if (raw.startsWith("/")) return `${props.server}${raw}`;
    return null;
  };
  return (
    <group>
      <rectangle
        width={size}
        height={size}
        color={props.swatch}
        effect={<effect borderRadius={radius} />}
      />
      <Show
        when={url()}
        keyed
        fallback={
          <label
            text={(props.person?.name || "•").slice(0, 1).toUpperCase()}
            width={size}
            height={size}
            horizAlign="center"
            vertAlign="center"
            font={scaledFont("medium", true, props.scale)}
            color={COLOUR.text}
          />
        }
      >
        {(src: string) => (
          <poster
            width={size}
            height={size}
            loadDisplayMode="scaleToZoom"
            shaderCompatible={true}
            effect={<effect borderRadius={radius} />}
            uri={src}
          />
        )}
      </Show>
    </group>
  );
}

export function ProfileMenu(props: {
  shell: Shell;
  person: Profile | null;
  leave: () => void;
}) {
  const seen = () => props.shell.seen();
  const focus = new ProfileMenuFocus(seen().profiles, props.person);
  const [tick, setTick] = createSignal(0);
  const bump = (): void => {
    setTick((n) => n + 1);
  };

  function read(word: Word): boolean {
    const did = focus.press(word);
    bump();
    if (did.kind === "leave") {
      props.leave();
      return true;
    }
    if (did.kind === "choose") {
      const pick = did.pick;
      switch (pick.kind) {
        case "switch":
          props.leave();
          props.shell.go(ADDRESS.PROFILES);
          return true;
        case "other":
          props.leave();
          if (pick.person.has_pin) {
            props.shell.go(ADDRESS.PROFILES);
          } else {
            props.shell.speak(pick.person.language ?? null);
            props.shell.act({ action: "enter_profile", profile: pick.person.id });
          }
          return true;
        case "settings":
          props.leave();
          props.shell.go(ADDRESS.SETTINGS);
          return true;
        case "help":
          props.leave();
          props.shell.go(ADDRESS.HELP);
          return true;
      }
    }
    return true;
  }

  const { ref } = screenRemote({
    read,
    rtl: () => seen().rtl,
    focusId: { id: "profile-menu-overlay" },
    says: () => {
      void tick();
      const words = seen().words;
      const pick = focus.current;
      switch (pick.kind) {
        case "switch":
          return sayBoth(props.person?.name, say(words, KEY.menuSwitch));
        case "other":
          return pick.person.name;
        case "settings":
          return say(words, KEY.menuSettings);
        case "help":
          return say(words, KEY.menuHelp);
      }
    },
  });

  const rtl = (): boolean => seen().rtl;
  const scale = (): string => seen().words[KEY.textScale] ?? "1";
  const innerWide = PROFILE_MENU_LAYOUT.wide - PROFILE_MENU_LAYOUT.inset * 2;
  const textWide =
    innerWide - PROFILE_MENU_LAYOUT.linePad * 2 - PROFILE_MENU_LAYOUT.face - 20;
  const cardHigh =
    focus.picks.length * PROFILE_MENU_LAYOUT.lineHigh + PROFILE_MENU_LAYOUT.inset * 2;
  const innerRadius = Math.max(8, ROUND.panel - PROFILE_MENU_LAYOUT.inset);

  return (
    <group ref={ref}>
      {/* Dimmed scrim over underlying page (`android-tv.md`, `t0332.27-f07975.jpg`). */}
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={black(55)} />
      <group
        translation={[
          across(PROFILE_MENU_LAYOUT.x, PROFILE_MENU_LAYOUT.wide, rtl(), SCREEN_WIDE),
          PROFILE_MENU_LAYOUT.y,
        ]}
      >
        <rectangle
          width={PROFILE_MENU_LAYOUT.wide}
          height={cardHigh}
          color={COLOUR.surface}
          effect={<effect borderRadius={ROUND.panel} borderWidth={1} borderColor={white(16)} />}
        />
        <group translation={[PROFILE_MENU_LAYOUT.inset, PROFILE_MENU_LAYOUT.inset]}>
          <For each={focus.picks}>
            {(pick: ProfileMenuPick, index: () => number) => {
              const on = (): boolean => (tick(), focus.at === index());
              const ink = (): string => (on() ? COLOUR.background : COLOUR.text);
              const subInk = (): string => (on() ? COLOUR.background : COLOUR.muted);
              const label = (): string => {
                if (pick.kind === "switch") return props.person?.name ?? "";
                if (pick.kind === "other") return pick.person.name;
                if (pick.kind === "settings") return say(seen().words, KEY.menuSettings);
                return say(seen().words, KEY.menuHelp);
              };
              const sub = (): string | null =>
                pick.kind === "switch" ? say(seen().words, KEY.menuSwitch) : null;
              const leadX = across(
                PROFILE_MENU_LAYOUT.linePad,
                PROFILE_MENU_LAYOUT.face,
                rtl(),
                innerWide,
              );
              const wordX = across(
                PROFILE_MENU_LAYOUT.linePad + PROFILE_MENU_LAYOUT.face + 20,
                textWide,
                rtl(),
                innerWide,
              );
              const swatch =
                AVATAR_SWATCHES[index() % AVATAR_SWATCHES.length] ?? COLOUR.accent;

              return (
                <group translation={[0, index() * PROFILE_MENU_LAYOUT.lineHigh]}>
                  <rectangle
                    width={innerWide}
                    height={PROFILE_MENU_LAYOUT.lineHigh}
                    color={on() ? COLOUR.focus : COLOUR.none}
                    effect={<effect borderRadius={innerRadius} />}
                  />
                  {/* Leading avatar or icon */}
                  <group
                    translation={[
                      leadX,
                      Math.round((PROFILE_MENU_LAYOUT.lineHigh - PROFILE_MENU_LAYOUT.face) / 2),
                    ]}
                  >
                    <Show
                      when={pick.kind === "switch" || pick.kind === "other"}
                      fallback={
                        <poster
                          width={38}
                          height={38}
                          translation={[
                            Math.round((PROFILE_MENU_LAYOUT.face - 38) / 2),
                            Math.round((PROFILE_MENU_LAYOUT.face - 38) / 2),
                          ]}
                          blendColor={ink()}
                          uri={icon(pick.kind === "settings" ? ICON.gear : ICON.question)}
                        />
                      }
                    >
                      <AvatarBox
                        person={pick.kind === "other" ? pick.person : props.person}
                        server={seen().server}
                        swatch={swatch}
                        on={on()}
                        scale={scale()}
                      />
                    </Show>
                  </group>
                  {/* Primary label + optional "Switch Profiles" subtitle */}
                  <Show
                    when={sub()}
                    keyed
                    fallback={
                      <label
                        text={label()}
                        translation={[wordX, 0]}
                        width={textWide}
                        height={PROFILE_MENU_LAYOUT.lineHigh}
                        horizAlign={lineStart(rtl())}
                        vertAlign="center"
                        maxLines={1}
                        font={scaledFont("medium", on(), scale())}
                        color={ink()}
                      />
                    }
                  >
                    {(subtitle: string) => (
                      <group translation={[wordX, 12]}>
                        <label
                          text={label()}
                          width={textWide}
                          height={34}
                          horizAlign={lineStart(rtl())}
                          vertAlign="center"
                          maxLines={1}
                          font={scaledFont("medium", true, scale())}
                          color={ink()}
                        />
                        <label
                          text={subtitle}
                          translation={[0, 34]}
                          width={textWide}
                          height={28}
                          horizAlign={lineStart(rtl())}
                          vertAlign="center"
                          maxLines={1}
                          font={scaledFont("small", false, scale())}
                          color={subInk()}
                        />
                      </group>
                    )}
                  </Show>
                </group>
              );
            }}
          </For>
        </group>
      </group>
    </group>
  );
}
