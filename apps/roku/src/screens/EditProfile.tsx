// The pages of a profile: its PIN, Add Profile and Edit Profile. What they do is `saved.ts`; this
// draws it. (`PinPanel.kt`, `AddProfile.kt`, `EditSteps.kt`, `LockSteps.kt`, `ProfileCard.kt`)

import { For, Show, createMemo, type JSX } from "@roku-sdk/solid";

import type { Profile } from "../contract";
import type { PictureRow, PinFocus } from "../focus";
import { ICON, icon } from "../icons";
import type { Word } from "../keys";
import { COLOUR, ROUND, SCREEN_HIGH, SCREEN_WIDE, SUB_EDGE, across, lineStart } from "../numbers";
import { PICTURES, PROFILE_CARD, PROFILE_PAGE, white } from "../parts";
import type { Pictures, Shell } from "../ports";
import { textWide } from "../type";
import { KEY, number, say, sayBoth } from "../words";
import { Keyboard, lettersSay } from "./Keyboard";
import { LanguageGrid } from "./LanguageGrid";
import { AgeTicket, Pill, ProfileFace, ageTicketWide, pillWide } from "./Parts";
import { scaledFont } from "./TypeFace";
import { screenRemote } from "./remote";
import { ageSaid, type PinCheck, type ProfileEditor, type ProfileLine } from "./saved";

interface MenuLine {
  word: string;
  icon?: string;
}

/** Rows of words. The one in focus is a white pill. (`Menu.kt`) */
function Menu(props: { lines: MenuLine[]; at: number; x: number; wide: number; rtl: boolean; scale: string }) {
  const wordsX = () => (props.lines.some((one) => one.icon !== undefined) ? 90 : 36);
  const wordsWide = () => props.wide - wordsX() - 24;
  return (
    <For each={props.lines}>
      {(line: MenuLine, idx: () => number) => {
        const on = () => idx() === props.at;
        const ink = () => (on() ? COLOUR.background : COLOUR.text);
        return (
          <group translation={[across(props.x, props.wide, props.rtl), PROFILE_PAGE.menuY + idx() * PROFILE_PAGE.lineStep]}>
            <Show when={on()}>
              <rectangle
                width={props.wide}
                height={PROFILE_PAGE.lineHigh}
                color={COLOUR.focus}
                effect={<effect borderRadius={ROUND.button(PROFILE_PAGE.lineHigh)} />}
              />
            </Show>
            <Show when={line.icon} keyed>
              {(name: string) => (
                <poster
                  width={34}
                  height={34}
                  translation={[across(33, 34, props.rtl, props.wide), Math.round((PROFILE_PAGE.lineHigh - 34) / 2)]}
                  blendColor={ink()}
                  uri={icon(name)}
                />
              )}
            </Show>
            <label
              text={line.word}
              translation={[across(wordsX(), wordsWide(), props.rtl, props.wide), 0]}
              width={wordsWide()}
              height={PROFILE_PAGE.lineHigh}
              horizAlign={lineStart(props.rtl)}
              vertAlign="center"
              maxLines={1}
              font={scaledFont("medium", on(), props.scale)}
              color={ink()}
            />
          </group>
        );
      }}
    </For>
  );
}

/** The heading of a page, and the line under it. (`PageHead.kt`) */
function PageHead(props: { title: string; help: string; rtl: boolean; scale: string }) {
  return (
    <group>
      <label
        text={props.title}
        translation={[across(SUB_EDGE, PROFILE_PAGE.headWide, props.rtl), PROFILE_PAGE.headY]}
        width={PROFILE_PAGE.headWide}
        horizAlign={lineStart(props.rtl)}
        maxLines={1}
        font={scaledFont("large", true, props.scale)}
        color={COLOUR.text}
      />
      <label
        text={props.help}
        translation={[across(SUB_EDGE, PROFILE_PAGE.headWide, props.rtl), PROFILE_PAGE.helpY]}
        width={PROFILE_PAGE.headWide}
        horizAlign={lineStart(props.rtl)}
        maxLines={2}
        wrap={true}
        font={scaledFont("medium", false, props.scale)}
        color={COLOUR.text}
      />
    </group>
  );
}

