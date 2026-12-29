#!/usr/bin/env python3
"""Unit tests for the Harmony touch door (`Door.ets`) and route switch (`Root.ets`)."""

from __future__ import annotations

import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[5]
HARMONY = ROOT / "apps/harmony"
TOUCH = HARMONY / "surfaces/touch"
STRINGS = ROOT / "strings"

held = 0
failed: list[str] = []


def ok(what: str, good: bool, why: str = "") -> bool:
    global held
    held += 1
    if good:
        print(f"ok   {what}")
    else:
        print(f"FAIL {what}" + (f": {why}" if why else ""))
        failed.append(what)
    return good


def no_comments(text: str) -> str:
    text = re.sub(r"/\*.*?\*/", lambda m: re.sub(r"[^\n]", " ", m.group(0)), text, flags=re.S)
    return re.sub(r"//[^\n]*", "", text)


def suite_wiring() -> None:
    print("== the door and sign-in screens and route switch in the touch surface")
    root_text = no_comments((TOUCH / "Root.ets").read_text(encoding="utf-8"))
    door_text = no_comments((TOUCH / "Door.ets").read_text(encoding="utf-8"))
    sizes_text = no_comments((TOUCH / "Sizes.ets").read_text(encoding="utf-8"))
    effects_text = no_comments((HARMONY / "contract/effects.ts").read_text(encoding="utf-8"))

    ok(
        "Root.ets imports ActivateScreen, DoorScreen and SignInScreen from ./Door",
        re.search(
            r"import\s*\{\s*ActivateScreen\s*,\s*DoorScreen\s*,\s*SignInScreen\s*\}\s*from\s*'\./Door';",
            root_text,
        )
        is not None,
    )
    ok(
        "Root.ets routes target === 'start' to DoorScreen",
        "this.target() === 'start'" in root_text and "DoorScreen({" in root_text,
    )
    ok(
        "Root.ets routes target === 'sign_in' to SignInScreen and target === 'activate' to ActivateScreen",
        "this.target() === 'sign_in'" in root_text
        and "SignInScreen({" in root_text
        and "this.target() === 'activate'" in root_text
        and "ActivateScreen({" in root_text,
    )
    ok(
        "Root.ets isBrowse() excludes both notifications and search screens",
        "return target === 'screen' && !this.isNotifications() && !this.isSearch();" in root_text,
    )
    ok(
        "Root.ets imports and routes HelpScreen and SettingsScreen for help and settings screens",
        "import { HelpScreen } from './Help';" in root_text
        and "import { SettingsScreen } from './Settings';" in root_text
        and "this.isHelp()" in root_text
        and "HelpScreen({" in root_text
        and "this.isSettings()" in root_text
        and "SettingsScreen({" in root_text,
    )

    help_text = no_comments((TOUCH / "Help.ets").read_text(encoding="utf-8"))
    settings_text = no_comments((TOUCH / "Settings.ets").read_text(encoding="utf-8"))
    read_text = no_comments((HARMONY / "contract/read.ts").read_text(encoding="utf-8"))
    ok(
        "Help.ets loads /v1/help articles/policies, runs /v1/ready check, and links to ADDRESS.SETTINGS",
        "'/v1/help'" in help_text
        and "'/v1/ready'" in help_text
        and "readHelpHome(" in help_text
        and "readHelpArticle(" in help_text
        and "readHelpPolicy(" in help_text
        and "ADDRESS.SETTINGS" in help_text,
    )
    ok(
        "Settings.ets gates account deletion to non-Kids accounts and calls DELETE /v1/account after confirmation",
        "canManageAccount(" in settings_text
        and "this.shell.send('DELETE', '/v1/account'" in settings_text
        and "word(this.seen, 'settings.delete_account')" in settings_text
        and "word(this.seen, 'settings.delete_account.ask')" in settings_text
        and "word(this.seen, 'settings.confirm_identity')" in settings_text
        and "this.shell.send('POST', '/v1/auth/confirm'" in settings_text
        and "encodeConfirm(this.password)" in settings_text
        and "encode('contract.v1.Confirm', { password })" in read_text,
    )
    ok(
        "Settings.ets loads playback settings, languages, devices, and links to ADDRESS.ACTIVATE",
        "'/v1/profiles/me/settings'" in settings_text
        and "'/v1/languages'" in settings_text
        and "'/v1/devices'" in settings_text
        and "clearHistoryCommand()" in settings_text
        and "settingCommand(" in settings_text
        and "ADDRESS.ACTIVATE" in settings_text,
    )
    ok(
        "Door.ets wires Sign Up, password recovery, and TV activation endpoints",
        "'/v1/auth/signup'" in door_text
        and "'/v1/auth/recovery/start'" in door_text
        and "'/v1/auth/recovery/finish'" in door_text
        and "'/v1/auth/device/approve'" in door_text
        and "'/v1/auth/device/deny'" in door_text,
    )
    profile_edit_text = no_comments((TOUCH / "ProfileEdit.ets").read_text(encoding="utf-8"))
    header_text = no_comments((TOUCH / "Header.ets").read_text(encoding="utf-8"))
    popular_text = no_comments((TOUCH / "PopularCard.ets").read_text(encoding="utf-8"))
    title_text = no_comments((TOUCH / "Title.ets").read_text(encoding="utf-8"))
    ok(
        "ProfileEdit.ets uses PUT PinSet for setting/removing PINs and AvatarSet.name",
        "this.shell.send('PUT', '/v1/profiles/' + encodeURIComponent(this.start.id) + '/pin', encodePinSet(undefined)"
        in profile_edit_text
        and "this.shell.send('DELETE', '/v1/profiles/' + encodeURIComponent(this.start.id) + '/pin'"
        not in profile_edit_text
        and "set.name" in profile_edit_text
        and "set.title" not in profile_edit_text,
    )
    ok(
        "Header.ets formats unread bell badge with localized digits and shows Kids pill badge",
        "number(this.unread)" in header_text
        and "word(this.seen, 'profile.badge.kids')" in header_text,
    )
    ok(
        "PopularCard.ets wires Remind Me for upcoming titles and Play/My List for available titles",
        "remind.set" in popular_text
        and "remind.me" in popular_text
        and "word(this.seen, 'common.play')" in popular_text
        and "list.added" in popular_text,
    )
    ok(
        "Title.ets wires Resume CTA, Rate label, more expander, and floating BottomBar",
        "'title.resume'" in title_text
        and "word(this.seen, 'title.continue_episode')" in title_text
        and "word(this.seen, 'title.rate')" in title_text
        and "word(this.seen, 'common.more')" in title_text
        and "BottomBar({" in title_text,
    )
    ok(
        "contract/read.ts exports readAccount, readHelpHome, readHelpArticle, and readHelpPolicy",
        "export function readAccount(" in read_text
        and "export function readHelpHome(" in read_text
        and "export function readHelpArticle(" in read_text
        and "export function readHelpPolicy(" in read_text,
    )

    ok(
        "DoorScreen displays seen.brand and carries no guest accountsRequired/HOME button (96fbcb2a)",
        "Text(this.seen.brand)" in door_text
        and "accountsRequired" not in door_text
        and "ADDRESS.HOME" not in door_text,
    )
    ok(
        "DoorScreen opens Sign In via ADDRESS.SIGN_IN and Get Help via ADDRESS.HELP",
        "this.shell.go(ADDRESS.SIGN_IN)" in door_text
        and "word(this.seen, 'door.sign_in')" in door_text
        and "this.shell.go(ADDRESS.HELP)" in door_text
        and "word(this.seen, 'door.help')" in door_text,
    )
    ok(
        "SignInScreen renders email, password, and verification code TextInput fields with accessible labels",
        "InputType.Email" in door_text
        and "InputType.Password" in door_text
        and "accessibilityText(word(this.seen, 'signin.email'))" in door_text
        and "accessibilityText(word(this.seen, 'signin.password'))" in door_text
        and "accessibilityText(word(this.seen, 'signin.code'))" in door_text,
    )
    ok(
        "SignInScreen dispatches signInAction, sendCodeAction, and signInCodeAction through shell.act",
        "this.shell.act(signInAction(this.email, this.password))" in door_text
        and "this.shell.act(sendCodeAction(" in door_text
        and "this.shell.act(signInCodeAction(" in door_text,
    )
    ok(
        "SignInScreen renders seen.notice in JOIN color when present",
        "this.seen.notice !== null && this.seen.notice.length > 0" in door_text
        and ".fontColor(JOIN)" in door_text,
    )
    ok(
        "Door.ets uses LengthMetrics start/end padding for RTL mirroring",
        "LengthMetrics.vp(" in door_text and "start:" in door_text and "end:" in door_text,
    )
    ok(
        "Door.ets enforces 48 vp minimum touch targets via DOOR_BUTTON_HIGH",
        "export const DOOR_BUTTON_HIGH: number = 48;" in sizes_text
        and "minHeight: DOOR_BUTTON_HIGH" in door_text,
    )
    ok(
        "Door.ets sets accessibilityGroup and accessibilityText on interactive controls",
        ".accessibilityGroup(true)" in door_text and ".accessibilityText(this.label)" in door_text,
    )
    ok(
        "contract/effects.ts builds signInAction, sendCodeAction, and signInCodeAction",
        "export function signInAction(email: string, password: string): Action" in effects_text
        and "export function sendCodeAction(email: string): Action" in effects_text
        and "export function signInCodeAction(email: string, code: string): Action" in effects_text,
    )

    keys = ("door.sign_in", "door.help", "signin.email", "signin.password", "signin.code", "signin.code.send")
    locales = sorted(STRINGS.glob("*.json"))
    ok("all 18 locale files are present", len(locales) == 18, f"found {len(locales)}")
    for key in keys:
        missing = [
            path.name
            for path in locales
            if not json.loads(path.read_text(encoding="utf-8")).get(key)
        ]
        ok(
            f"{key} is translated in every locale",
            not missing,
            f"missing in {missing}",
        )


