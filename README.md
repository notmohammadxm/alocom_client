# alocom_client

A compact desktop wrapper for opening an online classroom in a dedicated native WebView. Built with Tauri 2, Rust, Vite and JavaScript.

## Included

- A small RTL Persian control panel.
- Opens a validated HTTP/HTTPS classroom URL in a separate WebView window.
- The classroom view remains a separate native window so the control panel can stay available.
- HTML audio/video volume and mute controls using a document-start script and a MutationObserver.
- Optional always-on-top behavior. It does not steal keyboard focus from other applications or falsify document focus.
- An explicit microphone opt-in. Camera permission is denied by this build.
- Runtime platform reporting from the actual compile target (Windows/WebView2 or Linux/WebKitGTK); no OS spoofing or synthetic device identity.
- A session reset command that clears WebView browsing data and closes the classroom window.
- No application telemetry and no remotely loaded UI fonts.

## Important platform behavior

The application does not force document.hasFocus() or impersonate foreground activity. Operating systems own foreground focus. When the class window is in the background, normal media playback can continue, subject to the website, WebView engine, and operating-system power policies. Always-on-top can keep the class window visible, but does not make it the keyboard-focused window.

The audio slider controls HTMLMediaElement audio/video elements. Sites that route audio through Web Audio, protected media paths, or their own audio mixer may need site-specific handling. This first build does not claim to control every possible audio output path or the OS-wide per-process mixer.

Enable microphone access in the control panel before opening or reloading the class if you need to speak. The app only grants microphone permission after this explicit opt-in; camera access is denied. Operating-system privacy settings may still block microphone access.

Session reset calls Tauri WebView's clear-all-browsing-data API, covering cookies, local storage, session storage, IndexedDB, HTTP cache and service workers. It then closes the classroom window. Clearing local browser data does not revoke a server-side session or invalidate a link token on the service.

On Linux, WebKitGTK browsing data may be shared by webviews using the same WebKit data directory. Windows uses the WebView2 profile associated with the webview data directory. A current WebView2 Runtime is required on Windows; WebKitGTK 4.1 is required on Linux.

## Not included in this build

- System-wide or process-level bandwidth shaping (download, upload, latency and packet loss). Reliable per-application shaping requires OS-specific network facilities and elevated permissions; a browser-only slider would not shape WebRTC/UDP reliably.
- Changing or spoofing the browser's operating-system identity.
- Forcing real foreground focus while another application owns it.
- A cross-platform OS sound-mixer control for the whole application. Use the operating system's audio mixer for application-level output; the in-app control is for media elements in the classroom WebView.

## Development

Requirements:
- Node.js 22 or newer
- Rust stable
- Linux: GTK 3 and WebKitGTK 4.1 development packages
- Windows: Microsoft C++ Build Tools and the WebView2 Runtime

Install dependencies with npm install.

Run in development with npm run tauri -- dev.

Build locally on Linux with npm run tauri -- build --bundles deb,appimage.

Build locally on Windows with npm run tauri -- build --bundles nsis.

The raw Windows executable is emitted at src-tauri/target/release/alocom_client.exe. Linux bundles are emitted under src-tauri/target/release/bundle/deb/ and src-tauri/target/release/bundle/appimage/.

## GitHub Actions

The workflow at .github/workflows/build.yml runs on pushes and pull requests to main, and can also be started manually from the Actions tab. It builds Windows x64 (raw executable and NSIS installer) and Ubuntu x64 (DEB and AppImage).

Artifacts are attached to the workflow run and can be downloaded from its Artifacts section. The raw Windows EXE still requires a compatible WebView2 Runtime. A DEB is a package, not a portable executable; AppImage is the portable Linux format.
