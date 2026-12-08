<p align="center">
  <img src="assets/muselink-logo.png" alt="MuseLink app icon" width="128">
</p>

<h1 align="center">MuseLink — Remote &amp; Multi-Device Connector for Muse</h1>

<p align="center">
  Remotely connect Muse to your Windows, Linux, and macOS computers from anywhere: choose Tailnet-only private or encrypted public HTTPS endpoints, target devices by name, scope multiple Muses with per-token operations and folder trees, safely search, read, and write files via OS-verified handles, and optionally run Windows commands inside a write-restricted sandbox with an out-of-band cross-device approval console, independent PIN, and memory-only timed auto-approve.
</p>

<p align="center">
  <a href="README.md">简体中文</a> · <a href="README.en.md">English</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> ·
  <a href="https://github.com/Aenvo/MuseLink/releases/latest">Download latest</a> ·
  <a href="#quick-start">Quick start</a> · <a href="#build-from-source">Build from source</a> ·
  <a href="CHANGELOG.en.md">Changelog</a>
</p>

<p align="center">
  <img alt="Windows x64" src="https://img.shields.io/badge/Windows-x64-0078D4">
  <img alt="Linux x64" src="https://img.shields.io/badge/Linux-x64-FCC624?logo=linux&amp;logoColor=black">
  <img alt="macOS Universal" src="https://img.shields.io/badge/macOS-Universal-181717?logo=apple&amp;logoColor=white">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&amp;logoColor=white">
  <a href="./LICENSE"><img alt="MIT License" src="https://img.shields.io/badge/License-MIT-green"></a>
</p>

![MuseLink overview showing connection status, the connection endpoint, and file activity](assets/readme/en/overview.png)

## Key highlights

- **Remote access from anywhere, choose by exposure**: No static public IP or port forwarding needed—three encrypted HTTPS endpoints: Tailscale Funnel (default; publicly reachable, token-authenticated), Tailscale Serve (Tailnet-only; the endpoint never leaves your tailnet), or a Cloudflare named tunnel on your own domain (publicly reachable, token-authenticated). If you don't want the endpoint exposed to the public internet, choose Serve. The two Tailscale modes never cross over by accident: Serve mode refuses to take over an active public Funnel, and Funnel mode refuses to auto-upgrade an existing Serve mapping to public.
- **Multi-device orchestration**: Deploy on your home desktop, work laptop, Mac, and Linux hosts at the same time. Each computer gets its own device name and connector so you can target a specific device by name without cross-device mix-ups, with synced rename confirmation.
- **Multi-Muse tokens & folder-tree scoping**: Issue separate tokens for multiple Muses on one host (stored on disk as SHA-256 hashes only), scope per-token operations and authorized folder/subfolder trees, toggle/rotate/revoke individually, sync Muse names automatically, and verify caller identity with AI-immutable Muse notes in logs and approvals.
- **Scoped file access & fast transfer**: Authorize selected folders or local fixed drives with built-in credential and system-path protection, OS handle verification against path escape, fast indexed search, chunked large-file reads, and raw binary streaming.
- **Sandboxed commands, cross-device remote approval & out-of-band isolation (Windows)**: Off by default; when enabled, Muse runs project commands inside a per-workspace write-restricted sandbox and you can optionally enable an out-of-band Remote Approval Console (`/approval`, 404 by default) from another computer or phone browser with an independent high-risk PIN, memory-only tiered timed auto-approve, and L1 emergency token disable—Muse tokens and approval sessions are strictly isolated so even a prompt-injected AI cannot self-approve or expand authorized folders.

## App preview

The setup guide in the lower-right corner walks you through granting file access, preparing a connection endpoint, connecting Muse, and testing it for the first time. Return to **Connection** to choose Tailnet-only or public endpoints and manage per-Muse tokens, or **File Access** to adjust authorized folders, command sandboxing, cross-device remote approval, and tiered timed auto-approve.

