import { For, Show } from "@roku-sdk/solid";
import qrcode from "../../vendor/qrcode/qrcode.mjs";
import { COLOUR, ROUND } from "../numbers";
import { encodeUtf8 } from "../utf8";

qrcode.stringToBytes = (text) => Array.from(encodeUtf8(text));

interface Run {
  x: number;
  y: number;
  width: number;
}

export const PAIRING_QR_SIZE = 344;

/** Whole SceneGraph pixels per module, with a four-module quiet zone at every edge. */
function pairingQr(uri: string): { cell: number; dark: Run[] } | null {
  const code = qrcode(0, "M");
  code.addData(uri);
  try {
    code.make();
  } catch {
    // The plain address and code are still available if the URL cannot fit a QR symbol.
    return null;
  }
  const count = code.getModuleCount();
  const cell = Math.floor(PAIRING_QR_SIZE / (count + 8));
  if (cell < 3) return null;
  const pad = Math.floor((PAIRING_QR_SIZE - count * cell) / 2);
  const dark: Run[] = [];
  for (let row = 0; row < count; row++) {
    let start = -1;
    for (let column = 0; column <= count; column++) {
      if (column < count && code.isDark(row, column)) {
        if (start < 0) start = column;
      } else if (start >= 0) {
        dark.push({ x: pad + start * cell, y: pad + row * cell, width: (column - start) * cell });
        start = -1;
      }
    }
  }
  return { cell, dark };
}

export function PairingQr(props: { uri: string; x: number }) {
  return (
    <Show when={pairingQr(props.uri)} keyed>
      {(symbol) => (
        <group id="device-pairing-qr" translation={[props.x, 396]}>
          <rectangle
            width={PAIRING_QR_SIZE}
            height={PAIRING_QR_SIZE}
            color={COLOUR.focus}
            effect={<effect borderRadius={ROUND.panel} />}
          />
          <For each={symbol.dark}>
            {(run) => (
              <rectangle
                translation={[run.x, run.y]}
                width={run.width}
                height={symbol.cell}
                color={COLOUR.background}
              />
            )}
          </For>
        </group>
      )}
    </Show>
  );
}
