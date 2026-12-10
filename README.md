# Barrel for Tauri

[![CI](https://github.com/barrelsystems/sdk-tauri/actions/workflows/ci.yml/badge.svg)](https://github.com/barrelsystems/sdk-tauri/actions/workflows/ci.yml)
[![License: Apache 2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)

See which versions your installations run and what happens during updates.
Barrel uses Tauri's native updater. Your feeds, artifacts and signing keys stay
with you. Requires Tauri 2.

[Integration guide](https://barrel.codes/docs/sdk/tauri/) · [Documentation](https://barrel.codes/docs/)

## Install

Install the published beta:

```sh
cargo add tauri-plugin-barrel-kit@0.1.0-beta.1
```

The example below follows current source; the published beta predates the
observation-only integration. The integration guide identifies the source
installation to use after these changes merge, before the next SDK release.

## Connect your app

Keep your updater endpoints and public verification key configured. Get a
Project Token from SDK setup in the [console](https://console.barrel.codes).

```rust
use tauri_plugin_barrel_kit::{BarrelKitExt, InitConfig};

fn main() -> tauri::Result<()> {
    tauri::Builder::default()
        .barrel_kit(InitConfig {
            project_token: "your-project-token".into(),
            ..Default::default()
        })
        .run(tauri::generate_context!())
}
```

Launch your app, then open **Fleet** to confirm its version and last seen.
Barrel registers the updater and storage plugins and schedules native update
checks. Downloads are automatic by default; do not register the plugins twice
or run a second update loop. Reporting failures do not block native updates.
Native Windows and Linux compatibility verification remains in progress.

## Next steps

- [Configure your feed, check interval and update UI](https://barrel.codes/docs/sdk/tauri/)
- [Register a release after your pipeline uploads it](https://barrel.codes/docs/release-intelligence/first-release/)
- [Investigate installations and update history](https://barrel.codes/docs/release-intelligence/fleet/)
- [Application example](examples/README.md)
- [Crate reference](https://docs.rs/tauri-plugin-barrel-kit/0.1.0-beta.1/tauri_plugin_barrel_kit/)

## Contribute and get help

[Report a problem](https://github.com/barrelsystems/sdk-tauri/issues) ·
[Contributing](CONTRIBUTING.md) · [Apache-2.0](LICENSE)
