// Secrets adapter backed by @kit.AssetStoreKit (`asset`).
//
// Two rules from adapters/README.md:
// 1. `asset.querySync` throws when nothing matches -> catch and return null.
// 2. `put` returns false when the store refuses the write; it never claims success on failure.
import { asset } from '@kit.AssetStoreKit';
import { util } from '@kit.ArkTS';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { Secrets } from '../ports/Ports';

const DOMAIN = 0x0000;
const TAG = 'AssetSecrets';
const encoder = new util.TextEncoder();

export class AssetSecrets implements Secrets {
  get(name: string): ArrayBuffer | null {
    const query: asset.AssetMap = new Map();
    query.set(asset.Tag.ALIAS, encoder.encodeInto(name));
    query.set(asset.Tag.RETURN_TYPE, asset.ReturnType.ALL);
    try {
      const results = asset.querySync(query);
      if (results.length === 0) {
        return null;
      }
      const raw = results[0].get(asset.Tag.SECRET);
      if (raw instanceof Uint8Array) {
        const copy = new Uint8Array(raw.byteLength);
        copy.set(raw);
        return copy.buffer;
      }
      return null;
    } catch (_err) {
      // Asset Store throws NOT_FOUND (24000002) when no alias matches.
      return null;
    }
  }

  put(name: string, value: ArrayBuffer): boolean {
    const attrs: asset.AssetMap = new Map();
    attrs.set(asset.Tag.ALIAS, encoder.encodeInto(name));
    attrs.set(asset.Tag.SECRET, new Uint8Array(value));
    attrs.set(asset.Tag.ACCESSIBILITY, asset.Accessibility.DEVICE_POWERED_ON);
    attrs.set(asset.Tag.CONFLICT_RESOLUTION, asset.ConflictResolution.OVERWRITE);
    try {
      asset.addSync(attrs);
      return true;
    } catch (err) {
      hilog.error(DOMAIN, TAG, 'asset.addSync failed for %{public}s: %{public}s', name, JSON.stringify(err));
      return false;
    }
  }

  drop(name: string): void {
    const query: asset.AssetMap = new Map();
    query.set(asset.Tag.ALIAS, encoder.encodeInto(name));
    try {
      asset.removeSync(query);
    } catch (_err) {
      // Dropping an absent alias throws NOT_FOUND; ignore.
    }
  }
}
