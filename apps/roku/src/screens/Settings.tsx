// Seven-section TV Settings screen (`Settings.kt`, `apps/xbox/surfaces/remote/settings.h`, `android-tv.md`):
// Playback, Languages, Subtitles (with live preview), History, Devices, Account (with password step-up),
// and About. Kids profiles hide Devices and Account.

import { For, Show, createEffect, createMemo, createSignal, onMount } from "@roku-sdk/solid";

import { ROUTE } from "../api";
import type { Account, Command, DeviceSession, Language, ProfileSettings } from "../contract";
import {
  decodeAccount,
  decodeDeviceList,
  decodeLanguageList,
  decodeProfileSettings,
} from "../decode";
import { encodeConfirm } from "../encode";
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
import { LANGUAGE_GRID, SETTINGS_LAYOUT, black, white } from "../parts";
import type { Machine, Shell } from "../ports";
import {
  GRID_LINES,
  OFF,
  SUBTITLE_YELLOW,
  gridStep,
  isYellow,
  nextStyle,
  pushedUp,
  styleOf,
  styleText,
  type SubtitleStyle,
} from "./saved";
import { KEY, momentWords, say, sayBoth } from "../words";
import { Pill, pillWide } from "./Parts";
import { SignIn } from "./SignIn";
import { scaledFont, screenRemote } from "./remote";

type SectionId =
  | "playback"
  | "languages"
  | "subtitles"
  | "history"
  | "devices"
  | "account"
  | "about";

type ConfirmKind =
  | { kind: "clear_history" }
  | { kind: "sign_out_everywhere" }
  | { kind: "delete_account" }
  | { kind: "remove_device"; id: string; name: string }
  | { kind: "sign_out_others" };

type SettingKey = Extract<Command, { command: "setting" }>["key"];
type LanguageLine = "audio_language" | "subtitle_language";

const DEFAULT_SETTINGS: ProfileSettings = { autoplay_next: true, autoplay_previews: true };

export function Settings(props: { shell: Shell; machine: Machine }) {
  const [challenge, setChallenge] = createSignal(false);
  const [error, setError] = createSignal("");
  const [verified, setVerified] = createSignal(false);
  let pending = false;

  function verify(password: string): void {
    if (pending || !challenge()) return;
    pending = true;
    props.shell.send("POST", ROUTE.accountConfirm(), encodeConfirm({ password }), (status) => {
      pending = false;
      if (!challenge()) return;
      if (status >= 200 && status < 300) {
        setVerified(true);
        setChallenge(false);
      } else {
        setError(say(props.shell.seen().words, status === 0 ? KEY.errorNoServer : KEY.errorSignIn));
      }
    });
  }

  return (
    <Show
      when={challenge()}
      fallback={
        <SettingsView
          shell={props.shell}
          machine={props.machine}
          verified={verified()}
          challenge={() => {
            setError("");
            setChallenge(true);
          }}
        />
      }
    >
      <SignIn
        shell={props.shell}
        challenge={{
          submit: verify,
          cancel: () => {
            setVerified(false);
            setChallenge(false);
          },
          error: error(),
        }}
      />
    </Show>
  );
}

interface RightRow {
  id: string;
  label: string;
  value?: string;
  destructive?: boolean;
  onActivate: () => void;
}

