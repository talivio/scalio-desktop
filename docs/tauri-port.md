# The Tauri version

`tauri/` holds the next version of the app: a Rust engine layer, a Tauri 2 window and a React interface. The .NET app
in `src/` stays until this one has replaced it.

| Part | Where |
|---|---|
| Upscaling: reading images, queue, engine process, web sizes, formats, comparison | `tauri/src-tauri/crates/scalio-engine` |
| Settings folders, log, problem reports, updates | `tauri/src-tauri/crates/scalio-services` |
| Window, commands, single instance, self-test | `tauri/src-tauri/src` |
| Interface | `tauri/src` (`?state=queue&lang=tr` and similar show it in a browser with sample data) |
| Windows installer | `tauri/installer` |
| Packages | `tools/desktop/build.ps1` (Windows), `tools/desktop/build.sh` (macOS, Linux), `.github/workflows/desktop.yml` |

The version is in `tauri/src-tauri/tauri.conf.json` and nowhere else.

## Same as before

- 2×, 3× and 4×, a target width, web sizes, PNG, JPEG and WebP; photo and drawing models.
- The engine is the separate program `realesrgan-ncnn-vulkan`. It always runs at 4×; smaller results are scaled down.
- Results go next to the originals under a new name. Originals are never written to.

## Different

- Dropping a folder adds the images directly inside it. The .NET app read a dropped folder as a file and failed.
- The engine never finishes on images smaller than about ten pixels. They are padded before and cropped after it, and
  the start-up check has a time limit.
- Data is in `%APPDATA%\Talivio\Scalio` and `%LOCALAPPDATA%\Talivio\Scalio`. What the old folder holds is copied once;
  the old folder stays.
- The installer is per user and needs no administrator. It removes the old per-machine install, for which Windows asks
  once. If that is refused, the next update asks again.
- Updates: signed manifest (minisign). Windows installs them itself; macOS and Linux open the download page.

## From 0.3.x

0.3.x and older cannot install by themselves: they read `/api/version`, show a notice and open its address in the
browser, where the site picks the download for that system. The installer also takes the old silent switches
(`/SILENT /CLOSEAPPLICATIONS /NORESTART`). Either way it installs the new version and removes the old one.

## Building

The window frame, menus and settings come from the Talivio shell kit, which is not in this repository. Set
`TALIVIO_DESKTOP` to its folder and run `npm run link-kit` in `tauri/`. The two crates build and test without it:

    cd tauri/src-tauri
    cargo test -p scalio-engine -p scalio-services

    tools/desktop/build.ps1 -Channel beta
    tauri/installer/test-installer.ps1      # installs under a made-up name, touches no real install

## Licences

The app is MIT. `tauri/scripts/licenses.mjs` collects the licence texts of all Rust crates, npm packages, fonts and
icons into `THIRD-PARTY-LICENSES.txt`, which ships with the app, and fails on a licence nobody has looked at.

- Crates and npm packages: MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0, CDLA-Permissive-2.0 and MPL-2.0 (five
  unmodified crates).
- Fonts: Inter, Outfit, JetBrains Mono, all SIL Open Font License 1.1. Icons: Lucide, ISC.
- Engine: Real-ESRGAN (BSD-3-Clause), Real-ESRGAN-ncnn-vulkan (MIT), ncnn (BSD-3-Clause); texts in `engine-licenses/`.

## Tried on Windows (0.4.0-beta.1, 23 December 2026)

- Release build, self-test of the packaged program, NSIS setup (44 MB, not Authenticode-signed).
- Installer tests under a made-up name: clean install, locked file, old Inno install, running app, user data.
- In the built app, on a real graphics card: a 1001×667 photo to 2002×1334 and 4004×2668 (about 12 s each), a batch of
  three from a folder, originals byte for byte unchanged, comparison, settings, light and dark theme.
- The folder went in through the app's own path reader in place of the folder dialog.

Not tried: a real mouse drag of a folder onto the window; removal of a real per-machine 0.3.x install (needs the
administrator prompt); the update from 0.3.x on a real install; the Linux packages on real graphics hardware. The macOS package was built,
notarized and its self-test run on Apple Silicon, natively and under Rosetta; nobody has used its window yet. The Linux
packages were built under emulation and tried in clean Ubuntu 22.04 containers with software Vulkan.

## Desktop standard, adoption checklist (§13)

| Item | State |
|---|---|
| Entry in `apps.json` and the server's `config/desktop.php` | done |
| NSIS per-user installer | done, tested |
| Data folders and migration | done, tried on a machine with old data |
| One version source, channel, About, request header | done |
| Updater with the embedded public key, mandatory path | built and unit-tested; not run against a live manifest |
| Build scripts writing `release.json` | `build.ps1` run; `build.sh` run on macOS and Linux |
| Shell: window, menus, settings, theme, 9 languages | done; translations not reviewed by native speakers |
| First beta published, manifest verified, old→new on a real install | 0.4.0-beta.1 published for Windows, macOS and Linux, manifests verified; old→new open |
