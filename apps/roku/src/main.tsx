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
  type AnchorNodeDescriptor,
  type AnchorNodeImplementation,
} from "@roku-sdk/rsg-ts";
import { getAppInfo } from "@roku-sdk/runtime/app-info";
import { getDeviceInfo } from "@roku-sdk/runtime/device-info";
import { getRegistry } from "@roku-sdk/runtime/registry";
import { Match, Show, Switch, createResource, createSignal, onMount } from "@roku-sdk/solid";

import {
  RegistryStore,
  RuntimeLaunch,
  ServerPictures,
  TimerClock,
  VideoBridgePlayer,
  machineOf,
} from "./adapters";
import { SERVER_PARAMETER } from "./door";
import { Host } from "./host";
import { RokuNetwork, type StartBinaryTask } from "./adapters-network";
import { binaryTasks } from "./adapters/BinaryTasks";
import { COLOUR, SCREEN_HIGH, SCREEN_WIDE } from "./numbers";
import { NO_MACHINE, type Machine, type Pictures, type Seen, type Shell, type Store, type VideoSurfacePort } from "./ports";
import { Browse } from "./screens/Browse";
import { Door } from "./screens/Door";
import { Gate } from "./screens/Gate";
import { Help } from "./screens/Help";
import { Lost } from "./screens/Lost";
import { Notifications } from "./screens/Notifications";
import { Problem } from "./screens/Problem";
import { SCREEN_FOCUS_ID } from "./screens/remote";
import { Search } from "./screens/Search";
import { Settings } from "./screens/Settings";
import { SignIn } from "./screens/SignIn";
import { TitlePage } from "./screens/TitlePage";
import { Watch } from "./screens/Watch";

export function App(props: {
  shell: Shell;
  player?: VideoSurfacePort | undefined;
  pictures?: Pictures | undefined;
  machine?: Machine | undefined;
}) {
  const seen = () => props.shell.seen();
  const target = () => seen().route?.target ?? null;
  const machine = () => props.machine ?? NO_MACHINE;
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
          <Match when={target() === "screen" && seen().route?.screen === "help"}>
            <Help shell={props.shell} machine={machine()} />
          </Match>
          <Match when={target() === "screen" && seen().route?.screen === "notifications"}>
            <Notifications shell={props.shell} />
          </Match>
          <Match when={target() === "screen" && seen().route?.screen === "search"}>
            <Search shell={props.shell} />
          </Match>
          <Match when={target() === "screen" && seen().route?.screen === "settings"}>
            <Settings shell={props.shell} machine={machine()} />
          </Match>
          <Match when={target() === "not_found"}>
            <Problem shell={props.shell} kind="not_found" />
          </Match>
          <Match when={target() === "upgrade"}>
            <Problem shell={props.shell} kind="upgrade" />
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
  machine?: Machine | undefined;
  keyEvent?: RemoteKeyEvent | null | undefined;
  focusActive?: boolean | undefined;
  setHandledKeys?: ((keys: Record<string, boolean>) => void) | undefined;
}) {
  return (
    <RootFocusBoundary
      initialFocus={SCREEN_FOCUS_ID}
      keyEvent={props.keyEvent ?? null}
      focusActive={props.focusActive ?? true}
      setHandledKeys={(keys) => props.setHandledKeys?.(keys)}
    >
      <App shell={props.shell} player={props.player} pictures={props.pictures} machine={props.machine} />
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
    keepProfiles: (profiles) => host.keepProfiles(profiles),
    act: (action) => host.act(action),
    ask: (path, reply) => host.ask(path, reply),
    send: (method, path, body, reply) => host.send(method, path, body, reply),
    speak: (language) => host.speak(language),
    after: (ms, run) => host.after(ms, run),
  };
}

/** What the firmware says this app and this Roku are. It may have nothing to say, and Get Help still opens. */
function firmwareMachine(): Machine {
  try {
    return machineOf(getAppInfo(), getDeviceInfo());
  } catch {
    return NO_MACHINE;
  }
}

/** Builds the channel host once its launch parameters and store are available. */
function startChannel(startBinary: StartBinaryTask, store: Store, launchServer: string) {
  const clock = new TimerClock();
  const player = new VideoBridgePlayer();
  let hostRef: Host | null = null;
  const launch = new RuntimeLaunch({ [SERVER_PARAMETER]: launchServer }, () => {
    hostRef?.start();
  });
  const host = new Host(
    {
      network: new RokuNetwork(clock, startBinary),
      store,
      clock,
      player,
      launch,
    },
  );
  hostRef = host;
  const shell = reactiveShell(host);
  return { shell, player, host };
}

export const ChannelSceneDescriptor: AnchorNodeDescriptor = {
  componentName: "ChannelScene",
  extends: "FocusBoundaryBase" as const,
  inputFields: {
    keyEvent: FieldType.Object(),
    focusActive: FieldType.Boolean(true),
    launchServer: FieldType.String(""),
    launchReady: FieldType.Boolean(false),
  },
  outputFields: {
    handledKeys: FieldType.Object(),
  },
};

const ChannelSceneImpl: AnchorNodeImplementation<typeof ChannelSceneDescriptor> = (inputs, outputs) => {
  function Channel() {
    const [store] = createResource(async () => {
      try {
        return new RegistryStore(await getRegistry());
      } catch {
        return new RegistryStore();
      }
    });
    return <Show when={store()} keyed>{(ready) => <Running store={ready} />}</Show>;
  }

  function Running(props: { store: Store }) {
    const { start, Tasks } = binaryTasks();
    const launchServer = typeof inputs.launchServer === "string" ? inputs.launchServer : "";
    const { shell, player, host } = startChannel(start, props.store, launchServer);
    onMount(() => host.start());
    return (
      <>
        <Tasks />
        <Root
          shell={shell}
          player={player}
          machine={firmwareMachine()}
          keyEvent={inputs.keyEvent as RemoteKeyEvent | null}
          focusActive={typeof inputs.focusActive === "boolean" ? inputs.focusActive : true}
          setHandledKeys={outputs.handledKeys as (keys: Record<string, boolean>) => void}
        />
      </>
    );
  }
  return <Show when={inputs.launchReady === true}><Channel /></Show>;
};

export const ChannelScene = defineAnchorNode(ChannelSceneDescriptor, ChannelSceneImpl);