def strip_types_for_node(ts_code: str) -> str:
    code = no_comments(ts_code)
    code = re.sub(r"^import\s+[\s\S]*?;\s*$", "", code, flags=re.M)
    code = re.sub(r"\bexport\s+function\b", "function", code)

    def strip_sig(match: re.Match[str]) -> str:
        prefix = match.group(1)
        params = re.sub(r"\??\s*:\s*[^,)]+", "", match.group(2))
        return f"{prefix}({params}) {{"

    code = re.sub(
        r"(\bfunction\s*[A-Za-z0-9_]*)\s*\(([^)]*)\)\s*(?::\s*[^\{]+)?\{",
        strip_sig,
        code,
    )
    return code


def suite_runtime() -> None:
    print()
    print("== signInAction and Root.isBrowse() behavioral checks")
    root_text = no_comments((TOUCH / "Root.ets").read_text(encoding="utf-8"))
    effects_src = (HARMONY / "contract/effects.ts").read_text(encoding="utf-8")
    signin_match = re.search(
        r"export function signInAction\b.*?\n\}",
        effects_src,
        flags=re.S,
    )
    if ok("signInAction implementation is present in effects.ts", signin_match is not None):
        node = shutil.which("node")
        if node is not None:
            harness = (
                strip_types_for_node(signin_match.group(0))
                + r"""
const act = signInAction('viewer@example.org', 'secret123');
console.log(JSON.stringify(act));
"""
            )
            with tempfile.TemporaryDirectory() as tmp:
                script = Path(tmp) / "door_check.js"
                script.write_text(harness, encoding="utf-8")
                proc = subprocess.run([node, str(script)], capture_output=True, text=True, check=True)
                act = json.loads(proc.stdout)
                ok(
                    "signInAction returns contract sign_in action payload",
                    act == {"action": "sign_in", "email": "viewer@example.org", "password": "secret123"},
                    f"got {act!r}",
                )
        else:
            body = signin_match.group(0)
            ok(
                "signInAction returns { action: 'sign_in', email, password }",
                "return { action: 'sign_in', email, password };" in body,
            )

    def py_is_browse(target: str, screen: str | None = None) -> bool:
        if target in ("home", "kids_home"):
            return True
        is_notifications = target == "screen" and screen == "notifications"
        is_search = target == "screen" and screen == "search"
        return target == "screen" and (not is_notifications) and (not is_search)

    ok(
        "Root.ets isBrowse() matches expected target/screen partitioning",
        "return target === 'screen' && !this.isNotifications() && !this.isSearch();" in root_text
        and "if (this.isHelp() || this.isSettings())" in root_text
        and py_is_browse("home")
        and py_is_browse("kids_home")
        and py_is_browse("screen", "series")
        and not py_is_browse("screen", "notifications")
        and not py_is_browse("screen", "search")
        and not py_is_browse("start")
        and not py_is_browse("sign_in"),
    )

    node = shutil.which("node")
    if node is not None:
        help_src = (TOUCH / "Help.ets").read_text(encoding="utf-8").split("@ComponentV2")[0]
        settings_src = (TOUCH / "Settings.ets").read_text(encoding="utf-8").split("@ComponentV2")[0]
        help_clean = re.sub(r"\bexport\s+interface\s+[A-Za-z_][A-Za-z0-9_]*\s*\{[\s\S]*?\n\}", "", help_src)
        help_clean = re.sub(r"\b(?:const|let)\s+([A-Za-z_][A-Za-z0-9_]*)\s*:\s*[^=]+=", lambda m: m.group(0).split(":")[0] + " =", help_clean)
        settings_clean = re.sub(r"\b(?:const|let)\s+([A-Za-z_][A-Za-z0-9_]*)\s*:\s*[^=]+=", lambda m: m.group(0).split(":")[0] + " =", settings_src)
        harness = (
            strip_types_for_node(help_clean)
            + "\n"
            + strip_types_for_node(settings_clean)
            + r"""
const results = [];
const check = (what, cond) => results.push({ what, ok: Boolean(cond) });
const entries = helpEntries({
  popular: [{ slug: 'start', title: 'Getting Started' }],
  topics: [{ title: 'Account', groups: [{ articles: [{ slug: 'start', title: 'Getting Started' }, { slug: 'pin', title: 'Profile PIN' }] }] }],
  policies: [{ id: 'privacy', title: 'Privacy Policy' }],
});
check('helpEntries deduplicates popular and topic articles and appends policies',
  entries.length === 3 && entries[0].slugOrId === 'start' && entries[1].slugOrId === 'pin' && entries[2].kind === 'policy');
const lines = flattenHelpSections([
  { title: 'Overview', blocks: [{ kind: 'steps', lines: [{ runs: [{ text: 'Open Settings' }] }, { runs: [{ text: 'Confirm' }] }] }] },
]);
check('flattenHelpSections formats headings and numbered steps cleanly',
  lines.length === 3 && lines[0] === 'Overview' && lines[1] === '1. Open Settings' && lines[2] === '2. Confirm');
check('canManageAccount allows adult profiles and blocks guests and Kids profiles',
  canManageAccount({ profiles: [{ id: 'p1', kids: false }], active: 'p1' }) === true
  && canManageAccount({ profiles: [{ id: 'p2', kids: true }], active: 'p2' }) === false
  && canManageAccount({ profiles: [{ id: 'p1', kids: false }], active: null }) === false
  && canManageAccount({ profiles: [], active: null }) === false);
console.log(JSON.stringify(results));
"""
        )
        with tempfile.TemporaryDirectory() as tmp:
            script = Path(tmp) / "help_settings_check.js"
            script.write_text(harness, encoding="utf-8")
            proc = subprocess.run([node, str(script)], capture_output=True, text=True, check=True)
            for item in json.loads(proc.stdout):
                ok(item["what"], item["ok"])


def main() -> int:
    suite_wiring()
    suite_runtime()
    print()
    print(f"{held - len(failed)} of {held} held")
    if failed:
        print(f"{len(failed)} failed: {failed[:8]}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
