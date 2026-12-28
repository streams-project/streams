// Who's watching: the Profile chooser Gate (`target === "profiles"`), with Kids badges, featured
// gate backdrop, 4-digit PIN entry for locked profiles, and Sign Out.
//
// Port of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/profiles/Profiles.kt` on 1920x1080.

import { For, Show, createSignal, onMount } from "@roku-sdk/solid";

import { ROUTE } from "../api";
import { wide } from "../art";
import { ADDRESS, type Profile, type ProfileGate } from "../contract";
import { decodeProfileGate } from "../decode";
import type { Word } from "../keys";
import { COLOUR, PAGE_EDGE, ROUND, SCREEN_HIGH, SCREEN_WIDE } from "../numbers";
import { black, white } from "../parts";
import type { Pictures, Shell } from "../ports";
import { KEY, number as localizedDigits, say } from "../words";
import { scaledFont, screenRemote } from "./remote";

const AVATAR_SWATCHES = [
  "0x5f28ebff",
  "0x2b6cb0ff",
  "0x2f855aff",
  "0xb7791fff",
  "0x9b2c2cff",
] as const;

const PIN_DIGITS = 4;
const PIN_KEYS = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"] as const;

export function Gate(props: { shell: Shell; pictures?: Pictures | undefined }) {
  const seen = () => props.shell.seen();
  const pictureOf = (url: string | null | undefined): string | null =>
    props.pictures !== undefined ? props.pictures.of(url) : (url ?? null);

  const [gate, setGate] = createSignal<ProfileGate | null>(null);
  const [index, setIndex] = createSignal(0);
  const [onSignOut, setOnSignOut] = createSignal(false);
  const [footAt, setFootAt] = createSignal<0 | 1 | 2>(0);
  const [locked, setLocked] = createSignal<Profile | null>(null);
  const [pin, setPin] = createSignal("");
  const [pinKeyAt, setPinKeyAt] = createSignal(0);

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

  function chooseProfile(person: Profile): void {
    if (person.has_pin) {
      setLocked(person);
      setPin("");
      setPinKeyAt(0);
      return;
    }
    props.shell.speak(person.language ?? null);
    props.shell.act({ action: "enter_profile", profile: person.id });
  }

  function appendPinDigit(digit: string): void {
    const person = locked();
    if (person === null) return;
    const nextPin = (pin() + digit).slice(0, PIN_DIGITS);
    setPin(nextPin);
    if (nextPin.length === PIN_DIGITS) {
      setLocked(null);
      setPin("");
      props.shell.speak(person.language ?? null);
      props.shell.act({ action: "enter_profile", profile: person.id, pin: nextPin });
    }
  }

  function read(word: Word): boolean {
    const list = seen().profiles;

    if (locked() !== null) {
      // 12 PIN stops: 0..9 digits, 10 = Delete, 11 = Cancel
      switch (word) {
        case "back":
          setLocked(null);
          setPin("");
          return true;
        case "left":
          if (pinKeyAt() > 0) setPinKeyAt(pinKeyAt() - 1);
          return true;
        case "right":
          if (pinKeyAt() < 11) setPinKeyAt(pinKeyAt() + 1);
          return true;
        case "ok":
          if (pinKeyAt() < 10) {
            appendPinDigit(PIN_KEYS[pinKeyAt()] ?? "0");
          } else if (pinKeyAt() === 10) {
            setPin(pin().slice(0, -1));
          } else {
            setLocked(null);
            setPin("");
          }
          return true;
        default:
          return true;
      }
    }

    if (word === "back") {
      if (seen().active !== null) {
        props.shell.back();
      }
      return true;
    }

    if (onSignOut()) {
      if (word === "up") {
        setOnSignOut(false);
      } else if (word === "left" && footAt() > 0) {
        setFootAt((footAt() - 1) as 0 | 1 | 2);
      } else if (word === "right" && footAt() < 2) {
        setFootAt((footAt() + 1) as 0 | 1 | 2);
      } else if (word === "ok") {
        if (footAt() === 0) props.shell.act({ action: "sign_out", everywhere: false });
        else if (footAt() === 1) props.shell.go(ADDRESS.SETTINGS);
        else props.shell.go(ADDRESS.HELP);
      }
      return true;
    }

    switch (word) {
      case "left":
        if (index() > 0) setIndex(index() - 1);
        return true;
      case "right":
        if (index() + 1 < list.length) setIndex(index() + 1);
        return true;
      case "down":
        setOnSignOut(true);
        return true;
      case "ok": {
        const person = list[index()];
        if (person !== undefined) chooseProfile(person);
        return true;
      }
      default:
        return true;
    }
  }

  function says(): string {
    const words = seen().words;
    const lockedPerson = locked();
    if (lockedPerson !== null) {
      if (pinKeyAt() < 10) return PIN_KEYS[pinKeyAt()] ?? "";
      return say(words, pinKeyAt() === 10 ? KEY.sayDelete : KEY.cancel);
    }
    if (onSignOut()) {
      return say(
        words,
        footAt() === 0 ? KEY.menuSignOut : footAt() === 1 ? KEY.helpSettings : KEY.doorHelp,
      );
    }
    const person = seen().profiles[index()];
    if (!person) return say(words, KEY.profilesChoose);
    return person.kids ? `${person.name}\n${say(words, KEY.profileBadgeKids)}` : person.name;
  }

  const { ref } = screenRemote({ read, rtl: () => seen().rtl, says });

  const scale = (): string => seen().words[KEY.textScale] ?? "1";
  const digits = (): string => seen().words[KEY.digits] ?? "latn";

  const featuredBackdrop = (): string | null => {
    const titles = gate()?.titles ?? [];
    if (titles.length === 0) return null;
    const match = titles[index() % titles.length] ?? titles[0];
    return pictureOf(wide(match?.tile.images));
  };

  const CARD_SIZE = 228;
  const CARD_GAP = 44;

  const rowStartX = (): number => {
    const count = Math.max(1, seen().profiles.length);
    const total = count * CARD_SIZE + (count - 1) * CARD_GAP;
    return Math.max(PAGE_EDGE, Math.round((SCREEN_WIDE - total) / 2));
  };

  return (
    <group ref={ref}>
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={COLOUR.background} />

      <Show when={featuredBackdrop()} keyed>
        {(url: string) => (
          <poster
            width={SCREEN_WIDE}
            height={SCREEN_HIGH}
            loadDisplayMode="scaleToZoom"
            uri={url}
            opacity={0.34}
          />
        )}
      </Show>

      <rectangle
        width={SCREEN_WIDE}
        height={SCREEN_HIGH}
        color={black(62)}
        effect={
          <effect
            gradientStyle="linear"
            gradientAngle={270}
            gradientColors={["0x171717aa", "0x171717cc", "0x171717f5"]}
          />
        }
      />

      <label
        text={say(seen().words, KEY.profilesChoose)}
        translation={[360, 180]}
        width={1200}
        horizAlign="center"
        font={scaledFont("xlarge", true, scale())}
        color={COLOUR.text}
      />

      <Show when={seen().notice} keyed>
        {(msg: string) => (
          <label
            text={msg}
            translation={[360, 266]}
            width={1200}
            horizAlign="center"
            font={scaledFont("medium", true, scale())}
            color={COLOUR.join}
          />
        )}
      </Show>

      {/* Horizontal row of profile avatar tiles */}
      <For each={seen().profiles}>
        {(person: Profile, idx: () => number) => {
          const focused = () => locked() === null && !onSignOut() && index() === idx();
          const slotIndex = () => (seen().rtl ? seen().profiles.length - 1 - idx() : idx());
          const x = () => rowStartX() + slotIndex() * (CARD_SIZE + CARD_GAP);
          const swatch = () => AVATAR_SWATCHES[idx() % AVATAR_SWATCHES.length] ?? COLOUR.accent;

          return (
            <group translation={[x(), 356]}>
              <Show when={focused()}>
                <rectangle
                  translation={[-6, -6]}
                  width={CARD_SIZE + 12}
                  height={CARD_SIZE + 12}
                  color={COLOUR.focus}
                  effect={<effect borderRadius={ROUND.panel + 6} />}
                />
              </Show>
              <rectangle
                width={CARD_SIZE}
                height={CARD_SIZE}
                color={swatch()}
                effect={<effect borderRadius={ROUND.panel} />}
              />
              <Show
                when={pictureOf(person.avatar)}
                keyed
                fallback={
                  <label
                    text={(person.name || "•").slice(0, 1).toUpperCase()}
                    width={CARD_SIZE}
                    height={CARD_SIZE}
                    horizAlign="center"
                    vertAlign="center"
                    font={scaledFont("xlarge", true, scale())}
                    color={COLOUR.text}
                  />
                }
              >
                {(avatarUrl: string) => (
                  <poster
                    width={CARD_SIZE}
                    height={CARD_SIZE}
                    loadDisplayMode="scaleToZoom"
                    effect={<effect borderRadius={ROUND.panel} />}
                    uri={avatarUrl}
                  />
                )}
              </Show>

              <Show when={person.kids}>
                <group translation={[16, CARD_SIZE - 48]}>
                  <rectangle
                    width={CARD_SIZE - 32}
                    height={34}
                    color={black(76)}
                    effect={<effect borderRadius={ROUND.chip} />}
                  />
                  <label
                    text={say(seen().words, KEY.profileBadgeKids)}
                    width={CARD_SIZE - 32}
                    height={34}
                    horizAlign="center"
                    vertAlign="center"
                    font={scaledFont("small", true, scale())}
                    color={COLOUR.text}
                  />
                </group>
              </Show>

              <label
                text={person.name}
                translation={[-16, CARD_SIZE + 22]}
                width={CARD_SIZE + 32}
                horizAlign="center"
                maxLines={1}
                font={scaledFont("medium", focused(), scale())}
                color={focused() ? COLOUR.text : COLOUR.muted}
              />
            </group>
          );
        }}
      </For>

      {/* Bottom utility strip: Sign Out, Settings, Get Help */}
      <For each={[0, 1, 2] as const}>
        {(slot: 0 | 1 | 2) => {
          const visualSlot = () => (seen().rtl ? 2 - slot : slot);
          const focused = () => onSignOut() && locked() === null && footAt() === slot;
          const labelKey = slot === 0 ? KEY.menuSignOut : slot === 1 ? KEY.helpSettings : KEY.doorHelp;
          return (
            <group translation={[476 + visualSlot() * 336, 824]}>
              <rectangle
                width={304}
                height={72}
                color={focused() ? COLOUR.focus : COLOUR.tabHere}
                effect={<effect borderRadius={ROUND.button(72)} />}
              />
              <label
                text={say(seen().words, labelKey)}
                width={304}
                height={72}
                horizAlign="center"
                vertAlign="center"
                font={scaledFont("medium", true, scale())}
                color={focused() ? COLOUR.background : COLOUR.text}
              />
            </group>
          );
        }}
      </For>

      {/* 4-digit PIN entry modal for locked profiles (`PinPanel` in `Profiles.kt`) */}
      <Show when={locked()} keyed>
        {(person: Profile) => (
          <group>
            <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={black(84)} />
            <group translation={[410, 220]}>
              <rectangle
                width={1100}
                height={620}
                color={COLOUR.surface}
                effect={<effect borderRadius={ROUND.panel} />}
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
                translation={[80, 128]}
                width={940}
                horizAlign="center"
                font={scaledFont("medium", false, scale())}
                color={COLOUR.muted}
              />

              {/* 4 PIN boxes */}
              <For each={[0, 1, 2, 3]}>
                {(slot: number) => {
                  const filled = () => pin().length > slot;
                  const current = () => pin().length === slot;
                  return (
                    <group translation={[354 + slot * 104, 224]}>
                      <rectangle
                        width={84}
                        height={96}
                        color={current() ? white(24) : COLOUR.raised}
                        effect={<effect borderRadius={ROUND.field} />}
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

              {/* 0-9 + Delete + Cancel strip */}
              <For each={PIN_KEYS}>
                {(digit: string, kIdx: () => number) => {
                  const focused = () => pinKeyAt() === kIdx();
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

              <For
                each={[
                  { at: 10, x: 854, w: 164, key: KEY.sayDelete },
                  { at: 11, x: 430, y: 500, w: 240, key: KEY.cancel },
                ]}
              >
                {(btn) => {
                  const focused = () => pinKeyAt() === btn.at;
                  return (
                    <group translation={[btn.x, btn.y ?? 396]}>
                      <rectangle
                        width={btn.w}
                        height={68}
                        color={focused() ? COLOUR.focus : COLOUR.tabHere}
                        effect={<effect borderRadius={ROUND.button(68)} />}
                      />
                      <label
                        text={say(seen().words, btn.key)}
                        width={btn.w}
                        height={68}
                        horizAlign="center"
                        vertAlign="center"
                        font={scaledFont("small", true, scale())}
                        color={focused() ? COLOUR.background : COLOUR.text}
                      />
                    </group>
                  );
                }}
              </For>
            </group>
          </group>
        )}
      </Show>
    </group>
  );
}
