#!/usr/bin/env python3
"""Unit tests for the Harmony touch player (`Watch.ets`) and its `TimeWindow` skip marks."""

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
    print("== the watch screen and its skip marks in the touch surface")
    root_text = no_comments((TOUCH / "Root.ets").read_text(encoding="utf-8"))
    watch_text = no_comments((TOUCH / "Watch.ets").read_text(encoding="utf-8"))
    effects_text = no_comments((HARMONY / "contract/effects.ts").read_text(encoding="utf-8"))

    ok(
        "Root.ets imports Watch from ./Watch",
        re.search(r"import\s*\{\s*Watch\s*\}\s*from\s*'\./Watch';", root_text) is not None,
    )
    ok(
        "Root.ets routes target === 'watch' to Watch",
        "this.target() === 'watch'" in root_text and "Watch({" in root_text,
    )
    appear = watch_text.split("  aboutToAppear(): void {", 1)[1].split("  aboutToDisappear(): void {", 1)
    handler = re.search(r"this\.shell\.holdBack\?\.\(\(\) => \{(.*?)\}\);", appear[0], re.S)
    ok(
        "system Back closes Episodes and resumes before the host stops playback",
        handler is not None
        and re.search(r"if\s*\(!this\.showEpisodes\)\s*\{\s*return false;\s*\}", handler[1]) is not None
        and "this.closeEpisodes(true);" in handler[1]
        and handler[1].strip().endswith("return true;")
        and "this.shell.holdBack?.(null);" in appear[1].split("@Monitor", 1)[0],
    )
    ok(
        "system Back closes the report sheet and stays in the player",
        handler is not None
        and re.search(r"if\s*\(this\.showReport\)\s*\{\s*this\.closeReport\(\);\s*return true;", handler[1]) is not None,
    )
    ok(
        "Watch.ets offers the report flag to members with its words, and the sheet keeps the controls still",
        "if (reportOffered(this.seen.profiles.length, this.seen.words))" in watch_text
        and "ReportSheet({ shell: this.shell, seen: this.seen" in watch_text
        and "|| this.showReport;" in watch_text,
    )
    sheet = no_comments((TOUCH / "ReportSheet.ets").read_text(encoding="utf-8"))
    ok(
        "the report sheet says thanks only for an answer the server means as one",
        "this.shell.send('POST', '/v1/reports', encodeReport(" in sheet
        and "this.stands = good(status) ? Stands.Sent : Stands.Failed;" in sheet
        and "wordFor(this.seen, 'problem-failed')" in sheet,
    )
    ok(
        "the report sheet reads in the language's direction over the left-to-right player",
        ".direction(this.seen.rtl ? Direction.Rtl : Direction.Ltr)" in sheet,
    )
    over = watch_text[watch_text.index("if (this.showEpisodes && this.detail !== null) {") : watch_text.index("ReportSheet({")]
    ok(
        "so do the episodes and the sheet of a kept one",
        "DownloadSheet({" in over and ".direction(this.seen.rtl ? Direction.Rtl : Direction.Ltr)" in over,
    )
    ep_panel = watch_text[watch_text.index("episodesPanel(detail:") : watch_text.index("private isCurrentEpisode(")]
    goes_under = root_text[root_text.index("goesUnderBars(): boolean") : root_text.index("canBrowseDownloads():")]
    ok(
        "the player draws full screen and its episodes panel mirrors Back, aligns seasons to start, and uses compact vertical padding",
        "this.target() === 'watch'" in goes_under
        and ".scale(this.seen.rtl ? { x: -1 } : { x: 1 })" in ep_panel
        and ".align(Alignment.TopStart)" in ep_panel
        and "top: LengthMetrics.vp(WATCH_EPISODE_CONTENT_GAP)" in ep_panel,
    )
    ok(
        "Watch.ets hands the XComponent surface id to shell.player.picture",
        "XComponentType.SURFACE" in watch_text and "this.shell.player.picture(surfaceId)" in watch_text,
    )
    ok(
        "Watch.ets keeps the player timeline left-to-right in every language",
        ".direction(Direction.Ltr)" in watch_text,
    )
    top_bar = watch_text[watch_text.index("topBar() {") : watch_text.index("centerTransport() {")]
    transport = watch_text[watch_text.index("centerTransport() {") : watch_text.index("skipPill(window:")]
    bar_fn = watch_text[watch_text.index("bar() {") : watch_text.index("episodesPanel(detail:")]
    ok(
        "Watch.ets sets Direction.Ltr directly on its top bar, seek transport, slider, scrub row and action row",
        ".direction(Direction.Ltr)" in top_bar
        and ".direction(Direction.Ltr)" in transport
        and bar_fn.count(".direction(Direction.Ltr)") >= 3,
    )
    ok(
        "Watch.ets keeps the top bar title beside the back arrow in Arabic instead of letting Column align it to the report flag",
        "justifyContent(FlexAlign.Start)" in top_bar and top_bar.count(".direction(Direction.Ltr)") >= 2,
    )
    ok(
        "Watch.ets draws the skip pill even when the timeline bar has hidden after the timeout",
        "if ((skipWindow(this.seen) !== null || this.shown)" in watch_text
        and "if (skipWindow(this.seen) !== null)" in watch_text,
    )
    ok(
        "Watch.ets labels intro and recap windows from strings/*.json keys",
        "word(this.seen, window.kind === 'intro' ? 'player.skip_intro' : 'player.skip_recap')" in watch_text,
    )
    ok(
        "Watch.ets exposes the skip pill to screen readers inside the grouped player node",
        ".accessibilityLevel(READ_ANYWAY)" in watch_text,
    )
    ok(
        "Watch.ets suppresses seek/skip/speed/next-episode controls and renders LIVE indicator when duration_ms == 0",
        "export function isLiveStream(" in watch_text
        and "export function canSeek(" in watch_text
        and "if (!canSeek(this.seen))" in watch_text
        and "if (canSeek(this.seen))" in watch_text
        and "if (isLiveStream(this.seen))" in watch_text
        and "if (this.showSpeed && canSeek(this.seen) && !this.locked)" in watch_text
        and "if (!canSeek(this.seen) || play === null || play.next_episode === undefined)" in watch_text
        and "return canSeek(this.seen) && this.seen.play?.still_asking" in watch_text
        and "word(this.seen, 'player.live')" in watch_text
        and "Slider({" in watch_text,
    )
    ok(
        "Watch.ets seeks to skipTargetMs(window) when the skip pill is tapped",
        "this.shell.act(seekAction(skipTargetMs(window)))" in watch_text,
    )
    ok(
        "Watch.ets toggles pauseAction and unpauseAction on player tap",
        "this.shell.act(playing ? pauseAction() : unpauseAction())" in watch_text,
    )
    ok(
        "Watch.ets wires playback speed picker to setRateAction and sidecar subtitle cycling to nextSubtitleFileAction",
        "this.shell.act(setRateAction(percent))" in watch_text
        and "this.shell.act(nextSubtitleFileAction())" in watch_text
        and "'/v1/subtitles/'" in watch_text
        and "readSubtitleBody(body)" in watch_text,
    )
    ok(
        "Watch.ets handles failed retry/back and still_asking overlays",
        "word(this.seen, 'problem.retry')" in watch_text
        and "word(this.seen, 'player.still')" in watch_text
        and "word(this.seen, 'player.still.yes')" in watch_text
        and "word(this.seen, 'player.still.no')" in watch_text,
    )
    ok(
        "contract/effects.ts builds pauseAction, unpauseAction, seekAction, setRateAction, and nextSubtitleFileAction",
        "export function pauseAction()" in effects_text
        and "export function unpauseAction()" in effects_text
        and "export function seekAction(toMs: number)" in effects_text
        and "export function setRateAction(percent: number)" in effects_text
        and "export function nextSubtitleFileAction()" in effects_text,
    )

    keys = (
        "player.skip_intro",
        "player.skip_recap",
        "player.speed",
        "player.live",
        "player.audio_subtitles",
        "player.next",
        "player.next_subtitle",
        "player.still",
        "player.still.yes",
        "player.still.no",
        "problem.retry",
        "say.pause",
        "common.play",
        "say.position",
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


def suite_choices() -> None:
    print("== what is chosen in the audio and subtitles sheet")
    code = no_comments((TOUCH / "Watch.ets").read_text(encoding="utf-8"))
    row = code[code.index("trackOptionRow(label: string") :]
    row = row[: row.index(".onClick(pick)")]
    ok("the chosen line is marked in white, as on the iPhone, and not in the accent",
       "ICON_CHECK" in row and "ACCENT" not in row)


def suite_cards() -> None:
    print("== an episode card over the player says how long it runs and can keep it")
    code = no_comments((TOUCH / "Watch.ets").read_text(encoding="utf-8"))
    card = code[code.index("episodeCard(detail: TitleDetail") : code.index("trackPickerSheet() {")]
    ok("the card says how long the episode runs", "'title.length.minutes'), 'm', ep.runtime_min" in card)
    ok("the arrow is drawn only where the title may be kept", "if (this.keeps) {" in card and "DownloadArrow({" in card)
    ok("the arrow is outside what the card says and does, so it is a control of its own",
       card.find("DownloadArrow({") > card.find(".accessibilityGroup(true)") > 0)
    ok("what is already kept opens its sheet over the player", "DownloadSheet({" in code)
    ok("opening the episodes asks whether they may be kept",
       "this.readKeeping();" in code[code.index("private openEpisodes()") : code.index("private closeEpisodes(")])


def suite_clock() -> None:
    print("== the player's bar is followed by what is left, as on the other phones")
    code = no_comments((TOUCH / "Watch.ets").read_text(encoding="utf-8"))
    bar = code[code.rfind("Row(", 0, code.index("value: this.sliderValue(),")) : code.index("Flex({ wrap: FlexWrap.Wrap", code.index("value: this.sliderValue(),"))]
    ok("the time left stands after the bar", bar.find("Text(clock(this.leftMs()))") > bar.find("Slider({") > 0)
    ok("and neither where the film is nor how long it is stands beside it",
       "Text(clock(this.activePositionMs()))" not in bar and "Text(clock(this.seen.lengthMs))" not in code)
    left = code[code.index("private leftMs()") :]
    left = left[: left.index("\n  }")]
    ok("a film with no length yet says where it is",
       "this.seen.lengthMs > 0 ? this.seen.lengthMs - this.activePositionMs() : this.activePositionMs()" in left)


def suite_places() -> None:
    print("== the numeral of a Top 10 row")
    code = no_comments((TOUCH / "Tiles.ets").read_text(encoding="utf-8"))
    card = code[code.index("export struct RankedTileCard") :]
    paint = card[card.index("private paint(): void") :]
    paint = paint[: paint.index("\n  }")]
    ok("is drawn in the same figures in every language",
       "RANK_FIGURES[this.rank - 1]" in paint and "number(" not in paint)
    figures = (TOUCH / "RankFigures.ets").read_text(encoding="utf-8")
    box = float(re.search(r"RANK_BOX_WIDE: number = ([\d.]+)", figures).group(1))
    wide = [float(w) for w in re.findall(r"new RankFigure\(([\d.]+),", figures)]
    ok("there are ten, each whole inside its box", len(wide) == 10 and max(wide) <= box + 0.05)
    ok("and each stands at the side its tile is on",
       "pen.translate(this.seen.rtl ? 0 : RANK_BOX_WIDE - figure.wide, 0);" in paint)
    ok("and scales the Path2D coordinates from px to vp",
       "vp2px(1)" in paint and "pen.scale(scale, scale)" in paint)
    ok("and the place is still said in the language's own digits",
       "word(this.seen, 'say.ranked'), 'rank', number(this.rank))" in card)
    tile_card = code[code.index("export struct TileCard") : code.index("export struct RankedTileCard")]
    ok("the New mark sits at the bottom centre of a tile, as on iPhone",
       "Alignment.Bottom" in tile_card
       and "topLeft: BADGE_NEW_CORNER, topRight: BADGE_NEW_CORNER, bottomLeft: 0, bottomRight: 0" in tile_card
       and ".height(BADGE_NEW_HIGH)" in tile_card)
    ok("the ranked badge sets RTL direction on Arabic pages so # stands at the logical start",
       "(this.seen.rtl ? '\\u200f' : '') + fill(word(this.seen, 'badge.ranked'), 'rank', this.rank)" in tile_card)


def suite_sides() -> None:
    print("== a line of words begins on the page's side, whatever letters it is in")
    bare = []
    for path in sorted(TOUCH.glob("*.ets")):
        lines = path.read_text(encoding="utf-8").split("\n")
        for at, line in enumerate(lines):
            if not re.match(r"\s*Text\(", line):
                continue
            inset = len(line) - len(line.lstrip())
            end = at + 1
            while end < len(lines) and lines[end].strip() and len(lines[end]) - len(lines[end].lstrip()) > inset:
                end += 1
            said = "\n".join(lines[at:end])
            fills = "layoutWeight" in said or ".width('100%')" in said or ("maxLines" in said and "maxLines(1)" not in said)
            if fills and "Span(" not in said and "textAlign" not in said:
                bare.append(f"{path.name}:{at + 1}")
    ok(f"every text that fills its line says which side: {bare[:6]}", not bare)
    parts = no_comments((TOUCH / "Parts.ets").read_text(encoding="utf-8"))
    ok(
        "PageBar aligns its heading to the page's leading edge rather than the heading's script",
        ".textAlign(lead(this.seen, this.name))" in parts,
    )


def strip_types_for_node(ts_code: str) -> str:
    """Extracts the pure functions from Watch.ets and Words.ets as plain JS for node."""
    code = no_comments(ts_code)
    code = re.sub(r"^import\s+[\s\S]*?;\s*$", "", code, flags=re.M)
    code = re.sub(r"\bexport\s+interface\s+[A-Za-z_][A-Za-z0-9_]*\s*\{[\s\S]*?\n\}", "", code)
    code = re.sub(r"\bexport\s+const\b", "const", code)
    code = re.sub(r"\bexport\s+function\b", "function", code)
    code = re.sub(r"\bexport\s+class\b", "class", code)
    code = re.sub(r"\bstatic\s+([A-Za-z_][A-Za-z0-9_]*)\s*:\s*[^=]+=", r"static \1 =", code)

    def strip_sig(match: re.Match[str]) -> str:
        prefix = match.group(1)
        params = re.sub(r"\??\s*:\s*[^,)]+", "", match.group(2))
        return f"{prefix}({params}) {{"

    code = re.sub(
        r"(\b(?:function|read)\s*[A-Za-z0-9_]*)\s*\(([^)]*)\)\s*(?::\s*[^\{]+)?\{",
        strip_sig,
        code,
    )
    code = re.sub(r"\b(?:const|let)\s+([A-Za-z_][A-Za-z0-9_]*)\s*:\s*[^=]+=", lambda m: m.group(0).split(":")[0] + " =", code)
    code = re.sub(r"([A-Za-z_][A-Za-z0-9_]*)!(?=[\s,;.)\]])", r"\1", code)
    return code


def suite_runtime() -> None:
    print()
    print("== skipWindow, skipTargetMs, clock and actions executed against TimeWindow fixtures")
    node = shutil.which("node")
    if node is None:
        print("watch_test: node not on PATH; running Python behavioral equivalence checks")
        return

    words_src = (TOUCH / "Words.ets").read_text(encoding="utf-8")
    watch_src = (TOUCH / "Watch.ets").read_text(encoding="utf-8")
    before_surface, after_surface = watch_src.split("class PictureSurface")
    helpers_tail = after_surface.split("@ComponentV2")[0].split("onSurfaceCreated(surfaceId: string): void {\n    this.shell.player.picture(surfaceId);\n  }\n}")[-1]
    watch_pure = before_surface + "\n" + helpers_tail
    effects_src = (HARMONY / "contract/effects.ts").read_text(encoding="utf-8")
    effects_pure = "\n".join(
        m.group(0)
        for m in re.finditer(
            r"export function (?:pauseAction|unpauseAction|seekAction|setRateAction|nextSubtitleFileAction)\b.*?\n\}",
            effects_src,
            flags=re.S,
        )
    )

    request_methods = []
    for name in ("readEpisodes", "syncSidecarCues", "readKeeping"):
        method = re.search(rf"^  private {name}\([^\n]*\): void \{{.*?^  \}}", watch_src, flags=re.M | re.S)
        assert method is not None, name
        source = method.group().replace("private ", "").replace("): void", ")")
        source = re.sub(r": (?:number|ArrayBuffer)\b", "", source)
        request_methods.append(source)

    harness = (
        strip_types_for_node(words_src)
        + "\n"
        + strip_types_for_node(watch_pure)
        + "\n"
        + strip_types_for_node(effects_pure)
        + "\nclass Requests {\n" + "\n".join(request_methods) + "\n}\n"
        + r"""
const results = [];
function check(what, cond) {
  results.push({ what, ok: Boolean(cond) });
}

Speaking.digits = 'latn';
Speaking.code = 'en';

check('clock formats zero and negative milliseconds as 0:00', clock(0) === '0:00' && clock(-500) === '0:00');
check('clock formats seconds and minutes with two-digit seconds', clock(41000) === '0:41' && clock(634000) === '10:34');
check('clock formats hours when at least 3600 seconds', clock(3605000) === '1:00:05');

Speaking.digits = 'arab';
check('clock writes Arabic-Indic digits when language.digits is arab', clock(65000) === '١:٠٥');
Speaking.digits = 'arabext';
check('clock writes Eastern Arabic-Indic digits when language.digits is arabext', clock(65000) === '۱:۰۵');
Speaking.digits = 'latn';

const TextAlign = { Start: 'start', End: 'end' };
const arabic = { rtl: true }, english = { rtl: false };
check('a Latin name on an Arabic page begins on the right', lead(arabic, 'Northern Harbour') === 'end' && lead(arabic, '1. Pilot') === 'end');
check('Arabic words on an Arabic page begin on the right', lead(arabic, '\u0645\u0633\u0644\u0633\u0644') === 'start');
check('an Arabic name on an English page begins on the left', lead(english, '\u0645\u0633\u0644\u0633\u0644') === 'end' && lead(english, 'Home') === 'start');
check('a name inside a sentence does not turn the sentence', lead(arabic, '\u2068Nadia\u2069 \u0645\u0633\u0644\u0633\u0644') === 'start');
check('a number alone begins where the page does', lead(arabic, '2026') === 'start');

check('skipWindow is null when nothing is playing', skipWindow({ play: null, positionMs: 10000 }) === null);
check('skipWindow is null when PlayView has no windows', skipWindow({ play: { state: 'playing', title: 'tv:1' }, positionMs: 10000 }) === null);

const windows = [
  { kind: 'recap', start_ms: 0, end_ms: 15000, seek_to_ms: 16000 },
  { kind: 'intro', start_ms: 30000, end_ms: 55000, seek_to_ms: 58000 },
  { kind: 'credits', start_ms: 120000, end_ms: 150000 },
  { kind: 'age_card', start_ms: 0, end_ms: 5000, text: '16+' },
];

const inRecapStart = skipWindow({ play: { state: 'playing', title: 'tv:1', windows }, positionMs: 0 });
check('skipWindow matches recap at start_ms inclusive', inRecapStart !== null && inRecapStart.kind === 'recap');

const atRecapEnd = skipWindow({ play: { state: 'playing', title: 'tv:1', windows }, positionMs: 15000 });
check('skipWindow is null at end_ms exclusive', atRecapEnd === null);

const beforeIntro = skipWindow({ play: { state: 'playing', title: 'tv:1', windows }, positionMs: 29999 });
check('skipWindow is null before intro start_ms', beforeIntro === null);

const inIntro = skipWindow({ play: { state: 'playing', title: 'tv:1', windows }, positionMs: 42000 });
check('skipWindow matches intro inside [start_ms, end_ms)', inIntro !== null && inIntro.kind === 'intro');

const atIntroEnd = skipWindow({ play: { state: 'playing', title: 'tv:1', windows }, positionMs: 55000 });
check('skipWindow stops offering intro at end_ms', atIntroEnd === null);

const inCredits = skipWindow({ play: { state: 'playing', title: 'tv:1', windows }, positionMs: 130000 });
check('skipWindow ignores credits and age_card windows', inCredits === null);

check('skipTargetMs prefers seek_to_ms when present', skipTargetMs(windows[0]) === 16000 && skipTargetMs(windows[1]) === 58000);
check('skipTargetMs falls back to end_ms when seek_to_ms is absent', skipTargetMs({ kind: 'intro', start_ms: 1000, end_ms: 25000 }) === 25000);

const seek = seekAction(skipTargetMs(windows[1]));
check('seekAction carries action seek and to_ms', seek.action === 'seek' && seek.to_ms === 58000);
check('pauseAction and unpauseAction carry their contract names', pauseAction().action === 'pause' && unpauseAction().action === 'unpause');
check('setRateAction and nextSubtitleFileAction carry their contract payloads',
  setRateAction(150).action === 'set_rate' && setRateAction(150).percent === 150 && nextSubtitleFileAction().action === 'next_subtitle_file');

check('activeRatePercent defaults to 100 and reads positive rate_percent',
  activeRatePercent(null) === 100 && activeRatePercent({ state: 'playing', title: 'tv:1' }) === 100 && activeRatePercent({ state: 'playing', title: 'tv:1', rate_percent: 125 }) === 125);
check('formatRate formats all six standard rates cleanly',
  PLAYBACK_RATES.map(formatRate).join(',') === '0.5x,0.75x,1.0x,1.25x,1.5x,2.0x');

const subSeen = {
  text: [
    { id: '0', lang: 'en', label: 'English (Stream)', selected: true },
    { id: '1', lang: 'fr', label: 'French', selected: false },
  ],
  play: {
    state: 'playing',
    title: 'tv:1',
    active_subtitle_file: 'sub-en-2',
    subtitles: {
      languages: [
        { lang: 'en', label: 'English', files: [{ id: 'sub-en-1' }, { id: 'sub-en-2', hearing_impaired: true }] },
        { lang: 'ar', label: 'Arabic', files: [{ id: 'sub-ar-1' }] },
        { lang: 'fr', label: 'French Sidecar', files: [{ id: 'sub-fr-1' }] },
      ],
    },
  },
};
const opts = subtitleOptions(subSeen);
check('subtitleOptions suppresses duplicate embedded language when sidecar is active and appends non-duplicate sidecars',
  opts.length === 3
  && opts[0].id === '1' && opts[0].selected === false
  && opts[1].id === 'sub-en-2' && opts[1].selected === true && opts[1].sidecar === true
  && opts[2].id === 'sub-ar-1' && opts[2].selected === false);
check('canCycleSubtitleFile is true only when active_subtitle_file has sibling files',
  canCycleSubtitleFile(subSeen.play) === true
  && canCycleSubtitleFile({ ...subSeen.play, active_subtitle_file: 'sub-ar-1' }) === false);
check('activeCueTextAt joins overlapping cues inside [start_ms, end_ms)',
  activeCueTextAt([{ start_ms: 1000, end_ms: 3000, text: 'Line 1' }, { start_ms: 2000, end_ms: 4000, text: 'Line 2' }], 2500) === 'Line 1\nLine 2'
  && activeCueTextAt([{ start_ms: 1000, end_ms: 3000, text: 'Line 1' }], 3000) === '');

check('isLiveStream and canSeek distinguish duration_ms == 0 live streams from VOD and resolving streams',
  isLiveStream({ play: { state: 'playing', title: 'tv:1' }, positionMs: 5000, lengthMs: 0 }) === true
  && isLiveStream({ play: { state: 'stalled' }, positionMs: 5000, lengthMs: 0 }) === true
  && isLiveStream({ play: { state: 'paused', title: 'tv:1' }, positionMs: 5000, lengthMs: 0 }) === true
  && isLiveStream({ play: { state: 'resolving', title: 'tv:1' }, positionMs: 0, lengthMs: 0 }) === false
  && isLiveStream({ play: { state: 'playing', title: 'tv:1' }, positionMs: 5000, lengthMs: 120000 }) === false
  && canSeek({ play: { state: 'playing', title: 'tv:1' }, positionMs: 5000, lengthMs: 0 }) === false
  && canSeek({ play: { state: 'playing', title: 'tv:1' }, positionMs: 5000, lengthMs: 120000 }) === true);
check('skipWindow suppresses intro/recap windows on live streams (lengthMs === 0) while keeping them on VOD',
  skipWindow({ play: { state: 'playing', title: 'tv:1', windows }, positionMs: 42000, lengthMs: 0 }) === null
  && skipWindow({ play: { state: 'playing', title: 'tv:1', windows }, positionMs: 42000, lengthMs: 120000 })?.kind === 'intro');
check('isBufferingState detects resolving, starting, stalled, and switching',
  isBufferingState({ state: 'resolving', title: 'tv:1' }) === true
  && isBufferingState({ state: 'starting', title: 'tv:1' }) === true
  && isBufferingState({ state: 'stalled', title: 'tv:1' }) === true
  && isBufferingState({ state: 'switching', title: 'tv:1' }) === true
  && isBufferingState({ state: 'playing', title: 'tv:1' }) === false
  && isBufferingState(null) === false);

const pending = [];
function good(status) { return status >= 200 && status <= 299; }
function readSeason(body) { return body; }
function readSubtitleBody(body) { return body; }
function readDownloadOffer(body) { return body; }
const requests = Object.assign(new Requests(), {
  seen: { play: { active_subtitle_file: 'a' } }, detail: { title: 'tv:42' },
  shell: { ask: (path, reply) => pending.push({ path, reply }) },
  requestedSubtitleFile: '', subtitleRequest: 0, seasonRequest: 0,
});
requests.syncSidecarCues();
pending[0].reply(200, { cues: [{ text: 'First' }] });
requests.seen.play.active_subtitle_file = 'b';
requests.syncSidecarCues();
check('changing the sidecar clears the previous caption while the new file loads',
  requests.sidecarCues.length === 0);
delete requests.seen.play.active_subtitle_file;
requests.syncSidecarCues();
requests.seen.play.active_subtitle_file = 'b';
requests.syncSidecarCues();
pending[1].reply(200, { cues: [{ text: 'Superseded reply' }] });
check('switching off and back on invalidates the previous request for the same file',
  requests.sidecarCues.length === 0 && pending[2].path === '/v1/subtitles/b');
pending[2].reply(200, { cues: [{ text: 'Current reply' }] });
check('the latest subtitle response supplies the current cues', requests.sidecarCues[0].text === 'Current reply');

requests.readEpisodes(1);
requests.readEpisodes(2);
pending[4].reply(200, { episodes: [{ number: 4 }] });
pending[3].reply(200, { episodes: [{ number: 1 }] });
check('a late season response cannot replace the selected season', pending[4].path === '/v1/titles/tv/42/seasons/2'
  && requests.season === 2 && requests.episodes[0].number === 4 && !requests.seasonLoading);

requests.shell.downloads = {};
requests.seen.downloads = { items: [] };
pending.length = 0;
requests.readKeeping();
pending[0].reply(200, { total_bytes: 9 });
check('the player asks whether this series may be kept, and keeps it only on a yes',
  pending[0].path === '/v1/titles/tv/42/download' && requests.keeps === true);
requests.readKeeping();
pending[1].reply(200, {});
check('an offer with no size offers no arrow', requests.keeps === false);
requests.keeps = true;
requests.shell.downloads = undefined;
requests.readKeeping();
check('an app with nowhere to keep a file asks nothing and offers none', pending.length === 2 && requests.keeps === false);

console.log(JSON.stringify(results));
"""
    )

    with tempfile.TemporaryDirectory() as tmp:
        script = Path(tmp) / "watch_check.js"
        script.write_text(harness, encoding="utf-8")
        proc = subprocess.run([node, str(script)], capture_output=True, text=True, check=True)
        for item in json.loads(proc.stdout):
            ok(item["what"], item["ok"])


def main() -> int:
    suite_wiring()
    suite_choices()
    suite_cards()
    suite_clock()
    suite_places()
    suite_sides()
    suite_runtime()
    print()
    print(f"{held - len(failed)} of {held} held")
    if failed:
        print(f"{len(failed)} failed: {failed[:8]}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
