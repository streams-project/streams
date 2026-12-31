import { CloseCross, PageBar } from './Parts';
// Downloads screen, storage bar, download mark, action sheet, title save controls, and local
// offline playback for touch devices. Ported from
// `apps/android/surfaces/phone/src/main/kotlin/streams/phone/downloads/{Downloads,Parts}.kt` and
// `apps/android/surfaces/phone/src/main/kotlin/streams/phone/title/Save.kt`.
import { LengthMetrics } from '@kit.ArkUI';
import {
  ADDRESS, DownloadCard, DownloadOp, DownloadState, DownloadView, Episode, EpisodeRef, TitleDetail,
  TitleKey,
} from '../../contract/contract';
import { downloadAction, localCloseCommand, localOpenCommand } from '../../contract/effects';
import { Pictures, Seen, Shell, Storage } from '../../ports/Ports';
import { BarAtFoot, phoneBar } from './BottomBar';
import { READ_ANYWAY, SKIP_ALL } from './Heard';
import {
  ICON_BACK, ICON_CHECK, ICON_DOWNLOAD, ICON_ERASE, ICON_ONWARD, ICON_PAUSE, ICON_PENCIL,
  ICON_PLAY, ICON_RESTART,
} from './Icons';
import { Art } from './Pictures';
import { wide } from './Pick';
import {
  BAR_BOX, BAR_BOX_EDGE, BAR_ICON, BAR_ROOM, CARD_PAD, DOWNLOAD_DELETE_MAX, DOWNLOAD_EMPTY_CIRCLE,
  DOWNLOAD_EMPTY_GAP, DOWNLOAD_EMPTY_HELP_LINE, DOWNLOAD_EMPTY_ICON, DOWNLOAD_EMPTY_PAD,
  DOWNLOAD_EMPTY_TITLE_TYPE, DOWNLOAD_LIST_TOP, DOWNLOAD_META_LINE, DOWNLOAD_META_TYPE,
  DOWNLOAD_NOTICE_LINE, DOWNLOAD_NOTICE_PAD_Y, DOWNLOAD_PICK_BOX, DOWNLOAD_PICK_ICON,
  DOWNLOAD_PLAY_DISC, DOWNLOAD_PLAY_EDGE, DOWNLOAD_PLAY_ICON, DOWNLOAD_RING_INNER_SHARE,
  DOWNLOAD_RING_STROKE, DOWNLOAD_ROW_GAP, DOWNLOAD_ROW_MAX, DOWNLOAD_SAVE_ICON,
  DOWNLOAD_SAVE_TOP, DOWNLOAD_TEXT_GAP, DOWNLOAD_THUMB_HIGH,
  DOWNLOAD_THUMB_WIDE, DOWNLOAD_TITLE_LINE, DOWNLOAD_TITLE_TYPE, HAIRLINE,
  ROW_START, SETTINGS_ROW_PAD_Y, SHEET_BAR_EDGE, SHEET_BAR_HIGH,
  SHEET_HANDLE_HIGH, SHEET_HANDLE_TOP, SHEET_HANDLE_WIDE, SHEET_ROW_HIGH, SHEET_ROW_ICON_GAP,
  SHEET_ROW_TYPE, STORAGE_BAR_CORNER, STORAGE_BAR_HIGH, STORAGE_CARD_PAD_X,
  STORAGE_CARD_PAD_Y, STORAGE_DOT, STORAGE_DOT_GAP, STORAGE_TEXT_TYPE, TITLE_BUTTON_WORD_GAP,
  TITLE_PLAY_HIGH, TITLE_PLAY_TYPE, WIDE_BUTTON_GAP, WIDE_BUTTON_HIGH, WIDE_BUTTON_TYPE,
} from './Sizes';
import {
  ACCENT, argb, BACK, BLACK, brandFont, CORNER_BUTTON, CORNER_CARD, CORNER_PANEL, INK, MUTED,
  PLATE, RAISED, round, SHEET_FILL,
} from './Theme';
import { fill, lead, number, Speaking, word } from './Words';

export function savedItems(seen: Seen): DownloadView[] {
  return seen.downloads?.items ?? [];
}

export function savedOf(seen: Seen, title: TitleKey, episode?: EpisodeRef): DownloadView | null {
  for (const item of savedItems(seen)) {
    if (item.title !== title) {
      continue;
    }
    const ep = item.episode;
    if (episode === undefined && ep === undefined) {
      return item;
    }
    if (episode !== undefined && ep !== undefined && ep.season === episode.season && ep.episode === episode.episode) {
      return item;
    }
  }
  return null;
}

export function cardOf(detail: TitleDetail, episode?: Episode, widthPx: number = 0): DownloadCard {
  const image = (episode !== undefined ? wide(episode.images, widthPx) : null) ?? wide(detail.images, widthPx);
  const card: DownloadCard = { name: detail.name };
  if (image !== null) {
    card.image = image;
  }
  if (episode !== undefined) {
    if (episode.name.length > 0) {
      card.episode_name = episode.name;
    }
    if (episode.runtime_min !== undefined && episode.runtime_min > 0) {
      card.runtime_min = episode.runtime_min;
    }
  } else if (detail.runtime_min !== undefined && detail.runtime_min > 0) {
    card.runtime_min = detail.runtime_min;
  }
  return card;
}

export function episodeMark(seen: Seen, episode: EpisodeRef): string {
  const season = fill(word(seen, 'title.season.number'), 'n', episode.season);
  const ep = fill(word(seen, 'title.episode'), 'n', episode.episode);
  if (season.length > 0 && ep.length > 0) {
    return season + ' · ' + ep;
  }
  return season.length > 0 ? season : ep;
}

