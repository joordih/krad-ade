# Krad for Android

A native client for Krad Connect. It pairs with a computer, follows its sessions, chats with its agents and
answers what they ask. `PLAN.md` holds the approved plan; this file says how to build, test and deliver it.

## Modules

Every module lives in its own `dev.getkrad.<module>` package. `checkPackages`, `checkLanguages` and `checkModules` enforce the layout.

| Module | Package | Language | Depends on |
|---|---|---|---|
| `:domain` | `dev.getkrad.domain` | Java, no Android | nothing |
| `:protocol` | `dev.getkrad.protocol` | Java, no Android | nothing |
| `:data` | `dev.getkrad.data` | Java | `:domain`, `:protocol` |
| `:presentation` | `dev.getkrad.presentation` | Java | `:domain` |
| `:ui` | `dev.getkrad.ui` | Kotlin, Compose UI and Foundation, no Material | `:presentation` |
| `:app` | `dev.getkrad.app` | Java | `:data`, `:domain`, `:presentation`, `:ui`; `:protocol` only through `:data` |

`:app` declares no dependency on `:protocol`, but it does see it: `:data` exposes it with `api`, so the edge is
`:app` → `:data` → `:protocol`. The Hilt modules in `dev.getkrad.app.wiring` use one class of it directly, `JsonCodec`: they
create the only instance and hand it to the classes of `:data`. The demo of the debug build also uses `JsonCodec` and
`Frames`. `checkModules` looks at the declared edges, not at the transitive ones.

Versions live in `gradle/libs.versions.toml` and `gradle.properties`: API 31 or later, target 36, compiled with 37.1.

## Screens

Home holds the arcade when it is turned on, a composer that starts a chat in the last project used on that computer,
four suggestions, the activity (what waits for you, who works and the limit that runs out first) and the recent chats. The usage screen opens
from there. A floating bar moves between Home, Sessions and Inbox, with the global search beside it; outside Home a
capsule above it shows the request that waits or the chat that works. From 840 dp wide the bar becomes a rail and lists
open beside their content; a wide Home shows the activity in detail beside the composer.

- **Arcade.** Off until it is turned on in Settings, under **Arcade on Home**; an installation
  that already kept a choice keeps it. Byte run, Bug hunt, Line break, Token trail and Orbit flip play themselves until
  someone takes control.
  The rules are plain Java in `dev.getkrad.domain.arcade`. Best scores stay on the device.
- **Settings.** Appearance, theme, text size, motion, touch feedback, the arcade and its game, suggestions, the mode of
  new chats, Enter to send, tool details, keeping the screen on, the app lock and hiding the screen.
- **App lock.** Asks for the fingerprint, face or screen lock when the app opens and after 30 seconds away. It covers the
  screen; the pairings are encrypted with or without it.

## Build and check

The Gradle daemon runs on JDK 25, which `gradle/gradle-daemon-jvm.properties` asks for and Gradle downloads when it is
missing; the one inside Android Studio is enough to start the wrapper. The code is Java 17. An Android SDK with `platforms;android-37.1` and `build-tools;37.0.0` is needed.

```bash
./gradlew clean test lint assembleDebug
./gradlew checkLanguages checkPackages checkModules checkMaterial
./gradlew connectedDebugAndroidTest
```

`checkMaterial` walks the debug and the release dependencies separately and prints how many components each one has.

Lint does not look for calls newer than API 31 in `:domain` and `:protocol`. This reads them from the built APK:

```bash
python3 tools/platform/check.py app/build/outputs/apk/debug/app-debug.apk
```

`test` also walks the demo on a phone and a tablet and paints a chat with all 28 themes. The captures stay in
`app/build/screenshots`.

The contract test is skipped unless it is given a server and a pairing code, which works once:

```bash
KRAD_SERVER=https://computer.tailnet.ts.net KRAD_CODE=ABCD2345 KRAD_SERVER_THEMES=true \
  ./gradlew :data:testDebugUnitTest --tests '*ServerContractTest*' --rerun
```

`KRAD_SERVER_THEMES` is `false` for a server without `GET /themes`. Use a disposable server: the test pairs a device with it and asks
it to read the plan usage, and deletes nothing.

## Signed build