function SettingsView(props: { shell: Shell; machine: Machine; verified: boolean; challenge: () => void }) {
  const seen = () => props.shell.seen();
  const rtl = () => seen().rtl;
  const words = () => seen().words;
  const scale = () => words()[KEY.textScale] ?? "1";

  const person = createMemo(() => {
    const all = seen().profiles;
    return all.find((p) => p.id === seen().active) ?? null;
  });
  const canManage = createMemo(() => person()?.kids === false);

  const sections = createMemo<SectionId[]>(() =>
    canManage()
      ? ["playback", "languages", "subtitles", "history", "devices", "account", "about"]
      : ["playback", "languages", "subtitles", "history", "about"],
  );

  const [inPanel, setInPanel] = createSignal(false);
  const [secAt, setSecAt] = createSignal(props.verified ? 5 : 0);
  const [rowAt, setRowAt] = createSignal(0);

  const [settings, setSettings] = createSignal<ProfileSettings>(DEFAULT_SETTINGS);
  const [languages, setLanguages] = createSignal<Language[]>([]);
  const [devices, setDevices] = createSignal<DeviceSession[]>([]);
  const [account, setAccount] = createSignal<Account | null>(null);
  const [confirming, setConfirming] = createSignal<ConfirmKind | null>(
    props.verified ? { kind: "delete_account" } : null,
  );
  const [confirmPick, setConfirmPick] = createSignal<0 | 1>(1);
  const [statusMessage, setStatusMessage] = createSignal<string | null>(null);
  const [picking, setPicking] = createSignal<LanguageLine | null>(null);
  const [gridAt, setGridAt] = createSignal(0);

  /** The settings as they stood before the last change, for when it is refused and nothing can be read. */
  let settingsBefore: ProfileSettings | null = null;

  /** Draw the change and send that one setting: the server takes them one at a time. */
  function save(next: Partial<ProfileSettings>, key: SettingKey, value: string): void {
    setStatusMessage(null);
    settingsBefore = settings();
    setSettings({ ...settings(), ...next });
    props.shell.act({ action: "command", command: { command: "setting", key, value } });
  }

  function readSettings(): void {
    props.shell.ask(ROUTE.profileSettings(), (status, body) => {
      if (status >= 200 && status <= 299) {
        try {
          setSettings(decodeProfileSettings(body));
        } catch {
          // Keep defaults on decode error.
        }
      }
    });
  }

  // A setting the server did not take goes back, and a history that was not cleared is not called so.
  const unsaved = createMemo(() => seen().unsaved);
  createEffect(() => {
    const lost = unsaved();
    if (lost === null) return;
    const kept = settingsBefore;
    if (lost.command.command === "setting") {
      if (kept !== null) setSettings(kept);
      readSettings();
    }
    setStatusMessage(lost.why);
  });

  onMount(() => {
    readSettings();
    props.shell.ask(ROUTE.languages(), (status, body) => {
      if (status >= 200 && status <= 299) {
        try {
          setLanguages(decodeLanguageList(body).languages);
        } catch {
          // Keep empty fallback.
        }
      }
    });
    if (canManage()) {
      props.shell.ask(ROUTE.account(), (status, body) => {
        if (status >= 200 && status <= 299) {
          try {
            setAccount(decodeAccount(body));
          } catch {
            // Keep null.
          }
        }
      });
      props.shell.ask(ROUTE.devices(), (status, body) => {
        if (status >= 200 && status <= 299) {
          try {
            setDevices(decodeDeviceList(body).devices);
          } catch {
            // Keep empty.
          }
        }
      });
    }
  });

  function sectionLabel(id: SectionId): string {
    const w = words();
    switch (id) {
      case "playback":
        return say(w, KEY.settingsPlayback);
      case "languages":
        return say(w, KEY.settingsLanguages);
      case "subtitles":
        return say(w, KEY.settingsSubtitles);
      case "history":
        return say(w, KEY.settingsHistory);
      case "devices":
        return say(w, KEY.settingsDevices);
      case "account":
        return say(w, KEY.settingsAccount);
      case "about":
        return say(w, KEY.settingsAbout);
    }
  }

  const currentSection = createMemo<SectionId>(() => {
    const list = sections();
    return list[Math.min(secAt(), list.length - 1)] ?? "playback";
  });

  function languageName(code: string | undefined): string {
    if (!code) return say(words(), KEY.settingsOff);
    const hit = languages().find((l) => l.code === code);
    return hit?.name ?? code;
  }

  const audioLanguage = (): string => settings().audio_language || seen().language || "en";

  /** The languages of the open grid. Subtitles can also be off, which comes first. */
  const gridList = createMemo<Language[]>(() =>
    picking() === "subtitle_language"
      ? [{ code: OFF, name: say(words(), KEY.settingsOff), rtl: false }, ...languages()]
      : languages(),
  );
  const ticked = (): number => {
    const code = picking() === "subtitle_language" ? (settings().subtitle_language ?? OFF) : audioLanguage();
    return Math.max(0, gridList().findIndex((one) => one.code === code));
  };

  function pickLanguage(line: LanguageLine): void {
    setPicking(line);
    setGridAt(ticked());
  }

  function readGrid(line: LanguageLine, word: Word): void {
    const did = gridStep(gridAt(), gridList().length, word);
    if (did === "leave") {
      setPicking(null);
    } else if (did === "choose") {
      const code = gridList()[gridAt()]?.code;
      setPicking(null);
      if (code !== undefined) save({ [line]: code }, line, code);
    } else {
      setGridAt(did.at);
    }
  }

  const style = createMemo<SubtitleStyle>(() => styleOf(settings().subtitle_style));

  function changeStyle(line: keyof SubtitleStyle): void {
    const next = nextStyle(style(), line);
    save({ subtitle_style: { ...next } }, "subtitle_style", styleText(next));
  }

  const rightRows = createMemo<RightRow[]>(() => {
    const w = words();
    const cur = settings();
    const onOff = (b: boolean) => say(w, b ? KEY.settingsOn : KEY.settingsOff);

    switch (currentSection()) {
      case "playback":
        return [
          {
            id: "autoplay_next",
            label: say(w, KEY.settingsAutoplayNext),
            value: onOff(cur.autoplay_next),
            onActivate: () =>
              save({ autoplay_next: !cur.autoplay_next }, "autoplay_next", String(!cur.autoplay_next)),
          },
          {
            id: "autoplay_previews",
            label: say(w, KEY.settingsAutoplayPreviews),
            value: onOff(cur.autoplay_previews),
            onActivate: () =>
              save({ autoplay_previews: !cur.autoplay_previews }, "autoplay_previews", String(!cur.autoplay_previews)),
          },
        ];

      case "languages":
        return [
          {
            id: "audio_lang",
            label: say(w, KEY.settingsAudioLanguage),
            value: languageName(audioLanguage()),
            onActivate: () => pickLanguage("audio_language"),
          },
          {
            id: "sub_lang",
            label: say(w, KEY.settingsSubtitleLanguage),
            value: languageName(cur.subtitle_language),
            onActivate: () => pickLanguage("subtitle_language"),
          },
        ];

      case "subtitles": {
        const look = style();
        const szWord = say(
          w,
          look.size === "0" ? KEY.settingsSizeSmall : look.size === "2" ? KEY.settingsSizeLarge : KEY.settingsSizeMedium,
        );
        const colWord = say(w, isYellow(look) ? KEY.settingsColorYellow : KEY.settingsColorWhite);
        const bgWord = say(w, look.background === "black" ? KEY.settingsBgBlack : KEY.settingsBgNone);
        return [
          {
            id: "sub_size",
            label: say(w, KEY.settingsSubtitleSize),
            value: szWord,
            onActivate: () => changeStyle("size"),
          },
          {
            id: "sub_color",
            label: say(w, KEY.settingsSubtitleColor),
            value: colWord,
            onActivate: () => changeStyle("color"),
          },
          {
            id: "sub_bg",
            label: say(w, KEY.settingsSubtitleBackground),
            value: bgWord,
            onActivate: () => changeStyle("background"),
          },
        ];
      }

      case "history":
        return [
          {
            id: "clear_history",
            label: say(w, KEY.settingsClearHistory),
            onActivate: () => {
              setConfirmPick(1);
              setConfirming({ kind: "clear_history" });
            },
          },
        ];

      case "devices": {
        const rows: RightRow[] = devices().map((dev) => {
            const tag = dev.current ? ` · ${say(w, KEY.settingsDeviceCurrent)}` : "";
            const seenText = momentWords(dev.last_seen_ms, seen().language, w[KEY.digits]);
            return {
              id: `dev-${dev.id}`,
              label: `${dev.name} (${dev.class})${tag}`,
              value: seenText,
              onActivate: () => {
                if (dev.current) return;
                setConfirmPick(1);
                setConfirming({ kind: "remove_device", id: dev.id, name: dev.name });
              },
            };
          });
        if (devices().some((d) => !d.current)) {
          rows.push({
            id: "sign_out_others",
            label: say(w, KEY.settingsDevicesSignOutOthers),
            onActivate: () => {
              setConfirmPick(1);
              setConfirming({ kind: "sign_out_others" });
            },
          });
        }
        return rows;
      }

      case "account":
        return [
          {
            id: "delete_account",
            label: say(w, KEY.settingsDeleteAccount),
            destructive: true,
            onActivate: () => {
              setConfirmPick(1);
              setConfirming({ kind: "delete_account" });
            },
          },
        ];

      case "about":
        // Not on a Kids profile, which has no Account section either.
        return canManage()
          ? [
              {
                id: "sign_out_everywhere",
                label: say(w, KEY.settingsSignOutEverywhere),
                onActivate: () => {
                  setConfirmPick(1);
                  setConfirming({ kind: "sign_out_everywhere" });
                },
              },
            ]
          : [];
    }
  });

  function confirmPrompt(item: ConfirmKind): string {
    const w = words();
    switch (item.kind) {
      case "clear_history":
        return say(w, KEY.settingsClearHistoryAsk);
      case "sign_out_everywhere":
        return say(w, KEY.settingsSignOutEverywhereAsk);
      case "delete_account":
        return say(w, KEY.settingsDeleteAccountAsk);
      case "remove_device":
        return say(w, KEY.settingsDeviceRemoveAsk);
      case "sign_out_others":
        return say(w, KEY.settingsDevicesSignOutOthersAsk);
    }
  }

  function confirmYesWord(item: ConfirmKind): string {
    const w = words();
    if (item.kind === "delete_account") return say(w, KEY.sayDelete);
    if (item.kind === "sign_out_everywhere" || item.kind === "sign_out_others") {
      return say(w, KEY.menuSignOut);
    }
    if (item.kind === "remove_device") return say(w, KEY.settingsDeviceRemove);
    return say(w, KEY.done);
  }

  function executeConfirmed(item: ConfirmKind): void {
    setConfirming(null);
    setStatusMessage(null);
    if (item.kind === "clear_history") {
      props.shell.act({ action: "command", command: { command: "clear_history" } });
      setStatusMessage(say(words(), KEY.settingsCleared));
      return;
    }
    if (item.kind === "sign_out_everywhere") {
      props.shell.act({ action: "sign_out", everywhere: true });
      return;
    }
    if (item.kind === "remove_device") {
      props.shell.send("DELETE", ROUTE.devices(item.id), new Uint8Array(0), (status) => {
        if (status >= 200 && status <= 299) {
          setDevices((prev) => prev.filter((d) => d.id !== item.id));
        } else {
          setStatusMessage(say(words(), KEY.errorNoServer));
        }
      });
      return;
    }
    if (item.kind === "sign_out_others") {
      props.shell.send("DELETE", ROUTE.devices(), new Uint8Array(0), (status) => {
        if (status >= 200 && status <= 299) {
          setDevices((prev) => prev.filter((d) => d.current));
        } else {
          setStatusMessage(say(words(), KEY.errorNoServer));
        }
      });
      return;
    }
    props.shell.send("DELETE", ROUTE.account(), new Uint8Array(0), (status) => {
      if (status >= 200 && status <= 299) {
        props.shell.act({ action: "sign_out", everywhere: true });
      } else if (status === 403) {
        props.challenge();
      } else {
        setStatusMessage(say(words(), KEY.errorNoServer));
      }
    });
  }

  function read(word: Word): boolean {
    const line = picking();
    if (line !== null) {
      readGrid(line, word);
      return true;
    }
    const pending = confirming();
    if (pending !== null) {
      if (word === "back") {
        setConfirming(null);
        return true;
      }
      if (word === "left") setConfirmPick(0);
      else if (word === "right") setConfirmPick(1);
      else if (word === "ok") {
        if (confirmPick() === 0) executeConfirmed(pending);
        else setConfirming(null);
      }
      return true;
    }

    if (inPanel()) {
      const rows = rightRows();
      const cur = Math.min(rowAt(), Math.max(0, rows.length - 1));
      switch (word) {
        case "back":
        case "left":
          setInPanel(false);
          return true;
        case "up":
          if (cur > 0) setRowAt(cur - 1);
          return true;
        case "down":
          if (cur + 1 < rows.length) setRowAt(cur + 1);
          return true;
        case "ok":
          rows[cur]?.onActivate();
          return true;
        default:
          return true;
      }
    }

    const list = sections();
    const cur = Math.min(secAt(), list.length - 1);
    switch (word) {
      case "back":
      case "left":
        props.shell.back();
        return true;
      case "up":
        if (cur > 0) {
          setSecAt(cur - 1);
          setRowAt(0);
          setStatusMessage(null);
        }
        return true;
      case "down":
        if (cur + 1 < list.length) {
          setSecAt(cur + 1);
          setRowAt(0);
          setStatusMessage(null);
        }
        return true;
      case "right":
      case "ok":
        if (rightRows().length > 0) {
          setRowAt(0);
          setInPanel(true);
        }
        return true;
      default:
        return true;
    }
  }

  function says(): string {
    if (picking() !== null) {
      const at = gridAt();
      const name = gridList()[at]?.name ?? say(words(), KEY.cancel);
      return at === ticked() && gridList().length > 0 ? sayBoth(name, say(words(), KEY.sayChosen)) : name;
    }
    const pending = confirming();
    if (pending !== null) {
      return confirmPick() === 0 ? confirmYesWord(pending) : say(words(), KEY.cancel);
    }
    const told = statusMessage();
    if (told !== null) return sayBoth(told, saysHere());
    return saysHere();
  }

  function saysHere(): string {
    if (inPanel()) {
      const row = rightRows()[Math.min(rowAt(), Math.max(0, rightRows().length - 1))];
      return row ? (row.value ? `${row.label}\n${row.value}` : row.label) : "";
    }
    return sectionLabel(currentSection());
  }

  const { ref } = screenRemote({ read, rtl, says });

  const fullName = () => {
    const acc = account();
    if (!acc) return "";
    return [acc.first_name, acc.last_name].filter((s) => Boolean(s)).join(" ");
  };

  const previewFont = (): string => {
    const size = style().size;
    return scaledFont(size === "0" ? "small" : size === "2" ? "large" : "medium", false, scale());
  };
  const previewInk = (): string => (isYellow(style()) ? SUBTITLE_YELLOW : COLOUR.text);
  const previewBg = (): string => (style().background === "black" ? black(90) : COLOUR.none);

  /** The first row drawn: a list longer than the page moves up under the remote. */
  const firstRow = (): number => (inPanel() ? pushedUp(Math.min(rowAt(), Math.max(0, rightRows().length - 1))) : 0);

  return (
    <group ref={ref}>
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={COLOUR.background} />

      {/* Page head (`PageHead.kt` / `Settings.kt`: x 130, title y 60, intro y 126) */}
      <label
        text={say(words(), KEY.settingsTitle)}
        translation={[SUB_EDGE, SETTINGS_LAYOUT.headingY]}
        width={SCREEN_WIDE - SUB_EDGE * 2}
        horizAlign={lineStart(rtl())}
        font={scaledFont("large", true, scale())}
        color={COLOUR.text}
      />
      {/* What was asked for and did not happen is said here until the next move on. */}
      <Show when={(statusMessage() ?? say(words(), KEY.settingsIntro)) !== ""}>
        <label
          text={statusMessage() ?? say(words(), KEY.settingsIntro)}
          translation={[SUB_EDGE, SETTINGS_LAYOUT.introY]}
          width={SCREEN_WIDE - SUB_EDGE * 2}
          horizAlign={lineStart(rtl())}
          font={scaledFont("small", false, scale())}
          color={COLOUR.muted}
        />
      </Show>

      {/* Left 7-section rail (`Menu.kt`: x = SUB_EDGE - 36, y = 262, width = 480, height = 63, step = 69) */}
      <group translation={[across(SETTINGS_LAYOUT.railX, SETTINGS_LAYOUT.railWide, rtl()), SETTINGS_LAYOUT.firstLine]}>
        <For each={sections()}>
          {(sec: SectionId, idx: () => number) => {
            const active = () => idx() === Math.min(secAt(), sections().length - 1);
            const focused = () => active() && !inPanel();
            return (
              <group translation={[0, idx() * SETTINGS_LAYOUT.railStep]}>
                <Show when={focused() || active()}>
                  <rectangle
                    width={SETTINGS_LAYOUT.railWide}
                    height={SETTINGS_LAYOUT.railRowHigh}
                    color={focused() ? COLOUR.focus : white(14)}
                    effect={<effect borderRadius={ROUND.button(SETTINGS_LAYOUT.railRowHigh)} />}
                  />
                </Show>
                <label
                  text={sectionLabel(sec)}
                  translation={[SETTINGS_LAYOUT.railWordsX, 0]}
                  width={SETTINGS_LAYOUT.railWide - SETTINGS_LAYOUT.railWordsX * 2}
                  height={SETTINGS_LAYOUT.railRowHigh}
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

      {/* Right section rows — directly on the page background, no outer box or per-row boxes (`Settings.kt`, `Settings.swift`). */}
      <group translation={[across(SETTINGS_LAYOUT.paneX, SETTINGS_LAYOUT.paneWide, rtl()), SETTINGS_LAYOUT.firstLine]}>
        {/* Account identity lines */}
        <Show when={currentSection() === "account"}>
          <group translation={[SETTINGS_LAYOUT.rowInsetX, 0]}>
            <Show when={account()?.email}>
              <label
                text={`${say(words(), KEY.settingsAccountEmail)}: ${account()!.email}`}
                width={SETTINGS_LAYOUT.paneWide - SETTINGS_LAYOUT.rowInsetX * 2}
                horizAlign={lineStart(rtl())}
                font={scaledFont("medium", false, scale())}
                color={COLOUR.muted}
              />
            </Show>
            <Show when={fullName() !== ""}>
              <label
                text={`${say(words(), KEY.settingsAccountName)}: ${fullName()}`}
                translation={[0, 48]}
                width={SETTINGS_LAYOUT.paneWide - SETTINGS_LAYOUT.rowInsetX * 2}
                horizAlign={lineStart(rtl())}
                font={scaledFont("medium", false, scale())}
                color={COLOUR.muted}
              />
            </Show>
          </group>
        </Show>

        {/* About info lines */}
        <Show when={currentSection() === "about"}>
          <group translation={[SETTINGS_LAYOUT.rowInsetX, 0]}>
            <label
              text={`${seen().brand}  ·  ${say(words(), KEY.helpAppVersion)}: ${props.machine.appVersion}`}
              width={SETTINGS_LAYOUT.paneWide - SETTINGS_LAYOUT.rowInsetX * 2}
              horizAlign={lineStart(rtl())}
              font={scaledFont("medium", false, scale())}
              color={COLOUR.text}
            />
            <label
              text={`${say(words(), KEY.helpServer)}: ${seen().server}`}
              translation={[0, 56]}
              width={SETTINGS_LAYOUT.paneWide - SETTINGS_LAYOUT.rowInsetX * 2}
              horizAlign={lineStart(rtl())}
              font={scaledFont("medium", false, scale())}
              color={COLOUR.muted}
            />
            <label
              text={`${say(words(), KEY.helpLanguage)}: ${seen().language || "en"}`}
              translation={[0, 108]}
              width={SETTINGS_LAYOUT.paneWide - SETTINGS_LAYOUT.rowInsetX * 2}
              horizAlign={lineStart(rtl())}
              font={scaledFont("medium", false, scale())}
              color={COLOUR.muted}
            />
          </group>
        </Show>

        {/* Interactive rows for current section */}
        <group translation={[0, currentSection() === "account" ? 116 : currentSection() === "about" ? 176 : 0]}>
          <For each={rightRows().slice(firstRow(), firstRow() + SETTINGS_LAYOUT.rowsShown)}>
            {(row: RightRow, idx: () => number) => {
              const focused = () => inPanel() && idx() + firstRow() === Math.min(rowAt(), rightRows().length - 1);
              const rowW = SETTINGS_LAYOUT.paneWide;
              const rowH = SETTINGS_LAYOUT.rowHigh;
              const inset = SETTINGS_LAYOUT.rowInsetX;
              const valW = SETTINGS_LAYOUT.valueWide;
              const labelW = row.value !== undefined ? rowW - inset * 2 - valW - 24 : rowW - inset * 2;
              const ink = () =>
                focused() ? (row.destructive ? COLOUR.text : COLOUR.background) : COLOUR.text;
              const valueInk = () =>
                row.destructive ? COLOUR.join : focused() ? COLOUR.background : COLOUR.muted;
              return (
                <group translation={[0, idx() * SETTINGS_LAYOUT.rowStep]}>
                  <Show when={focused()}>
                    <rectangle
                      width={rowW}
                      height={rowH}
                      color={row.destructive ? COLOUR.join : COLOUR.focus}
                      effect={<effect borderRadius={ROUND.button(rowH)} />}
                    />
                  </Show>
                  <label
                    text={row.label}
                    translation={[across(inset, labelW, rtl(), rowW), 0]}
                    width={labelW}
                    height={rowH}
                    horizAlign={lineStart(rtl())}
                    vertAlign="center"
                    maxLines={1}
                    font={scaledFont("medium", focused(), scale())}
                    color={ink()}
                  />
                  <Show when={row.value !== undefined}>
                    <label
                      text={row.value!}
                      translation={[across(rowW - inset - valW, valW, rtl(), rowW), 0]}
                      width={valW}
                      height={rowH}
                      horizAlign={rtl() ? "left" : "right"}
                      vertAlign="center"
                      maxLines={1}
                      font={scaledFont("medium", focused(), scale())}
                      color={valueInk()}
                    />
                  </Show>
                </group>
              );
            }}
          </For>
        </group>

        {/* Live Subtitle style preview box (`SettingsRows.kt` / `SettingsRows.swift`) */}
        <Show when={currentSection() === "subtitles"}>
          <group translation={[16, 262]}>
            <rectangle
              width={1040}
              height={140}
              color={COLOUR.raised}
              effect={<effect borderRadius={ROUND.field} />}
            />
            <group translation={[Math.round((1040 - 660) / 2), 40]}>
              <rectangle
                width={660}
                height={60}
                color={previewBg()}
                effect={<effect borderRadius={ROUND.chip} />}
              />
              <label
                text={say(words(), KEY.settingsSubtitlePreview)}
                width={660}
                height={60}
                horizAlign="center"
                vertAlign="center"
                maxLines={1}
                font={previewFont()}
                color={previewInk()}
              />
            </group>
          </group>
        </Show>
      </group>

      {/* Confirmation dialog */}
      <Show when={confirming()} keyed>
        {(item: ConfirmKind) => {
          const yesWord = () => confirmYesWord(item);
          const cancelWord = () => say(words(), KEY.cancel);
          const yesW = () => pillWide(yesWord(), null, scale());
          const cancelW = () => pillWide(cancelWord(), null, scale());
          const startX = () => Math.round((920 - (yesW() + 32 + cancelW())) / 2);
          const destructive = () => item.kind === "delete_account";
          return (
            <group>
              <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={black(76)} />
              <group translation={[Math.round((SCREEN_WIDE - 920) / 2), 330]}>
                <rectangle
                  width={920}
                  height={340}
                  color={COLOUR.surface}
                  effect={<effect borderRadius={ROUND.panel} borderWidth={2} borderColor={white(22)} />}
                />
                <label
                  text={confirmPrompt(item)}
                  translation={[56, 56]}
                  width={808}
                  horizAlign="center"
                  wrap={true}
                  maxLines={3}
                  font={scaledFont("medium", true, scale())}
                  color={COLOUR.text}
                />
                <Pill
                  word={yesWord()}
                  on={confirmPick() === 0}
                  fillOn={destructive() ? COLOUR.join : COLOUR.focus}
                  inkOn={destructive() ? COLOUR.text : COLOUR.background}
                  x={startX()}
                  y={212}
                  scale={scale()}
                  rtl={rtl()}
                />
                <Pill
                  word={cancelWord()}
                  on={confirmPick() === 1}
                  x={startX() + yesW() + 32}
                  y={212}
                  scale={scale()}
                  rtl={rtl()}
                />
              </group>
            </group>
          );
        }}
      </Show>

      {/* The language grid, over the whole page (`EditSteps.kt:225-255`, `TickGrid.kt`) */}
      <Show when={picking() !== null}>
        <group>
          <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={COLOUR.background} />
          <label
            text={say(words(), KEY.profileEdit)}
            translation={[SUB_EDGE, SETTINGS_LAYOUT.headingY]}
            width={SCREEN_WIDE - SUB_EDGE * 2}
            horizAlign={lineStart(rtl())}
            font={scaledFont("large", true, scale())}
            color={COLOUR.text}
          />
          <label
            text={say(words(), KEY.profileLanguageHelp)}
            translation={[SUB_EDGE, SETTINGS_LAYOUT.introY]}
            width={SCREEN_WIDE - SUB_EDGE * 2}
            horizAlign={lineStart(rtl())}
            font={scaledFont("small", false, scale())}
            color={COLOUR.muted}
          />
          <For each={gridList()}>
            {(one: Language, idx: () => number) => {
              const on = () => idx() === gridAt();
              const ink = () => (on() ? COLOUR.background : COLOUR.text);
              const x = () => LANGUAGE_GRID.columns[Math.floor(idx() / GRID_LINES)] ?? LANGUAGE_GRID.columns[3];
              const y = () => LANGUAGE_GRID.top + (idx() % GRID_LINES) * LANGUAGE_GRID.step;
              return (
                <group translation={[across(x(), LANGUAGE_GRID.wide, rtl()), y()]}>
                  <Show when={on()}>
                    <rectangle
                      width={LANGUAGE_GRID.wide}
                      height={LANGUAGE_GRID.high}
                      color={COLOUR.focus}
                      effect={<effect borderRadius={ROUND.button(LANGUAGE_GRID.high)} />}
                    />
                  </Show>
                  <Show when={idx() === ticked()}>
                    <poster
                      width={LANGUAGE_GRID.tick}
                      height={LANGUAGE_GRID.tick}
                      translation={[
                        across(LANGUAGE_GRID.tickX, LANGUAGE_GRID.tick, rtl(), LANGUAGE_GRID.wide),
                        (LANGUAGE_GRID.high - LANGUAGE_GRID.tick) / 2,
                      ]}
                      blendColor={ink()}
                      uri={icon(ICON.check)}
                    />
                  </Show>
                  <label
                    text={one.name}
                    translation={[
                      across(LANGUAGE_GRID.wordsX, LANGUAGE_GRID.wordsWide, rtl(), LANGUAGE_GRID.wide),
                      0,
                    ]}
                    width={LANGUAGE_GRID.wordsWide}
                    height={LANGUAGE_GRID.high}
                    horizAlign={lineStart(rtl())}
                    vertAlign="center"
                    maxLines={1}
                    font={scaledFont("medium", on(), scale())}
                    color={ink()}
                  />
                </group>
              );
            }}
          </For>
          <Pill
            word={say(words(), KEY.cancel)}
            on={gridAt() >= gridList().length}
            x={across(SUB_EDGE, pillWide(say(words(), KEY.cancel), null, scale()), rtl())}
            y={LANGUAGE_GRID.cancelY}
            scale={scale()}
            rtl={rtl()}
          />
        </group>
      </Show>
    </group>
  );
}