/** The profile large on the right, with what is being typed under it, and a line under that. (`ProfileCard.kt`) */
function ProfileCard(props: {
  person: Profile;
  text: string;
  typing: boolean;
  under: string | null;
  pictureOf: (url: string | null | undefined) => string | null;
  rtl: boolean;
  scale: string;
}) {
  const textAt = () => Math.min(PROFILE_CARD.textWide, textWide(props.text, 44));
  return (
    <group>
      <group translation={[across(PROFILE_CARD.faceX, PROFILE_CARD.face, props.rtl), PROFILE_CARD.faceY]}>
        <ProfileFace person={props.person} size={PROFILE_CARD.face} pictureOf={props.pictureOf} scale={props.scale} />
      </group>
      <group translation={[across(PROFILE_CARD.textX, PROFILE_CARD.textWide, props.rtl), 0]}>
        <label
          text={props.text}
          translation={[0, PROFILE_CARD.textY]}
          width={PROFILE_CARD.textWide}
          horizAlign="center"
          maxLines={1}
          font={scaledFont("large", false, props.scale)}
          color={COLOUR.text}
        />
        <Show when={props.typing}>
          <rectangle
            translation={[
              across(Math.round((PROFILE_CARD.textWide + textAt()) / 2) + 3, 3, props.rtl, PROFILE_CARD.textWide),
              PROFILE_CARD.textY + 4,
            ]}
            width={3}
            height={44}
            color={COLOUR.text}
          />
        </Show>
        <Show when={props.under} keyed>
          {(line: string) => (
            <label
              text={line}
              translation={[0, PROFILE_CARD.underY]}
              width={PROFILE_CARD.textWide}
              horizAlign="center"
              maxLines={3}
              wrap={true}
              font={scaledFont("medium", false, props.scale)}
              color={COLOUR.text}
            />
          )}
        </Show>
      </group>
    </group>
  );
}

/** The digits of a PIN, the one under the remote white. (`PinPanel.kt`) */
function PinBoxes(props: { pin: () => PinFocus; y: number; words: Record<string, string>; rtl: boolean; scale: string }) {
  const count = createMemo(() => props.pin().digits.length);
  const places = createMemo(() => Array.from({ length: count() }, (_, index) => index));
  const wide = () => count() * PROFILE_PAGE.box + (count() - 1) * PROFILE_PAGE.boxGap;
  return (
    <group translation={[Math.round((SCREEN_WIDE - wide()) / 2), props.y]}>
      <For each={places()}>
        {(index: number) => {
          const on = () => props.pin().at === index;
          return (
            <group
              translation={[
                across(index * (PROFILE_PAGE.box + PROFILE_PAGE.boxGap), PROFILE_PAGE.box, props.rtl, wide()),
                0,
              ]}
            >
              <rectangle
                width={PROFILE_PAGE.box}
                height={PROFILE_PAGE.box}
                color={on() ? COLOUR.focus : COLOUR.raised}
                effect={<effect borderRadius={ROUND.field} />}
              />
              <label
                text={number(props.pin().digits[index] ?? 0, say(props.words, KEY.digits))}
                width={PROFILE_PAGE.box}
                height={PROFILE_PAGE.box}
                horizAlign="center"
                vertAlign="center"
                font={scaledFont("large", true, props.scale)}
                color={on() ? COLOUR.background : COLOUR.text}
              />
            </group>
          );
        }}
      </For>
    </group>
  );
}

