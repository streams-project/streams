// Device facts required by Host: monotonic clock, CSPRNG seed, and system language.
import { systemDateTime } from '@kit.BasicServicesKit';
import { cryptoFramework } from '@kit.CryptoArchitectureKit';
import { i18n } from '@kit.LocalizationKit';
import { Machine } from '../core/Host';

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
