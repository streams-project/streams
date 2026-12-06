// Minimal adapters for booting and testing the HarmonyOS / OpenHarmony host on the emulator.
// Full platform adapters (AssetStoreKit, AVPlayer, ImageKit decoding) will replace the stubs below.
import { http } from '@kit.NetworkKit';
import { systemDateTime } from '@kit.BasicServicesKit';
import { cryptoFramework } from '@kit.CryptoArchitectureKit';
import { i18n } from '@kit.LocalizationKit';
import { DriverCommand, DriverEvent } from '../contract/contract';
import { Machine } from '../core/Host';
import { Answer, Call, Network, Player, Reel, Secrets, Store } from '../ports/Ports';

export class HttpNetwork implements Network {
  send(call: Call, done: (answer: Answer) => void): void {
    const req = http.createHttp();
    let method = http.RequestMethod.GET;
    if (call.method === 'POST') {
      method = http.RequestMethod.POST;
    } else if (call.method === 'PUT') {
      method = http.RequestMethod.PUT;
    } else if (call.method === 'DELETE') {
      method = http.RequestMethod.DELETE;
    } else if (call.method === 'HEAD') {
      method = http.RequestMethod.HEAD;
    }
    const timeout = call.deadlineMs > 0 ? call.deadlineMs : 15000;
    const options: http.HttpRequestOptions = {
      method: method,
      header: call.headers,
      extraData: call.body,
      connectTimeout: timeout,
      readTimeout: timeout,
      expectDataType: http.HttpDataType.STRING,
    };
    req.request(call.url, options, (err, data) => {
      req.destroy();
      if (err) {
        done({ kind: 'no_reply', reason: 'offline' });
        return;
      }
      const text = typeof data.result === 'string' ? data.result : '';
      let etag: string | undefined = undefined;
      if (data.header !== undefined && typeof data.header === 'object') {
        const headerObj = data.header as Record<string, Object>;
        const raw = headerObj['etag'] ?? headerObj['ETag'];
        if (typeof raw === 'string') {
          etag = raw;
        }
      }
      done({
        kind: 'reply',
        status: data.responseCode,
        text: text,
        etag: etag,
      });
    });
  }

  watch(_changed: (online: boolean) => void): void {
    // Minimal stub; full connection.createNetConnection() comes with the full Network adapter.
  }
}

export class MemorySecrets implements Secrets {
  private readonly items: Map<string, string> = new Map();

  get(name: string): string | null {
    return this.items.get(name) ?? null;
  }

  put(name: string, value: string): boolean {
    this.items.set(name, value);
    return true;
  }

  drop(name: string): void {
    this.items.delete(name);
  }
}

export class MemoryStore implements Store {
  private readonly items: Map<string, string> = new Map();

  get(key: string): string | null {
    return this.items.get(key) ?? null;
  }

  put(key: string, value: string): void {
    this.items.set(key, value);
  }

  delete(key: string): void {
    this.items.delete(key);
  }

  keys(prefix: string): string[] {
    const out: string[] = [];
    this.items.forEach((_v: string, k: string) => {
      if (k.startsWith(prefix)) {
        out.push(k);
      }
    });
    return out;
  }
}

export class NoPlayer implements Player {
  picture(_surfaceId: string): void {}
  command(_given: DriverCommand): void {}
  listen(_report: (generation: number, event: DriverEvent) => void): void {}
  now(): number { return 0; }
  lift(_share: number): void {}
  wordsLook(_size: number, _color: string, _background: string): void {}
}

class EmptyReelHandle {}

export class NoReel implements Reel {
  picture(_context: Object, _url: string, _loop: boolean, _ready: () => void, ended: () => void): Object {
    ended();
    return new EmptyReelHandle();
  }
  play(_picture: Object, _on: boolean): void {}
  release(_picture: Object): void {}
  hold(_still: boolean): void {}
}

export class HarmonyMachine implements Machine {
  monoMs(): number {
    try {
      return systemDateTime.getUptime(systemDateTime.TimeType.STARTUP, false);
    } catch (_err) {
      return Date.now();
    }
  }

  seedHex(): string {
    try {
      const rand = cryptoFramework.createRandom();
      const blob = rand.generateRandomSync(16);
      let hex = '';
      for (let i = 0; i < blob.data.length; i++) {
        hex += blob.data[i].toString(16).padStart(2, '0');
      }
      return hex;
    } catch (_err) {
      return '0123456789abcdef0123456789abcdef';
    }
  }

  language(): string | null {
    try {
      return i18n.System.getSystemLanguage();
    } catch (_err) {
      return null;
    }
  }
}
