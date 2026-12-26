// The protobuf code under `apps/roku/wire`, loaded the way the suites load everything: compiled to
// CommonJS and run by node with no `node_modules`. It proves three things nothing else here does:
// the vendored runtime loads (every generated file calls `fileDesc` at load, which walks the
// descriptors), a message survives a round trip, and the words a viewer reads are not mangled by
// the UTF-8 path. What it cannot prove is Hermes: see `platform/tools/roku_wire.py`.

import { create, fromBinary, toBinary } from "../../wire/runtime/index.js";
import { SectionKind } from "../../wire/contract/v1/common_pb";
import { SectionSchema, TileSchema } from "../../wire/contract/v1/screen_pb";

describe("wire", () => {
  it("round trips a section with a tile through the vendored runtime", () => {
    const tile = create(TileSchema, { name: "Dune", percent: 40, tags: ["a", "é"] });
    const section = create(SectionSchema, { id: "r1", kind: SectionKind.ROW, tiles: [tile] });
    const back = fromBinary(SectionSchema, toBinary(SectionSchema, section));
    expect(back.id).toBe("r1");
    expect(back.kind).toBe(SectionKind.ROW);
    expect(back.tiles.length).toBe(1);
    expect(back.tiles[0]?.name).toBe("Dune");
    expect(back.tiles[0]?.percent).toBe(40);
    expect(back.tiles[0]?.tags).toEqual(["a", "é"]);
  });

  it("keeps an absent optional field absent", () => {
    const tile = create(TileSchema, { name: "Dune" });
    const back = fromBinary(TileSchema, toBinary(TileSchema, tile));
    expect(back.percent).toBe(undefined);
  });
});