/** A size as the phone's own settings count it: decimal MB/GB, tenths only in GB under 10. */
export function fileSize(seen: Seen, bytes: number): string {
  const safe = bytes > 0 ? bytes : 0;
  const tenths = Math.floor((safe + 50_000_000) / 100_000_000);
  if (tenths < 10) {
    return fill(word(seen, 'size.mb'), 'n', Math.floor((safe + 999_999) / 1_000_000));
  }
  const dot = Speaking.code.startsWith('de') || Speaking.code.startsWith('fr') || Speaking.code.startsWith('es')
    || Speaking.code.startsWith('it') || Speaking.code.startsWith('pt') || Speaking.code.startsWith('ru')
    || Speaking.code.startsWith('pl') || Speaking.code.startsWith('tr') || Speaking.code.startsWith('nl')
    ? ','
    : '.';
  const raw = tenths >= 100 || tenths % 10 === 0
    ? Math.floor((tenths + 5) / 10).toString()
    : Math.floor(tenths / 10).toString() + dot + (tenths % 10).toString();
  return fill(word(seen, 'size.gb'), 'n', number(raw));
}

/** Legend text with RTL isolate wrapping so Latin labels keep Arabic "[dot] label • size" order. */
export function storageLegendText(seen: Seen, label: string, bytes: number): string {
  const size = fileSize(seen, bytes);
  return seen.rtl ? '\u2068' + label + '\u2069 • ' + size : label + ' • ' + size;
}

export function downloadShare(item: DownloadView): number | null {
  const total = item.total_bytes;
  if (total === undefined || total <= 0) {
    return null;
  }
  const ratio = (item.bytes ?? 0) / total;
  return ratio < 0 ? 0 : (ratio > 1 ? 1 : ratio);
}

export function isStoppedDownload(state: DownloadState): boolean {
  return state === 'no_room' || state === 'failed' || state === 'expired';
}

export function stateWords(seen: Seen, item: DownloadView): string {
  const total = item.total_bytes;
  const part = total !== undefined
    ? fill(fill(word(seen, 'downloads.progress'), 'at', fileSize(seen, item.bytes ?? 0)), 'size', fileSize(seen, total))
    : '';
  switch (item.state) {
    case 'queued':
      return word(seen, 'downloads.queued');
    case 'running':
      return part.length > 0 ? part : word(seen, 'player.downloading');
    case 'paused':
      return part.length > 0 ? word(seen, 'player.paused') + ' · ' + part : word(seen, 'player.paused');
    case 'waiting_wifi':
      return word(seen, 'downloads.waiting_wifi');
    case 'waiting_connection':
      return word(seen, 'downloads.waiting_connection');
    case 'no_room':
      return word(seen, 'downloads.no_room');
    case 'failed':
      return word(seen, 'player.download_failed');
    case 'done':
      return total !== undefined ? fileSize(seen, total) : word(seen, 'player.downloaded');
    case 'expired':
      return word(seen, 'downloads.expired');
    default:
      return '';
  }
}

function formatMinutes(seen: Seen, minutes: number): string {
  if (minutes >= 60) {
    const held = fill(word(seen, 'title.length.hours'), 'h', Math.floor(minutes / 60));
    return fill(held, 'm', minutes % 60);
  }
  return fill(word(seen, 'title.length.minutes'), 'm', minutes);
}

class DownloadGroup {
  readonly key: string;
  readonly items: DownloadView[];

  constructor(key: string, items: DownloadView[]) {
    this.key = key;
    this.items = items;
  }
}

class SheetOption {
  readonly icon: Resource;
  readonly label: string;
  readonly run: () => void;

  constructor(icon: Resource, label: string, run: () => void) {
    this.icon = icon;
    this.label = label;
    this.run = run;
  }
}

/**
 * The mark of one download: a plain arrow for none, a ring filling with bytes, a tick in a full
 * ring when done, and restart when failed / expired / no room.
 */
@ComponentV2
export struct DownloadMark {
  @Param item: DownloadView | null = null;
  @Param compact: boolean = false;

  build() {
    if (this.item === null || isStoppedDownload(this.item.state)) {
      Image(this.item === null ? ICON_DOWNLOAD : ICON_RESTART)
        .width(this.compact ? DOWNLOAD_SAVE_ICON : BAR_ICON)
        .height(this.compact ? DOWNLOAD_SAVE_ICON : BAR_ICON)
        .fillColor(INK)
        .accessibilityLevel(SKIP_ALL)
    } else {
      Stack({ alignContent: Alignment.Center }) {
        Progress({
          value: this.percent(),
          total: 100,
          type: ProgressType.Ring,
        })
          .width(this.compact ? DOWNLOAD_SAVE_ICON : BAR_ICON)
          .height(this.compact ? DOWNLOAD_SAVE_ICON : BAR_ICON)
          .color(ACCENT)
          .backgroundColor(argb(INK, 0.3))
          .style({ strokeWidth: DOWNLOAD_RING_STROKE })
          .accessibilityLevel(SKIP_ALL)

        Image(this.innerIcon())
          .width(this.innerSize())
          .height(this.innerSize())
          .fillColor(INK)
          .accessibilityLevel(SKIP_ALL)
      }
      .width(this.compact ? DOWNLOAD_SAVE_ICON : BAR_ICON)
      .height(this.compact ? DOWNLOAD_SAVE_ICON : BAR_ICON)
    }
  }

  private innerSize(): number {
    return Math.round((this.compact ? DOWNLOAD_SAVE_ICON : BAR_ICON) * DOWNLOAD_RING_INNER_SHARE);
  }

  private percent(): number {
    if (this.item === null) {
      return 0;
    }
    if (this.item.state === 'done') {
      return 100;
    }
    return Math.round((downloadShare(this.item) ?? 0) * 100);
  }

  private innerIcon(): Resource {
    if (this.item?.state === 'done') {
      return ICON_CHECK;
    }
    if (this.item?.state === 'running') {
      return ICON_PAUSE;
    }
    return ICON_DOWNLOAD;
  }
}

/** Bottom action sheet for a single download item. */
@ComponentV2
export struct DownloadSheet {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  @Require @Param item: DownloadView;
  @Event play: () => void = () => {};
  @Event close: () => void = () => {};