<table>
  <tr>
    <td width="33%" align="center">
      <a href="assets/readme/en/setup-guide.png"><img src="assets/readme/en/setup-guide.png" alt="Connection tab choosing endpoints by exposure, showing Tailscale Serve Tailnet-only mode and custom HTTPS port"></a><br>
      <sub>Connection mode · Tailnet-only Serve / Funnel</sub>
    </td>
    <td width="33%" align="center">
      <a href="assets/readme/en/file-access.png"><img src="assets/readme/en/file-access.png" alt="File Access cross-device remote approval settings showing routing mode, independent high-risk PIN, and paired approval devices"></a><br>
      <sub>Cross-device setup · Routing, PIN &amp; paired devices</sub>
    </td>
    <td width="33%" align="center">
      <a href="assets/readme/en/timed-grant-dialog.png"><img src="assets/readme/en/timed-grant-dialog.png" alt="Tiered timed auto-approve confirmation modal showing Sandbox Only vs. Full tiers, duration presets, and structured risk breakdown"></a><br>
      <sub>Timed auto-approve · Tiered risk confirmation</sub>
    </td>
  </tr>
  <tr>
    <td width="33%" align="center">
      <a href="assets/readme/en/multi-tokens.png"><img src="assets/readme/en/multi-tokens.png" alt="Connection tab showing multiple named Muse tokens with synced names, notes, and pending first-connect state"></a><br>
      <sub>Multi-Muse · Dedicated tokens &amp; name sync</sub>
    </td>
    <td width="33%" align="center">
      <a href="assets/readme/en/token-editor.png"><img src="assets/readme/en/token-editor.png" alt="Edit Muse token modal showing scoped operation switches and folder-tree checkboxes"></a><br>
      <sub>Scoped permissions · Operations &amp; folder tree</sub>
    </td>
    <td width="33%" align="center">
      <a href="assets/readme/en/approval-dialog.png"><img src="assets/readme/en/approval-dialog.png" alt="Desktop command approval dialog showing requesting Muse identity card, clickable workspace path, one-click command copy, and 3-minute countdown"></a><br>
      <sub>Local approval · Muse identity &amp; 3-min countdown</sub>
    </td>
  </tr>
</table>

### Cross-Device Remote Approval Console (Web)

No client app is needed on your phone or second computer—open the target host's `/approval` URL in any browser and pair with a 3-minute one-time code to approve commands in real time, manage timed auto-approve, or trigger L1 emergency token disable:

<table>
  <tr>
    <td width="50%" align="center">
      <a href="assets/readme/en/web-approval-login.png"><img src="assets/readme/en/web-approval-login.png" alt="Remote Approval Console pairing login screen with 3-minute one-time pairing code input, device name, and out-of-band isolation notice"></a><br>
      <sub>Pairing login · 3-min one-time code &amp; out-of-band notice</sub>
    </td>
    <td width="50%" align="center">
      <a href="assets/readme/en/web-approval-console.png"><img src="assets/readme/en/web-approval-console.png" alt="Remote Approval Console live view showing pending high-risk command with PIN verification, timed auto-approve toggle, L1 emergency token disable, and paginated recent executions"></a><br>
      <sub>Live console · Real-time approval, PIN, L1 kill switch &amp; pagination</sub>
    </td>
  </tr>
</table>

All screenshots above are captured from MuseLink `v0.5.0` using synthetic demo device names, folders, URLs, tokens, and activity stats—no real environment data is included.

## Features

