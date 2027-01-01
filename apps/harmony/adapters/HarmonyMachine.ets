// Device facts required by Host: monotonic clock, CSPRNG seed, system language, and device info.
import { bundleManager } from '@kit.AbilityKit';
import { deviceInfo, systemDateTime } from '@kit.BasicServicesKit';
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

  appVersion(): string {
    try {
      const info = bundleManager.getBundleInfoForSelfSync(bundleManager.BundleFlag.GET_BUNDLE_INFO_DEFAULT);
      return (info.versionName ?? '').trim();
    } catch (_err) {
      return '';
    }
  }

  softwareVersion(): string {
    try {
      const full = (deviceInfo.osFullName ?? '').trim();
      if (full.length > 0) {
        return full;
      }
      return (deviceInfo.displayVersion ?? '').trim();
    } catch (_err) {
      return '';
    }
  }

  deviceModel(): string {
    try {
      const market = (deviceInfo.marketName ?? '').trim();
      if (market.length > 0) {
        return market;
      }
      const mfr = (deviceInfo.manufacture ?? '').trim();
      const mdl = (deviceInfo.productModel ?? '').trim();
      if (mfr.length === 0) {
        return mdl;
      }
      return mdl.toLowerCase().startsWith(mfr.toLowerCase()) ? mdl : (mdl.length > 0 ? mfr + ' ' + mdl : mfr);
    } catch (_err) {
      return '';
    }
  }
}