  build() {
    Stack({ alignContent: Alignment.Bottom }) {
      Stack()
        .width('100%')
        .height('100%')
        .backgroundColor(argb(BLACK, 0.65))
        .accessibilityLevel(SKIP_ALL)
        .onClick(() => this.close())

      Column() {
        Stack()
          .width(SHEET_HANDLE_WIDE)
          .height(SHEET_HANDLE_HIGH)
          .backgroundColor(argb(INK, 0.3))
          .borderRadius(SHEET_HANDLE_HIGH)
          .margin({ top: LengthMetrics.vp(SHEET_HANDLE_TOP) })

        Row() {
          Text(this.heading())
            .textAlign(lead(this.seen, this.heading()))
            .fontFamily(brandFont(this.seen, 700))
            .fontSize(SHEET_ROW_TYPE)
            .fontWeight(FontWeight.Bold)
            .fontColor(INK)
            .maxLines(1)
            .textOverflow({ overflow: TextOverflow.Ellipsis })
            .layoutWeight(1)
          Stack() {
            CloseCross()
          }
          .width(BAR_BOX)
          .height(BAR_BOX)
          .onClick(() => this.close())
          .accessibilityGroup(true)
          .accessibilityText(word(this.seen, 'say.close'))
        }
        .width('100%')
        .height(SHEET_BAR_HIGH)
        .padding({ start: LengthMetrics.vp(CARD_PAD), end: LengthMetrics.vp(SHEET_BAR_EDGE) })
        .alignItems(VerticalAlign.Center)

        ForEach(this.options(), (opt: SheetOption) => {
          Row({ space: SHEET_ROW_ICON_GAP }) {
            Image(opt.icon)
              .width(BAR_ICON)
              .height(BAR_ICON)
              .fillColor(INK)
              .accessibilityLevel(SKIP_ALL)
            Text(opt.label)
              .textAlign(lead(this.seen, opt.label))
              .fontFamily(brandFont(this.seen, 600))
              .fontSize(SHEET_ROW_TYPE)
              .fontWeight(FontWeight.Medium)
              .fontColor(INK)
              .layoutWeight(1)
          }
          .width('100%')
          .height(SHEET_ROW_HIGH)
          .padding({ start: LengthMetrics.vp(CARD_PAD), end: LengthMetrics.vp(CARD_PAD) })
          .alignItems(VerticalAlign.Center)
          .onClick(() => {
            opt.run();
            this.close();
          })
          .focusable(true)
          .accessibilityGroup(true)
        }, (opt: SheetOption) => opt.label)
      }
      .width('100%')
      .padding({ bottom: LengthMetrics.vp(CARD_PAD) })
      .backgroundColor(SHEET_FILL)
      .borderRadius({ topLeft: CORNER_PANEL, topRight: CORNER_PANEL })
      .alignItems(HorizontalAlign.Center)
    }
    .width('100%')
    .height('100%')
  }

  private heading(): string {
    const ep = this.item.episode;
    if (ep === undefined) {
      return this.item.card.name;
    }
    const epName = this.item.card.episode_name ?? '';
    const mark = episodeMark(this.seen, ep);
    return epName.length > 0 ? mark + ' ' + epName : mark;
  }

  private act(op: DownloadOp): void {
    this.shell.act(downloadAction(op, this.item.title, this.item.episode, this.item.card));
  }

  private options(): SheetOption[] {
    const st = this.item.state;
    if (st === 'done') {
      return [
        new SheetOption(ICON_PLAY, word(this.seen, 'player.open_download'), () => this.play()),
        new SheetOption(ICON_ERASE, word(this.seen, 'player.delete_download'), () => this.act('remove')),
      ];
    }
    if (st === 'paused') {
      return [
        new SheetOption(ICON_DOWNLOAD, word(this.seen, 'downloads.resume'), () => this.act('resume')),
        new SheetOption(ICON_ERASE, word(this.seen, 'downloads.cancel'), () => this.act('remove')),
      ];
    }
    if (st === 'expired') {
      return [
        new SheetOption(ICON_RESTART, word(this.seen, 'downloads.again'), () => this.act('add')),
        new SheetOption(ICON_ERASE, word(this.seen, 'player.delete_download'), () => this.act('remove')),
      ];
    }
    if (st === 'failed' || st === 'no_room') {
      return [
        new SheetOption(ICON_RESTART, word(this.seen, 'say.try_again'), () => this.act('add')),
        new SheetOption(ICON_ERASE, word(this.seen, 'downloads.cancel'), () => this.act('remove')),
      ];
    }
    return [
      new SheetOption(ICON_PAUSE, word(this.seen, 'downloads.pause'), () => this.act('pause')),
      new SheetOption(ICON_ERASE, word(this.seen, 'downloads.cancel'), () => this.act('remove')),
    ];
  }
}

/**
 * Storage bar: everything else (white), this app's downloads (accent), and free space (muted),
 * with 8x8 colour squares and decimal MB/GB labels under a 12 vp bar.
 */
@ComponentV2
export struct StorageBar {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  @Param framed: boolean = false;

  @Local info: Storage | null = null;
  private lastStamp: string = '';

  aboutToAppear(): void {
    this.refresh();
  }

  @Monitor('seen')
  changed(): void {
    const stamp = this.stamp();
    if (stamp !== this.lastStamp) {
      this.refresh();
    }
  }

  private stamp(): string {
    let bytes = 0;
    const states: string[] = [];
    for (const item of savedItems(this.seen)) {
      bytes += item.bytes ?? 0;
      states.push(item.state);
    }
    return Math.floor(bytes / 100_000_000).toString() + ':' + states.join(',');
  }

  private refresh(): void {
    const port = this.shell.downloads;
    if (port === undefined) {
      return;
    }
    this.lastStamp = this.stamp();
    port.storage().then(
      (s: Storage) => {
        this.info = s;
      },
      () => {},
    );
  }

