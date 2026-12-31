// Downloads adapter backed by HarmonyOS `@kit.BasicServicesKit` (`request.agent`),
// `@kit.CoreFileKit` (`fileIo`, `statfs`, `hash`), and `@kit.NetworkKit` (`connection`).
//
// Moves files one at a time in app-private storage, enforces Wi-Fi only / metered network rules,
// verifies exact byte count and SHA-256 through `KeptFiles` before reporting `done`, and reports
// storage usage without deciding eligibility or expiry policy.
import { common } from '@kit.AbilityKit';
import { request } from '@kit.BasicServicesKit';
import { fileIo, hash, statfs } from '@kit.CoreFileKit';
import { connection } from '@kit.NetworkKit';
import { TransferFile, TransferState } from '../contract/contract';
import { Downloads, Storage } from '../ports/Ports';
import {
  DiskRoom, FileAccess, FileStat, KeptFiles, KeptOrder, makeOrder, sameOrderFile,
} from './KeptFiles';

const SAY_EVERY_MS = 1000;
const TRIES_MAX = 2;

class HarmonyFileAccess implements FileAccess {
  ensureDir(dir: string): void {
    try {
      if (!fileIo.accessSync(dir)) {
        fileIo.mkdirSync(dir, true);
      }
    } catch (_err) {
      try {
        fileIo.mkdirSync(dir, true);
      } catch (_ignored) {
      }
    }
  }

  exists(path: string): boolean {
    try {
      return fileIo.accessSync(path);
    } catch (_err) {
      return false;
    }
  }

  stat(path: string): FileStat | null {
    try {
      if (!fileIo.accessSync(path)) {
        return null;
      }
      const info = fileIo.statSync(path);
      return { size: info.size, mtimeMs: info.mtime * 1000 };
    } catch (_err) {
      return null;
    }
  }

  readText(path: string): string | null {
    try {
      if (!fileIo.accessSync(path)) {
        return null;
      }
      return fileIo.readTextSync(path);
    } catch (_err) {
      return null;
    }
  }

  writeText(path: string, text: string): boolean {
    let f: fileIo.File | null = null;
    try {
      f = fileIo.openSync(
        path,
        fileIo.OpenMode.CREATE | fileIo.OpenMode.READ_WRITE | fileIo.OpenMode.TRUNC,
      );
      fileIo.writeSync(f.fd, text);
      return true;
    } catch (_err) {
      return false;
    } finally {
      if (f !== null) {
        try {
          fileIo.closeSync(f);
        } catch (_ignored) {
        }
      }
    }
  }

  remove(path: string): void {
    try {
      if (fileIo.accessSync(path)) {
        fileIo.unlinkSync(path);
      }
    } catch (_err) {
    }
  }

  move(fromPath: string, toPath: string): boolean {
    try {
      fileIo.renameSync(fromPath, toPath);
      return true;
    } catch (_err) {
      try {
        fileIo.copyFileSync(fromPath, toPath);
        this.remove(fromPath);
        return true;
      } catch (_copyErr) {
        return false;
      }
    }
  }

  list(dir: string): string[] {
    try {
      if (!fileIo.accessSync(dir)) {
        return [];
      }
      return fileIo.listFileSync(dir);
    } catch (_err) {
      return [];
    }
  }

  async sha256File(path: string): Promise<string | null> {
    try {
      const digest = await hash.hash(path, 'sha256');
      return digest.toLowerCase();
    } catch (_err) {
      return null;
    }
  }

  async room(dir: string): Promise<DiskRoom> {
    try {
      const free: number = await statfs.getFreeSize(dir);
      const total: number = await statfs.getTotalSize(dir);
      return { free: free, total: total };
    } catch (_err) {
      return { free: 0, total: 0 };
    }
  }
}

export class RequestDownloads implements Downloads {
  private readonly files: KeptFiles;
  private readonly contextProvider: () => common.UIAbilityContext | null;
  private readonly starting: Map<string, KeptOrder> = new Map();
  private readonly orders: Map<string, KeptOrder> = new Map();
  private readonly tasks: Map<string, request.agent.Task> = new Map();
  private readonly received: Map<string, number> = new Map();
  private readonly statuses: Map<string, number> = new Map();
  private readonly tries: Map<string, number> = new Map();
  private readonly saidAt: Map<string, number> = new Map();
  private readonly waiting: Map<string, TransferState> = new Map();
  private netConn: connection.NetConnection | null = null;
  private listener: (key: string, state: TransferState, bytes?: number) => void = () => {};

