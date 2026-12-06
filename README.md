# Nova

**A free, open-source Rust browser.** Tiny, glass-smooth, black or white, fully customizable.

- Linux and Windows
- Uses the system webview (no bundled Chromium), about 1.4 MB
- Built-in ad and tracker blocker
- Custom backgrounds, themes, blur, roundness and animation intensity

## Download
Grab the latest build from the [`downloads/`](downloads) folder or the website.

Linux AppImage: `chmod +x Nova-x86_64.AppImage && ./Nova-x86_64.AppImage`

Linux binary: `chmod +x nova-linux-x86_64 && ./nova-linux-x86_64` (needs webkit2gtk-4.1 and gtk3)

## Build from source
```
cd browser
./build.sh deps
./build.sh linux      # or: windows, appimage
```

MIT licensed.