  build() {
    if (this.info !== null && this.info.total > 0) {
      if (this.framed) {
        Column() {
          this.inner(this.info)
        }
        .width('100%')
        .padding({
          start: LengthMetrics.vp(STORAGE_CARD_PAD_X),
          end: LengthMetrics.vp(STORAGE_CARD_PAD_X),
          top: LengthMetrics.vp(STORAGE_CARD_PAD_Y),
          bottom: LengthMetrics.vp(STORAGE_CARD_PAD_Y),
        })
        .backgroundColor(PLATE)
        .border({ width: HAIRLINE, color: argb(INK, 0.08) })
        .borderRadius(CORNER_CARD)
      } else {
        this.inner(this.info)
      }
    }
  }

  @Builder
  inner(found: Storage) {
    Column({ space: STORAGE_BAR_HIGH }) {
      Row() {
        if (this.otherBytes(found) > 0) {
          Stack()
            .layoutWeight(this.otherBytes(found))
            .height('100%')
            .backgroundColor(INK)
        }
        if (found.used > 0) {
          Stack()
            .layoutWeight(found.used)
            .height('100%')
            .backgroundColor(ACCENT)
        }
        if (found.free > 0) {
          Stack()
            .layoutWeight(found.free)
            .height('100%')
            .backgroundColor(MUTED)
        }
      }
      .width('100%')
      .height(STORAGE_BAR_HIGH)
      .borderRadius(STORAGE_BAR_CORNER)
      .clip(true)
      .accessibilityLevel(SKIP_ALL)

      Row() {
        this.legend(INK, word(this.seen, 'downloads.used'), this.otherBytes(found))
        this.legend(ACCENT, this.seen.brand, found.used)
        this.legend(MUTED, word(this.seen, 'downloads.free'), found.free)
      }
      .width('100%')
      .justifyContent(FlexAlign.SpaceBetween)
      .alignItems(VerticalAlign.Center)
    }
    .width('100%')
  }

  @Builder
  legend(ink: string, label: string, bytes: number) {
    Row({ space: STORAGE_DOT_GAP }) {
      Stack()
        .width(STORAGE_DOT)
        .height(STORAGE_DOT)
        .backgroundColor(ink)
        .accessibilityLevel(SKIP_ALL)
      Text(storageLegendText(this.seen, label, bytes))
        .fontFamily(brandFont(this.seen, 400))
        .fontSize(STORAGE_TEXT_TYPE)
        .fontColor(MUTED)
        .direction(this.seen.rtl ? Direction.Rtl : Direction.Ltr)
        .maxLines(1)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
    }
    .alignItems(VerticalAlign.Center)
  }

  private otherBytes(found: Storage): number {
    const rest = found.total - found.free - found.used;
    return rest > 0 ? rest : 0;
  }
}

/** Downloads screen: films and series rows, series drill-in, edit/delete, notices, and storage bar. */
@ComponentV2
export struct DownloadsScreen {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  @Require @Param pictures: Pictures;
  @Param offline: boolean = false;
  @Param startEditing: boolean = false;
  @Param topInset: number = 0;
  @Param bottomInset: number = 0;
  @Event onBack: () => void = () => {};

  @Local openSeries: TitleKey | null = null;
  @Local editing: boolean = false;
  @Local picked: string[] = [];
  @Local sheetKey: string | null = null;
  @Local failedToOpen: boolean = false;

  aboutToAppear(): void {
    this.shell.holdBack?.(() => {
      this.handleBack();
      return true;
    }, 'downloads');
    if (this.startEditing && savedItems(this.seen).length > 0) {
      this.editing = true;
    }
  }

  aboutToDisappear(): void {
    this.shell.holdBack?.(null, 'downloads');
  }

  @Monitor('seen')
  reconcile(): void {
    const all = savedItems(this.seen);
    if (all.length === 0 || (this.openSeries !== null && this.seriesItems().length === 0)) {
      this.openSeries = null;
      this.leaveEdit();
    } else if (this.picked.length > 0) {
      const available = new Set<string>(all.map((item: DownloadView) => item.key));
      this.picked = this.picked.filter((key: string) => available.has(key));
    }
    if (this.sheetKey !== null && this.sheetItem() === null) {
      this.sheetKey = null;
    }
  }

  private seriesItems(): DownloadView[] {
    if (this.openSeries === null) {
      return [];
    }
    const list: DownloadView[] = [];
    for (const item of savedItems(this.seen)) {
      if (item.title === this.openSeries) {
        list.push(item);
      }
    }
    list.sort((a: DownloadView, b: DownloadView) => {
      const sa = a.episode?.season ?? 0;
      const sb = b.episode?.season ?? 0;
      if (sa !== sb) {
        return sa - sb;
      }
      return (a.episode?.episode ?? 0) - (b.episode?.episode ?? 0);
    });
    return list;
  }

  private groups(): DownloadGroup[] {
    const inside = this.seriesItems();
    if (this.openSeries !== null && inside.length > 0) {
      return inside.map((item: DownloadView) => new DownloadGroup(item.key, [item]));
    }
    const order: string[] = [];
    const byTitle: Map<string, DownloadView[]> = new Map();
    for (const item of savedItems(this.seen)) {
      const list = byTitle.get(item.title);
      if (list === undefined) {
        order.push(item.title);
        byTitle.set(item.title, [item]);
      } else {
        list.push(item);
      }
    }
    const out: DownloadGroup[] = [];
    for (const title of order) {
      const held = byTitle.get(title);
      if (held !== undefined && held.length > 0) {
        out.push(new DownloadGroup(held[0].key, held));
      }
    }
    return out;
  }

  private leaveEdit(): void {
    this.editing = false;
    this.picked = [];
  }

  private handleBack(): void {
    if (this.sheetKey !== null) {
      this.sheetKey = null;
    } else if (this.editing) {
      this.leaveEdit();
    } else if (this.openSeries !== null) {
      this.openSeries = null;
    } else {
      this.onBack();
    }
  }

  private playItem(item: DownloadView): void {
    this.failedToOpen = false;
    this.shell.openDownload(item.key, () => {
      this.failedToOpen = true;
    });
  }

  private isPicked(held: DownloadView[]): boolean {
    for (const item of held) {
      if (this.picked.indexOf(item.key) < 0) {
        return false;
      }
    }
    return held.length > 0;
  }