  constructor(filesDir: string, contextProvider: () => common.UIAbilityContext | null) {
    const base = filesDir.endsWith('/') ? `${filesDir}downloads` : `${filesDir}/downloads`;
    this.files = new KeptFiles(base, new HarmonyFileAccess());
    this.contextProvider = contextProvider;
    this.watchNetwork();
  }

  listen(say: (key: string, state: TransferState, bytes?: number) => void): void {
    this.listener = say;
    for (const whole of this.files.wholes()) {
      this.listener(whole.key, 'done', whole.bytes);
    }
    this.waiting.forEach((state: TransferState, key: string) => {
      this.listener(key, state);
    });
  }

  start(key: string, file: TransferFile): void {
    const order = makeOrder(key, file);
    this.starting.set(key, order);
    this.startAsync(order).catch(() => {
      if (this.starting.get(key) === order) {
        this.drop(key);
        this.listener(key, 'failed');
      }
    }).finally(() => {
      if (this.starting.get(key) === order) {
        this.starting.delete(key);
      }
    });
  }

  pause(key: string): void {
    this.starting.delete(key);
    const task = this.tasks.get(key);
    if (task !== undefined) {
      task.pause().catch(() => {});
    } else {
      this.drop(key);
    }
    this.waiting.delete(key);
  }

  remove(key: string): void {
    this.starting.delete(key);
    const task = this.tasks.get(key);
    if (task !== undefined) {
      request.agent.remove(task.tid).catch(() => {});
    }
    this.drop(key);
    this.files.remove(key);
  }

  async ready(key: string): Promise<string | null> {
    return this.files.ready(key);
  }

  async storage(): Promise<Storage> {
    let moving = 0;
    this.received.forEach((bytes: number) => {
      moving += bytes;
    });
    return this.files.storage(moving);
  }

  quiet(): void {
    this.listener = () => {};
    if (this.netConn !== null) {
      try {
        this.netConn.unregister(() => {});
      } catch (_err) {
      }
      this.netConn = null;
    }
  }

  private async startAsync(order: KeptOrder): Promise<void> {
    const current = (): boolean => this.starting.get(order.key) === order;
    const renewed = await this.files.renew(order, current);
    if (!current()) {
      return;
    }
    if (renewed) {
      this.drop(order.key);
      this.listener(order.key, 'done', order.bytes);
      return;
    }
    const existingTask = this.tasks.get(order.key);
    const existingOrder = this.orders.get(order.key);
    if (
      existingTask !== undefined
      && existingOrder !== undefined
      && sameOrderFile(existingOrder, order)
      && existingOrder.url === order.url
      && existingOrder.wifiOnly === order.wifiOnly
    ) {
      this.orders.set(order.key, order);
      this.files.began(order);
      existingTask.resume().catch(() => {});
      this.checkStanding(order.key);
      return;
    }
    if (existingTask !== undefined) {
      this.drop(order.key);
      await request.agent.remove(existingTask.tid).catch(() => {});
      if (!current()) {
        return;
      }
    }
    const others: KeptOrder[] = [];
    this.orders.forEach((other: KeptOrder) => {
      if (other.key !== order.key) {
        others.push(other);
      }
    });
    const refusal = await this.files.refusal(order, others);
    if (!current()) {
      return;
    }
    if (refusal !== null) {
      this.drop(order.key);
      this.listener(order.key, refusal);
      return;
    }
    this.tries.set(order.key, 0);
    await this.begin(order, current);
  }

