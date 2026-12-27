// Account & Settings surface for 16:9 television (`target === "screen" && screen === "settings"`).
//
// Port of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/settings/Settings.kt` and
// `apps/xbox/surfaces/remote/settings.h`:
//   * Displays signed-in account email and name (`/v1/account`).
//   * Exposes Clear Viewing History (`CommandClearHistory`), Sign Out Everywhere
//     (`ActionSignOut(everywhere: true)`), and permanent Account Deletion (`DELETE /v1/account`)
//     behind explicit confirmation modals (`settings.delete_account.ask` / `common.cancel` /
//     `say.delete`), surfacing `settings.confirm_identity` on 403 step-up challenges.

import { For, Show, createMemo, createSignal, onMount } from "@roku-sdk/solid";

import { ROUTE } from "../api";
import type { Account } from "../contract";
import { decodeAccount } from "../decode";
import { encodeConfirm } from "../encode";
import { SignIn } from "./SignIn";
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
import { KEY, say } from "../words";
import { Pill, pillWide } from "./Parts";
import { scaledFont, screenRemote } from "./remote";

type SettingRow = "back" | "clear_history" | "sign_out_everywhere" | "delete_account";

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
        // Re-open the question on Cancel. Verification alone must never delete anything.
        setVerified(true);
        setChallenge(false);
      } else {
        setError(say(props.shell.seen().words, status === 0 ? KEY.errorNoServer : KEY.errorSignIn));
      }
    });
  }
  return (
    <Show when={challenge()} fallback={
      <AccountMenu shell={props.shell} verified={verified()} challenge={() => {
        setError("");
        setChallenge(true);
      }} />
    }>
      <SignIn shell={props.shell} challenge={{
        submit: verify, cancel: () => { setVerified(false); setChallenge(false); }, error: error(),
      }} />
    </Show>
  );
}

