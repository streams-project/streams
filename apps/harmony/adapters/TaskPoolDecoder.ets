// Background protobuf answer decoding via @kit.ArkTS taskpool.
// Keeps Wire decode + UTF-8 string marshalling + `{brand}` substitution off the ArkUI main thread.
import { taskpool } from '@kit.ArkTS';
import { Nav, NotificationCount, Screen, Strings, TitleDetail } from '../contract/contract';
import { readNav, readNotificationCount, readScreen, readStrings, readTitle } from '../contract/read';
import { AnswerDecoder } from '../ports/Ports';

@Concurrent
function decodeScreenTask(body: ArrayBuffer): Screen | null {
  return readScreen(body);
}

@Concurrent
function decodeNavTask(body: ArrayBuffer): Nav | null {
  return readNav(body);
}

@Concurrent
function decodeTitleTask(body: ArrayBuffer): TitleDetail | null {
  return readTitle(body);
}

@Concurrent
function decodeNotificationCountTask(body: ArrayBuffer): NotificationCount | null {
  return readNotificationCount(body);
}

@Concurrent
function decodeStringsTask(body: ArrayBuffer, brand: string): Strings | null {
  const read = readStrings(body);
  if (read === null) {
    return null;
  }
  const keys = Object.keys(read.texts);
  for (let i = 0; i < keys.length; i++) {
    const k = keys[i];
    read.texts[k] = read.texts[k].replace('{brand}', brand);
  }
  return read;
}

export class TaskPoolDecoder implements AnswerDecoder {
  screen(body: ArrayBuffer): Promise<Screen | null> {
    const task = new taskpool.Task(decodeScreenTask, body);
    if (body.byteLength > 0) {
      task.setTransferList([body]);
    }
    return taskpool.execute(task) as Promise<Screen | null>;
  }

  nav(body: ArrayBuffer): Promise<Nav | null> {
    const task = new taskpool.Task(decodeNavTask, body);
    if (body.byteLength > 0) {
      task.setTransferList([body]);
    }
    return taskpool.execute(task) as Promise<Nav | null>;
  }

  title(body: ArrayBuffer): Promise<TitleDetail | null> {
    const task = new taskpool.Task(decodeTitleTask, body);
    if (body.byteLength > 0) {
      task.setTransferList([body]);
    }
    return taskpool.execute(task) as Promise<TitleDetail | null>;
  }

  notificationCount(body: ArrayBuffer): Promise<NotificationCount | null> {
    const copy = body.byteLength > 0 ? body.slice(0) : body;
    const task = new taskpool.Task(decodeNotificationCountTask, copy);
    if (copy.byteLength > 0) {
      task.setTransferList([copy]);
    }
    return taskpool.execute(task) as Promise<NotificationCount | null>;
  }

  strings(body: ArrayBuffer, brand: string): Promise<Strings | null> {
    // Callers using `ask()` pass `body` onward into Core `httpDoneEvent`, so transfer a copy.
    const copy = body.byteLength > 0 ? body.slice(0) : body;
    const task = new taskpool.Task(decodeStringsTask, copy, brand);
    if (copy.byteLength > 0) {
      task.setTransferList([copy]);
    }
    return taskpool.execute(task) as Promise<Strings | null>;
  }
}