/** The face, the name, a line, the digits and why they were refused, down the middle of the page. */
function PinColumn(props: {
  person: Profile;
  top: number;
  prompt: string | null;
  pin: () => PinFocus;
  refused: string | null;
  words: Record<string, string>;
  pictureOf: (url: string | null | undefined) => string | null;
  rtl: boolean;
  scale: string;
}) {
  const boxesY = () => props.top + (props.prompt === null ? PROFILE_PAGE.boxesUnderName : PROFILE_PAGE.boxesUnderPrompt);
  const line = (text: string, y: number, tier: "medium" | "xlarge", color: string): JSX.Element => (
    <label
      text={text}
      translation={[SUB_EDGE, y]}
      width={SCREEN_WIDE - SUB_EDGE * 2}
      horizAlign="center"
      maxLines={1}
      font={scaledFont(tier, tier === "xlarge", props.scale)}
      color={color}
    />
  );
  return (
    <group>
      <group translation={[Math.round((SCREEN_WIDE - PROFILE_PAGE.face) / 2), props.top]}>
        <ProfileFace person={props.person} size={PROFILE_PAGE.face} pictureOf={props.pictureOf} scale={props.scale} />
      </group>
      {line(props.person.name, props.top + PROFILE_PAGE.nameUnderFace, "xlarge", COLOUR.text)}
      <Show when={props.prompt} keyed>
        {(prompt: string) => line(prompt, props.top + PROFILE_PAGE.promptUnderFace, "medium", COLOUR.muted)}
      </Show>
      <PinBoxes pin={props.pin} y={boxesY()} words={props.words} rtl={props.rtl} scale={props.scale} />
      <Show when={props.refused} keyed>
        {(why: string) => line(why, boxesY() + PROFILE_PAGE.box + 28, "medium", COLOUR.muted)}
      </Show>
    </group>
  );
}

interface PageProps {
  shell: Shell;
  pictures?: Pictures | undefined;
  /** Goes up at every change of the plain object the page draws. */
  tick: () => number;
}

function drawing(props: PageProps) {
  const seen = () => props.shell.seen();
  return {
    words: () => seen().words,
    rtl: () => seen().rtl,
    scale: () => seen().words[KEY.textScale] ?? "1",
    pictureOf: (url: string | null | undefined): string | null =>
      props.pictures !== undefined ? props.pictures.of(url) : (url ?? null),
  };
}

/** The PIN of a locked profile. (`PinPanel.kt`) */
export function PinPage(props: PageProps & { check: PinCheck }) {
  const { words, rtl, scale, pictureOf } = drawing(props);
  const pin = () => (props.tick(), props.check.pin);
  const refused = () => (props.tick(), props.check.refused === null ? null : say(words(), props.check.refused));
  const { ref } = screenRemote({
    read: (word: Word) => (props.check.press(word), true),
    rtl,
    says: () => sayBoth(refused() ?? props.check.person.name, number(pin().digits[pin().at] ?? 0, say(words(), KEY.digits))),
  });
  return (
    <group ref={ref}>
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={COLOUR.background} />
      <PinColumn
        person={props.check.person}
        top={PROFILE_PAGE.pinTop}
        prompt={say(words(), KEY.profilePinEnter)}
        pin={pin}
        refused={refused()}
        words={words()}
        pictureOf={pictureOf}
        rtl={rtl()}
        scale={scale()}
      />
    </group>
  );
}

const LINE_ICONS: Partial<Record<ProfileLine, string>> = {
  name: ICON.person,
  icon: ICON.face,
  language: ICON.language,
};

