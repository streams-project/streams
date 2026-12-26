// Sign In: phone device-code pairing (with QR matrix) and 60-key remote keyboard for password or
// email verification-code sign-in.
//
// Port of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/door/SignIn.kt` on the 1920x1080 grid.

import { For, Show, createSignal, onCleanup, onMount } from "@roku-sdk/solid";

import { CLIENT_HEADERS } from "../api";
import type { Word } from "../keys";
import { COLOUR, ROUND, SCREEN_HIGH, SCREEN_WIDE } from "../numbers";
import { white } from "../parts";
import type { Shell } from "../ports";
import { KEY, fill, number as localizedDigits, say } from "../words";
import { scaledFont, screenRemote } from "./remote";

type SignInWay = "phone" | "remote";
type RemoteZone = "fields" | "grid" | "tools" | "actions";
type SecretMode = "password" | "code";

const KEY_ROWS: readonly (readonly string[])[] = [
  ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
  ["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"],
  ["a", "s", "d", "f", "g", "h", "j", "k", "l", "@"],
  ["z", "x", "c", "v", "b", "n", "m", ".", "-", "_"],
  ["+", "!", "?", "#", "$", "%", "&", "*", "/", ":"],
  [";", "=", "~", "^", "(", ")", "[", "]", "{", "}"],
];

const QR_SIZE = 21;

function isFinderCell(r: number, c: number): "dark" | "light" | null {
  const checkCorner = (top: number, left: number): "dark" | "light" | null => {
    const dr = r - top;
    const dc = c - left;
    if (dr < -1 || dr > 7 || dc < -1 || dc > 7) return null;
    if (dr === -1 || dr === 7 || dc === -1 || dc === 7) return "light";
    if (dr === 0 || dr === 6 || dc === 0 || dc === 6) return "dark";
    if (dr >= 2 && dr <= 4 && dc >= 2 && dc <= 4) return "dark";
    return "light";
  };
  return (
    checkCorner(0, 0) ??
    checkCorner(0, QR_SIZE - 7) ??
    checkCorner(QR_SIZE - 7, 0)
  );
}

/** Deterministic 21x21 QR-style matrix derived from `uri` for visual pairing preview on 16:9 TV. */
function qrDarkModules(uri: string): { r: number; c: number }[] {
  let seed = 2166136261;
  for (let i = 0; i < uri.length; i += 1) {
    seed ^= uri.charCodeAt(i);
    seed = Math.imul(seed, 16777619) >>> 0;
  }
  const out: { r: number; c: number }[] = [];
  for (let r = 0; r < QR_SIZE; r += 1) {
    for (let c = 0; c < QR_SIZE; c += 1) {
      const finder = isFinderCell(r, c);
      if (finder === "dark") {
        out.push({ r, c });
        continue;
      }
      if (finder === "light") continue;
      if (r === 6 || c === 6) {
        if ((r + c) % 2 === 0) out.push({ r, c });
        continue;
      }
      seed ^= (r * 31 + c * 17 + (uri.charCodeAt((r * QR_SIZE + c) % Math.max(1, uri.length)) || 0)) >>> 0;
      seed = Math.imul(seed ^ (seed >>> 15), 2246822507) >>> 0;
      if ((seed & 1) === 1) out.push({ r, c });
    }
  }
  return out;
}

