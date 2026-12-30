// Which picture goes in which place. A port of
// `apps/android/surfaces/shared/src/main/kotlin/streams/shared/Art.kt:14-22`, so a Roku chooses the
// same artwork as every other surface.

import type { Image } from "./contract";

function find(images: Image[] | undefined, role: string, widthPx = 0): string | null {
  if (images === undefined) return null;
  let first: string | null = null;
  let bestFit: Image | null = null;
  let widest: Image | null = null;
  for (const image of images) {
    if (image.role !== role || image.url.length === 0) continue;
    if (first === null) first = image.url;
    const w = image.width;
    if (w !== undefined && w > 0) {
      if (widest === null || w > (widest.width ?? 0)) widest = image;
      if (widthPx > 0 && w >= widthPx && (bestFit === null || w < (bestFit.width ?? 0))) {
        bestFit = image;
      }
    }
  }
  if (widthPx <= 0 || widest === null) return first;
  return (bestFit ?? widest).url;
}

/** The picture for a wide place, sized for `widthPx` rendered pixels. (`Art.kt:17-19`) */
export function wide(images: Image[] | undefined, widthPx = 0): string | null {
  return (
    find(images, "backdrop", widthPx) ??
    find(images, "still", widthPx) ??
    find(images, "poster", widthPx)
  );
}

/** The picture for a tall place, sized for `widthPx` rendered pixels. (`Art.kt:21-22`) */
export function tall(images: Image[] | undefined, widthPx = 0): string | null {
  return find(images, "poster", widthPx) ?? wide(images, widthPx);
}

/** A title's own lettering, when it has some. (`TitlePage.kt:195`) */
export function logo(images: Image[] | undefined): string | null {
  return find(images, "logo");
}