  private togglePick(held: DownloadView[]): void {
    if (this.isPicked(held)) {
      const removeKeys = new Set<string>(held.map((i: DownloadView) => i.key));
      this.picked = this.picked.filter((k: string) => !removeKeys.has(k));
    } else {
      const next = this.picked.slice();
      for (const item of held) {
        if (next.indexOf(item.key) < 0) {
          next.push(item.key);
        }
      }
      this.picked = next;
    }
  }

  private removePicked(): void {
    const selected = new Set<string>(this.picked);
    for (const item of savedItems(this.seen)) {
      if (selected.has(item.key)) {
        this.shell.act(downloadAction('remove', item.title, item.episode));
      }
    }
    this.leaveEdit();
  }

  private sheetItem(): DownloadView | null {
    if (this.sheetKey === null) {
      return null;
    }
    for (const item of savedItems(this.seen)) {
      if (item.key === this.sheetKey) {
        return item;
      }
    }
    return null;
  }

  private noConnection(): boolean {
    if (this.offline || this.seen.offline) {
      return true;
    }
    return savedItems(this.seen).some((item: DownloadView) => item.state === 'waiting_connection');
  }

  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      Column() {
        this.topBar()

        if (this.noConnection()) {
          this.notice(word(this.seen, 'downloads.offline'))
        }
        if (this.failedToOpen) {
          this.notice(word(this.seen, 'downloads.open_error'))
        }

        if (savedItems(this.seen).length === 0) {
          this.emptyState()
        } else {
          if (this.openSeries === null) {
            Column() {
              StorageBar({ shell: this.shell, seen: this.seen, framed: true })
                .constraintSize({ maxWidth: DOWNLOAD_ROW_MAX })
            }
            .width('100%')
            .padding({
              start: LengthMetrics.vp(ROW_START),
              end: LengthMetrics.vp(ROW_START),
              top: LengthMetrics.vp(BAR_BOX_EDGE),
              bottom: LengthMetrics.vp(DOWNLOAD_LIST_TOP),
            })
            .alignItems(HorizontalAlign.Center)
          }

          List({ space: DOWNLOAD_ROW_GAP }) {
            Repeat<DownloadGroup>(this.groups())
              .each((held: RepeatItem<DownloadGroup>) => {
                ListItem() {
                  this.row(held.item.items)
                }
              })
              .key((group: DownloadGroup) => group.key)
              .virtualScroll()

            ListItem() {
              Stack().height(BAR_ROOM + WIDE_BUTTON_GAP)
            }
          }
          .layoutWeight(1)
          .width('100%')
          .scrollBar(BarState.Off)
          .contentStartOffset(DOWNLOAD_LIST_TOP)
          .alignListItem(ListItemAlign.Center)
        }
      }
      .width('100%')
      .height('100%')
      .padding({ top: LengthMetrics.vp(this.topInset) })
      .accessibilityLevel(this.sheetItem() === null ? 'auto' : SKIP_ALL)

      if (this.editing) {
        this.deleteBar()
      } else if (this.seen.nav.length > 0 && this.sheetItem() === null) {
        BarAtFoot({
          items: phoneBar(this.shell, this.seen, 'mine', null),
          seen: this.seen,
          pictures: this.pictures,
          bottomInset: this.bottomInset,
        })
      }

