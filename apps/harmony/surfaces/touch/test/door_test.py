#!/usr/bin/env python3
"""Unit tests for the Harmony touch door, sign-in, help, notifications, and route switch."""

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
    def keep_or_blank(match: re.Match[str]) -> str:
        token = match.group(0)
        if token[0] in ("'", '"'):
            return token
        return re.sub(r"[^\n]", " ", token)

    return re.sub(
        r"'(?:\\.|[^'\\])*'|\"(?:\\.|[^\"\\])*\"|/\*.*?\*/|//[^\n]*",
        keep_or_blank,
        text,
        flags=re.S,
    )


def extract_fn(source: str, name: str) -> str:
    """Extract a top-level function declaration by balanced braces from stripped source."""
    match = re.search(rf"(?:export\s+)?function\s+{re.escape(name)}\s*\(", source)
    if match is None:
        raise ValueError(f"function {name} not found")
    start = match.start()
    brace = source.index("{", match.end())
    depth = 0
    for idx in range(brace, len(source)):
        ch = source[idx]
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
            if depth == 0:
                return source[start : idx + 1]
    raise ValueError(f"unterminated function {name}")


def strip_types_for_node(ts_code: str) -> str:
    code = no_comments(ts_code)
    code = re.sub(r"^import\s+[\s\S]*?;\s*$", "", code, flags=re.M)
    code = re.sub(r"\bexport\s+(?=function\b|class\b|const\b|let\b)", "", code)
    # Remove simple typed variable declarations (`const x: Type =`).
    code = re.sub(
        r"\b(const|let)\s+([A-Za-z_][A-Za-z0-9_]*)\s*:\s*[^=;\n]+=",
        r"\1 \2 =",
        code,
    )
    # Remove `static field: Type =` in classes.
    code = re.sub(
        r"\b(static\s+[A-Za-z_][A-Za-z0-9_]*)\s*:\s*[^=;\n]+=",
        r"\1 =",
        code,
    )
    # Remove typed arrow parameters like `(group: HelpGroup) =>`.
    code = re.sub(
        r"\(([A-Za-z_][A-Za-z0-9_]*)\s*:\s*[^,)]+(?:,\s*([A-Za-z_][A-Za-z0-9_]*)\s*:\s*[^,)]+)*\)\s*=>",
        lambda m: "(" + ", ".join(p.split(":")[0].strip() for p in m.group(0)[1 : m.group(0).rindex(")")].split(",")) + ") =>",
        code,
    )

    def strip_sig(match: re.Match[str]) -> str:
        prefix = match.group(1)
        params = re.sub(r"\??\s*:\s*[^,)=]+", "", match.group(2))
        return f"{prefix}({params}) {{"

    code = re.sub(
        r"(\b(?:function\s*[A-Za-z0-9_]*|static\s+[A-Za-z0-9_]+))\s*\(([^)]*)\)\s*(?::\s*[^{]+)?\{",
        strip_sig,
        code,
    )
    return code


