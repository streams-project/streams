// The one place this surface asks for a font.
//
// The firmware's named fonts (`font:SmallSystemFont` and the rest) each have a size of their own and
// ignore any other: a label drawn in one is as large as the firmware says, not as the page was laid
// out for. Only these two files take a size, through a Font node.
// (`@roku-sdk/components/src/sg-nodes/font.props.ts`, `simple-label.props.ts`)

import type { JSX } from "@roku-sdk/solid";

import { typeSize, type Tier } from "../type";

export const REGULAR = "font:SystemFontFile";
export const BOLD = "font:BoldSystemFontFile";

/** The system font at one of this surface's four sizes or one a page states, grown by the language's own scale. */
export function scaledFont(size: Tier | number, bold = false, scale = "1"): JSX.Element {
  return <font uri={bold ? BOLD : REGULAR} size={typeSize(size, scale)} />;
}