      if (this.sheetItem() !== null) {
        DownloadSheet({
          shell: this.shell,
          seen: this.seen,
          item: this.sheetItem()!,
          play: () => {
            const target = this.sheetItem();
            if (target !== null) {
              this.playItem(target);
            }
          },
          close: () => {
            this.sheetKey = null;
          },
        })
      }
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BACK)
  }

  @Builder
  topBar() {
    PageBar({
      seen: this.seen,
      name: this.openSeries !== null && this.seriesItems().length > 0
        ? this.seriesItems()[0].card.name
        : word(this.seen, 'downloads.title'),
      back: () => this.handleBack(),
    }) {
      this.topBarAction()
    }
  }

  @Builder
  topBarAction() {
    if (this.editing) {
      Row() {
        Text(word(this.seen, 'common.done'))
          .fontFamily(brandFont(this.seen, 700))
          .fontSize(WIDE_BUTTON_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
      }
      .constraintSize({ minHeight: BAR_BOX })
      .padding({ start: LengthMetrics.vp(CARD_PAD), end: LengthMetrics.vp(CARD_PAD) })
      .alignItems(VerticalAlign.Center)
      .onClick(() => this.leaveEdit())
      .focusable(true)
      .accessibilityGroup(true)
    } else if (savedItems(this.seen).length > 0) {
      Stack() {
        Image(ICON_PENCIL)
          .width(BAR_ICON)
          .height(BAR_ICON)
          .fillColor(INK)
          .accessibilityLevel(SKIP_ALL)
      }
      .width(BAR_BOX)
      .height(BAR_BOX)
      .margin({ end: LengthMetrics.vp(BAR_BOX_EDGE) })
      .onClick(() => {
        this.editing = true;
      })
      .focusable(true)
      .accessibilityGroup(true)
      .accessibilityLevel(READ_ANYWAY)
      .accessibilityText(word(this.seen, 'profiles.edit'))
    }
  }

  @Builder
  notice(says: string) {
    if (says.length > 0) {
      Column() {
        Text(says)
          .textAlign(lead(this.seen, says))
          .fontFamily(brandFont(this.seen, 400))
          .fontSize(DOWNLOAD_TITLE_TYPE)
          .lineHeight(DOWNLOAD_NOTICE_LINE)
          .fontColor(INK)
          .width('100%')
          .padding({
            start: LengthMetrics.vp(CARD_PAD),
            end: LengthMetrics.vp(CARD_PAD),
            top: LengthMetrics.vp(DOWNLOAD_NOTICE_PAD_Y),
            bottom: LengthMetrics.vp(DOWNLOAD_NOTICE_PAD_Y),
          })
          .backgroundColor(PLATE)
          .borderRadius(CORNER_CARD)
      }
      .width('100%')
      .padding({
        start: LengthMetrics.vp(ROW_START),
        end: LengthMetrics.vp(ROW_START),
        top: LengthMetrics.vp(DOWNLOAD_LIST_TOP),
        bottom: LengthMetrics.vp(DOWNLOAD_LIST_TOP),
      })
    }
  }

  @Builder
  emptyState() {
    Column() {
      Stack() {
        Image(ICON_DOWNLOAD)
          .width(DOWNLOAD_EMPTY_ICON)
          .height(DOWNLOAD_EMPTY_ICON)
          .fillColor(MUTED)
          .accessibilityLevel(SKIP_ALL)
      }
      .width(DOWNLOAD_EMPTY_CIRCLE)
      .height(DOWNLOAD_EMPTY_CIRCLE)
      .backgroundColor(PLATE)
      .borderRadius(round(CORNER_BUTTON, DOWNLOAD_EMPTY_CIRCLE))

      Text(word(this.seen, 'downloads.empty'))
        .fontFamily(brandFont(this.seen, 700))
        .fontSize(DOWNLOAD_EMPTY_TITLE_TYPE)
        .fontWeight(FontWeight.Bold)
        .fontColor(INK)
        .textAlign(TextAlign.Center)
        .margin({ top: LengthMetrics.vp(DOWNLOAD_EMPTY_GAP) })

      Text(word(this.seen, 'downloads.help'))
        .fontFamily(brandFont(this.seen, 400))
        .fontSize(WIDE_BUTTON_TYPE)
        .lineHeight(DOWNLOAD_EMPTY_HELP_LINE)
        .fontColor(MUTED)
        .textAlign(TextAlign.Center)
        .margin({ top: LengthMetrics.vp(DOWNLOAD_LIST_TOP) })

      if (this.seen.nav.length > 0) {
        Row() {
          Text(word(this.seen, 'downloads.find'))
            .fontFamily(brandFont(this.seen, 700))
            .fontSize(WIDE_BUTTON_TYPE)
            .fontWeight(FontWeight.Bold)
            .fontColor(BLACK)
        }
        .height(WIDE_BUTTON_HIGH)
        .padding({ start: LengthMetrics.vp(DOWNLOAD_EMPTY_GAP), end: LengthMetrics.vp(DOWNLOAD_EMPTY_GAP) })
        .margin({ top: LengthMetrics.vp(DOWNLOAD_EMPTY_GAP) })
        .backgroundColor(INK)
        .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
        .justifyContent(FlexAlign.Center)
        .alignItems(VerticalAlign.Center)
        .onClick(() => {
          this.onBack();
          this.shell.go(ADDRESS.HOME);
        })
        .accessibilityGroup(true)
      }
    }
    .layoutWeight(1)
    .width('100%')
    .padding({
      start: LengthMetrics.vp(DOWNLOAD_EMPTY_PAD),
      end: LengthMetrics.vp(DOWNLOAD_EMPTY_PAD),
      bottom: LengthMetrics.vp(BAR_ROOM),
    })
    .justifyContent(FlexAlign.Center)
    .alignItems(HorizontalAlign.Center)
  }

  @Builder
  row(held: DownloadView[]) {
    Row() {
      Row() {
        Stack({ alignContent: Alignment.Center }) {
          Art({
            url: held[0].card.image ?? null,
            wide: DOWNLOAD_THUMB_WIDE,
            high: DOWNLOAD_THUMB_HIGH,
            pictures: this.pictures,
          })
            .opacity(!this.isSeriesGroup(held) && held[0].state !== 'done' ? 0.5 : 1)

          if (!this.isSeriesGroup(held) && held[0].state === 'done' && !this.editing) {
            Stack({ alignContent: Alignment.Center }) {
              Image(ICON_PLAY)
                .width(DOWNLOAD_PLAY_ICON)
                .height(DOWNLOAD_PLAY_ICON)
                .fillColor(INK)
                .accessibilityLevel(SKIP_ALL)
            }
            .width(DOWNLOAD_PLAY_DISC)
            .height(DOWNLOAD_PLAY_DISC)
            .backgroundColor(argb(BLACK, 0.5))
            .border({ width: DOWNLOAD_PLAY_EDGE, color: argb(INK, 0.85) })
            .borderRadius(round(CORNER_BUTTON, DOWNLOAD_PLAY_DISC))
            .accessibilityLevel(SKIP_ALL)
          }
        }
        .width(DOWNLOAD_THUMB_WIDE)
        .height(DOWNLOAD_THUMB_HIGH)
        .backgroundColor(PLATE)
        .borderRadius(CORNER_CARD)
        .clip(true)

        Column({ space: DOWNLOAD_TEXT_GAP }) {
          Text(this.rowName(held))
            .textAlign(lead(this.seen, this.rowName(held)))
            .fontFamily(brandFont(this.seen, 700))
            .fontSize(DOWNLOAD_TITLE_TYPE)
            .lineHeight(DOWNLOAD_TITLE_LINE)
            .fontWeight(FontWeight.Bold)
            .fontColor(INK)
            .maxLines(2)
            .textOverflow({ overflow: TextOverflow.Ellipsis })
          if (this.rowFacts(held).length > 0) {
            Text(this.rowFacts(held))
              .fontFamily(brandFont(this.seen, 400))
              .fontSize(DOWNLOAD_META_TYPE)
              .fontColor(MUTED)
              .maxLines(1)
              .textOverflow({ overflow: TextOverflow.Ellipsis })
          }
          Text(this.rowState(held))
            .textAlign(lead(this.seen, this.rowState(held)))
            .fontFamily(brandFont(this.seen, 400))
            .fontSize(DOWNLOAD_META_TYPE)
            .lineHeight(DOWNLOAD_META_LINE)
            .fontColor(isStoppedDownload(this.loudItem(held).state) ? INK : MUTED)
            .maxLines(2)
            .textOverflow({ overflow: TextOverflow.Ellipsis })
        }
        .layoutWeight(1)
        .padding({ start: LengthMetrics.vp(ROW_START) })
        .alignItems(HorizontalAlign.Start)
      }
      .layoutWeight(1)
      .alignItems(VerticalAlign.Center)
      .onClick(() => {
        if (this.editing) {
          this.togglePick(held);
        } else if (this.isSeriesGroup(held)) {
          this.openSeries = held[0].title;
        } else if (held[0].state === 'done') {
          this.playItem(held[0]);
        } else {
          this.sheetKey = held[0].key;
        }
      })
      .accessibilityGroup(true)
      .accessibilitySelected(this.editing && this.isPicked(held))
      .accessibilityDescription(this.editing && this.isPicked(held) ? word(this.seen, 'say.chosen') : '')

      if (this.editing) {
        Stack({ alignContent: Alignment.Center }) {
          Stack({ alignContent: Alignment.Center }) {
            if (this.isPicked(held)) {
              Image(ICON_CHECK)
                .width(DOWNLOAD_PICK_ICON)
                .height(DOWNLOAD_PICK_ICON)
                .fillColor(INK)
                .accessibilityLevel(SKIP_ALL)
            }
          }
          .width(DOWNLOAD_PICK_BOX)
          .height(DOWNLOAD_PICK_BOX)
          .backgroundColor(this.isPicked(held) ? ACCENT : argb(BLACK, 0))
          .border({ width: DOWNLOAD_PLAY_EDGE, color: this.isPicked(held) ? ACCENT : MUTED })
          .borderRadius(round(CORNER_BUTTON, DOWNLOAD_PICK_BOX))
        }
        .width(BAR_BOX)
        .height(BAR_BOX)
        .onClick(() => this.togglePick(held))
        .accessibilityLevel(SKIP_ALL)
      } else if (this.isSeriesGroup(held)) {
        Stack({ alignContent: Alignment.Center }) {
          Image(ICON_ONWARD)
            .width(BAR_ICON)
            .height(BAR_ICON)
            .fillColor(INK)
            .scale(this.seen.rtl ? { x: -1 } : { x: 1 })
            .accessibilityLevel(SKIP_ALL)
        }
        .width(BAR_BOX)
        .height(BAR_BOX)
        .onClick(() => {
          this.openSeries = held[0].title;
        })
        .accessibilityLevel(SKIP_ALL)
      } else {
        Stack({ alignContent: Alignment.Center }) {
          DownloadMark({ item: held[0] })
        }
        .width(BAR_BOX)
        .height(BAR_BOX)
        .onClick(() => {
          this.sheetKey = held[0].key;
        })
        .accessibilityGroup(true)
        .accessibilityText(word(this.seen, 'say.more_options'))
        .accessibilityDescription(this.rowState(held))
      }
    }
    .constraintSize({ maxWidth: DOWNLOAD_ROW_MAX })
    .width('100%')
    .padding({ start: LengthMetrics.vp(ROW_START), end: LengthMetrics.vp(BAR_BOX_EDGE) })
    .alignItems(VerticalAlign.Center)
  }

  @Builder
  deleteBar() {
    Stack({ alignContent: Alignment.Bottom }) {
      Column() {
        Row() {
          Text(this.deleteLabel())
            .fontFamily(brandFont(this.seen, 700))
            .fontSize(WIDE_BUTTON_TYPE)
            .fontWeight(FontWeight.Bold)
            .fontColor(this.picked.length > 0 ? BLACK : MUTED)
        }
        .constraintSize({ maxWidth: DOWNLOAD_DELETE_MAX })
        .width('100%')
        .height(WIDE_BUTTON_HIGH)
        .backgroundColor(this.picked.length > 0 ? INK : RAISED)
        .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
        .justifyContent(FlexAlign.Center)
        .alignItems(VerticalAlign.Center)
        .enabled(this.picked.length > 0)
        .onClick(() => this.removePicked())
        .accessibilityGroup(true)
      }
      .width('100%')
      .padding({
        start: LengthMetrics.vp(ROW_START),
        end: LengthMetrics.vp(ROW_START),
        top: LengthMetrics.vp(SETTINGS_ROW_PAD_Y),
        bottom: LengthMetrics.vp(SETTINGS_ROW_PAD_Y + this.bottomInset),
      })
      .backgroundColor(BACK)
      .border({ width: { top: HAIRLINE }, color: argb(INK, 0.1) })
      .alignItems(HorizontalAlign.Center)
    }
    .width('100%')
    .height('100%')
    .hitTestBehavior(HitTestMode.Transparent)
  }

  private isSeriesGroup(held: DownloadView[]): boolean {
    return this.openSeries === null && held[0].episode !== undefined;
  }

  private rowName(held: DownloadView[]): string {
    const item = held[0];
    if (this.isSeriesGroup(held) || item.episode === undefined) {
      return item.card.name;
    }
    const epName = item.card.episode_name ?? '';
    return number(item.episode.episode) + '. ' + (epName.length > 0 ? epName : item.card.name);
  }

  private rowFacts(held: DownloadView[]): string {
    const item = held[0];
    const ep = item.episode;
    if (this.isSeriesGroup(held) && held.length > 1) {
      return fill(word(this.seen, 'title.episodes.count'), 'n', held.length);
    }
    if (this.isSeriesGroup(held) && ep !== undefined) {
      return episodeMark(this.seen, ep);
    }
    const parts: string[] = [];
    if (ep !== undefined) {
      const seasonLabel = fill(word(this.seen, 'title.season.number'), 'n', ep.season);
      if (seasonLabel.length > 0) {
        parts.push(seasonLabel);
      }
    }
    if (item.card.runtime_min !== undefined && item.card.runtime_min > 0) {
      parts.push(formatMinutes(this.seen, item.card.runtime_min));
    }
    return parts.join(' · ');
  }

  private loudItem(held: DownloadView[]): DownloadView {
    for (const item of held) {
      if (item.state === 'running') {
        return item;
      }
    }
    for (const item of held) {
      if (item.state !== 'done') {
        return item;
      }
    }
    return held[0];
  }

  private rowState(held: DownloadView[]): string {
    const loud = this.loudItem(held);
    if (this.isSeriesGroup(held) && loud.state === 'done') {
      let sum = 0;
      for (const item of held) {
        sum += item.total_bytes ?? 0;
      }
      return fileSize(this.seen, sum);
    }
    return stateWords(this.seen, loud);
  }

  private deleteLabel(): string {
    const base = word(this.seen, 'say.delete');
    return this.picked.length > 0 ? base + ' (' + number(this.picked.length) + ')' : base;
  }
}