def suite_wiring() -> None:
    print("== the door, sign-in, help, notifications, and route switch in the touch surface")
    root_text = no_comments((TOUCH / "Root.ets").read_text(encoding="utf-8"))
    door_text = no_comments((TOUCH / "Door.ets").read_text(encoding="utf-8"))
    help_text = no_comments((TOUCH / "Help.ets").read_text(encoding="utf-8"))
    reading_text = no_comments((TOUCH / "Reading.ets").read_text(encoding="utf-8"))
    reach_text = no_comments((TOUCH / "Reach.ets").read_text(encoding="utf-8"))
    notif_text = no_comments((TOUCH / "Notifications.ets").read_text(encoding="utf-8"))
    typed_text = no_comments((TOUCH / "Typed.ets").read_text(encoding="utf-8"))
    problem_text = no_comments((TOUCH / "Problem.ets").read_text(encoding="utf-8"))
    lines_text = no_comments((TOUCH / "Lines.ets").read_text(encoding="utf-8"))
    page_text = no_comments((TOUCH / "Page.ets").read_text(encoding="utf-8"))
    sizes_text = no_comments((TOUCH / "Sizes.ets").read_text(encoding="utf-8"))
    settings_text = no_comments((TOUCH / "Settings.ets").read_text(encoding="utf-8"))
    profile_edit_text = no_comments((TOUCH / "ProfileEdit.ets").read_text(encoding="utf-8"))
    profile_menu_text = no_comments((TOUCH / "ProfileMenu.ets").read_text(encoding="utf-8"))
    header_text = no_comments((TOUCH / "Header.ets").read_text(encoding="utf-8"))
    popular_text = no_comments((TOUCH / "PopularCard.ets").read_text(encoding="utf-8"))
    title_text = no_comments((TOUCH / "Title.ets").read_text(encoding="utf-8"))
    bottom_bar_text = no_comments((TOUCH / "BottomBar.ets").read_text(encoding="utf-8"))
    effects_text = no_comments((HARMONY / "contract/effects.ts").read_text(encoding="utf-8"))
    read_text = no_comments((HARMONY / "contract/read.ts").read_text(encoding="utf-8"))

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
        "Root.ets draws the picker in a branch of its own while who is watching is asked, before any page",
        re.search(r"if \(this\.seen\.asksWho\(\)\) \{\s*Gate\(\{", root_text) is not None
        and root_text.index("(this.seen.asksWho())") < root_text.index("this.target() === 'profiles'")
        and "return this.seen.stands();" in root_text
        and re.search(r"if \(seen\.asksWho\(\)\) \{\s*this\.downloadsOpen = false;", root_text) is not None,
    )
    ok(
        "Root.ets routes target === 'sign_in' to SignInScreen and target === 'activate' to ActivateScreen",
        "this.target() === 'sign_in'" in root_text
        and "SignInScreen({" in root_text
        and "this.target() === 'activate'" in root_text
        and "ActivateScreen({" in root_text,
    )
    ok(
        "a button that cannot be pressed is dimmed once, as a whole",
        page_text.count(".opacity(this.on ? 1 : OFF)") == 4
        and re.search(r"argb\([^)]*OFF\)", page_text) is None,
    )
    ok(
        "Root.ets never floats the offline Downloads pill over Door's Sign In button",
        "return t === '' || t === 'wait';" in root_text,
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

    ok(
        "Help.ets, Reading.ets, and Reach.ets wire /v1/help, search, articles/policies, /v1/ready, and ProfileMenu links Settings",
        "'/v1/help'" in help_text
        and "'/v1/help/search?q='" in help_text
        and "'/v1/hello'" in help_text
        and "readHelpHome(" in help_text
        and "readHelpResults(" in help_text
        and "Reading({" in help_text
        and "Reach({" in help_text
        and "this.shell.holdBack?.(" in help_text
        and "readHelpArticle(" in reading_text
        and "readHelpPolicy(" in reading_text
        and "word(this.seen, 'error.no_server')" in reading_text
        and "'/v1/ready'" in reach_text
        and "word(this.seen, 'help.check.ok')" in reach_text
        and "word(this.seen, 'help.check.fail')" in reach_text
        and "ADDRESS.SETTINGS" in profile_menu_text,
    )
    ok(
        "Help.ets mirrors stacked transitions for RTL and blocks click-through on stacked overlays",
        "this.seen.rtl ? '-100%' : '100%'" in help_text
        and ".onClick(() => {})" in help_text
        and "this.reading.length === 0 ? 'auto' : SKIP_ALL" in help_text,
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
        "Settings.ets loads devices and links ADDRESS.ACTIVATE; ProfileEdit.ets loads playback settings and languages",
        "'/v1/devices'" in settings_text
        and "ADDRESS.ACTIVATE" in settings_text
        and "'/v1/profiles/me/settings'" in profile_edit_text
        and "'/v1/languages'" in profile_edit_text
        and "clearHistoryCommand()" in profile_edit_text
        and "settingCommand(" in profile_edit_text,
    )
    ok(
        "Door.ets wires Sign Up, password recovery, and TV activation endpoints",
        "'/v1/auth/signup'" in door_text
        and "'/v1/auth/recovery/start'" in door_text
        and "'/v1/auth/recovery/finish'" in door_text
        and "'/v1/auth/device/approve'" in door_text
        and "'/v1/auth/device/deny'" in door_text,
    )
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
        "Title.ets wires Resume CTA, Rate label, more expander, and floating BarAtFoot/BottomBar",
        "'title.resume'" in title_text
        and "word(this.seen, 'title.continue_episode')" in title_text
        and "word(this.seen, 'title.rate')" in title_text
        and "word(this.seen, 'common.more')" in title_text
        and "BarAtFoot({" in title_text
        and "phoneBar(" in title_text
        and "export struct BarAtFoot" in bottom_bar_text
        and "BottomBar({" in bottom_bar_text,
    )
    ok(
        "contract/read.ts exports readAccount, readHelpHome, readHelpArticle, and readHelpPolicy",
        "export function readAccount(" in read_text
        and "export function readHelpHome(" in read_text
        and "export function readHelpArticle(" in read_text
        and "export function readHelpPolicy(" in read_text,
    )

    ok(
        "DoorScreen displays brand mark with seen.brand label, portrait wide fallback, and no guest HOME button",
        "DoorMark({" in door_text
        and "says: this.seen.brand" in door_text
        and "/mark.svg" in door_text
        and "bare(images, widthPx) ?? tall(images, widthPx) ?? wide(images, widthPx)" in door_text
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
        "SignInScreen and Typed.ets render email, password, and verification code fields with accessible labels and RTL start alignment",
        "kind: InputType.Email" in door_text
        and "kind: InputType.Number" in door_text
        and "name: word(this.seen, 'signin.email')" in door_text
        and "name: word(this.seen, 'signin.password')" in door_text
        and "name: word(this.seen, 'signin.code')" in door_text
        and "name: word(this.seen, 'signin.new_password')" in door_text
        and "InputType.Password" in typed_text
        and ".textAlign(TextAlign.Start)" in typed_text
        and ".accessibilityText(this.name)" in typed_text
        and ".accessibilityDescription(this.wrong)" in typed_text,
    )
    ok(
        "SignInScreen dispatches trimmed signInAction, sendCodeAction, and signInCodeAction through shell.act",
        "this.shell.act(signInAction(this.address(), this.password))" in door_text
        and "this.shell.act(sendCodeAction(this.address()))" in door_text
        and "this.shell.act(signInCodeAction(this.address(), this.code.trim()))" in door_text,
    )
    ok(
        "SignInScreen surfaces seen.notice and refusal errors via Wrong and Typed in JOIN color",
        "this.seen.notices > this.before" in door_text
        and "this.seen.notice" in door_text
        and "refusal(this.seen, reply)" in door_text
        and "Wrong({ seen: this.seen, words: this.wrong })" in door_text
        and "ink: JOIN" in page_text
        and "return JOIN;" in typed_text,
    )
    ok(
        "Door, Help, Notifications, Reach, Reading, Typed, and Lines use LengthMetrics start/end and RTL mirroring",
        all(
            "LengthMetrics.vp(" in src and "start:" in src and "end:" in src
            for src in (door_text, help_text, notif_text, reach_text, typed_text, lines_text)
        )
        and "scale(this.seen.rtl ? { x: -1 } : { x: 1 })" in lines_text
        and "scale(this.seen.rtl ? { x: -1 } : { x: 1 })" in page_text,
    )
    ok(
        "Door and shared buttons enforce >=48 vp primary touch targets via FIRST_PRESS_HIGH, PRESS_HIGH, and BAR_BOX",
        "export const FIRST_PRESS_HIGH: number = 52;" in sizes_text
        and "export const PRESS_HIGH: number = 48;" in sizes_text
        and "export const BAR_BOX: number = 48;" in sizes_text
        and "high: FIRST_PRESS_HIGH" in door_text
        and "minHeight: PRESS_HIGH" in page_text
        and "minHeight: this.high" in page_text
        and ".height(BAR_BOX)" in page_text,
    )
    ok(
        "Interactive controls across Door, Page, Lines, and Typed set accessibilityGroup and accessibilityText",
        ".accessibilityGroup(true)" in door_text
        and ".accessibilityGroup(true)" in page_text
        and ".accessibilityText(this.label)" in page_text
        and ".accessibilityGroup(true)" in lines_text
        and ".accessibilityText(this.help.length > 0 ? this.name + ', ' + this.help : this.name)" in lines_text
        and ".accessibilityGroup(true)" in typed_text
        and ".accessibilityText(this.open ? this.hide : this.show)" in typed_text,
    )
    ok(
        "Notifications.ets handles loading, empty/401/403, offline (status 0), server error, retry, full dates, and read-on-tap",
        "status === 401 || status === 403" in notif_text
        and "status === 0 ? Feed.OFFLINE : Feed.REFUSED" in notif_text
        and "word(this.seen, 'problem.offline')" in notif_text
        and "wordFor(this.seen, 'problem-failed')" in notif_text
        and "word(this.seen, 'notifications.empty')" in notif_text
        and "dayInFull(this.seen, item.date)" in notif_text
        and "this.shell.send('POST', '/v1/notifications/read'" in notif_text
        and "this.shell.go(titleAddress(item.tile.title))" in notif_text,
    )
    ok(
        "Problem.ets wires WaitingScreen offline fallback to ProblemScreen and shell.retry()",
        "this.seen.offline" in problem_text
        and "word(this.seen, 'problem.offline')" in problem_text
        and "word(this.seen, 'problem.retry')" in problem_text
        and "this.shell.retry()" in problem_text,
    )
    ok(
        "contract/effects.ts builds signInAction, sendCodeAction, and signInCodeAction",
        "export function signInAction(email: string, password: string): Action" in effects_text
        and "export function sendCodeAction(email: string): Action" in effects_text
        and "export function signInCodeAction(email: string, code: string): Action" in effects_text,
    )

    keys = (
        "door.sign_in",
        "door.help",
        "signin.email",
        "signin.password",
        "signin.code",
        "signin.code.send",
        "help.check.ok",
        "help.check.fail",
        "problem.offline",
        "notifications.empty",
    )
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