| Feature | What it does |
| --- | --- |
| Remote secure connection | No static public IP or port forwarding required—uses Tailscale Funnel by default, and also supports Tailscale Serve (Tailnet-only, not exposed publicly) and Cloudflare named tunnels on your own domain for encrypted Muse access. |
| Multi-device collaboration | Connect multiple Windows, Linux, and macOS computers at once; each device has its own name, connector, and dedicated token so you can address it by name in Muse without mix-ups, with online rename and confirmation sync. |
| File permissions | Authorize selected folders and their subfolders, or choose from local fixed drives, with built-in protection for credentials and sensitive system paths. |
| Remote file tools | Let Muse search rapidly by file name, list folders, read and write files, and create folders, with chunked large-file reads and `raw=1` raw binary streaming. |
| Controlled command execution | Off by default; when enabled, lets Muse remotely run developer tools and controlled PowerShell/cmd inside authorized project subfolders under a per-workspace Windows write-restricted sandbox, 3-tier approvals, and optional cross-device remote approval & tiered timed auto-approve. |
| Dedicated tokens | Issue separate tokens for multiple Muses under **Connection** (stored as SHA-256 hashes only with one-time reveal), scope per-token operations and folders, copy tailored setup instructions, toggle/rotate/revoke individually, sync Muse names automatically, and audit caller sources with automatic token redaction. |
| Desktop controls | Unified **All types** log timeline merging access and runtime events with filter types (All types / File operations / Command execution / Approvals / Access logs / Runtime logs), keyword search, and default folding of repeated `health 200` probes; inspect disk usage, clear or export logs (`JSONL`/`CSV`), and manage the local file index under **Settings → Data**; supports background silent update checks, native desktop update notifications on Windows / macOS / Linux (toggleable in Settings), a tray-menu shortcut to the update dialog, synced in-app changelog/release-notes modals, silent launch at startup, configurable minimize-to-tray on close, clean child-process teardown on exit, and Simplified Chinese / English / Japanese / Korean UI. |

## Download and install