/** Wide Download button under Play on the Title page. */
@ComponentV2
export struct DownloadButton {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  @Require @Param data: TitleDetail;
  @Param episode: Episode | null = null;
  @Param season: number = 0;
  @Event openSheet: (item: DownloadView) => void = () => {};

  build() {
    Row({ space: TITLE_BUTTON_WORD_GAP }) {
      DownloadMark({ item: this.held(), compact: true })
      Text(this.label())
        .fontFamily(brandFont(this.seen, 700))
        .fontSize(TITLE_PLAY_TYPE)
        .fontWeight(FontWeight.Bold)
        .fontColor(INK)
        .maxLines(1)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
    }
    .width('100%')
    .height(TITLE_PLAY_HIGH)
    .margin({ top: LengthMetrics.vp(DOWNLOAD_SAVE_TOP) })
    .padding({ start: LengthMetrics.vp(CARD_PAD), end: LengthMetrics.vp(CARD_PAD) })
    .backgroundColor(RAISED)
    .borderRadius(round(CORNER_BUTTON, TITLE_PLAY_HIGH))
    .justifyContent(FlexAlign.Center)
    .alignItems(VerticalAlign.Center)
    .onClick(() => {
      const held = this.held();
      if (held !== null) {
        this.openSheet(held);
      } else {
        this.shell.act(downloadAction('add', this.data.title, this.which(),
          cardOf(this.data, this.episode ?? undefined, this.getUIContext().vp2px(DOWNLOAD_THUMB_WIDE))));
      }
    })
    .accessibilityGroup(true)
  }