export function SignIn(props: { shell: Shell }) {
  const seen = () => props.shell.seen();

  const [way, setWay] = createSignal<SignInWay>("phone");
  const [onPills, setOnPills] = createSignal(true);
  const [secretMode, setSecretMode] = createSignal<SecretMode>("password");
  const [activeField, setActiveField] = createSignal<0 | 1>(0);
  const [email, setEmail] = createSignal("");
  const [secret, setSecret] = createSignal("");
  const [shifted, setShifted] = createSignal(false);
  const [zone, setZone] = createSignal<RemoteZone>("grid");
  const [gridRow, setGridRow] = createSignal(1);
  const [gridCol, setGridCol] = createSignal(0);
  const [toolCol, setToolCol] = createSignal(0);
  const [actionCol, setActionCol] = createSignal(2);

  onMount(() => {
    props.shell.act({
      action: "device_sign_in",
      device_name: seen().brand || CLIENT_HEADERS["client-app"] || "tv",
    });
  });

  onCleanup(() => {
    props.shell.act({ action: "device_sign_in_stop" });
  });

  function appendMark(ch: string): void {
    const out = shifted() && ch >= "a" && ch <= "z" ? ch.toUpperCase() : ch;
    if (activeField() === 0) setEmail(email() + out);
    else setSecret(secret() + out);
  }

  function backspace(): void {
    if (activeField() === 0) setEmail(email().slice(0, -1));
    else setSecret(secret().slice(0, -1));
  }

  function submitPrimary(): void {
    const trimmedEmail = email().trim();
    const trimmedSecret = secret().trim();
    if (trimmedEmail === "") {
      setActiveField(0);
      setZone("grid");
      return;
    }
    if (trimmedSecret === "") {
      setActiveField(1);
      setZone("grid");
      return;
    }
    if (secretMode() === "code") {
      props.shell.act({
        action: "sign_in_code",
        email: trimmedEmail,
        code: trimmedSecret,
      });
    } else {
      props.shell.act({
        action: "sign_in",
        email: trimmedEmail,
        password: secret(),
      });
    }
  }

  function requestEmailCode(): void {
    const trimmedEmail = email().trim();
    setSecretMode("code");
    setSecret("");
    setActiveField(1);
    if (trimmedEmail !== "") {
      props.shell.act({ action: "send_code", email: trimmedEmail });
    }
  }

  function read(word: Word): boolean {
    if (word === "back") {
      if (!onPills()) {
        setOnPills(true);
        return true;
      }
      props.shell.back();
      return true;
    }

    if (onPills()) {
      switch (word) {
        case "left":
          setWay("phone");
          return true;
        case "right":
          setWay("remote");
          return true;
        case "down":
          if (way() === "remote") {
            setOnPills(false);
            setZone("grid");
          }
          return true;
        case "ok":
          if (way() === "remote") {
            setOnPills(false);
            setZone("grid");
          }
          return true;
        default:
          return true;
      }
    }

    // Inside remote entry panel
    switch (zone()) {
      case "fields":
        if (word === "up") {
          if (activeField() === 1) setActiveField(0);
          else setOnPills(true);
        } else if (word === "down") {
          if (activeField() === 0) setActiveField(1);
          else setZone("actions");
        } else if (word === "left") {
          setZone("grid");
        } else if (word === "ok") {
          setZone("grid");
        }
        return true;

      case "grid":
        if (word === "left") {
          if (gridCol() > 0) setGridCol(gridCol() - 1);
        } else if (word === "right") {
          if (gridCol() + 1 < 10) setGridCol(gridCol() + 1);
          else setZone("fields");
        } else if (word === "up") {
          if (gridRow() > 0) setGridRow(gridRow() - 1);
          else setOnPills(true);
        } else if (word === "down") {
          if (gridRow() + 1 < KEY_ROWS.length) setGridRow(gridRow() + 1);
          else setZone("tools");
        } else if (word === "ok") {
          const ch = KEY_ROWS[gridRow()]?.[gridCol()];
          if (ch !== undefined) appendMark(ch);
        }
        return true;

      case "tools":
        if (word === "left") {
          if (toolCol() > 0) setToolCol(toolCol() - 1);
        } else if (word === "right") {
          if (toolCol() < 2) setToolCol(toolCol() + 1);
          else setZone("actions");
        } else if (word === "up") {
          setZone("grid");
        } else if (word === "ok") {
          if (toolCol() === 0) setShifted(!shifted());
          else if (toolCol() === 1) appendMark(" ");
          else backspace();
        }
        return true;

      case "actions":
        if (word === "left") {
          if (actionCol() > 0) setActionCol(actionCol() - 1);
          else setZone("tools");
        } else if (word === "right") {
          if (actionCol() < 2) setActionCol(actionCol() + 1);
        } else if (word === "up") {
          setZone("fields");
        } else if (word === "ok") {
          if (actionCol() === 0) {
            props.shell.back();
          } else if (actionCol() === 1) {
            if (secretMode() === "password") {
              requestEmailCode();
            } else {
              setSecretMode("password");
              setSecret("");
            }
          } else {
            submitPrimary();
          }
        }
        return true;
    }
  }

  function says(): string {
    const words = seen().words;
    if (onPills()) {
      return say(words, way() === "phone" ? KEY.signinPhone : KEY.signinRemote);
    }
    if (zone() === "fields") {
      return say(
        words,
        activeField() === 0
          ? KEY.signinEmail
          : secretMode() === "code"
            ? KEY.signinCode
            : KEY.signinPassword,
      );
    }
    if (zone() === "grid") {
      const ch = KEY_ROWS[gridRow()]?.[gridCol()] ?? "";
      return shifted() && ch >= "a" && ch <= "z" ? ch.toUpperCase() : ch;
    }
    if (zone() === "tools") {
      return say(words, toolCol() === 0 ? KEY.sayShift : toolCol() === 1 ? KEY.saySpace : KEY.sayDelete);
    }
    return say(
      words,
      actionCol() === 0
        ? KEY.cancel
        : actionCol() === 1
          ? secretMode() === "password"
            ? KEY.signinCodeSend
            : KEY.signinPassword
          : KEY.done,
    );
  }

  const { ref } = screenRemote({ read, rtl: () => seen().rtl, says });

  const scale = (): string => seen().words[KEY.textScale] ?? "1";
  const digits = (): string => seen().words[KEY.digits] ?? "latn";

  const codeDisplay = (): string => {
    const dev = seen().device;
    const words = seen().words;
    if (dev?.state === "off") return say(words, KEY.signinOff);
    if (dev?.user_code && dev.user_code.length > 0) return dev.user_code;
    return say(words, KEY.signinGetting);
  };

  return (
    <group ref={ref}>
      <rectangle
        width={SCREEN_WIDE}
        height={SCREEN_HIGH}
        color={COLOUR.background}
        effect={
          <effect
            gradientStyle="linear"
            gradientAngle={270}
            gradientColors={["0x3a1c72aa", "0x0b0b10ff", "0x0b0b10ff"]}
          />
        }
      />

      {/* Heading + Phone / Remote segmented pills (`SignIn.kt:52-75`) */}
      <label
        text={say(seen().words, KEY.signinChoose)}
        translation={[460, 48]}
        width={1000}
        horizAlign="center"
        font={scaledFont("large", true, scale())}
        color={COLOUR.text}
      />

      <group translation={[716, 118]}>
        <rectangle
          width={488}
          height={62}
          color={white(16)}
          effect={<effect borderRadius={31} />}
        />
        <For
          each={[
            { id: "phone" as const, key: KEY.signinPhone, x: 4 },
            { id: "remote" as const, key: KEY.signinRemote, x: 244 },
          ]}
        >
          {(pill) => {
            const here = () => way() === pill.id;
            const focused = () => here() && onPills();
            return (
              <group translation={[pill.x, 4]}>
                <rectangle
                  width={240}
                  height={54}
                  color={focused() ? COLOUR.focus : here() ? white(30) : COLOUR.none}
                  effect={<effect borderRadius={27} />}
                />
                <label
                  text={say(seen().words, pill.key)}
                  width={240}
                  height={54}
                  horizAlign="center"
                  vertAlign="center"
                  font={scaledFont("medium", true, scale())}
                  color={focused() ? COLOUR.background : COLOUR.text}
                />
              </group>
            );
          }}
        </For>
      </group>

      {/* Notice / error message */}
      <Show when={seen().notice} keyed>
        {(msg: string) => (
          <label
            text={msg}
            translation={[260, 192]}
            width={1400}
            horizAlign="center"
            font={scaledFont("medium", true, scale())}
            color={COLOUR.join}
          />
        )}
      </Show>

      {/* Mode 1: Phone / Device-code pairing (`SignIn.kt:88-119`) */}
      <Show when={way() === "phone"}>
        <group>
          <group translation={[170, 240]}>
            <rectangle
              width={52}
              height={52}
              color={white(22)}
              effect={<effect borderRadius={26} />}
            />
            <label
              text={localizedDigits(1, digits())}
              width={52}
              height={52}
              horizAlign="center"
              vertAlign="center"
              font={scaledFont("medium", true, scale())}
              color={COLOUR.text}
            />
          </group>
          <label
            text={fill(
              say(seen().words, KEY.signinStep1),
              "address",
              seen().device?.verification_uri ?? seen().server,
            )}
            translation={[240, 242]}
            width={680}
            maxLines={3}
            wrap={true}
            font={scaledFont("medium", false, scale())}
            color={COLOUR.text}
          />

          <Show when={seen().device?.verification_uri_complete} keyed>
            {(qrUri: string) => {
              const cell = 14;
              const pad = 25;
              const boxSize = QR_SIZE * cell + pad * 2;
              return (
                <group translation={[240, 396]}>
                  <rectangle
                    width={boxSize}
                    height={boxSize}
                    color={COLOUR.focus}
                    effect={<effect borderRadius={ROUND.panel} />}
                  />
                  <For each={qrDarkModules(qrUri)}>
                    {(mod: { r: number; c: number }) => (
                      <rectangle
                        translation={[pad + mod.c * cell, pad + mod.r * cell]}
                        width={cell}
                        height={cell}
                        color={COLOUR.background}
                      />
                    )}
                  </For>
                </group>
              );
            }}
          </Show>

          <group translation={[1030, 240]}>
            <rectangle
              width={52}
              height={52}
              color={white(22)}
              effect={<effect borderRadius={26} />}
            />
            <label
              text={localizedDigits(2, digits())}
              width={52}
              height={52}
              horizAlign="center"
              vertAlign="center"
              font={scaledFont("medium", true, scale())}
              color={COLOUR.text}
            />
          </group>
          <label
            text={say(seen().words, KEY.signinStep2)}
            translation={[1100, 242]}
            width={680}
            maxLines={3}
            wrap={true}
            font={scaledFont("medium", false, scale())}
            color={COLOUR.text}
          />

          <group translation={[1100, 410]}>
            <rectangle
              width={660}
              height={164}
              color={COLOUR.surface}
              effect={<effect borderRadius={ROUND.field} />}
            />
            <label
              text={codeDisplay()}
              width={660}
              height={164}
              horizAlign="center"
              vertAlign="center"
              font={scaledFont(seen().device?.user_code ? "xlarge" : "large", true, scale())}
              color={COLOUR.text}
            />
          </group>
        </group>
      </Show>

      {/* Mode 2: 60-key Remote keyboard + password / verification-code entry */}
      <Show when={way() === "remote"}>
        <group>
          {/* Left: 10x6 character grid + utility row */}
          <For each={KEY_ROWS}>
            {(rowChars: readonly string[], rIdx: () => number) => (
              <For each={rowChars}>
                {(ch: string, cIdx: () => number) => {
                  const focused = () =>
                    !onPills() && zone() === "grid" && gridRow() === rIdx() && gridCol() === cIdx();
                  const shownChar = () =>
                    shifted() && ch >= "a" && ch <= "z" ? ch.toUpperCase() : ch;
                  return (
                    <group translation={[120 + cIdx() * 76, 250 + rIdx() * 76]}>
                      <rectangle
                        width={68}
                        height={68}
                        color={focused() ? COLOUR.focus : COLOUR.raised}
                        effect={<effect borderRadius={ROUND.key} />}
                      />
                      <label
                        text={shownChar()}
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
            )}
          </For>

          {/* Utility row: Shift, Space, Delete */}
          <For
            each={[
              { col: 0, x: 120, w: 220, key: KEY.sayShift },
              { col: 1, x: 348, w: 300, key: KEY.saySpace },
              { col: 2, x: 656, w: 216, key: KEY.sayDelete },
            ]}
          >
            {(tool) => {
              const focused = () => !onPills() && zone() === "tools" && toolCol() === tool.col;
              return (
                <group translation={[tool.x, 720]}>
                  <rectangle
                    width={tool.w}
                    height={68}
                    color={
                      focused()
                        ? COLOUR.focus
                        : tool.col === 0 && shifted()
                          ? COLOUR.accent
                          : COLOUR.raised
                    }
                    effect={<effect borderRadius={ROUND.key} />}
                  />
                  <label
                    text={say(seen().words, tool.key)}
                    width={tool.w}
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

          {/* Right: Email field, Password/Code field, and action buttons */}
          <For
            each={[
              {
                idx: 0 as const,
                y: 260,
                placeholderKey: KEY.signinEmail,
                value: (): string => email(),
                masked: (): boolean => false,
              },
              {
                idx: 1 as const,
                y: 376,
                placeholderKey: secretMode() === "code" ? KEY.signinCode : KEY.signinPassword,
                value: (): string => secret(),
                masked: (): boolean => secretMode() === "password",
              },
            ]}
          >
            {(field) => {
              const active = () => activeField() === field.idx;
              const focused = () => !onPills() && zone() === "fields" && active();
              const val = () => field.value();
              const text = () =>
                val() === ""
                  ? say(seen().words, field.placeholderKey)
                  : field.masked()
                    ? "•".repeat(val().length)
                    : val();
              return (
                <group translation={[960, field.y]}>
                  <rectangle
                    translation={[-3, -3]}
                    width={826}
                    height={82}
                    color={focused() ? COLOUR.focus : active() ? COLOUR.accent : white(30)}
                    effect={<effect borderRadius={ROUND.field + 3} />}
                  />
                  <rectangle
                    width={820}
                    height={76}
                    color={COLOUR.surface}
                    effect={<effect borderRadius={ROUND.field} />}
                  />
                  <label
                    text={text()}
                    translation={[26, 0]}
                    width={768}
                    height={76}
                    vertAlign="center"
                    font={scaledFont("medium", val() !== "", scale())}
                    color={val() === "" ? COLOUR.muted : COLOUR.text}
                  />
                </group>
              );
            }}
          </For>

          {/* Action buttons: Cancel, Send email code / Use password, Done */}
          <For
            each={[
              { col: 0, x: 960, w: 220, key: () => KEY.cancel, joinFill: false },
              {
                col: 1,
                x: 1196,
                w: 344,
                key: () => (secretMode() === "password" ? KEY.signinCodeSend : KEY.signinPassword),
                joinFill: false,
              },
              { col: 2, x: 1556, w: 224, key: () => KEY.done, joinFill: true },
            ]}
          >
            {(btn) => {
              const focused = () => !onPills() && zone() === "actions" && actionCol() === btn.col;
              return (
                <group translation={[btn.x, 712]}>
                  <rectangle
                    width={btn.w}
                    height={76}
                    color={
                      focused()
                        ? btn.joinFill
                          ? COLOUR.join
                          : COLOUR.focus
                        : COLOUR.tabHere
                    }
                    effect={<effect borderRadius={38} />}
                  />
                  <label
                    text={say(seen().words, btn.key())}
                    width={btn.w}
                    height={76}
                    horizAlign="center"
                    vertAlign="center"
                    font={scaledFont("small", true, scale())}
                    color={focused() && !btn.joinFill ? COLOUR.background : COLOUR.text}
                  />
                </group>
              );
            }}
          </For>
        </group>
      </Show>
    </group>
  );
}
