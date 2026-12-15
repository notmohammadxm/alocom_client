# alocom_client

A compact desktop wrapper for opening an online classroom in a dedicated native WebView. Built with Tauri 2, Rust, Vite and JavaScript.

## Included in 0.2.0

- Persian control panel and separate classroom WebView window.
- Validated HTTP/HTTPS class URL.
- HTML media volume and mute controls.
- Explicit microphone opt-in; camera permission is denied.
- Always-on-top option and an explicit "return to class" action that sets real OS focus only after a user click.
- Background keep-alive attempt using the Web Locks API. It does not falsify focus or visibility state.
- Local HTTP proxy for WebView requests with TCP download/upload throttling and added latency.
- Runtime OS, architecture and WebView engine reporting from the actual host.
- Session data reset.
- No telemetry.

## Background audio and focus

The application does not fake focus, blur, document.hasFocus(), or visibilityState. The class window remains a separate WebView. The keep-alive Web Lock may reduce background suspension in engines that support it. It cannot override a website that deliberately stops playback when its page loses focus, and Tauri documents backgroundThrottling configuration as unsupported on Windows and Linux.

For chatting, use the class window itself and the "return to class" button. If the class audio pauses on blur despite normal browser background playback, the site may be implementing its own focus policy; this client does not override that site behavior.

## Network shaping

The classroom WebView is routed through an in-process HTTP proxy bound only to 127.0.0.1 on an ephemeral port. The proxy supports HTTP requests and HTTPS CONNECT tunnels. Download and upload rate limits and additional latency apply to TCP traffic that passes through that proxy.

Important limitations:
- WebRTC and other UDP traffic may bypass the HTTP proxy.
- Packet loss is not enabled. True packet loss simulation requires packet-layer facilities such as Linux traffic control or a Windows filtering driver; randomly dropping TCP stream bytes in an HTTP proxy would corrupt connections rather than accurately emulate packet loss.
- These limits apply to the class WebView only, not the rest of the computer.
- A zero rate means unlimited. Latency is an approximate per-direction delay and is not a full network emulator.

## Browser and OS identity

The application reports the actual host OS and actual embedded engine. Windows uses WebView2, which is Chromium-based but identifies as the Edge WebView runtime. Linux uses WebKitGTK. The app does not impersonate Windows or Google Chrome. If the classroom requires Google Chrome specifically, use a real installed Google Chrome browser or ask the school/vendor to support the installed runtime and operating system.

## Session reset

Reset clears WebView browsing data (cookies, local storage, session storage, IndexedDB, HTTP cache and service workers) and closes the class window. It does not revoke a server-side session or invalidate a class link on the service.

## Development

Requirements:
- Node.js 22+
- Rust stable
- Linux: GTK 3 and WebKitGTK 4.1 development packages
- Windows: Microsoft C++ Build Tools and WebView2 Runtime

Install dependencies with npm install. Run with npm run tauri -- dev.

Linux build: npm run tauri -- build --bundles deb,appimage
Windows build: npm run tauri -- build --bundles nsis

## GitHub Actions

The workflow at .github/workflows/build.yml builds Windows x64 (raw EXE and NSIS installer) and Ubuntu x64 (DEB and AppImage) on pushes and pull requests to main, and supports manual dispatch.