def suite_runtime() -> None:
    print()
    print("== runtime behavioral checks for sign-in actions, help, reading, notifications, dates, and settings")
    root_text = no_comments((TOUCH / "Root.ets").read_text(encoding="utf-8"))
    effects_src = no_comments((HARMONY / "contract/effects.ts").read_text(encoding="utf-8"))
    help_src = no_comments((TOUCH / "Help.ets").read_text(encoding="utf-8"))
    reading_src = no_comments((TOUCH / "Reading.ets").read_text(encoding="utf-8"))
    notif_src = no_comments((TOUCH / "Notifications.ets").read_text(encoding="utf-8"))
    page_src = no_comments((TOUCH / "Page.ets").read_text(encoding="utf-8"))
    settings_src = no_comments((TOUCH / "Settings.ets").read_text(encoding="utf-8"))
    release_days_src = no_comments((TOUCH / "ReleaseDays.ts").read_text(encoding="utf-8"))
    words_src = no_comments((TOUCH / "Words.ets").read_text(encoding="utf-8"))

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
    if not ok("node is available for runtime checks", node is not None):
        return

    pieces = [
        extract_fn(effects_src, "signInAction"),
        extract_fn(effects_src, "sendCodeAction"),
        extract_fn(effects_src, "signInCodeAction"),
        extract_fn(help_src, "answersOf"),
        extract_fn(reading_src, "inLanguage"),
        extract_fn(reading_src, "wayOut"),
        extract_fn(notif_src, "kindKey"),
        extract_fn(page_src, "together"),
        extract_fn(page_src, "lineOf"),
        extract_fn(settings_src, "canManageAccount"),
        release_days_src,
        words_src,
    ]
    harness = (
        "\n\n".join(strip_types_for_node(piece) for piece in pieces)
        + r"""
const results = [];
const check = (what, cond, why = '') => results.push({ what, ok: Boolean(cond), why });

const signIn = signInAction('viewer@example.org', 'secret123');
check('signInAction returns contract sign_in action payload',
  JSON.stringify(signIn) === JSON.stringify({ action: 'sign_in', email: 'viewer@example.org', password: 'secret123' }),
  JSON.stringify(signIn));

const sendCode = sendCodeAction('viewer@example.org');
check('sendCodeAction returns contract send_code action payload',
  JSON.stringify(sendCode) === JSON.stringify({ action: 'send_code', email: 'viewer@example.org' }),
  JSON.stringify(sendCode));

const signInCode = signInCodeAction('viewer@example.org', '123456');
check('signInCodeAction returns contract sign_in_code action payload',
  signInCode.action === 'sign_in_code'
  && signInCode.email === 'viewer@example.org'
  && signInCode.code === '123456'
  && Object.keys(signInCode).length === 3,
  JSON.stringify(signInCode));

const topicAnswers = answersOf({
  id: 'watching',
  title: 'Watching',
  groups: [
    { id: 'g1', articles: [{ slug: 'start', title: 'Start' }] },
    { id: 'g2', articles: [] },
    { id: 'g3', articles: [{ slug: 'subs', title: 'Subtitles' }, { slug: 'audio', title: 'Audio' }] },
  ],
});
check('answersOf flattens topic groups in order',
  topicAnswers.map((a) => a.slug).join(',') === 'start,subs,audio',
  JSON.stringify(topicAnswers));

check('inLanguage appends lang query parameter with ? or & and skips empty',
  inLanguage('/v1/help', '') === '/v1/help'
  && inLanguage('/v1/help', 'ar') === '/v1/help?lang=ar'
  && inLanguage('/v1/help/search?q=sub', 'zh-Hans') === '/v1/help/search?q=sub&lang=zh-Hans');

check('wayOut allows only https:// and mailto: links',
  wayOut('https://example.org/help') === 'https://example.org/help'
  && wayOut('mailto:help@example.org') === 'mailto:help@example.org'
  && wayOut('http://example.org') === ''
  && wayOut('javascript:alert(1)') === ''
  && wayOut('/v1/help/articles/start') === ''
  && wayOut(undefined) === '');

check('kindKey maps all five notification kinds and blanks unknown kinds',
  kindKey('coming') === 'notification.coming'
  && kindKey('reminder_live') === 'notification.reminder_live'
  && kindKey('new_arrival') === 'notification.new_arrival'
  && kindKey('new_season') === 'notification.new_season'
  && kindKey('new_episode') === 'notification.new_episode'
  && kindKey('unknown_kind') === '');

check('together joins last two words with NBSP only for four or more words',
  together('Short three words') === 'Short three words'
  && together('Find answers about your account.') === 'Find answers about your\u00a0account.');

check('lineOf computes Inter line height matching Android Page.kt',
  lineOf(16) === Math.round(16 * 0.969) + Math.round(16 * 0.241));

check('canManageAccount allows adult profiles and blocks guests and Kids profiles',
  canManageAccount({ profiles: [{ id: 'p1', kids: false }], active: 'p1' }) === true
  && canManageAccount({ profiles: [{ id: 'p2', kids: true }], active: 'p2' }) === false
  && canManageAccount({ profiles: [{ id: 'p1', kids: false }], active: null }) === false
  && canManageAccount({ profiles: [], active: null }) === false);

const enSeen = { language: 'en', words: { 'language.digits': 'latn' }, offlineWords: {} };
Speaking.read(enSeen);
check('dayInFull formats British dates for English and returns blank for invalid dates',
  dayInFull(enSeen, '2026-12-29') === '29 December 2026'
  && dayInFull(enSeen, '2026-02-31') === ''
  && dayInFull(enSeen, 'not-a-date') === '',
  dayInFull(enSeen, '2026-12-29'));

const arSeen = { language: 'ar', words: { 'language.digits': 'arab' }, offlineWords: {} };
Speaking.read(arSeen);
const arDate = dayInFull(arSeen, '2026-12-29');
check('dayInFull formats Arabic dates with Arabic-Indic digits and no raw ISO fallback',
  arDate.includes('٢٩') && arDate.includes('٢٠٢٦') && !arDate.includes('2026'),
  arDate);

const filled = fill('Code {n} expires in {minutes} min ({n})', 'n', 6);
check('fill replaces every placeholder with bidi-isolated localized digits',
  filled === 'Code \u2068٦\u2069 expires in {minutes} min (\u2068٦\u2069)',
  filled);

console.log(JSON.stringify(results));
"""
    )
    with tempfile.TemporaryDirectory() as tmp:
        script = Path(tmp) / "door_runtime_check.js"
        script.write_text(harness, encoding="utf-8")
        proc = subprocess.run([node, str(script)], capture_output=True, text=True)
        if proc.returncode != 0:
            ok("runtime harness executed cleanly", False, proc.stderr.strip()[:400])
            return
        for item in json.loads(proc.stdout):
            ok(item["what"], item["ok"], item.get("why", ""))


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
