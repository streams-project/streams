import { Host } from '../core/Host';
import { NoPictures } from '../ports/Ports';
import { Root } from '../surfaces/touch/Root';
import {
  HarmonyMachine,
  HttpNetwork,
  MemorySecrets,
  MemoryStore,
  NoPlayer,
  NoReel,
} from '../adapters/StubAdapters';

@Entry
@ComponentV2
struct Index {
  private readonly host: Host = new Host(
    new HttpNetwork(),
    new MemorySecrets(),
    new MemoryStore(),
    new NoPlayer(),
    new NoReel(),
    new NoPictures(),
    new HarmonyMachine(),
    'phone',
    'phone',
    '0.1.0',
    'https://streams.watch',
  );

  aboutToDisappear(): void {
    this.host.stop();
  }

  build() {
    Stack() {
      Root({ shell: this.host })
    }
    .width('100%')
    .height('100%')
  }
}
