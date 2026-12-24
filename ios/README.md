# Krad for iOS

A native SwiftUI client for the Krad runtime. It uses the same protocol as the web client, so the agents, terminals and files stay on your computer.

## Requirements

- Xcode 27 or later, and iOS 26.1 or later
- Krad Connect turned on in Settings, in Krad on your computer, and Tailscale on both. The app connects over HTTPS; plain HTTP works only for `localhost`.

## Run it

Open `Krad.xcodeproj`, choose an iPhone or iPad and press Run. To install on a real device, choose your team in Signing & Capabilities.

On first start, scan the pairing code, or type the address and the code. **Try the demo** opens a sample workspace without a computer. The `-demo` launch argument does the same.

## Test it

```sh
xcodebuild test -project Krad.xcodeproj -scheme Krad -destination 'platform=iOS Simulator,name=iPhone 17e'
```

## Layout

| Folder | Holds |
|---|---|
| `Krad/Runtime` | Connection, pairing, frames and commands |
| `Krad/State` | The store that applies runtime events |
| `Krad/Stream`, `Krad/Markdown` | Text reveal and rendering |
| `Krad/Motion`, `Krad/Theme` | Curves, colors and type shared with the desktop app |
| `Krad/Features` | One folder per screen |
| `Krad/Demo` | The sample workspace |

Fonts come from `../assets/fonts`. After changing `../assets/icons`, run `python3 Scripts/sync-assets.py`.

## Not included

- Push notifications: the runtime sends Web Push only.
- Runtimes on cloud runners: the app connects to the runtime of one computer.
- Kraddies, which are also turned off on the desktop.
