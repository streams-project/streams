// The subset of qrcode-generator 2.0.4 used by device pairing.
declare const qrcode: {
  (version: 0, correction: "M"): {
    addData(text: string): void;
    make(): void;
    getModuleCount(): number;
    isDark(row: number, column: number): boolean;
  };
  stringToBytes(text: string): number[];
};
export default qrcode;
