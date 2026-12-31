import { PageBar } from './Parts';
// The notices. A port of
// `apps/android/surfaces/phone/src/main/kotlin/streams/phone/notifications/Notifications.kt`.
//
// `NotificationsScreen` and not `Notifications`: the contract exports an interface of that name,
// which this file reads, and a struct would shadow it.
import { LengthMetrics } from '@kit.ArkUI';
import { NoticeItem, Notifications } from '../../contract/contract';
import { encodeNotificationRead, good, readNotifications } from '../../contract/read';
import { Pictures, Seen, Shell } from '../../ports/Ports';
import { BarAtFoot, phoneBar } from './BottomBar';
import { SKIP_ALL } from './Heard';
import { QUIET, Reason, Say } from './Page';
import { tall, titleAddress, wide } from './Pick';
import { Art } from './Pictures';
import { ACCENT, BACK, CORNER_CARD, MUTED, PLATE } from './Theme';
import { dayInFull, word, wordFor } from './Words';
import {
  BAR_ROOM, FEED_ART_HIGH, FEED_ART_WIDE, FEED_DAY_TYPE, FEED_DOT, FEED_DOT_BOX, FEED_LINE_HIGH,
  FEED_PAD_HIGH, FEED_TOP, FEED_TYPE, FEED_WAIT_BESIDE, FEED_WAIT_GAP, FEED_WAIT_HIGH,
  FEED_WAIT_NAME_HIGH, FEED_WAIT_NAME_WIDE, FEED_WAIT_START, FEED_WAIT_TOP, FEED_WAIT_WIDE,
  FEED_WIDE, FEED_WORDS_END, FEED_WORDS_GAP, FEED_WORDS_START,
} from './Sizes';

/** How a read of the notices went: still waiting, answered, refused, or never reached a server. */
enum Feed {
  WAITING,
  READ,
  REFUSED,
  OFFLINE,
}

/**
 * What each kind of notice is called. A kind this app does not know has no name to say, so the
 * answer is the key of nothing.
 */
export function kindKey(kind: string): string {
  if (kind === 'coming') {
    return 'notification.coming';
  }
  if (kind === 'reminder_live') {
    return 'notification.reminder_live';
  }
  if (kind === 'new_arrival') {
    return 'notification.new_arrival';
  }
  if (kind === 'new_season') {
    return 'notification.new_season';
  }
  if (kind === 'new_episode') {
    return 'notification.new_episode';
  }
  return '';
}

/**
 * The notices (`ADDRESS.NOTIFICATIONS`): a line for each, newest first, with a dot while it is not
 * read. A tap marks it read and opens its title.
 */
@ComponentV2
export struct NotificationsScreen {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  @Require @Param pictures: Pictures;
  @Param topInset: number = 0;
  @Param bottomInset: number = 0;

  @Local items: NoticeItem[] = [];
  @Local state: Feed = Feed.WAITING;
  /** How high the page under the bar is, or 0 before it has been measured. */
  @Local high: number = 0;

  /** The cursor of the page after the one held, and whether one is in flight. */
  private cursor: string = '';
  private reading: boolean = false;
  private standing: boolean = true;

  aboutToAppear(): void {
    this.readPage('');
  }

  aboutToDisappear(): void {
    this.standing = false;
  }

  private readPage(cursor: string): void {
    if (this.reading) {
      return;
    }
    this.reading = true;
    const first = cursor.length === 0;
    if (first) {
      this.state = Feed.WAITING;
    }
    const path = first ? '/v1/notifications' : '/v1/notifications?cursor=' + encodeURIComponent(cursor);
    this.shell.ask(path, (status: number, body: ArrayBuffer): void => {
      if (!this.standing) {
        return;
      }
      this.reading = false;
      const page: Notifications | null = good(status) ? readNotifications(body) : null;
      if (page !== null) {
        this.cursor = page.has_more ? page.cursor ?? '' : '';
        this.items = first ? page.items : this.items.concat(page.items);
      }
      if (first) {
        // Someone who may not read them has none.
        if (page !== null || status === 401 || status === 403) {
          this.state = Feed.READ;
        } else {
          this.state = status === 0 ? Feed.OFFLINE : Feed.REFUSED;
        }
      }
    });
  }

  /** The next page, once the last line held is in view. */
  private reached(last: number): void {
    if (this.cursor.length > 0 && last >= this.items.length - 1) {
      this.readPage(this.cursor);
    }
  }

  /** Marks it read here at the tap and on the server up to its id, and goes to its title. */
  private opened(item: NoticeItem): void {
    if (item.unread) {
      const body = encodeNotificationRead(item.id);
      this.shell.send('POST', '/v1/notifications/read', body, (_status: number, _body: ArrayBuffer): void => {
        this.shell.refreshNotifications();
      });
      this.items = this.items.map((one: NoticeItem) => one.id === item.id ? this.read(one) : one);
    }
    this.shell.go(titleAddress(item.tile.title));
  }

  /** The same notice, read. A new object: a `@Local` array notices an assignment, not a write. */
  private read(item: NoticeItem): NoticeItem {
    return {
      date: item.date,
      id: item.id,
      kind: item.kind,
      tile: item.tile,
      unread: false,
    };
  }

  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      Column() {
        PageBar({ seen: this.seen, name: word(this.seen, 'notifications.title'), back: () => this.shell.back() })
        Stack({ alignContent: Alignment.Top }) {
          if (this.items.length > 0) {
            this.feed()
          } else if (this.state === Feed.WAITING) {
            this.waiting()
          } else {
            this.reason()
          }
        }
        .width('100%')
        .layoutWeight(1)
        .onAreaChange((_old: Area, now: Area) => {
          this.high = Number.parseFloat(now.height.toString());
        })
      }
      .width('100%')
      .height('100%')
      .padding({ top: LengthMetrics.vp(this.topInset) })