  private which(): EpisodeRef | undefined {
    if (this.episode === null || this.season <= 0) {
      return undefined;
    }
    return { season: this.season, episode: this.episode.number };
  }

  private held(): DownloadView | null {
    return savedOf(this.seen, this.data.title, this.which());
  }

  private label(): string {
    const held = this.held();
    const ep = this.which();
    if (held === null) {
      return ep !== undefined
        ? fill(word(this.seen, 'downloads.episode'), 'episode', episodeMark(this.seen, ep))
        : word(this.seen, 'player.download');
    }
    if (held.state === 'done') {
      return word(this.seen, 'player.downloaded');
    }
    return stateWords(this.seen, held);
  }
}

/** Per-episode download arrow / ring at the end of an episode row on the Title page. */
@ComponentV2
export struct DownloadArrow {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  @Require @Param data: TitleDetail;
  @Require @Param season: number;
  @Require @Param episode: Episode;
  @Event openSheet: (item: DownloadView) => void = () => {};

  build() {
    Stack({ alignContent: Alignment.Center }) {
      DownloadMark({ item: this.held() })
    }
    .width(BAR_BOX)
    .height(BAR_BOX)
    .onClick(() => {
      const held = this.held();
      if (held !== null) {
        this.openSheet(held);
      } else {
        this.shell.act(downloadAction('add', this.data.title, this.which(),
          cardOf(this.data, this.episode, this.getUIContext().vp2px(DOWNLOAD_THUMB_WIDE))));
      }
    })
    .accessibilityGroup(true)
    .accessibilityText(fill(word(this.seen, 'downloads.episode'), 'episode', episodeMark(this.seen, this.which())))
    .accessibilityDescription(this.held() !== null ? stateWords(this.seen, this.held()!) : '')
  }

  private which(): EpisodeRef {
    return { season: this.season, episode: this.episode.number };
  }

  private held(): DownloadView | null {
    return savedOf(this.seen, this.data.title, this.which());
  }
}

class LocalSurface extends XComponentController {
  private readonly shell: Shell;
  private readonly path: string;

  constructor(shell: Shell, path: string) {
    super();
    this.shell = shell;
    this.path = path;
  }

  onSurfaceCreated(surfaceId: string): void {
    this.shell.player.picture(surfaceId);
    this.shell.player.command(localOpenCommand(this.path));
  }
}

/** Full-screen local offline player driven through `shell.player` when playing a verified download. */
@ComponentV2
export struct LocalWatch {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  @Require @Param path: string;
  @Param topInset: number = 0;

  aboutToAppear(): void {
    this.shell.holdBack?.(() => {
      this.shell.closeLocalPlayback();
      return true;
    }, 'local-watch');
  }

  aboutToDisappear(): void {
    this.shell.holdBack?.(null, 'local-watch');
    this.shell.player.command(localCloseCommand());
  }

  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      XComponent({
        type: XComponentType.SURFACE,
        controller: new LocalSurface(this.shell, this.path),
      })
        .width('100%')
        .height('100%')
        .accessibilityLevel(SKIP_ALL)

      Stack({ alignContent: Alignment.Center }) {
        Image(ICON_BACK)
          .width(BAR_ICON)
          .height(BAR_ICON)
          .fillColor(INK)
          .scale(this.seen.rtl ? { x: -1 } : { x: 1 })
          .accessibilityLevel(SKIP_ALL)
      }
      .width(BAR_BOX)
      .height(BAR_BOX)
      .margin({ top: LengthMetrics.vp(this.topInset + BAR_BOX_EDGE), start: LengthMetrics.vp(BAR_BOX_EDGE) })
      .backgroundColor(argb(BLACK, 0.5))
      .borderRadius(round(CORNER_BUTTON, BAR_BOX))
      .onClick(() => this.shell.closeLocalPlayback())
      .accessibilityGroup(true)
      .accessibilityLevel(READ_ANYWAY)
      .accessibilityText(word(this.seen, 'common.back'))
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BLACK)
  }
}