function AccountMenu(props: { shell: Shell; verified: boolean; challenge: () => void }) {
  const seen = () => props.shell.seen();
  const rtl = () => seen().rtl;
  const words = () => seen().words;
  const scale = () => words()[KEY.textScale] ?? "1";

  const [account, setAccount] = createSignal<Account | null>(null);
  const [at, setAt] = createSignal(props.verified ? 3 : 1);
  const [confirming, setConfirming] = createSignal<Exclude<SettingRow, "back"> | null>(props.verified ? "delete_account" : null);
  const [confirmPick, setConfirmPick] = createSignal<0 | 1>(1);
  const [statusMessage, setStatusMessage] = createSignal<string | null>(null);

  const person = createMemo(() => {
    const all = seen().profiles;
    return all.find((p) => p.id === seen().active) ?? null;
  });
  const canManageAccount = createMemo(() => person()?.kids === false);

  const rows = createMemo<SettingRow[]>(() =>
    canManageAccount() ? ["back", "clear_history", "sign_out_everywhere", "delete_account"] : ["back"],
  );

  onMount(() => {
    if (canManageAccount()) {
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

  function rowLabel(row: SettingRow): string {
    const w = words();
    switch (row) {
      case "back":
        return say(w, KEY.helpBack);
      case "clear_history":
        return say(w, KEY.settingsClearHistory);
      case "sign_out_everywhere":
        return say(w, KEY.settingsSignOutEverywhere);
      case "delete_account":
        return say(w, KEY.settingsDeleteAccount);
    }
  }

  function confirmPrompt(action: Exclude<SettingRow, "back">): string {
    const w = words();
    switch (action) {
      case "clear_history":
        return say(w, KEY.settingsClearHistoryAsk);
      case "sign_out_everywhere":
        return say(w, KEY.settingsSignOutEverywhereAsk);
      case "delete_account":
        return say(w, KEY.settingsDeleteAccountAsk);
    }
  }

  function confirmYesLabel(action: Exclude<SettingRow, "back">): string {
    const w = words();
    if (action === "delete_account") return say(w, KEY.sayDelete);
    if (action === "sign_out_everywhere") return say(w, KEY.menuSignOut);
    return say(w, KEY.done);
  }

  function executeConfirmed(action: Exclude<SettingRow, "back">): void {
    setConfirming(null);
    if (!canManageAccount()) return;
    if (action === "clear_history") {
      props.shell.act({ action: "command", command: { command: "clear_history" } });
      setStatusMessage(say(words(), KEY.settingsCleared));
      return;
    }
    if (action === "sign_out_everywhere") {
      props.shell.act({ action: "sign_out", everywhere: true });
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

    const list = rows();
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
      case "ok": {
        const picked = list[cur];
        if (picked === "back" || picked === undefined) {
          props.shell.back();
        } else {
          setConfirmPick(1);
          setConfirming(picked);
        }
        return true;
      }
      default:
        return false;
    }
  }

  function says(): string {
    const pending = confirming();
    if (pending !== null) {
      return confirmPick() === 0 ? confirmYesLabel(pending) : say(words(), KEY.cancel);
    }
    const list = rows();
    return rowLabel(list[Math.min(at(), list.length - 1)] ?? "back");
  }

  const { ref } = screenRemote({ read, rtl, says });
  const fullName = () => {
    const acc = account();
    if (!acc) return "";
    return [acc.first_name, acc.last_name].filter((s) => Boolean(s)).join(" ");
  };

  const colWide = 720;
  const infoStart = SUB_EDGE + colWide + 64;
  const infoWide = SCREEN_WIDE - infoStart - SUB_EDGE;

  return (
    <group ref={ref}>
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={COLOUR.background} />

      <label
        text={say(words(), KEY.helpSettings)}
        translation={[SUB_EDGE, 78]}
        width={SCREEN_WIDE - SUB_EDGE * 2}
        horizAlign={lineStart(rtl())}
        font={scaledFont("large", true, scale())}
        color={COLOUR.text}
      />

      {/* Action list */}
      <group translation={[across(SUB_EDGE, colWide, rtl()), 186]}>
        <For each={rows()}>
          {(row: SettingRow, idx: () => number) => {
            const focused = () => idx() === Math.min(at(), rows().length - 1);
            const destructive = () => row === "delete_account";
            return (
              <group translation={[0, idx() * 88]}>
                <rectangle
                  width={colWide}
                  height={76}
                  color={focused() ? (destructive() ? COLOUR.join : COLOUR.focus) : COLOUR.surface}
                  effect={<effect borderRadius={ROUND.field} />}
                />
                <label
                  text={rowLabel(row)}
                  translation={[32, 0]}
                  width={colWide - 64}
                  height={76}
                  horizAlign={lineStart(rtl())}
                  vertAlign="center"
                  font={scaledFont("medium", focused(), scale())}
                  color={focused() ? (destructive() ? COLOUR.text : COLOUR.background) : COLOUR.text}
                />
              </group>
            );
          }}
        </For>
      </group>

      {/* Account details & feedback panel */}
      <group translation={[across(infoStart, infoWide, rtl()), 186]}>
        <rectangle
          width={infoWide}
          height={420}
          color={COLOUR.surface}
          effect={<effect borderRadius={ROUND.panel} />}
        />
        <label
          text={say(words(), KEY.settingsAccount)}
          translation={[40, 40]}
          width={infoWide - 80}
          horizAlign={lineStart(rtl())}
          font={scaledFont("medium", true, scale())}
          color={COLOUR.text}
        />
        <Show when={account()?.email}>
          <label
            text={`${say(words(), KEY.settingsAccountEmail)}: ${account()!.email}`}
            translation={[40, 118]}
            width={infoWide - 80}
            horizAlign={lineStart(rtl())}
            font={scaledFont("small", false, scale())}
            color={COLOUR.muted}
          />
        </Show>
        <Show when={fullName() !== ""}>
          <label
            text={`${say(words(), KEY.settingsAccountName)}: ${fullName()}`}
            translation={[40, 178]}
            width={infoWide - 80}
            horizAlign={lineStart(rtl())}
            font={scaledFont("small", false, scale())}
            color={COLOUR.muted}
          />
        </Show>
        <Show when={statusMessage()} keyed>
          {(msg: string) => (
            <label
              text={msg}
              translation={[40, 274]}
              width={infoWide - 80}
              wrap={true}
              maxLines={3}
              horizAlign={lineStart(rtl())}
              font={scaledFont("small", true, scale())}
              color={COLOUR.accent}
            />
          )}
        </Show>
      </group>

      {/* Confirmation dialog */}
      <Show when={confirming()} keyed>
        {(action: Exclude<SettingRow, "back">) => {
          const yesWord = () => confirmYesLabel(action);
          const cancelWord = () => say(words(), KEY.cancel);
          const yesW = () => pillWide(yesWord(), null, scale());
          const cancelW = () => pillWide(cancelWord(), null, scale());
          const startX = () => Math.round((920 - (yesW() + 32 + cancelW())) / 2);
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
                  text={confirmPrompt(action)}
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
                  fillOn={action === "delete_account" ? COLOUR.join : COLOUR.focus}
                  inkOn={action === "delete_account" ? COLOUR.text : COLOUR.background}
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
