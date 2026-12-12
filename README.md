# Limbo

**A quieter place to read.** An offline PDF reader for Windows 11, with an OLED canvas and quiet astral accents.

![Limbo welcome screen](docs/screenshots/welcome.png)

## Install

Download a Windows 11 x64 installer from [GitHub Releases](https://github.com/rajsrule/limbo-pdf-reader/releases/latest).

- **Limbo-Setup.exe** is the lightweight download. It uses an existing LibreOffice install for Office files and downloads WebView2 if Windows needs it.
- **Limbo-Full-Setup.exe** includes a private LibreOffice converter and the offline WebView2 installer. Choose it to open Office files without a separate download. LibreOffice runs only when Limbo prepares an Office preview.

Close older Limbo windows, run the installer, and open **Limbo** from Start. Limbo installs for your Windows account and adds **Limbo Document Reader** to Explorer’s **Open with** options. The installers use a signed in-app update feed. The Windows executables currently lack an Authenticode signature and can trigger a SmartScreen warning.

Use the app menu → **Check for updates** → **Install update**. The app contacts GitHub only when you check or install. Install 0.2.0 manually if you’re on 0.1.2 or earlier.

If Limbo cannot start, try the fresh profile option in its startup dialog. The startup log is at `%LOCALAPPDATA%\LimboDocumentReader\startup.log`. WebView2 profiles are stored separately from drafts and reading positions.

If Limbo opens to a black window while RivaTuner Statistics Server is running, add `msedgewebview2.exe` to RTSS and set its **Application detection level** to **None**. The executable is under `C:\Program Files (x86)\Microsoft\EdgeWebView\Application\<version>\` for a system-wide Evergreen installation. Reopen Limbo normally from Start. Updating RTSS can also help if your version has a compatibility fix.

## Reading

- **Office:** PPTX, DOCX, and XLSX open as PDF previews with search, selection, thumbnails, bookmarks, color modes, printing, and markup. Save highlights and comments locally or export them as an annotated PDF. Slides are static, and Excel uses sheet print layouts. Fonts and layouts can differ from Microsoft Office. Files with linked resources, macros, or embedded objects can be exported to PDF first. The lightweight installer can use **Locate LibreOffice** for a custom installation.
- **Images and text:** PNG, JPEG, WebP, BMP and GIF support fit, zoom, and rotation. TXT and Markdown support find and wrapping. Markdown skips raw HTML and remote images.

- **Smart Dark:** neutral paper becomes black and neutral ink becomes soft white, while colors and embedded images retain their original pixels. Already-dark pages, scans, and complex artwork are preserved. Choose **Original** or **Full Invert** whenever needed; hold the floating **Original** button or **\\** for a temporary comparison.
- **Your place, remembered:** page, zoom, rotation, color mode, bookmarks, and per-page original-color overrides are stored locally.
- **Reading tools:** continuous/single-page views, fit width/page, text selection, search, outline chapters, lazy thumbnails, bookmarks, fullscreen, and focus mode.
- **Markup:** highlight text and attach a comment. Drafts save locally; **Export annotated PDF** writes a separate shareable PDF, with original page colors. Original files are never overwritten.

![Reading in Smart Dark](docs/screenshots/reading.png)

## Two documents, one space

Use the split button or **Ctrl+\\** to split the window. Each pane has its own tab group, navigation, zoom, and search. Drag tabs between groups; drag the divider to resize it, or double-click to return to 50/50. **F6** switches panes. Toggle split again to merge the groups.

Right-click a tab → **Move to new window**, or press **Ctrl+Shift+N**. You can also drag a tab outside the window. The original tab remains until its destination acknowledges receiving the document. Use Windows snapping with **Win+Left/Right**, **Win+Z**, or the Maximize hover picker.

![Side-by-side reading](docs/screenshots/split.png)

## Shortcuts

| Action | Shortcut |
|---|---|
| Open PDF | Ctrl+O |
| Find | Ctrl+F |
| Previous / next page | ← / → |
| Save local draft | Ctrl+S |
| Export annotated copy | Ctrl+Shift+S |
| Split / merge panes | Ctrl+\\ |
| Switch pane | F6 |
| Move tab to new window | Ctrl+Shift+N |
| Next / previous tab | Ctrl+Tab / Ctrl+Shift+Tab |
| Close tab | Ctrl+W |
| Bookmark page | Ctrl+D |
| Hold original colors | \\ |
| Print original colors | Ctrl+P |
| Fullscreen | F11 |
| Leave focus mode | Escape |
| Shortcut reference | ? |

## Privacy and local drafts

Limbo has no account requirement, telemetry, cloud upload, or embedded PDF scripting. Web links open in your system browser. Draft PDFs, reading settings, and recent paths are stored under `%LOCALAPPDATA%\io.github.rajsrule.limbo`. Drafts can contain the document's contents and your comments; clearing the recent list only clears that list. The uninstaller does not silently erase your drafts.

Document identity uses the canonical path, file size, modification time, and header digest. A changed source receives a different identity, and previous drafts are preserved separately. Keep an exported copy when you need portable or archival notes.

## Build from source

Prerequisites: Node.js 24, stable Rust (MSVC), Microsoft C++ Build Tools with the Windows SDK, and WebView2. Dependencies are pinned in `package-lock.json` and `src-tauri/Cargo.lock`.

```powershell
npm ci
npm run tauri dev
```

Build the installer:

```powershell
cargo fetch --manifest-path src-tauri/Cargo.toml --locked
node scripts/notices.mjs
npm run tauri build -- --bundles nsis
# Or build the full offline installer (requires PowerShell 7).
npm run bundle:windows
```

The setup executable appears under `src-tauri/target/release/bundle/nsis/`. See [Publishing a release](docs/PUBLISHING.md) for signing and release steps.

For frontend-only development, `npm run dev` opens a browser-compatible reader. Native file associations, window transfer, and Windows Snap Layouts require the desktop build. Browser preview stores drafts in browser storage, which has smaller quotas.

## Verification

```powershell
npm run fixtures
npm test
npm run build
npx playwright install chromium
npm run test:e2e
cargo test --manifest-path src-tauri/Cargo.toml --locked
```

Fixtures are original generated documents covering digital text, dark pages, colors, raster imagery, scans, transparency, rotation, outlines, and a 600-page document. See [validation notes](docs/VALIDATION.md) for actual results and limits.

## Smart Dark implementation

`scripts/prepare-pdf.mjs` deterministically prepares the pinned PDF.js compatibility build and local assets. It asserts every renderer replacement occurs exactly once, so upstream changes fail installation rather than silently damaging color rendering. The isolated hooks remap only low-chroma solid drawing colors and the implicit page background. Image drawing is untouched. Page analysis is cached and advanced compositing uses original rendering. This is a conservative reading aid, not a promise of semantic understanding of every PDF's artwork.

Insertable note pages, OCR, cloud sync, AI chat, and PDF text editing are outside this release.

## License

MIT for Limbo's original code. See [third-party notices](THIRD_PARTY_NOTICES.md) and `notices/` for dependencies. Artwork is original; no Geometry Dash assets or music are included.
