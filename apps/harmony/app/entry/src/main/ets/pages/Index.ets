import { common } from '@kit.AbilityKit';
import { Host } from '../core/Host';
import { Root } from '../surfaces/touch/Root';
import { AssetSecrets } from '../adapters/AssetSecrets';
import { AvPlayer } from '../adapters/AvPlayer';
import { AvReel } from '../adapters/AvReel';
import { FileStore } from '../adapters/FileStore';
import { HarmonyMachine } from '../adapters/HarmonyMachine';
import { HttpNetwork } from '../adapters/HttpNetwork';
import { ImagePictures } from '../adapters/ImagePictures';
import { SystemSharing } from '../adapters/SystemSharing';
import { SERVER_URL } from '../ServerConfig';

@Entry
@ComponentV2
struct Index {
  private readonly host: Host = new Host(
    new HttpNetwork(),
    new AssetSecrets(),
    new FileStore(AppStorage.get<string>('filesDir') ?? '/data/storage/el2/base/haps/entry/files'),
    new AvPlayer(),
    new AvReel(),
    new ImagePictures(),
    new SystemSharing(() => this.getUIContext().getHostContext() as common.UIAbilityContext),
    new HarmonyMachine(),
    'phone',
    'phone',
    '0.1.0',
    SERVER_URL,
  );

  onPageShow(): void {
    this.host.shown(true);
  }

  onPageHide(): void {
    this.host.shown(false);
  }

  onBackPress(): boolean {
    return this.host.systemBack();
  }

  aboutToDisappear(): void {
    this.host.stop();
  }

  build() {
    Stack() {
      Root({
        shell: this.host,
        topInset: AppStorage.get<number>('topInsetVp') ?? 0,
        bottomInset: AppStorage.get<number>('bottomInsetVp') ?? 0,
      })
    }
    .width('100%')
    .height('100%')
  }
}
