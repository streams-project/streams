#!/usr/bin/env python3
"""Mutation tests for tools/check_bound_server.py."""

import importlib.util
import json
import os
import tempfile
import unittest
from pathlib import Path

TOOLS = Path(__file__).resolve().parent

spec = importlib.util.spec_from_file_location("check_bound_server", TOOLS / "check_bound_server.py")
bound = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bound)


class BoundServerRules(unittest.TestCase):
    def test_catches_server_address_screens_and_settings_server(self):
        self.assertTrue(bound.check_surface_source("Door.kt", "fun Server(shell: Shell) {}"))
        self.assertTrue(bound.check_surface_source("Door.swift", "struct ServerAddress: View {}"))
        self.assertTrue(bound.check_surface_source("mod.rs", "Face::Address => door::address(self)"))
        self.assertTrue(bound.check_surface_source("Settings.kt", 'words.say("settings.server")'))
        self.assertEqual(bound.check_surface_source("Door.kt", "fun Door(shell: Shell) {}"), [])

    def test_catches_settings_server_in_strings_json(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "en.json").write_text(json.dumps({"door.sign_in": "Sign In"}), encoding="utf-8")
            self.assertEqual(bound.check_strings(root), [])
            (root / "en.json").write_text(
                json.dumps({"settings.server": "Server"}), encoding="utf-8"
            )
            self.assertTrue(bound.check_strings(root))

    def test_catches_shell_connect_or_missing_retry(self):
        self.assertTrue(bound.check_ports_text("Ports.kt", "interface Shell { fun connect(server: String) }"))
        self.assertTrue(bound.check_ports_text("Ports.kt", "interface Shell { fun go(address: String) }"))
        self.assertEqual(
            bound.check_ports_text("Ports.kt", "interface Shell { fun retry() }"), []
        )

    def test_catches_host_address_persistence_and_env_fallback(self):
        self.assertTrue(bound.check_host_text("Host.swift", 'let x = ProcessInfo.processInfo.environment["SERVER_URL"]'))
        self.assertTrue(bound.check_host_text("Host.kt", 'const val SERVER = "app:server"'))
        self.assertEqual(bound.check_host_text("Host.kt", "class Host(private val server: String) {}"), [])

    def test_catches_app_wide_cleartext_and_apple_local_networking(self):
        self.assertTrue(
            bound.check_android_nsc_text("nsc.xml", '<base-config cleartextTrafficPermitted="true" />')
        )
        self.assertEqual(
            bound.check_android_nsc_text("nsc.xml", '<base-config cleartextTrafficPermitted="false" />'),
            [],
        )
        self.assertTrue(
            bound.check_apple_plist_text(
                "Info.plist", "<dict><key>NSAllowsLocalNetworking</key><true/><key>SERVER</key></dict>"
            )
        )
        self.assertTrue(
            bound.check_apple_plist_text(
                "Info.plist",
                '<?xml version="1.0" encoding="UTF-8"?>'
                "<plist version=\"1.0\"><dict>"
                "<key>NSAppTransportSecurity</key><dict><key>NSAllowsArbitraryLoads</key><true/></dict>"
                "<key>SERVER</key><string>$(SERVER)</string></dict></plist>",
            )
        )
        self.assertEqual(
            bound.check_apple_plist_text("Info.plist", "<dict><key>SERVER</key><string>$(SERVER)</string></dict>"),
            [],
        )

    def test_catches_guest_home_on_door_and_missing_accounts_off_router(self):
        self.assertTrue(
            bound.check_door_text(
                "Doors.kt",
                "if (!seen.accountsRequired) { shell.go(Address.HOME) }",
                ("accountsRequired", "Address.HOME"),
            )
        )
        self.assertEqual(
            bound.check_door_text("Doors.kt", "fun Door() { shell.go(Address.SIGN_IN) }", ("accountsRequired", "Address.HOME")),
            [],
        )
        self.assertTrue(
            bound.check_router_text(
                "routes.rs",
                "Place::Start if who.member => target(who.home)",
                ("who.accounts_required == Some(false)", "who.accounts_required.is_none()", "Target::Wait"),
            )
        )
        self.assertEqual(
            bound.check_router_text(
                "routes.rs",
                "Place::Start if who.member || who.accounts_required == Some(false) => target(who.home),\n"
                "Place::Start if who.accounts_required.is_none() => target(Target::Wait),",
                ("who.accounts_required == Some(false)", "who.accounts_required.is_none()", "Target::Wait"),
            ),
            [],
        )

    def test_ignores_comment_or_test_mentions_on_door_and_enforces_real_code(self):
        comment_only = (
            "// Accounts-off never opens Door; no accountsRequired or Address.HOME button here.\n"
            "fun Door(shell: Shell) { shell.go(Address.SIGN_IN) }\n"
        )
        self.assertEqual(bound.check_door_text("Door.kt", comment_only, ("accountsRequired", "Address.HOME")), [])

        test_only = (
            "pub fn landing() { host::go(address::SIGN_IN); }\n"
            "#[cfg(test)]\n"
            "mod tests { fn t() { let _ = hello.features.accounts_required; } }\n"
        )
        self.assertEqual(bound.check_door_text("door.rs", test_only, ("accounts_required",)), [])

        with_guest_home = (
            'const EXAMPLE = "https://streams.example";\n'
            "export function Door() {\n"
            "  return !accountsRequired ? ADDRESS.HOME : ADDRESS.SIGN_IN;\n"
            "}\n"
        )
        self.assertTrue(bound.check_door_text("Door.tsx", with_guest_home, ("accountsRequired", "ADDRESS.HOME")))

    def test_checks_all_interactive_door_surfaces_and_routers(self):
        surfaces = dict(bound.DOOR_SURFACES)
        for expected in (
            "apps/web/src/surfaces/door.rs",
            "apps/desktop/src/surfaces/door.rs",
            "apps/roku/src/screens/Door.tsx",
            "apps/xbox/surfaces/remote/door.cpp",
            "apps/android/surfaces/phone/src/main/kotlin/streams/phone/door/Doors.kt",
            "apps/android/surfaces/tv/src/main/kotlin/streams/tv/door/Door.kt",
            "apps/apple/Sources/SurfacesPhone/door/Door.swift",
            "apps/apple/Sources/SurfacesTV/door/Door.swift",
            "apps/apple/Sources/SurfacesMac/MacDoorAndSignIn.swift",
            "apps/apple/Sources/SurfacesVision/app/Routes.swift",
            "apps/harmony/surfaces/touch/Door.ets",
        ):
            self.assertIn(expected, surfaces)
        routers = dict(bound.ACCOUNTS_OFF_ROUTERS)
        self.assertIn("platform/core/src/routes.rs", routers)
        self.assertIn("apps/roku/src/route.ts", routers)
        self.assertEqual(bound.run_all(bound.ROOT), [])

    def test_run_all_positive_and_negative_door_surface_regressions(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "strings").symlink_to(bound.ROOT / "strings")
            (root / "launcher").symlink_to(bound.ROOT / "launcher")
            (root / "platform").symlink_to(bound.ROOT / "platform")
            src_apps = bound.ROOT / "apps"
            dst_apps = root / "apps"
            for dirpath, dirnames, filenames in os.walk(src_apps):
                dirnames[:] = [d for d in dirnames if d not in bound.BUILD_DIRS and not d.startswith(".")]
                rel_dir = Path(dirpath).relative_to(src_apps)
                (dst_apps / rel_dir).mkdir(parents=True, exist_ok=True)
                for fname in filenames:
                    (dst_apps / rel_dir / fname).symlink_to(Path(dirpath) / fname)

            self.assertEqual(bound.run_all(root), [])

            broken_by_surface = (
                ("apps/web/src/surfaces/door.rs", "pub fn Landing() { if !accounts_required { host::go(address::HOME); } }\n"),
                ("apps/desktop/src/surfaces/door.rs", "pub fn landing() { if !accounts_required { let _ = Ask::Go(address::HOME.to_owned()); } }\n"),
                ("apps/roku/src/screens/Door.tsx", 'export function Door() { return !accountsRequired ? ADDRESS.HOME : ADDRESS.SIGN_IN; }\n'),
                ("apps/xbox/surfaces/remote/door.cpp", "void Landing::pressCard() { if (!accounts_required_) opening_ = Opening::Home; }\n"),
                ("apps/android/surfaces/phone/src/main/kotlin/streams/phone/door/Doors.kt", "fun Door(shell: Shell) { if (!seen.accountsRequired) shell.go(Address.HOME) }\n"),
                ("apps/android/surfaces/tv/src/main/kotlin/streams/tv/door/Door.kt", "fun Door(shell: Shell) { if (!seen.accountsRequired) shell.go(Address.HOME) }\n"),
                ("apps/apple/Sources/SurfacesPhone/door/Door.swift", "struct Door { func open() { if !seen.accountsRequired { shell.go(Address.home) } } }\n"),
                ("apps/apple/Sources/SurfacesTV/door/Door.swift", "struct Door { func open() { if !seen.accountsRequired { shell.go(Address.home) } } }\n"),
                ("apps/apple/Sources/SurfacesMac/MacDoorAndSignIn.swift", "struct MacDoorView { func open() { if !seen.accountsRequired { shell.go(Address.home) } } }\n"),
                ("apps/apple/Sources/SurfacesVision/app/Routes.swift", "struct DoorView { func open() { if !seen.accountsRequired { shell.go(Address.home) } } }\n"),
                (
                    "apps/harmony/surfaces/touch/Door.ets",
                    "import { ADDRESS } from '../../contract/contract';\nexport struct DoorScreen { build() { if (!this.seen.accountsRequired) this.shell.go(ADDRESS.HOME); } }\n",
                ),
            )
            self.assertEqual([rel for rel, _ in broken_by_surface], [rel for rel, _ in bound.DOOR_SURFACES])

            for rel, broken_source in broken_by_surface:
                target = root / rel
                original = target.resolve()
                target.unlink()
                target.write_text(broken_source, encoding="utf-8")
                try:
                    issues = bound.run_all(root)
                finally:
                    target.unlink()
                    target.symlink_to(original)
                self.assertTrue(issues, f"expected {rel} regression to fail run_all")
                self.assertTrue(
                    all(rel in issue and "door must not reference" in issue for issue in issues),
                    f"expected only {rel} door issues, got: {issues}",
                )

    def test_catches_server_address_file_on_disk(self):
        with tempfile.TemporaryDirectory() as tmp:
            apps = Path(tmp) / "apps"
            (apps / "android/surfaces").mkdir(parents=True)
            for i in range(50):
                (apps / f"android/surfaces/F{i}.kt").write_text("package x\n", encoding="utf-8")
            self.assertEqual(bound.check_apps_tree(apps), [])
            (apps / "android/surfaces/ServerAddress.kt").write_text("package x\n", encoding="utf-8")
            issues = bound.check_apps_tree(apps)
            self.assertTrue(any("ServerAddress.kt" in issue for issue in issues))


if __name__ == "__main__":
    unittest.main()