/** Add Profile and Edit Profile, whichever `editor` was opened as. */
export function EditProfile(props: PageProps & { editor: ProfileEditor }) {
  const { words, rtl, scale, pictureOf } = drawing(props);
  const seen = () => props.shell.seen();
  const editor = () => (props.tick(), props.editor);
  const page = createMemo(() => editor().page);
  const w = (key: string) => say(words(), key);
  const refused = () => {
    const why = editor().refused;
    return why === null ? null : w(why);
  };
  const adding = () => props.editor.person === null;
  const letters = () => page() === "add_name" || page() === "name" || page() === "password";
  const pins = () => page() === "pin" || page() === "pin_again";
  const done = () => (page() === "name" ? w(KEY.done) : w(KEY.next));

  /** The profile as the page shows it. One being added has no picture yet, only its first letter. */
  const person = (): Profile =>
    editor().person ?? {
      id: "",
      name: editor().keys.text.trim() === "" ? "+" : editor().keys.text,
      kids: page() === "add_kids" && editor().kidsAt === 1,
      has_pin: false,
      main: false,
    };

  const lineWord = (line: ProfileLine): string => {
    switch (line) {
      case "name":
        return w(KEY.profileName);
      case "icon":
        return w(KEY.profileIcon);
      case "language":
        return w(KEY.profileLanguage);
      case "lock":
        return w(person().has_pin ? KEY.profileLockRemove : KEY.profileLock);
      case "delete":
        return w(KEY.profileDelete);
    }
  };

  const lineCount = createMemo(() => editor().lines().length);
  const menuLines = createMemo<MenuLine[]>(() => {
    if (page() === "add_kids") return [{ word: w(KEY.profileAddKidsNo) }, { word: w(KEY.profileAddKidsYes) }];
    if (page() === "delete") return [{ word: w(KEY.profileDelete) }, { word: w(KEY.cancel) }];
    if (page() !== "menu") return [];
    void lineCount();
    return props.editor.lines().map((line) => {
      const drawn = line === "lock" ? (person().has_pin ? ICON.lockOpen : ICON.locked) : LINE_ICONS[line];
      return drawn === undefined ? { word: lineWord(line) } : { word: lineWord(line), icon: drawn };
    });
  });
  const menuAt = () =>
    page() === "add_kids" ? editor().kidsAt : page() === "delete" ? editor().askAt : editor().menuAt;

  const title = (): string => {
    if (adding()) return w(KEY.profileAdd);
    if (pins()) return w(KEY.profileLock);
    if (page() === "password") return w(person().has_pin ? KEY.profileLockRemove : KEY.profileLock);
    return w(page() === "language" ? KEY.profileLanguage : KEY.profileEdit);
  };

  const help = (): string => {
    switch (page()) {
      case "add_name":
        return w(KEY.profileAddHelp);
      case "add_kids":
        return refused() ?? w(KEY.profileAddKids);
      case "menu":
        return refused() ?? w(KEY.profileEditHelp);
      case "delete":
        return refused() ?? w(KEY.profileDeleteAsk);
      case "name":
        return w(KEY.profileNameHelp);
      case "icon":
        return refused() ?? w(KEY.profileIconHelp);
      case "language":
        return refused() ?? w(KEY.profileLanguageHelp);
      case "password":
        return w(KEY.profileLockPasswordHelp);
      case "pin":
        return w(KEY.profileLockPinHelp);
      case "pin_again":
        return w(KEY.profileLockConfirmHelp);
    }
  };

  const rows = createMemo<PictureRow[]>(() => {
    if (page() !== "icon") return [];
    return props.editor.rows(w(KEY.profileIconHistory));
  });

  function says(): string {
    const now = props.editor;
    if (letters()) return lettersSay(refused() ?? title(), now.keys, words(), done());
    if (pins()) return sayBoth(refused() ?? help(), number(now.pin.digits[now.pin.at] ?? 0, w(KEY.digits)));
    if (page() === "icon") return sayBoth(refused() ?? title(), rows()[now.pictures.row]?.label);
    if (page() === "language") return sayBoth(refused(), now.languages[now.gridAt]?.name ?? w(KEY.cancel));
    return sayBoth(refused(), menuLines()[menuAt()]?.word ?? w(KEY.done));
  }

  const { ref } = screenRemote({ read: (word: Word) => (props.editor.press(word), true), rtl, says });

  const cardText = () =>
    page() === "password" ? "•".repeat(Array.from(editor().keys.text).length) : letters() || adding() ? editor().keys.text : person().name;
  const cardUnder = (): string | null => {
    if (letters()) return refused();
    if (page() !== "menu" && page() !== "delete") return null;
    const code = person().language ?? seen().language;
    return editor().languages.find((one) => one.code === code)?.name ?? null;
  };

  return (
    <group ref={ref}>
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={COLOUR.background} />
      <Show when={page() === "icon"}>
        <PictureRowsView editor={editor} rows={rows()} pictureOf={pictureOf} rtl={rtl()} scale={scale()} />
        <ProfileCorner person={person()} pictureOf={pictureOf} rtl={rtl()} scale={scale()} />
      </Show>
      <PageHead title={title()} help={help()} rtl={rtl()} scale={scale()} />
      <Show when={letters()}>
        <Keyboard keys={() => editor().keys} words={words()} done={done()} rtl={rtl()} scale={scale()} />
      </Show>
      <Show when={menuLines().length > 0}>
        <Menu
          lines={menuLines()}
          at={menuAt()}
          x={page() === "menu" ? SUB_EDGE : SUB_EDGE - 36}
          wide={page() === "add_kids" ? 460 : 395}
          rtl={rtl()}
          scale={scale()}
        />
      </Show>
      <Show when={page() === "menu"}>
        <AgeNote
          words={words()}
          person={person()}
          limit={editor().limit}
          y={lineCount() > 4 ? PROFILE_PAGE.ageLowY : PROFILE_PAGE.ageY}
          rtl={rtl()}
          scale={scale()}
        />
        <Pill
          word={w(KEY.done)}
          on={editor().menuAt >= lineCount()}
          x={across(SUB_EDGE, pillWide(w(KEY.done), null, scale()), rtl())}
          y={PROFILE_PAGE.doneY}
          scale={scale()}
          rtl={rtl()}
        />
      </Show>
      <Show when={letters() || menuLines().length > 0}>
        <ProfileCard
          person={person()}
          text={cardText()}
          typing={letters()}
          under={cardUnder()}
          pictureOf={pictureOf}
          rtl={rtl()}
          scale={scale()}
        />
      </Show>
      <Show when={page() === "language"}>
        <LanguageGrid
          list={editor().languages}
          at={editor().gridAt}
          ticked={editor().ticked()}
          words={words()}
          rtl={rtl()}
          scale={scale()}
        />
      </Show>
      <Show when={pins()}>
        <PinColumn
          person={person()}
          top={PROFILE_PAGE.lockTop}
          prompt={null}
          pin={() => editor().pin}
          refused={refused()}
          words={words()}
          pictureOf={pictureOf}
          rtl={rtl()}
          scale={scale()}
        />
      </Show>
    </group>
  );
}

