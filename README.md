# Stremio Native for Windows

A native Windows client for Stremio, written in Rust with Slint and libmpv, with its own streaming server inside. It also works with a [central server](https://github.com/emanique/stremio-native-central-server) on the home network.

**Português:** app Windows nativa para o Stremio, com servidor próprio incluído. Também funciona com um servidor central na rede de casa. Descarregue o instalador, abra a app e inicie sessão; em Settings → Streaming pode procurar o servidor central na rede.

This is a modified version of [Stremio Native](https://github.com/stremio-native/stremio-native) by perpetus. It is not made or supported by Stremio or by the author of the original.

## Install

Windows 10 or 11, 64 bits, with a processor that has AVX2 (Intel from 2013, AMD from 2015 onwards) and a graphics card with OpenGL 3.3.

Download `StremioNativeSetup-v…-x64.exe` from [Releases](https://github.com/emanique/stremio-native-app-windows/releases/latest) and run it. No administrator rights are needed. The installer is not signed, so Windows SmartScreen asks for confirmation. After that the app finds new versions by itself.

A new installation uses the built-in server. To use a central server, open Settings → Streaming and press **Search**.

## Build

Needs Visual Studio 2022 Build Tools (C++), LLVM (`libclang`), [vcpkg](https://github.com/microsoft/vcpkg) and Inno Setup 6. Rust is chosen by `rust-toolchain.toml`. The exact steps are in [`.github/workflows/release.yml`](.github/workflows/release.yml).

```
git clone --recurse-submodules https://github.com/emanique/stremio-native-app-windows
cd stremio-native-app-windows
vcpkg install --triplet x64-windows-v3-static-md-release --overlay-triplets triplets --overlay-ports vcpkg-overlays --x-install-root vcpkg_installed
setup\create_setup.cmd
```

The installer is written to `artifacts`.

| Folder | |
| --- | --- |
| `app`, `core-env`, `playback-mpv`, … | The app |
| `core` | Modified copy of [stremio-core](https://github.com/perpetus/stremio-core) |

The streaming server is not in this repository: Cargo fetches it from [stremio-native-local-server](https://github.com/emanique/stremio-native-local-server), the same code as in the phone and TV apps and the central server, at the commit written in `Cargo.toml`. It is built without RAR. To use a newer server, change `rev` there and run `cargo update -p server`.

GitHub builds only version tags, so compile and test here first. To publish a version: change it in `app/Cargo.toml` and `Cargo.lock`, describe it in `CHANGELOG.md`, and push the tag `vX.Y.Z`.

## Licence

The app is under the [GPL-3.0](LICENSE); `core` is under the MIT licence, in its folder. The interface translations are not copied here: they come from [Stremio/stremio-translations](https://github.com/Stremio/stremio-translations).
