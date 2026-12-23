<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/analyze-dark.png">
    <img src="assets/screenshots/analyze-light.png" alt="Bytescape showing a 412 GB home folder as a treemap: Movies, Library and Projects are the largest folders, with 62.5 GB suggested for cleanup" width="880">
  </picture>
</p>

<p align="center">
  <a href="https://github.com/goncharovpavel/bytescape/releases/download/v2.0.1-readonly/Bytescape-2.0.1-readonly-arm64.dmg"><img src="assets/download-macos.svg" alt="Download Bytescape Read Only for macOS (Apple Silicon, .dmg)" width="230"></a>
  <br><sub>v2.0.1 Read Only · <a href="#download">Installation notes</a></sub>
</p>

# Bytescape — Read Only

See what is eating your disk. Bytescape scans a folder or a whole drive and draws it as a treemap. This build is permanently **Read Only**: it shows what takes space, what could be cleaned up and which files are duplicates, but it never changes, moves or deletes your files.

This fork of [Bytescape](https://github.com/flarewaveLTD/bytescape) removes Trash commands and delete shortcuts, disables AI and MCP access, and keeps scan data in a private temporary folder for each session. [See what changed](#read-only-mode).

## Features

- **Treemap and simple view.** Drill into any folder; sizes update live while the scan runs.
- **Fast scans, honest sizes.** Folders are read on several threads; about two million files take a minute. Sizes are space on disk, and on macOS a scan of `/` counts firmlinked folders once.
- **Cleanup recommendations.** Old node_modules, git-ignored build output, tool caches (Xcode, Gradle, npm, Yarn, Homebrew, CocoaPods, pip and more), old archives and logs. Each has a reason and shows what removing it would free: files that share their space, as package managers and macOS copies do, are not promised twice. These are recommendations only; Bytescape does not select, move or delete anything.
- **Duplicates.** Files with exactly the same contents, whatever they are called, compared byte for byte. You choose which one would stay, and the rest are shown as copies to review yourself. Files in git projects, apps and photo libraries are left alone. On Windows other built-in disks count too, but there only photos, videos, music, documents and archives, and never in folders of programs, games or projects.
- **Breakdown by file type.** Find every video, disk image or archive across the scan.
- **Read Only, no AI, no network.** The app has no Trash action, no delete buttons or shortcuts, no AI tab and no local MCP server. It does not start a server, accept agent keys, or read or write storage locations from settings. Duplicate checking only reads files; suggestions only inspect metadata.
- **Nothing missed on a Mac.** macOS hides some folders from apps, like iPhone backups, Mail and Messages. Bytescape names the ones it could not read and shows how to allow access.
- **Private and self-contained.** Everything runs locally and only reads your files. Scan data lives in a private temporary folder for the current session, created with owner-only permissions, and is removed when you close the app. It never deletes old scans, old storage folders or anything outside that folder, and never follows symlinks for storage.

<table>
  <tr>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/cleanup-dark.png">
        <img src="assets/screenshots/cleanup-light.png" alt="Cleanup recommendations: build output, node_modules and tool caches that can be made again, with an old backup left for you to decide; Read Only mode does not delete anything">
      </picture>
    </td>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/simple-dark.png">
        <img src="assets/screenshots/simple-light.png" alt="Simple mode: the biggest folders as a list, with Open and Copy path buttons">
      </picture>
    </td>
  </tr>
  <tr>
    <td align="center"><sub>Cleanup recommendations to review; Read Only never deletes anything</sub></td>
    <td align="center"><sub>Simple mode: biggest folders first, open or copy any path</sub></td>
  </tr>
</table>

## Download

[Download Bytescape Read Only 2.0.1 for macOS (Apple Silicon)](https://github.com/goncharovpavel/bytescape/releases/download/v2.0.1-readonly/Bytescape-2.0.1-readonly-arm64.dmg). Open the DMG and drag Bytescape into Applications.

This fork uses an ad hoc signature and has not been notarized by Apple. macOS may block the first launch. Check the SHA-256 checksum on the [release page](https://github.com/goncharovpavel/bytescape/releases/tag/v2.0.1-readonly) before opening the app.

## Build from source

Bytescape is written in Rust with [Tauri](https://tauri.app); the window is React and TypeScript. You need [Rust](https://rustup.rs), Node.js 22 or newer, and Tauri's [system packages](https://tauri.app/start/prerequisites/).

```sh
npm install
npm run dev      # run the app, reloading as you edit
npm run build    # make the app and its installer for this system
npm test         # all tests: Rust and the window
npm run lint
```

| Folder | What is in it |
| --- | --- |
| `core` | Scanning, temporary session scans, read-only cleanup and duplicate analysis. No UI. |
| `mcp` | Read-only scan tools for AI apps. Not connected in Read Only mode: the desktop app never starts the server or issues a key. |
| `src-tauri` | The desktop app around them: window and tray icon. Only read-only IPC commands are registered. |
| `src` | What you see in the window. |

## Read Only mode

This build is permanently Read Only by design:

- There is no move-to-Trash operation in the core, no Trash IPC command in Tauri, and no delete button or shortcut in the window.
- AI/MCP is off and disconnected: no agent server is started, no agent key exists, and the Ask AI UI is gone.
- Scans are stored only in a fresh private temporary folder for the current session. Old scan stores, old storage paths from settings, and other files are never opened for deletion, and nothing is removed with a recursive delete.
- Only the theme is kept in `~/.disk-space-visualizer/settings.json`; legacy storage fields in that file are ignored.
- Analysis, treemap and simple views, file-type breakdown, duplicate search, cleanup recommendations and path viewing all remain available.

## License

MIT
