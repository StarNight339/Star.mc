# Star.mc

A desktop launcher for **Minecraft: Java Edition**, built with [Tauri 2](https://tauri.app/) (Rust) and React + TypeScript.

> **Personal project.** I built Star.mc for my own use and to learn. It is not affiliated with Mojang or Microsoft, and it is not meant to be a public product. The source code is open under the MIT license.

## Features

- **Instances**: create and manage separate game folders, each with its own version, mods and settings
- **Vanilla install**: downloads game files, libraries and assets from Mojang's official servers
- **Mod loaders**: Fabric, Quilt, Forge and NeoForge
- **Java detection**: finds the Java runtimes installed on the system and picks one that suits each version
- **Game console**: shows the game's log output while it runs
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

## License

[MIT](LICENSE) © 2026 StarNight339

Minecraft is a trademark of Mojang Synergies AB. This project is not an official Minecraft product and is not approved by or associated with Mojang or Microsoft.