/** What this profile may watch. The server holds the rule, and this only says it. (`EditSteps.kt`) */
function AgeNote(props: {
  words: Record<string, string>;
  person: Profile;
  limit: string;
  y: number;
  rtl: boolean;
  scale: string;
}) {
  const said = () => ageSaid(props.words, props.person, props.limit);
  const factor = () => Math.max(1, Math.min(1.35, Number(props.scale) || 1));
  const wide = (word: string) => (word === "" ? 0 : Math.round(textWide(word, 28) * factor()));
  const label = (text: string, x: number, width: number): JSX.Element => (
    <label
      text={text}
      translation={[x, 0]}
      width={width}
      height={34}
      horizAlign="center"
      vertAlign="center"
      maxLines={1}
      font={scaledFont("small", true, props.scale)}
      color={COLOUR.text}
    />
  );
  return (
    <group>
      <Show
        when={said().ticket}
        keyed
        fallback={
          <group translation={[across(PROFILE_PAGE.ageX, wide(said().chip) + 20, props.rtl), props.y]}>
            <rectangle
              width={wide(said().chip) + 20}
              height={34}
              color={white(20)}
              effect={<effect borderRadius={ROUND.chip} />}
            />
            {label(said().chip, 0, wide(said().chip) + 20)}
          </group>
        }
      >
        {(ticket: { before: string; label: string; after: string }) => {
          const before = () => (ticket.before === "" ? 0 : wide(ticket.before) + 12);
          const middle = () => ageTicketWide(ticket.label, props.scale);
          const after = () => (ticket.after === "" ? 0 : wide(ticket.after) + 12);
          const total = () => before() + middle() + after();
          return (
            <group translation={[across(PROFILE_PAGE.ageX, total(), props.rtl), props.y]}>
              <Show when={ticket.before !== ""}>
                {label(ticket.before, across(0, wide(ticket.before), props.rtl, total()), wide(ticket.before))}
              </Show>
              <AgeTicket
                label={ticket.label}
                mark={{ label: props.limit, tone: "" }}
                x={across(before(), middle(), props.rtl, total())}
                y={0}
                scale={props.scale}
              />
              <Show when={ticket.after !== ""}>
                {label(ticket.after, across(before() + middle() + 12, wide(ticket.after), props.rtl, total()), wide(ticket.after))}
              </Show>
            </group>
          );
        }}
      </Show>
      <label
        text={said().line}
        translation={[across(PROFILE_PAGE.ageX, PROFILE_PAGE.ageWide, props.rtl), props.y + 48]}
        width={PROFILE_PAGE.ageWide}
        horizAlign={lineStart(props.rtl)}
        maxLines={2}
        wrap={true}
        font={scaledFont("medium", false, props.scale)}
        color={COLOUR.text}
      />
    </group>
  );
}

