// Seven-section TV Settings screen (`Settings.kt`, `apps/xbox/surfaces/remote/settings.h`, `android-tv.md`):
// Playback, Languages, Subtitles (with live preview), History, Devices, Account (with password step-up),
// and About. Kids profiles hide Devices and Account.

import { For, Show, createMemo, createSignal, onMount } from "@roku-sdk/solid";

import { ROUTE } from "../api";
import type { Account, DeviceSession, Language, ProfileSettings } from "../contract";
import {
  decodeAccount,
  decodeDeviceList,
  decodeLanguageList,
  decodeProfileSettings,
} from "../decode";
import { encodeConfirm, encodeProfileSettings } from "../encode";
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
import { SETTINGS_LAYOUT, black, white } from "../parts";
import type { Shell } from "../ports";
import { KEY, momentWords, say } from "../words";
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

const SUB_SIZES = ["small", "medium", "large"] as const;
const SUB_COLORS = ["white", "yellow"] as const;
const SUB_BGS = ["none", "black"] as const;

const DEFAULT_SETTINGS: ProfileSettings = {
  autoplay_next: true,
  autoplay_previews: true,
  audio_language: "en",
  subtitle_language: "off",
  subtitle_style: { size: "medium", color: "white", background: "black" },
};

export function Settings(props: { shell: Shell }) {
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

function SettingsView(props: { shell: Shell; verified: boolean; challenge: () => void }) {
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

  function saveSettings(next: ProfileSettings): void {
    setSettings(next);
    props.shell.send("PUT", ROUTE.profileSettings(), encodeProfileSettings(next), () => {});
  }

  onMount(() => {
    props.shell.ask(ROUTE.profileSettings(), (status, body) => {
      if (status >= 200 && status <= 299) {
        try {
          setSettings(decodeProfileSettings(body));
        } catch {
          // Keep defaults on decode error.
        }
      }
    });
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
    if (!code || code === "off") return say(words(), KEY.settingsOff);
    const hit = languages().find((l) => l.code === code);
    return hit?.name ?? code;
  }

  function cycleLanguage(field: "audio_language" | "subtitle_language"): void {
    const cur = settings();
    const list = languages().map((l) => l.code);
    const options =
      field === "subtitle_language" ? ["off", ...(list.length > 0 ? list : ["en"])] : list.length > 0 ? list : ["en"];
    const curVal = cur[field] ?? options[0]!;
    const idx = options.indexOf(curVal);
    const nextVal = options[(idx + 1) % options.length] ?? options[0]!;
    saveSettings({ ...cur, [field]: nextVal });
  }

  function cycleSubStyle(field: "size" | "color" | "background", values: readonly string[]): void {
    const cur = settings();
    const style = { ...(cur.subtitle_style ?? {}) };
    const currentVal = style[field] ?? values[0]!;
    const idx = values.indexOf(currentVal);
    style[field] = values[(idx + 1) % values.length] ?? values[0]!;
    saveSettings({ ...cur, subtitle_style: style });
  }

  const rightRows = createMemo<RightRow[]>(() => {
    const w = words();
    const cur = settings();
    const style = cur.subtitle_style ?? {};
    const onOff = (b: boolean) => say(w, b ? KEY.settingsOn : KEY.settingsOff);

    switch (currentSection()) {
      case "playback":
        return [
          {
            id: "autoplay_next",
            label: say(w, KEY.settingsAutoplayNext),
            value: onOff(cur.autoplay_next),
            onActivate: () => saveSettings({ ...cur, autoplay_next: !cur.autoplay_next }),
          },
          {
            id: "autoplay_previews",
            label: say(w, KEY.settingsAutoplayPreviews),
            value: onOff(cur.autoplay_previews),
            onActivate: () => saveSettings({ ...cur, autoplay_previews: !cur.autoplay_previews }),
          },
        ];

      case "languages":
        return [
          {
            id: "audio_lang",
            label: say(w, KEY.settingsAudioLanguage),
            value: languageName(cur.audio_language ?? seen().language),
            onActivate: () => cycleLanguage("audio_language"),
          },
          {
            id: "sub_lang",
            label: say(w, KEY.settingsSubtitleLanguage),
            value: languageName(cur.subtitle_language ?? "off"),
            onActivate: () => cycleLanguage("subtitle_language"),
          },
        ];

      case "subtitles": {
        const sz = style["size"] ?? "medium";
        const col = style["color"] ?? "white";
        const bg = style["background"] ?? "black";
        const szWord = say(
          w,
          sz === "small" ? KEY.settingsSizeSmall : sz === "large" ? KEY.settingsSizeLarge : KEY.settingsSizeMedium,
        );
        const colWord = say(w, col === "yellow" ? KEY.settingsColorYellow : KEY.settingsColorWhite);
        const bgWord = say(w, bg === "none" ? KEY.settingsBgNone : KEY.settingsBgBlack);
        return [
          {
            id: "sub_size",
            label: say(w, KEY.settingsSubtitleSize),
            value: szWord,
            onActivate: () => cycleSubStyle("size", SUB_SIZES),
          },
          {
            id: "sub_color",
            label: say(w, KEY.settingsSubtitleColor),
            value: colWord,
            onActivate: () => cycleSubStyle("color", SUB_COLORS),
          },
          {
            id: "sub_bg",
            label: say(w, KEY.settingsSubtitleBackground),
            value: bgWord,
            onActivate: () => cycleSubStyle("background", SUB_BGS),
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
        const rows: RightRow[] = devices()
          .slice(0, 6)
          .map((dev) => {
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
            id: "sign_out_everywhere",
            label: say(w, KEY.settingsSignOutEverywhere),
            onActivate: () => {
              setConfirmPick(1);
              setConfirming({ kind: "sign_out_everywhere" });
            },
          },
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
        return [];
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
        }
      });
      return;
    }
    if (item.kind === "sign_out_others") {
      props.shell.send("DELETE", ROUTE.devices(), new Uint8Array(0), (status) => {
        if (status >= 200 && status <= 299) {
          setDevices((prev) => prev.filter((d) => d.current));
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
        }
        return true;
      case "down":
        if (cur + 1 < list.length) {
          setSecAt(cur + 1);
          setRowAt(0);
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
    const pending = confirming();
    if (pending !== null) {
      return confirmPick() === 0 ? confirmYesWord(pending) : say(words(), KEY.cancel);
    }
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

  const subStyle = () => settings().subtitle_style ?? {};
  const previewFont = (): string => {
    const sz = subStyle()["size"] ?? "medium";
    return scaledFont(sz === "small" ? "small" : sz === "large" ? "large" : "medium", false, scale());
  };
  const previewInk = (): string => (subStyle()["color"] === "yellow" ? "0xffe64dff" : COLOUR.text);
  const previewBg = (): string => (subStyle()["background"] === "none" ? COLOUR.none : black(82));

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
      <Show when={say(words(), KEY.settingsIntro) !== ""}>
        <label
          text={say(words(), KEY.settingsIntro)}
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
              text={`${seen().brand}  ·  ${say(words(), KEY.helpAppVersion)}: 1.0`}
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
          <For each={rightRows()}>
            {(row: RightRow, idx: () => number) => {
              const focused = () => inPanel() && idx() === Math.min(rowAt(), rightRows().length - 1);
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

        <Show when={statusMessage()} keyed>
          {(msg: string) => (
            <label
              text={msg}
              translation={[SETTINGS_LAYOUT.rowInsetX, 620]}
              width={SETTINGS_LAYOUT.paneWide - SETTINGS_LAYOUT.rowInsetX * 2}
              horizAlign={lineStart(rtl())}
              font={scaledFont("small", true, scale())}
              color={COLOUR.accent}
            />
          )}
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
    </group>
  );
}
