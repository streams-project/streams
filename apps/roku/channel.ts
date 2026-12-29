import "@roku-sdk/compat";
import { enableExceptionTagging, main, registerAnchorNode } from "@roku-sdk/rsg-ts";
import { ChannelScene } from "./src/main";

main(() => {
  enableExceptionTagging();
  registerAnchorNode(ChannelScene);
});