/** The profile small at the top, when the page needs the room. (`ProfileCard.kt`) */
function ProfileCorner(props: {
  person: Profile;
  pictureOf: (url: string | null | undefined) => string | null;
  rtl: boolean;
  scale: string;
}) {
  const faceX = PROFILE_CARD.textX + PROFILE_CARD.cornerWide - PROFILE_CARD.small;
  const nameWide = PROFILE_CARD.cornerWide - PROFILE_CARD.small - 30;
  return (
    <group>
      <label
        text={props.person.name}
        translation={[across(PROFILE_CARD.textX, nameWide, props.rtl), PROFILE_CARD.cornerY]}
        width={nameWide}
        height={PROFILE_CARD.small}
        horizAlign={props.rtl ? "left" : "right"}
        vertAlign="center"
        maxLines={1}
        font={scaledFont("medium", false, props.scale)}
        color={COLOUR.text}
      />
      <group translation={[across(faceX, PROFILE_CARD.small, props.rtl), PROFILE_CARD.cornerY]}>
        <ProfileFace person={props.person} size={PROFILE_CARD.small} pictureOf={props.pictureOf} scale={props.scale} />
      </group>
    </group>
  );
}

/** Rows of pictures by theme, the one with the remote at the top, with a label at the start of each. (`PictureRows.kt`) */
function PictureRowsView(props: {
  editor: () => ProfileEditor;
  rows: PictureRow[];
  pictureOf: (url: string | null | undefined) => string | null;
  rtl: boolean;
  scale: string;
}) {
  const top = createMemo(() => props.editor().pictures.row);
  return (
    <For each={props.rows}>
      {(row: PictureRow, index: () => number) => {
        const shown = () => index() >= top() && index() < top() + PICTURES.rowsShown;
        const at = createMemo(() => (props.editor(), props.editor().pictures.column(index())));
        const near = createMemo(() => {
          const from = Math.max(0, at() - 1);
          return row.pictures.slice(from, at() + PICTURES.ahead + 1);
        });
        return (
          <Show when={shown()}>
            <group translation={[0, PICTURES.y + (index() - top()) * PICTURES.down]}>
              <label
                text={row.label}
                translation={[across(90, 300, props.rtl), 94]}
                width={300}
                horizAlign="center"
                maxLines={2}
                wrap={true}
                font={scaledFont("medium", false, props.scale)}
                color={COLOUR.text}
              />
              <For each={near()}>
                {(picture: string) => {
                  const place = () => row.pictures.indexOf(picture) - at();
                  return (
                    <group translation={[across(PICTURES.x + place() * PICTURES.across, PICTURES.tile, props.rtl), 0]}>
                      <Show when={props.pictureOf(picture)} keyed>
                        {(url: string) => (
                          <poster
                            width={PICTURES.tile}
                            height={PICTURES.tile}
                            loadWidth={PICTURES.tile}
                            loadHeight={PICTURES.tile}
                            loadDisplayMode="scaleToZoom"
                            shaderCompatible={true}
                            effect={<effect borderRadius={ROUND.card} />}
                            uri={url}
                          />
                        )}
                      </Show>
                      <Show when={place() === 0 && index() === top()}>
                        <rectangle
                          width={PICTURES.tile}
                          height={PICTURES.tile}
                          color={COLOUR.none}
                          effect={<effect borderRadius={ROUND.card} borderWidth={4} borderColor={COLOUR.focus} />}
                        />
                      </Show>
                    </group>
                  );
                }}
              </For>
            </group>
          </Show>
        );
      }}
    </For>
  );
}
