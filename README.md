# Star.mc

A desktop launcher for **Minecraft: Java Edition**, built with [Tauri 2](https://tauri.app/) (Rust) and React + TypeScript.

> **Personal project.** I built Star.mc for my own use and to learn. It is not affiliated with Mojang or Microsoft, and it is not meant to be a public product. The source code is open under the MIT license.

## Features

- **Instances**: create and manage separate game folders, each with its own version, mods and settings
- **Vanilla install**: downloads game files, libraries and assets from Mojang's official servers
- **Mod loaders**: Fabric, Quilt, Forge and NeoForge
- **Java detection**: finds the Java runtimes installed on the system and picks one that suits each version
- **Modpacks**: browse and install modpacks from Modrinth or CurseForge as new instances, or import a Modrinth `.mrpack` (from disk or a URL) or a CurseForge `.zip`. Packs imported from a URL can update themselves before each launch. CurseForge files whose authors block third-party downloads are never fetched behind their back: the launcher lists them with links so you can download them from CurseForge yourself
- **Mod browser**: search and install mods, resource packs and shaders from Modrinth for the selected instance. Required dependencies are installed too. Each mod can be updated, turned off or removed
- **Project pages**: click any mod or modpack to see its description, GitHub README, screenshots and full version list. The version you have installed is marked, and you can install or switch to any other version
- **Server status**: save servers to see their MOTD, online players and ping. Join a server straight from the launcher
- **Game console**: shows the game's log output while it runs. Filter by level, open the logs and crash-report folders, or force-close a game that has frozen
- **Crash help**: when the game crashes, Star.mc reads the log, crash report and JVM error file, explains the likely cause (not enough RAM, wrong Java, missing or duplicate mods, mixin errors, graphics drivers and more) and suggests a fix. If the crash is the kind that a restart fixes, such as the game closing mid-session, it relaunches the game after a 3-second countdown (at most twice in a row; can be turned off in Settings)
- **World backups**: back up and restore each world from the instance's Worlds tab. All worlds are backed up automatically before a modpack update or a game version change (the last 3 automatic backups per world are kept). Backups live in `backups/<instance>/`, so they survive deleting the instance
- **Export and duplicate**: export an instance as a Modrinth `.mrpack` (files from Modrinth are linked, everything else is embedded) or copy it to a new instance
- **Update everything**: check and update all mods, resource packs and shaders of an instance at once
- **Storage cleanup**: Settings → Storage finds game versions, libraries, assets, Java runtimes and installers that no instance uses any more, and deletes the ones you pick
- **Microsoft account login**: sign in with your own Microsoft account to play the copy of Minecraft you own

## Microsoft sign-in

Star.mc uses the standard Minecraft sign-in flow:

```
Microsoft OAuth 2.0 (authorization code + PKCE, consumers endpoint)
  → Xbox Live → XSTS → Minecraft Services
```

- The app is a **public client**. It has no client secret, and the OAuth redirect goes back to a local loopback address (`http://localhost:<random port>`).
- After sign-in, the launcher checks the account's **entitlements** (`/entitlements/mcstore`). An account that does not own Minecraft: Java Edition cannot play.
- **Offline mode** works only after an account that owns the game has signed in on the same computer. It is meant for playing without an internet connection, not for getting around the purchase.
- Tokens are stored **only on the user's own computer**. They are sent only to Microsoft, Xbox Live and Mojang.
- Star.mc has no backend server and collects no user data.

## Hosting your own modpack (GitHub Releases)

1. Make the pack in the Modrinth App or [packwiz](https://packwiz.infra.link/), then export it as `.mrpack`.
2. Create a GitHub release and attach the file. Keep the same file name for every release, for example `pack.mrpack`.
3. In Star.mc, go to **Instances → Import modpack → From URL** and paste:
   ```
   https://github.com/<user>/<repo>/releases/latest/download/pack.mrpack
   ```
4. To update everyone, bump the pack's version and publish a new release. Star.mc picks it up the next time each player presses Play.

When a pack updates, Star.mc removes only the files the old version installed. Mods that players added themselves are kept. Files in `overrides/` (such as configs) are applied only when the pack version changes.

## Building from source

You need [Rust](https://rustup.rs/), [Bun](https://bun.sh/) and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your platform.

```sh
bun install
bun run tauri dev      # run in development mode
bun run tauri build    # build an installer
```

To use your own Azure app registration, set its client ID at build time:

```sh
STARMC_MS_CLIENT_ID=<your-client-id> bun run tauri build
```

You can also enter the client ID on the launcher's Settings page.

CurseForge modpacks need a CurseForge API key (free from [console.curseforge.com](https://console.curseforge.com)). Build one in with `STARMC_CURSEFORGE_KEY=<key>`, or enter it under Settings → Accounts and API. Without a key, only the CurseForge features are unavailable.

## Releasing

Pushing a tag `v*` runs `.github/workflows/release.yml`, which builds the installer, signs the update files and publishes a GitHub release with `latest.json`, so installed copies of Star.mc update themselves.

1. Once, add these repository secrets (Settings → Secrets and variables → Actions):
   - `TAURI_SIGNING_PRIVATE_KEY`: the private key that matches `plugins.updater.pubkey` in `tauri.conf.json`
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: its password (leave empty if it has none)
   - `STARMC_MS_CLIENT_ID` (optional): an Azure client ID to build in
   - `STARMC_CURSEFORGE_KEY` (optional): a CurseForge API key to build in
2. For each release:
   ```sh
   node scripts/bump-version.mjs 1.3.0
   git commit -am "Release 1.3.0"
   git tag v1.3.0
   git push && git push origin v1.3.0
   ```

The workflow stops early if the tag does not match the version in the project files or the signing key is missing. Every push also runs `.github/workflows/ci.yml` (TypeScript check, frontend build, `cargo clippy` and `cargo test`).

## License

[MIT](LICENSE) © 2026 StarNight339

Minecraft is a trademark of Mojang Synergies AB. This project is not an official Minecraft product and is not approved by or associated with Mojang or Microsoft.
