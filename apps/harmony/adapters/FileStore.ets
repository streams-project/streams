// File-backed Store adapter using @kit.CoreFileKit (`fileIo`), storing one file per key under
// `${filesDir}/store`. Keys are hex-encoded UTF-8 so arbitrary slashes, colons or Unicode stay safe
// filenames and `keys(prefix)` decodes every filename losslessly.
import { fileIo } from '@kit.CoreFileKit';
import { util } from '@kit.ArkTS';
import { Store } from '../ports/Ports';

const encoder = new util.TextEncoder();
const decoder = util.TextDecoder.create('utf-8');

function encodeKey(key: string): string {
  const bytes = encoder.encodeInto(key);
  let out = '';
  for (let i = 0; i < bytes.length; i++) {
    out += bytes[i].toString(16).padStart(2, '0');
  }
  return out.length > 0 ? out : '_';
}

function decodeKey(name: string): string | null {
  if (name === '_') {
    return '';
  }
  if (name.length % 2 !== 0) {
    return null;
  }
  const bytes = new Uint8Array(name.length / 2);
  for (let i = 0; i < bytes.length; i++) {
    const byte = Number.parseInt(name.substring(i * 2, i * 2 + 2), 16);
    if (Number.isNaN(byte)) {
      return null;
    }
    bytes[i] = byte;
  }
  return decoder.decodeToString(bytes);
}

export class FileStore implements Store {
  private readonly dir: string;

  constructor(filesDir: string) {
    this.dir = filesDir.endsWith('/') ? `${filesDir}store` : `${filesDir}/store`;
    this.ensureDir();
  }

  private ensureDir(): void {
    try {
      if (!fileIo.accessSync(this.dir)) {
        fileIo.mkdirSync(this.dir, true);
      }
    } catch (_err) {
      try {
        fileIo.mkdirSync(this.dir, true);
      } catch (_ignored) {
      }
    }
  }

  private pathOf(key: string): string {
    return `${this.dir}/${encodeKey(key)}`;
  }

  get(key: string): ArrayBuffer | null {
    const path = this.pathOf(key);
    let file: fileIo.File | null = null;
    try {
      if (!fileIo.accessSync(path)) {
        return null;
      }
      const stat = fileIo.statSync(path);
      const size = stat.size;
      if (size <= 0) {
        return new ArrayBuffer(0);
      }
      const buf = new ArrayBuffer(size);
      file = fileIo.openSync(path, fileIo.OpenMode.READ_ONLY);
      const read = fileIo.readSync(file.fd, buf);
      return read === size ? buf : buf.slice(0, read);
    } catch (_err) {
      return null;
    } finally {
      if (file !== null) {
        try {
          fileIo.closeSync(file);
        } catch (_ignored) {
        }
      }
    }
  }

  put(key: string, value: ArrayBuffer): void {
    this.ensureDir();
    const path = this.pathOf(key);
    let file: fileIo.File | null = null;
    try {
      file = fileIo.openSync(
        path,
        fileIo.OpenMode.CREATE | fileIo.OpenMode.READ_WRITE | fileIo.OpenMode.TRUNC,
      );
      fileIo.writeSync(file.fd, value);
    } catch (_err) {
      // Offline cache writes are best-effort; callers never rely on throw.
    } finally {
      if (file !== null) {
        try {
          fileIo.closeSync(file);
        } catch (_ignored) {
        }
      }
    }
  }

  delete(key: string): void {
    const path = this.pathOf(key);
    try {
      if (fileIo.accessSync(path)) {
        fileIo.unlinkSync(path);
      }
    } catch (_err) {
    }
  }

  keys(prefix: string): string[] {
    const found: string[] = [];
    try {
      if (!fileIo.accessSync(this.dir)) {
        return found;
      }
      const names = fileIo.listFileSync(this.dir);
      for (const name of names) {
        const decoded = decodeKey(name);
        if (decoded !== null && decoded.startsWith(prefix)) {
          found.push(decoded);
        }
      }
    } catch (_err) {
    }
    return found;
  }
}