      BarAtFoot({
        items: phoneBar(this.shell, this.seen, 'home', null),
        seen: this.seen,
        pictures: this.pictures,
        bottomInset: this.bottomInset,
      })
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BACK)
  }

  @Builder
  reason() {
    Stack() {
      if (this.state === Feed.READ) {
        Reason({ seen: this.seen, title: word(this.seen, 'notifications.empty'), bell: true })
      } else {
        Reason({
          seen: this.seen,
          title: this.state === Feed.OFFLINE
            ? word(this.seen, 'problem.offline')
            : wordFor(this.seen, 'problem-failed'),
          help: this.state === Feed.OFFLINE ? word(this.seen, 'problem.offline.help') : '',
          action: word(this.seen, 'problem.retry'),
          go: () => this.readPage(''),
        })
      }
    }
    .width('100%')
    .height('100%')
    .padding({ bottom: LengthMetrics.vp(this.bottomInset) })
  }

  /** The lines before they arrive: flat plates at their own size, still. */
  @Builder
  waiting() {
    Column({ space: FEED_WAIT_GAP }) {
      ForEach(this.plates(), (_at: number) => {
        Row({ space: FEED_WAIT_BESIDE }) {
          Stack().width(FEED_WAIT_WIDE).height(FEED_WAIT_HIGH).backgroundColor(PLATE).borderRadius(CORNER_CARD)
          Stack()
            .width(FEED_WAIT_NAME_WIDE)
            .height(FEED_WAIT_NAME_HIGH)
            .backgroundColor(PLATE)
            .borderRadius(FEED_WAIT_NAME_HIGH / 2)
        }
        .alignItems(VerticalAlign.Center)
      }, (at: number) => at.toString())
    }
    .width('100%')
    .height('100%')
    .clip(true)
    .padding({ start: LengthMetrics.vp(FEED_WAIT_START), top: LengthMetrics.vp(FEED_WAIT_TOP) })
    .alignItems(HorizontalAlign.Start)
    .justifyContent(FlexAlign.Start)
    .accessibilityGroup(true)
    .accessibilityText(word(this.seen, 'say.loading'))
  }

  private plates(): number[] {
    const many = Math.floor(this.high / (FEED_WAIT_HIGH + FEED_WAIT_GAP)) + 1;
    return Array.from<number, number>({ length: many }, (_none: number, at: number) => at);
  }

  @Builder
  feed() {
    List() {
      Repeat<NoticeItem>(this.items)
        .each((held: RepeatItem<NoticeItem>) => {
          ListItem() {
            this.line(held.item)
          }
        })
        .key((item: NoticeItem) => item.id)
        .virtualScroll()
    }
    .width('100%')
    .height('100%')
    .constraintSize({ maxWidth: FEED_WIDE })
    .scrollBar(BarState.Off)
    .contentStartOffset(FEED_TOP)
    .contentEndOffset(BAR_ROOM)
    .onScrollIndex((_first: number, last: number) => this.reached(last))
  }

  /**
   * One notice: its dot, the title's wide picture, what happened in bold, to which title, and when.
   * It is one control that gathers its own words. The dot is the one thing on it a person listening
   * cannot see at all, so it is read as the line's state.
   */
  @Builder
  line(item: NoticeItem) {
    Row() {
      Stack() {
        if (item.unread) {
          Stack().width(FEED_DOT).height(FEED_DOT).borderRadius(FEED_DOT / 2).backgroundColor(ACCENT)
        }
      }
      .width(FEED_DOT_BOX)
      .height(FEED_ART_HIGH)
      .accessibilityLevel(SKIP_ALL)

      Stack() {
        Art({
          url: wide(item.tile.images, this.getUIContext().vp2px(FEED_ART_WIDE)) ??
            tall(item.tile.images, this.getUIContext().vp2px(FEED_ART_WIDE)),
          wide: FEED_ART_WIDE,
          high: FEED_ART_HIGH,
          pictures: this.pictures,
        })
      }
      .width(FEED_ART_WIDE)
      .height(FEED_ART_HIGH)
      .backgroundColor(PLATE)
      .borderRadius(CORNER_CARD)
      .clip(true)
      .accessibilityLevel(SKIP_ALL)

      Column({ space: FEED_WORDS_GAP }) {
        if (kindKey(item.kind).length > 0) {
          Say({ seen: this.seen, words: word(this.seen, kindKey(item.kind)), type: FEED_TYPE, weight: 700 })
        }
        Say({ seen: this.seen, words: item.tile.name, type: FEED_TYPE, ink: QUIET, most: 2 })
        if (dayInFull(this.seen, item.date).length > 0) {
          Say({ seen: this.seen, words: dayInFull(this.seen, item.date), type: FEED_DAY_TYPE, ink: MUTED })
        }
      }
      .layoutWeight(1)
      .padding({ start: LengthMetrics.vp(FEED_WORDS_START), end: LengthMetrics.vp(FEED_WORDS_END) })
      .alignItems(HorizontalAlign.Start)
    }
    .width('100%')
    .constraintSize({ minHeight: FEED_LINE_HIGH })
    .padding({ top: FEED_PAD_HIGH, bottom: FEED_PAD_HIGH })
    .alignItems(VerticalAlign.Top)
    .onClick(() => this.opened(item))
    .accessibilityGroup(true)
    .accessibilityDescription(item.unread ? word(this.seen, 'say.unread') : '')
  }
}