Keep the keystore and its properties out of the repository. The file has `storeFile`, `storePassword`, `keyAlias` and
`keyPassword`:

```bash
KRAD_SIGNING_FILE=/safe/place/signing.properties ./gradlew :app:assembleRelease
apksigner verify --print-certs app/build/outputs/apk/release/app-release.apk
```

Without that file the release APK is left unsigned. Every update must use the same key.

## Generated files

Run them from the root of the repository.

| File | How |
|---|---|
| `data/src/main/assets/themes.json` | `cargo run --manifest-path android/tools/catalog/Cargo.toml > android/data/src/main/assets/themes.json` |
| JSON fixtures and `app/src/debug/assets/demo.json` | pass an array of messages through the `wire` binary of the same crate, which reads and writes them with the types of the server |
| `ui/src/main/res/drawable/ic_*.xml`, but `ic_krad.xml` | `python3 android/tools/icons/convert.py <folder of SVG icons> android/ui/src/main/res/drawable` |

## Trying it by hand

The application id stays `dev.krad.android`, with `.debug` added in the debug build, whatever the code packages are called: it is
the identity of the installed app, so a new build updates the one already there.

1. Install the debug APK with `adb install -t`, since the build marks it as test-only, and choose **Explore the demo**.
   It has no network and is not in the release build.
2. On the computer, open Krad Connect and show a pairing code. Scan it, or type the address and the code.
3. Start a chat, change the model, write while it answers, and stop it.
4. Answer a question and a permission. Approve a plan in each mode; cancel the device check once: nothing is sent.
5. Turn the network off and on, and restart Krad on the computer. The chat catches up without repeated text.
6. Pair a second computer, switch between both, and revoke one.
7. Choose a theme, import a file, and follow the theme of the computer.
8. Turn on **Arcade on Home** in Settings, play each game, turn on the app lock and come back after a minute.
9. Repeat with TalkBack, the largest text, the keyboard open and a resized window.

## Known limits

- Forgetting a computer removes its pairing from this device only, and the app says so. `DELETE /pairing` clears a cookie
  and revokes nothing; the pairing is removed in Krad Connect on the computer.
- When an order gets no answer, the app reads the whole state of the computer again before it lets anyone repeat it. An
  order that was lost on the way and arrives after that cannot be told apart, since the protocol does not number orders.
- After four connections that never send the state, the app stops and offers to try again.
- OkHttp takes a whole WebSocket message before the app can check its size.
- Search covers projects, sessions and agents, not messages.
- A computer whose certificate Android does not trust is refused; there is no way to skip the check.
- A session can be renamed and muted, not closed: closing it ends its terminals, which is left to the computer.
- The floating bar is opaque; it does not blur what is behind it.
- A plan is shown as its original text, not as formatted Markdown, so nothing in it is left out before it is approved. A
  plan that is empty or has characters that cannot be seen can only be rejected here.
- Without a screen lock, plans and permissions can be read and rejected, not approved.

## Checked on 2026-12-29 · version 0.1.0

| Where | What |
|---|---|
| Android 17 (API 37), accelerated emulator | The 3 instrumented tests. The signed release build installs and opens. Home, Settings and a game were played by hand before the review corrections |
| Android 12 (API 31), emulator without acceleration, before the redesign | Instrumented tests. The signed release build paired with a real Krad server, kept only a sealed token, reopened, lost the server and came back |
| Android 16 (API 36), the same kind of emulator, before the redesign | The signed release build installs and opens. The instrumented tests did not run: the system, too slow without acceleration, ends their process while it starts |
| Robolectric, API 31 and 36 | Phone, tablet, a width change, text at 200 %, all themes, names and touch sizes of the controls |
| JVM | Protocol, reconnection, pairing, certificates, requests and themes. The contract test against a disposable server with `GET /themes`; without it, before the review corrections |

Reference on the development machine, not on a phone: 5,000 pieces of a streamed answer are applied in 0.5 s, and 40
changes of computer in 0.2 s leave one open connection.

Still to be checked: the redesign on Android 12 and 16, physical phones and tablets, scanning with a real camera, the
real fingerprint prompt, TalkBack by hand, memory and smoothness on a device, a computer behind Tailscale, and a chat
with a real agent.