Choose a Windows x64, Linux x64, or macOS Universal (Apple Silicon & Intel) build from [GitHub Releases](https://github.com/Aenvo/MuseLink/releases/latest) (Windows builds require WebView2).

| Build | Download and launch |
| --- | --- |
| Windows Portable | Download `MuseLink-<version>-windows-x64-portable.zip`, extract the entire archive, and run `muse-connector.exe` (supports update alerts with a direct download link). |
| Windows Installer | Download `MuseLink-<version>-windows-x64-setup.exe` and run the installer (supports Minisign-verified in-app updates with automatic restart under **About → Check for updates**). |
| Linux AppImage | Download `MuseLink-<version>-x86_64.AppImage`, make it executable, and run it directly (supports Minisign-verified in-app updates with automatic restart, plus embedded update info and `.zsync` for AppImageUpdate). |
| Linux deb | Download `MuseLink-<version>-linux-x64.deb` and install via your package manager (supports update alerts, release notes, and direct download links). |
| macOS Installer (Universal) | Download `MuseLink-<version>-macos-universal.dmg`, open it, and drag `MuseLink.app` into `Applications` (Apple Silicon & Intel; supports update alerts and direct download links). |
| macOS Portable (Universal) | Download `MuseLink-<version>-macos-universal.app.zip` and extract `MuseLink.app` directly. |

Use `SHA256SUMS.txt` from the same release to verify your download. The MuseLink executables and installers are unsigned, so Windows may show an unknown publisher prompt. Free code signing for Windows releases has been requested from the [SignPath Foundation](https://signpath.org); see [CODE_SIGNING_POLICY.md](./CODE_SIGNING_POLICY.md) for the signing policy.

> **Important note for macOS first launch:** Because macOS builds are currently ad-hoc signed and not notarized with an Apple Developer ID, Gatekeeper blocks browser-downloaded builds on first launch:
> 1. Try opening `MuseLink.app` once, then go to **System Settings → Privacy & Security**, scroll down to **Security**, and click **Open Anyway**.
> 2. If macOS Sequoia (15+) still reports that the app "is damaged and can't be opened", clear the download quarantine attribute once in Terminal:
>    ```bash
>    xattr -dr com.apple.quarantine /Applications/MuseLink.app
>    ```
> (You can also build locally from source — see [Build from source → Linux](#linux) / [macOS](#macos) below.)

## Quick start

For the default connection method, install [Tailscale](https://tailscale.com/download) and sign in.

1. On **Overview** or **Connection**, select **Start guide**.
2. Choose the folders or drives to authorize. All available local fixed drives are selected by default in drive mode. Open the menu to narrow the selection.
3. Generate a Muse token and prepare your chosen connection method: authorize public access for Funnel, confirm that the Muse cloud computer sending requests is joined to the same Tailnet for Serve, or configure a domain and named tunnel under **Connection** for Cloudflare; then start the connection and verify the endpoint.
4. Save a device name for this computer and send the connection instructions to Muse. Confirm that Muse uses the name to create or update the connector, then paste the token into the security card that Muse sends back.
5. Choose a non-sensitive file within the authorized scope and check the contents Muse returns.

When connecting several computers, give each one a distinct device name, its own connector, and its own token. Ask Muse for the device by name, for example, “Find `hello.txt` on Laptop.” To rename a connected device, save the new name under **Connection**, then copy the rename instructions and paste them into Muse. The pending status clears when Muse sends its confirmation. You can also check the new name in Muse and confirm it manually under **Connection**.

File indexing starts in the background after you first save permissions (Windows uses bundled Everything when available; macOS uses system Spotlight and falls back automatically to the built-in directory index for paths Spotlight does not cover). Create, rotate, toggle, revoke, or scope individual Muse tokens under **Connection**; manage local data, file index usage/rebuilds, log cleanup/export, and bulk token revocation under **Settings → Data**. Configure display language (auto-detected from the system locale on first launch with English as the default outside Chinese/Japanese/Korean locales), silent startup launch, minimize-to-tray on close, and native desktop update notifications under **Settings → General**. If you still need early File Bridge (`/api/*`) compatibility, toggle the legacy `/api` interface and manage its separate token under **Settings → Compatibility** (not needed for MuseLink v0.1.0+ users).

## Access and connection boundaries

- **File & sensitive-path protection**: Muse's file operations follow the saved access scope and the current OS account's permissions. Folder selection deduplicates by filesystem directory identity so differently cased folders on case-sensitive volumes can be authorized separately. Credential directories, token-bearing configs, and browser credential stores (such as `~/.muse-bridge`, `~/.ssh`, `~/.aws`, `~/.gnupg`, `~/.docker`, `~/.kube`, `~/.azure`, gcloud, `~/.npmrc`, `~/.pypirc`, macOS `~/Library/Keychains`, and Chrome / Edge / Firefox credential containers) are excluded by default, and system folders, Startup/autostart folders, shell profiles, `.gitconfig`, and the app directory (including macOS `.app` bundles) are write-protected by default. Reads and atomic writes are verified through open OS handles.
- **Per-workspace write-restricted sandbox**: Local command execution is Windows-only and off by default; enable it under **File Access** with at least one readable and writable authorized scope before Muse setup instructions advertise command tools (re-copy the setup instructions after enabling). Commands run inside a Windows write-restricted sandbox (`CreateRestrictedToken(WRITE_RESTRICTED)` + `JobObject` memory and process-count hard limits; the execution timeout is enforced by runtime polling, not by a Job Object time limit) with a unique SHA-256-derived SID per workspace. Writes are restricted to the targeted project subfolder and an isolated per-job temp directory (bare drive roots are rejected, and sibling or parent folders cannot write into each other). Note, however, that the restricting token also includes the `Everyone` (S-1-1-0) and `RESTRICTED` (S-1-5-12) SIDs, so any location granting write access to those SIDs (such as world-writable shared folders or custom-ACL directories) remains writable too. The sandbox restricts writes only; reads are not isolated and run with the executing user's permissions. Internal and credential-like environment variables are stripped, and sandbox initialization fails closed without silently falling back to unsandboxed execution.
- **3-tier risk model, cross-device remote approval & timed auto-approve**:
  - **Auto-allowed**: Standard read-only and project build/test commands (such as `git status`/`diff`/`log`, `cargo test`/`check`, `pnpm build`, `pytest`) run without interrupting you and return HTTP 200 directly when they finish quickly; pure read-only direct commands skip workspace write ACLs entirely.
  - **Per-project session approval & read-only diagnostics**: First-time `powershell`/`cmd` usage, pure read-only Windows diagnostics (`sc query`/`qc`, `reg query`, `wevtutil qe`/`gl`/`el`, `driverquery`, `systeminfo`), package installs/updates, or `git push` in a project wakes the local approval dialog (or pushes to paired remote approval consoles; unified 3-minute / 180s timeout across desktop and web defaults to deny) with long-polling via `GET /agent/v1/exec/<job_id>?wait_ms=20000`. Choose **Allow once** or **Allow project this session** (valid for 4 hours, strictly scoped per folder, revocable anytime via **Revoke session grants** in **File Access**).
  - **Always single confirmation**: Sensitive paths, parent-directory traversal (`..`), force push, recursive/forced deletion, system-modifying admin tools, obfuscated scripts, download cradles, or `unsandboxed` requests always require single-use approval with session grants disabled.
  - **Cross-device Remote Approval Console & out-of-band isolation (`/approval`, off by default)**: Optionally enable under Windows **File Access** (all `/approval/*` routes return 404 when off). Designed around out-of-band credential isolation and least privilege:
    - **Bidirectional credential isolation**: `/approval/*` strictly rejects any request carrying an `Authorization` header, so Muse's `mfa_` agent token **cannot access the console, self-approve commands, or enable auto-approve**. Conversely, paired browsers hold only an `HttpOnly; SameSite=Strict` (`Secure` over HTTPS) `mas_` session cookie that cannot call any `/agent/v1/*` file or command endpoint.
    - **Anti-brute-force, CSRF, XSS & clickjacking hardening**: Browsers pair using a high-entropy 3-minute one-time memory-only code (single-use with rate-limited lockout). All state-changing requests enforce `X-MuseLink-CSRF` + `Sec-Fetch-Site` / `Origin` checks alongside strict CSP, `X-Frame-Options: DENY`, `X-Content-Type-Options: nosniff`, and `Cache-Control: no-store`. On disk, `remote-approval.json` stores only salted hashes and a 100,000-iteration salted SHA-256 PIN hash, is protected under sensitive-path exclusions (unreadable by AI), and `mas_` values are redacted from audit logs.
    - **L1 shrink-only boundary & recommended setup**: **Recommended setup: Tailscale Serve (Tailnet only) + independent high-risk PIN**. Under public tunnels (Funnel / Cloudflare), the `/approval` pairing page is publicly reachable—always enable a high-risk PIN (MuseLink also warns directly on Connection and Remote Approval settings when public exposure has no PIN). Supports **Remote preferred / Remote only / Notify both** routing (Remote preferred suppresses local focus-stealing while minimized and falls back locally when offline; Remote only never falls back locally), high-risk PIN verification (Deny and emergency stop remain PIN-free), and L1 emergency disable for individual Muse tokens—**remotely adding or expanding host `AccessPolicy` folders is forbidden**.
  - **Tiered timed auto-approve (memory-only, zero persistence)**: Recommended only for short, supervised troubleshooting sessions—revoke immediately afterward. Temporarily grant **Tier 2 · Sandbox Only** or **Tier 3 · Full High-Risk** auto-approve for a single Muse token (15/30/60 min presets or custom 1–24h max; Tier 3 durations over 4 hours require typing the hour count for extra confirmation) behind a structured risk & disclaimer modal (acknowledgment resets on tier switch + anti-misclick countdown), persistent red/amber countdown banners on both desktop and web, and one-click **Revoke & Abort**. Cleared immediately on restart, pause, disabling exec, or disabling the token, while every execution remains audited.
- **Kill switch, redaction, and clean teardown**: Disabling command execution or pausing the connection immediately cancels all running commands and pending approvals and terminates child process trees; disabling, rotating, or revoking an individual Muse token cancels only that token's jobs and session grants without disrupting other connected Muses; tightening saved file access likewise stops running commands (including child processes) and revokes approvals and sessions for projects that lose access (previous writes remain on disk while other authorized projects keep running). Audit and runtime logs automatically redact `mfa_` tokens, record the calling token source, default to a merged **All types** timeline with repeated `health 200` probes folded, and can be filtered by **File operations**, **Command execution**, **Approvals** (including expired approval records), **Access logs**, or **Runtime logs** and exported (`JSONL`/`CSV`). Exiting MuseLink cleanly tears down managed `Everything.exe`, `cloudflared`, and command child processes via Windows JobObjects.
- **Permission changes & legacy `/api` compatibility**: When you first authorize files, Muse can search, read, and write within that scope. Switching to selected folders preserves only the operations covered by your previous grant; switching from folders to drives requires confirming all operations on the selected drives. The early File Bridge legacy `/api` interface is off by default (all `/api/*` routes return 404 and no legacy token is generated automatically, leaving `/agent/v1` as the sole public surface; pure legacy File Bridge upgrades stay enabled automatically). Toggle it under **Settings → Compatibility** when needed—it stays scoped to selected folders or an existing legacy config without affecting current Muse drive access, preserves legacy read-only settings, and requires an explicit string `content` on legacy `/api/write` requests (send `"content": ""` for empty files).
- **Multi-Muse tokens, diagnostics & tunnels**: A single host can issue separate tokens for multiple Muses (stored on disk as SHA-256 hashes only; plaintext is shown once on creation or individual rotation with privacy-clipboard copy, and legacy `agent-token` files migrate automatically on upgrade). Each token can scope operations and folder subsets, enable/rotate/revoke independently, and sync its Muse name via `POST /agent/v1/client/identity` alongside an AI-immutable local note shown in approval dialogs and audit logs. Every active authenticated Muse token also has built-in access to isolated diagnostic logs via `GET /agent/v1/logs` (no extra toggle needed; `~/.muse-bridge` raw log files remain protected, audit entries are strictly isolated by calling `token_id` with `/approval/*`, other tokens, and remote device IDs stripped, and runtime logs expose only whitelisted redacted tunnel/index/health/service events capped at 30–50 entries and ≤ 32 KiB). On Linux and macOS, the private credential directory (`0700`) and token files (`0600`) enforce owner-only permissions. Local and endpoint probes use a short-lived memory-only probe credential restricted strictly to `GET /agent/v1/health` regardless of how many folders are authorized; authenticated Muses can also query the read-only `GET /agent/v1/connection` endpoint for the active tunnel provider, exposure (`tailnet` vs `public`), HTTPS port, `tailscale_cli_ready` / `cloudflare_configured` readiness flags, and remote approval/PIN posture (without revealing hostnames, tunnel IDs, or local paths), and request controlled tunnel switches via `POST /agent/v1/connection/switch-request` (never silent: always returns `202 Accepted` and opens a dedicated local desktop confirmation dialog, switching ~500ms after local approval; unconfigured Cloudflare returns `409` with step-by-step local wizard guidance without ever passing credentials through AI, and previously configured Cloudflare settings are preserved when switching back to Tailscale); transient failures keep retrying with bounded backoff up to two minutes, while port or mapping conflicts pause automatic retries and can be recovered via **Retry now** once resolved. Managed Cloudflare named tunnels verify edge readiness via local `/ready` and display process state, edge connection, endpoint check time, and categorized diagnostics (without logging raw tool output). If the Muse cloud computer is joined to the same Tailscale network as this machine and you do not want public exposure, switch to **Tailscale Serve (Tailnet only)** under **Connection**; otherwise use Tailscale Funnel or a Cloudflare named tunnel. Tailscale Funnel supports ports `443` (default), `8443`, and `10000`, while Tailscale Serve supports custom HTTPS ports (`1–65535`) so it can coexist with other services on port `443` (if the chosen port already has a matching `tailscale serve` rule, Funnel mode refuses to auto-upgrade it to public Funnel and prompts you to switch; Serve mode similarly refuses to take over an active public Funnel endpoint; existing matching manual mappings are borrowed so pausing or quitting stops the local API while preserving manual or externally modified rules). Cloudflare named tunnels require an available domain in your account; update the URL in Muse whenever switching providers or ports changes the endpoint.
- **File size limits, large-file reads & conditional writes**: `/agent/v1/read` supports whole-file JSON reads up to **10 MiB** and returns a content-hash `edit_version` on both whole-file reads and `/agent/v1/write` responses; pass `if_version` when updating an existing file to reject concurrent writes within the same MuseLink instance with HTTP 412 so callers can reread and merge (external local editors do not participate in this commit lock). Also supports `offset`/`limit` chunked reading with **no hard total-file-size limit** (2 MiB default / 4 MiB max per JSON chunk, with `if_match` / `ETag` consistency checks) and `raw=1` raw binary streaming (no Base64 overhead, up to 32 MiB per request; 4 MiB chunks are recommended above 4 MiB for tunnel reliability). Single-file writes are limited to **10 MiB**, and legacy `/api/read` remains at **2 MiB** for v0.3 compatibility.

## Build from source

### Windows

You'll need Windows, WebView2, Node.js 22.12 or later, pnpm, the Rust MSVC toolchain, and Visual Studio C++ Build Tools. Run these commands from the repository root to start development.

```powershell
pnpm -C muse-connector install --frozen-lockfile
pnpm -C muse-connector tauri dev
```

Development mode uses separate local settings and a simulated connection. The following commands build the frontend, run the tests, and make an NSIS installer.

```powershell
pnpm -C muse-connector build
cargo test --manifest-path muse-connector/src-tauri/Cargo.toml --locked
pnpm -C muse-connector tauri build --bundles nsis
```

The installer is written to `muse-connector/src-tauri/target/release/bundle/nsis/`. Without `TAURI_SIGNING_PRIVATE_KEY`, append `--config '{\"bundle\":{\"createUpdaterArtifacts\":false}}'` for an unsigned local installer; or run `pnpm -C muse-connector tauri build --no-bundle` to produce just `muse-connector/src-tauri/target/release/muse-connector.exe`.

### Linux

You'll need a Rust toolchain, Node.js 22.12 or later, pnpm, and these system packages: `build-essential`, `pkg-config`, `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libsoup-3.0-dev`, `libxdo-dev`, and `libssl-dev`. On Debian/Ubuntu:

```bash
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev \
  libayatana-appindicator3-dev librsvg2-dev libsoup-3.0-dev libxdo-dev libssl-dev
```

From the repository root:

```bash
pnpm -C muse-connector install --frozen-lockfile
pnpm -C muse-connector build
cargo test --manifest-path muse-connector/src-tauri/Cargo.toml --locked
pnpm -C muse-connector tauri build --no-bundle
```

The release binary is written to `muse-connector/src-tauri/target/release/muse-connector`. For local UI development, use `pnpm -C muse-connector tauri dev` (same isolated config as on Windows).

**Setup:** install Tailscale for Linux and run `sudo tailscale set --operator=$USER` once; otherwise the app cannot configure Funnel (serve config is denied).

**Limitation:** sandboxed command execution (`exec`) is Windows-only; on Linux it stays disabled and fails closed.

### macOS

You'll need a Rust toolchain, Node.js 22.12 or later, pnpm, and the Xcode Command Line Tools (`xcode-select --install`). From the repository root:

```bash
pnpm -C muse-connector install --frozen-lockfile
pnpm -C muse-connector build
cargo test --manifest-path muse-connector/src-tauri/Cargo.toml --locked
pnpm -C muse-connector tauri build --bundles app --config '{"bundle":{"createUpdaterArtifacts":false}}'
```

The app bundle is written to `muse-connector/src-tauri/target/release/bundle/macos/`. Run `pnpm -C muse-connector tauri build --no-bundle` to produce just the binary at `muse-connector/src-tauri/target/release/muse-connector`. For local UI development, use `pnpm -C muse-connector tauri dev` (same isolated config as on Windows).

**Setup:** install the Tailscale app from the website or the Mac App Store and sign in; the app discovers the CLI inside the app bundle (`/Applications/Tailscale.app/Contents/MacOS/Tailscale`) automatically, and Homebrew installs of `tailscale` / `cloudflared` (`/opt/homebrew/bin`) are discovered too. When using **Manage local drives (full access)** to access protected folders such as Desktop, Documents, or Downloads, allow the macOS system prompt or grant `MuseLink` access (or **Full Disk Access**) under **System Settings → Privacy & Security**.

**Limitation:** sandboxed command execution (`exec`) is Windows-only; on macOS it stays disabled and fails closed. Prebuilt macOS bundles are currently ad-hoc signed and not notarized, so browser-downloaded builds trigger Gatekeeper on first launch (follow the two-step instructions under **Download and install** above) or build locally from source using the commands here.

## Server edition (container gateway)

Besides the desktop app, MuseLink ships a headless `muselink-server`: run one container inside your network as a gateway and manage multiple Linux servers over SSH. Hosts, tokens, approvals, and logs are all handled in the browser.

```bash
docker compose up -d --build
docker compose logs muselink   # prints a one-time setup code on first start
```

Open `http://127.0.0.1:18790/admin/`, set the administrator password with the setup code, then:

1. Copy the gateway public key from the Hosts tab into `~/.ssh/authorized_keys` of a dedicated account on each server.
2. Under Hosts, enter the address and account, fetch and verify the host fingerprint, save, and list the directories that may be accessed.
3. Under Tokens, create a dedicated token per Muse, optionally limited to certain hosts and permissions; give Muse the endpoint `<gateway address>/agent/v1` and the token.
4. Commands sent by Muse show up under Approvals: read-only commands run automatically, other commands need approval, and high-risk commands are confirmed one at a time.

**Configuration:** `MUSELINK_LISTEN` (default `0.0.0.0:18790`), `MUSELINK_DATA_DIR` (default `/data`), `MUSELINK_WEB_DIR`, `MUSELINK_COOKIE_SECURE` (set to `1` when served over HTTPS), `MUSELINK_ADMIN_PASSWORD` (optional, sets the password on first start), `MUSELINK_TAILSCALE_HOSTNAME` (name of the built-in Tailscale node, default `muselink`), `MUSELINK_ENTRY_PORT` (loopback port that external access forwards to, default `18791`). The data volume holds the host list, token hashes, password hash, gateway key, the external access sign-in state and tunnel token, and logs.

**Boundaries:**

- The image bundles Tailscale and cloudflared, so no reverse proxy is needed outside the container: under Settings → External access, pick one of Tailscale Funnel (public internet), Tailscale Serve (inside your Tailscale network only), or a Cloudflare named tunnel (public internet) and enable it. Tailscale signs in with a link or a one-time auth key; Cloudflare takes the tunnel token and public hostname, and the hostname's service in Cloudflare must be set to `http://127.0.0.1:18791`.
- External access forwards `/agent/v1` only; the admin console is never exposed through it, and the example binds the console port to `127.0.0.1`. It runs as non-root without extra privileges and needs neither `NET_ADMIN` nor `/dev/net/tun`.
- Commands run on the target host with the privileges of that SSH account and are not sandboxed; allowed directories restrict the file endpoints only, not commands. Create a dedicated restricted account for MuseLink instead of using root.
- The host public key is pinned when the host is registered, and a mismatch is refused. Files go through SFTP, resolved paths must stay inside the allowed directories, and writes land in a temporary file before being renamed.
- Target hosts are currently Linux / POSIX shell.

**Build without Docker:**

```bash
pnpm -C muse-connector install --frozen-lockfile
pnpm -C muse-connector build:admin
cargo build --manifest-path muse-connector/src-tauri/Cargo.toml --release --locked --no-default-features --features server --bin muselink-server
MUSELINK_DATA_DIR=./data MUSELINK_WEB_DIR=muse-connector/dist-admin muse-connector/src-tauri/target/release/muselink-server
```

## Community

This project links to and recognizes the [LINUX DO](https://linux.do/) community, where it is shared and discussed. Public bug reports, compatibility feedback, and feature suggestions are welcome through GitHub Issues.

## License and acknowledgments

MuseLink is open-sourced under the [MIT License](./LICENSE). The legacy file API is based on the [muse-file-bridge](https://github.com/TTNAN/muse-file-bridge) v0.3 protocol. See [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md) for third-party licenses and bundled binary notices.