  private async begin(order: KeptOrder, current: () => boolean = () => true): Promise<void> {
    const context = this.contextProvider();
    if (context === null) {
      this.drop(order.key);
      this.listener(order.key, 'failed');
      return;
    }
    const landing = this.files.landing(order.key);
    const config: request.agent.Config = {
      action: request.agent.Action.DOWNLOAD,
      url: order.url,
      mode: request.agent.Mode.BACKGROUND,
      overwrite: true,
      saveas: landing,
      network: order.wifiOnly ? request.agent.Network.WIFI : request.agent.Network.ANY,
      metered: !order.wifiOnly,
      retry: true,
      redirect: true,
      gauge: true,
    };
    this.files.began(order);
    this.orders.set(order.key, order);
    this.statuses.delete(order.key);

    const task = await request.agent.create(context, config);
    if (!current() || this.orders.get(order.key) !== order) {
      request.agent.remove(task.tid).catch(() => {});
      return;
    }
    this.tasks.set(order.key, task);

    task.on('response', (resp: request.agent.HttpResponse) => {
      if (this.tasks.get(order.key) !== task) {
        return;
      }
      this.statuses.set(order.key, resp.statusCode);
    });

    task.on('wait', (_reason: request.agent.WaitingReason) => {
      if (this.tasks.get(order.key) !== task) {
        return;
      }
      this.checkStanding(order.key);
    });

    task.on('progress', (progress: request.agent.Progress) => {
      if (this.tasks.get(order.key) !== task) {
        return;
      }
      const code = this.statuses.get(order.key);
      if (code !== undefined && code !== 200 && code !== 206) {
        return;
      }
      const expected = progress.sizes.length > 0 ? progress.sizes[0] : -1;
      if (progress.processed > order.bytes || (expected > 0 && expected !== order.bytes)) {
        request.agent.remove(task.tid).catch(() => {});
        this.ended(order.key, 'failed', false);
        return;
      }
      this.received.set(order.key, progress.processed);
      this.waiting.delete(order.key);
      const now = Date.now();
      const last = this.saidAt.get(order.key) ?? 0;
      if (now - last >= SAY_EVERY_MS) {
        this.saidAt.set(order.key, now);
        this.listener(order.key, 'running', progress.processed);
      }
    });

    task.on('completed', (_progress: request.agent.Progress) => {
      if (this.tasks.get(order.key) !== task) {
        return;
      }
      this.finishCompleted(order, task, landing).catch(() => {
        this.drop(order.key);
        this.listener(order.key, 'failed');
      });
    });

    task.on('failed', (_progress: request.agent.Progress) => {
      if (this.tasks.get(order.key) !== task) {
        return;
      }
      const code = this.statuses.get(order.key) ?? 0;
      if (code === 401 || code === 403 || code === 410) {
        this.ended(order.key, 'stale', false);
      } else if (code === 404 || (code >= 400 && code < 500 && code !== 408 && code !== 416 && code !== 429)) {
        this.ended(order.key, 'failed', false);
      } else {
        this.ended(order.key, 'failed', true);
      }
    });

    await task.start();
    if (current() && this.tasks.get(order.key) === task) {
      this.checkStanding(order.key);
    }
  }

  private async finishCompleted(
    order: KeptOrder,
    task: request.agent.Task,
    landing: string,
  ): Promise<void> {
    const code = this.statuses.get(order.key) ?? 200;
    if (code === 401 || code === 403 || code === 410) {
      this.ended(order.key, 'stale', false);
      return;
    }
    if (code === 408 || code === 416 || code === 429 || code >= 500) {
      this.ended(order.key, 'failed', true);
      return;
    }
    if (code !== 200 && code !== 206) {
      this.ended(order.key, 'failed', false);
      return;
    }
    const state = await this.files.take(landing, order);
    request.agent.remove(task.tid).catch(() => {});
    this.drop(order.key);
    this.listener(order.key, state, state === 'done' ? order.bytes : undefined);
  }

  private ended(key: string, state: TransferState, retryable: boolean): void {
    const order = this.orders.get(key);
    if (order === undefined) {
      return;
    }
    this.tasks.delete(key);
    const tried = (this.tries.get(key) ?? 0) + 1;
    if (retryable && tried <= TRIES_MAX) {
      this.tries.set(key, tried);
      this.begin(order).catch(() => {
        if (this.orders.get(key) === order) {
          this.drop(key);
          this.listener(key, state);
        }
      });
      return;
    }
    this.drop(key);
    this.listener(key, state);
  }

  private drop(key: string): void {
    this.orders.delete(key);
    this.tasks.delete(key);
    this.received.delete(key);
    this.statuses.delete(key);
    this.tries.delete(key);
    this.saidAt.delete(key);
    this.waiting.delete(key);
  }

  private watchNetwork(): void {
    try {
      const conn = connection.createNetConnection();
      this.netConn = conn;
      const update = (): void => {
        this.tasks.forEach((_task: request.agent.Task, key: string) => {
          this.checkStanding(key);
        });
      };
      conn.on('netAvailable', update);
      conn.on('netLost', update);
      conn.on('netUnavailable', update);
      conn.on('netCapabilitiesChange', update);
      conn.register(() => {});
    } catch (_err) {
    }
  }

  private checkStanding(key: string): void {
    const order = this.orders.get(key);
    if (order === undefined) {
      return;
    }
    let state: TransferState | undefined = undefined;
    try {
      if (!connection.hasDefaultNetSync()) {
        state = 'waiting_connection';
      } else if (order.wifiOnly && connection.isDefaultNetMeteredSync()) {
        state = 'waiting_wifi';
      }
    } catch (_err) {
    }
    if (this.waiting.get(key) === state) {
      return;
    }
    if (state === undefined) {
      this.waiting.delete(key);
    } else {
      this.waiting.set(key, state);
      this.listener(key, state);
    }
  }
}
