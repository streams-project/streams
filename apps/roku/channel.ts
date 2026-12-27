import { enableExceptionTagging, main, registerAnchorNode } from "@roku-sdk/rsg-ts";
import { StreamsScene } from "./src/main";

main(() => {
  enableExceptionTagging();
  registerAnchorNode(StreamsScene);
});
