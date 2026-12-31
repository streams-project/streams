// How a picture reaches this surface. A port of
// `apps/android/surfaces/shared/src/main/kotlin/streams/shared/Art.kt`.
//
// It goes through the `Pictures` port and nowhere else. `Image(src)` on ArkUI accepts a url string
// and then performs the request itself, inside the UI framework, so a screen that wrote a url into
// a component would have the network reaching past its port with no line of code naming it.
//
// One import of a HarmonyOS module, and it is a TYPE: `image.PixelMap` is what the port hands back
// as an `Object`, and ArkTS has no structural typing, so the cast has to name the type. Nothing in
// this folder calls `image.createImageSource` or `image.createPixelMap` -- decoding is the
// adapter's. Hero tinting uses the port's `Painted.pixels` sample through `Ambient.ets`, so no
// platform colour-picker kit is imported here either.
import { image } from '@kit.ImageKit';
import { Picture, Pictures, Stop, Want } from '../../ports/Ports';
import { SKIP_ALL } from './Heard';

/**
 * A picture filling its box.
 *
 * Given the box's size it asks for that size, which is what lets a tile read ahead of the viewer be
 * the same tile that is drawn (`Art.kt:24-35`). Nothing fades in: the reference paints a flat tile
 * and then the artwork, with no shimmer and no crossfade.
 */
@ComponentV2
export struct Art {
  /** Where the picture is. Null draws nothing, which leaves the plate behind it showing. */
  @Param url: string | null = null;
  /** The box it will fill, in vp. Zero asks for the picture's own size. */
  @Param wide: number = 0;
  @Param high: number = 0;
  /** True when the caller means to read the pixels back, for a tint. */
  @Param pixels: boolean = false;
  @Param says: string = '';
  /** True for a title's lettering: all of it shows, from the start of the box, and nothing is cut. */
  @Param whole: boolean = false;
  @Require @Param pictures: Pictures;
  /** Handed the picture's 32x18 RGBA sample once, for the page behind it. */
  @Event tint: (sample: Uint8Array) => void = () => {};

  @Local painted: image.PixelMap | null = null;
  /** Release callback provided by the Pictures port so cached PixelMaps are refcounted safely. */
  private paintedDrop: (() => void) | null = null;
  /** The read in flight, so leaving the screen stops it instead of answering into a gone node. */
  private reading: Stop | null = null;
  private alive: boolean = false;

  aboutToAppear(): void {
    this.alive = true;
    this.read();
  }

  aboutToDisappear(): void {
    this.alive = false;
    this.drop();
    this.releasePainted();
  }

  @Monitor('url')
  moved(): void {
    this.drop();
    this.releasePainted();
    this.read();
  }

  private releasePainted(): void {
    const previous = this.painted;
    const drop = this.paintedDrop;
    this.painted = null;
    this.paintedDrop = null;
    if (drop !== null) {
      drop();
    } else if (previous !== null) {
      previous.release().catch(() => {});
    }
  }

  private drop(): void {
    const reading = this.reading;
    this.reading = null;
    if (reading !== null) {
      reading.stop();
    }
  }

  private read(): void {
    const url = this.url;
    if (url === null || url.length === 0) {
      return;
    }
    const context = this.getUIContext();
    const want: Want = {
      url: url,
      wide: this.wide > 0 ? context.vp2px(this.wide) : 0,
      high: this.high > 0 ? context.vp2px(this.high) : 0,
      pixels: this.pixels,
    };
    let settled = false;
    const stop = this.pictures.fetch(want, (picture: Picture): void => {
      settled = true;
      this.reading = null;
      if (picture.kind !== 'painted') {
        return;
      }
      const made = picture.picture as image.PixelMap;
      if (!this.alive) {
        if (picture.drop !== undefined) {
          picture.drop();
        } else {
          made.release().catch(() => {});
        }
        return;
      }
      const previous = this.painted;
      const previousDrop = this.paintedDrop;
      this.painted = made;
      this.paintedDrop = picture.drop ?? null;
      if (previousDrop !== null) {
        previousDrop();
      } else if (previous !== null && previous !== made) {
        previous.release().catch(() => {});
      }
      if (this.pixels && picture.pixels !== undefined) {
        this.tint(picture.pixels);
      }
    });
    if (!settled) {
      this.reading = stop;
    }
  }

  /** How wide [whole] draws the picture, so that both its sides fit the box. */
  private fits(): number {
    const size = this.painted?.getImageInfoSync().size;
    if (size === undefined || size.height === 0) {
      return this.wide;
    }
    return Math.min(this.wide, this.high * size.width / size.height);
  }

  build() {
    Stack({ alignContent: this.whole ? Alignment.Start : Alignment.Center }) {
      if (this.painted !== null) {
        Image(this.painted)
          .width(this.whole ? this.fits() : '100%')
          .height('100%')
          .objectFit(this.whole ? ImageFit.Contain : ImageFit.Cover)
          .draggable(false)
          .accessibilityLevel(this.says.length === 0 ? SKIP_ALL : 'auto')
          .accessibilityText(this.says);
      }
    }
    .width('100%')
    .height('100%')
  }
}

/**
 * Reads a picture before anything draws it, at the size the box will ask for.
 */
export function warm(pictures: Pictures, url: string | null, wide: number, high: number): void {
  if (url === null || url.length === 0) {
    return;
  }
  const want: Want = { url: url, wide: wide, high: high, pixels: false };
  pictures.warm(want);
}
