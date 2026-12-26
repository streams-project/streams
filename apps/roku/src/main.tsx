// The one place that picks a Roku screen and anchors RSG 2.0 virtual focus.
//
// A port of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/app/Television.kt:34-105`.
// Startup holds a clean dark background while `target === "wait"` (`/v1/hello` in flight), skips
// `Door` altogether when `accounts_required === false` (`96fbcb2a`), and renders `Door` only when
// `target === "start"`.

import type { RemoteKeyEvent } from "@roku-sdk/interfaces";
import { RootFocusBoundary } from "@roku-sdk/navigation";
import {
  FieldType,
  defineAnchorNode,
  enableExceptionTagging,
  main,
  registerAnchorNode,
  type AnchorNodeDescriptor,
  type AnchorNodeImplementation,
} from "@roku-sdk/rsg-ts";
import { Match, Show, Switch, createSignal } from "@roku-sdk/solid";

import {
  FetchNetwork,
  RegistryStore,
  RuntimeLaunch,
  ServerPictures,
  TimerClock,
  VideoBridgePlayer,
} from "./adapters";
import { Host } from "./host";
import { COLOUR, SCREEN_HIGH, SCREEN_WIDE } from "./numbers";
import type { Pictures, Seen, Shell, VideoSurfacePort } from "./ports";
import { Browse } from "./screens/Browse";
import { Door } from "./screens/Door";
import { Gate } from "./screens/Gate";
import { Lost } from "./screens/Lost";
import { SCREEN_FOCUS_ID } from "./screens/remote";
import { SignIn } from "./screens/SignIn";
import { TitlePage } from "./screens/TitlePage";
import { Watch } from "./screens/Watch";

export function App(props: {
  shell: Shell;
  player?: VideoSurfacePort | undefined;
  pictures?: Pictures | undefined;
}) {
  const seen = () => props.shell.seen();
  const target = () => seen().route?.target ?? null;
  const pics = props.pictures ?? new ServerPictures(() => seen().server);
  return (
    <group>
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={COLOUR.background} />
      {/*
        A run with no server yet (or `target === "wait"` while `/v1/hello` resolves) draws the
        clean dark background and nothing else — never flashing `Door` when accounts are off.
      */}
      <Show when={seen().server !== "" || seen().refused !== ""}>
        <Switch>
          <Match when={seen().lost || seen().refused !== ""}>
            <Lost shell={props.shell} />
          </Match>
          <Match when={target() === "start"}>
            <Door shell={props.shell} pictures={pics} />
          </Match>
          <Match when={target() === "sign_in"}>
            <SignIn shell={props.shell} />
          </Match>
          <Match when={target() === "profiles"}>
            <Gate shell={props.shell} pictures={pics} />
          </Match>
          <Match when={target() === "watch"}>
            <Watch shell={props.shell} player={props.player} />
          </Match>
          <Match when={target() === "title"}>
            <TitlePage shell={props.shell} />
          </Match>
          <Match when={target() === "home" || target() === "kids_home" || target() === "screen"}>
            <Browse shell={props.shell} />
          </Match>
        </Switch>
      </Show>
    </group>
  );
}

/**
 * The root virtual-focus boundary, wired to `SCREEN_FOCUS_ID` and optional SceneGraph key/focus
 * inputs from an `extends: "FocusBoundaryBase"` anchor node or test harness.
 */
export function Root(props: {
  shell: Shell;
  player?: VideoSurfacePort | undefined;
  pictures?: Pictures | undefined;
  keyEvent?: RemoteKeyEvent | null | undefined;
  focusActive?: boolean | undefined;
  setHandledKeys?: ((keys: Record<string, boolean>) => void) | undefined;
}) {
  return (
    <RootFocusBoundary
      initialFocus={SCREEN_FOCUS_ID}
      keyEvent={props.keyEvent ?? null}
      focusActive={props.focusActive ?? true}
      setHandledKeys={props.setHandledKeys}
    >
      <App shell={props.shell} player={props.player} pictures={props.pictures} />
    </RootFocusBoundary>
  );
}

/** Wraps a `Host` instance with a SolidJS signal so every `host.watch` update re-renders screens. */
export function reactiveShell(host: Host): Shell {
  const [current, setCurrent] = createSignal<Seen>(host.seen());
  host.watch((next) => setCurrent(next));
  return {
    seen: () => current(),
    retry: () => host.retry(),
    go: (address) => host.go(address),
    swap: (address) => host.swap(address),
    back: () => host.back(),
    act: (action) => host.act(action),
    ask: (path, reply) => host.ask(path, reply),
    send: (method, path, body, reply) => host.send(method, path, body, reply),
    speak: (language) => host.speak(language),
  };
}

/** Builds and starts the production Roku channel host against real RSG 2.0 adapters. */
export function startChannel(boundServer = ""): { shell: Shell; player: VideoBridgePlayer; host: Host } {
  const clock = new TimerClock();
  const player = new VideoBridgePlayer();
  const store = new RegistryStore();
  let hostRef: Host | null = null;
  const launch = new RuntimeLaunch({}, () => {
    hostRef?.start();
  });
  const host = new Host(
    {
      network: new FetchNetwork(clock),
      store,
      clock,
      player,
      launch,
    },
    boundServer,
  );
  hostRef = host;
  const shell = reactiveShell(host);
  host.start();
  return { shell, player, host };
}

export const StreamsSceneDescriptor: AnchorNodeDescriptor = {
  componentName: "StreamsScene",
  extends: "FocusBoundaryBase" as const,
  inputFields: {
    keyEvent: FieldType.Object(),
    focusActive: FieldType.Boolean(true),
  },
  outputFields: {
    handledKeys: FieldType.Object(),
  },
};

const StreamsSceneImpl: AnchorNodeImplementation<typeof StreamsSceneDescriptor> = (inputs, outputs) => {
  const { shell, player } = startChannel();
  return (
    <Root
      shell={shell}
      player={player}
      keyEvent={inputs.keyEvent as RemoteKeyEvent | null}
      focusActive={typeof inputs.focusActive === "boolean" ? inputs.focusActive : true}
      setHandledKeys={outputs.handledKeys as (keys: Record<string, boolean>) => void}
    />
  );
};

export const StreamsScene = defineAnchorNode(StreamsSceneDescriptor, StreamsSceneImpl);

/** Registers `StreamsScene` with the Roku OS 16 RSG 2.0 runtime. */
export function bootChannel(): void {
  main(() => {
    enableExceptionTagging();
    registerAnchorNode(StreamsScene);
  });
}
