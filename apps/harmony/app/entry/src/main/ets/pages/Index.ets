import { common } from '@kit.AbilityKit';
import { AppStorageV2 } from '@kit.ArkUI';
import { Edges } from '../entryability/Edges';
import { BUILT_IN_WORDS } from '../core/BuiltInWords';
import { Host } from '../core/Host';
import { Root } from '../surfaces/touch/Root';
import { AssetSecrets } from '../adapters/AssetSecrets';
import { AvPlayer } from '../adapters/AvPlayer';
import { AvReel } from '../adapters/AvReel';
import { FileStore } from '../adapters/FileStore';
import { HarmonyMachine } from '../adapters/HarmonyMachine';
import { HttpNetwork } from '../adapters/HttpNetwork';
import { ImagePictures } from '../adapters/ImagePictures';
import { RequestDownloads } from '../adapters/RequestDownloads';
import { SystemSharing } from '../adapters/SystemSharing';
import { TaskPoolDecoder } from '../adapters/TaskPoolDecoder';
import { SERVER_URL } from '../ServerConfig';

@Entry
@ComponentV2
struct Index {
  @Local edges: Edges = AppStorageV2.connect(Edges, () => new Edges()) ?? new Edges();
  private readonly filesDir: string = AppStorage.get<string>('filesDir') ?? '/data/storage/el2/base/haps/entry/files';
  private readonly pictures: ImagePictures = new ImagePictures();
  private readonly host: Host = new Host(
    new HttpNetwork(),
    new AssetSecrets(),
    new FileStore(this.filesDir),
    new AvPlayer(),
    new AvReel(),
    this.pictures,
    new SystemSharing(() => this.getUIContext().getHostContext() as common.UIAbilityContext),
    new HarmonyMachine(),
    'phone',
    'phone',
    '0.1.0',
    SERVER_URL,
    new RequestDownloads(
      this.filesDir,
      () => (this.getUIContext().getHostContext() as common.UIAbilityContext | undefined) ?? null,
    ),
    BUILT_IN_WORDS,
    new TaskPoolDecoder(),
  );

  @Monitor('edges.memorySeq')
  onMemoryPressure(): void {
    this.pictures.onMemoryLevel(this.edges.memoryLevel);
  }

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
        topInset: this.edges.top,
        bottomInset: this.edges.bottom,
      })
    }
    .width('100%')
    .height('100%')
  }
}
