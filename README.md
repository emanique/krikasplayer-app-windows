<p align="center">
  <img src=".github/readme/banner.png" alt="Stremio Native Windows App" width="100%">
</p>

<p align="center">
  <a href="https://github.com/emanique/stremio-native-app-windows/releases/latest"><img alt="Latest version" src="https://img.shields.io/github/v/release/emanique/stremio-native-app-windows?style=for-the-badge&label=version&color=1d4ed8"></a>
  <img alt="Windows 10 · 11" src="https://img.shields.io/badge/Windows-10_%C2%B7_11-334155?style=for-the-badge">
  <img alt="Rust Slint + libmpv" src="https://img.shields.io/badge/Rust-Slint_%2B_libmpv-334155?style=for-the-badge&logo=rust&logoColor=white">
  <img alt="Licence GPL-3.0" src="https://img.shields.io/badge/Licence-GPL--3.0-334155?style=for-the-badge">
</p>

<p align="center">
  <a href="https://github.com/emanique/stremio-native-central-server">🟣 Central Server</a> ·
  <b>🔵 Windows App</b> ·
  <a href="https://github.com/emanique/stremio-native-app-android">🟢 Android App</a> ·
  <a href="https://github.com/emanique/stremio-native-app-androidtv">🩷 Android TV App</a> ·
  <a href="https://github.com/emanique/stremio-native-local-server">🟠 Local Server</a>
</p>

**A native Stremio client for Windows**, written in Rust with Slint and libmpv, with its own streaming server inside.

> **🇵🇹 Português:** app Windows nativa para o Stremio, com servidor próprio incluído. Também funciona com o servidor central na rede de casa. Descarregue o instalador, abra a app e inicie sessão; em Settings → Streaming pode procurar o servidor central na rede.

## ✨ Features

| | |
| --- | --- |
| ⚡ **Native** | No browser inside: Rust, Slint and libmpv, drawn on the graphics card |
| 🎬 **Player** | Picture-in-picture, HDR modes, timeline previews, two subtitles at once, Anime4K and AMD FSR upscaling |
| ⏭️ **Skip segments** | Intros, recaps and credits, with TheIntroDB |
| 🎞️ **MyPlaylist** | The films kept by the chosen server, as a catalogue in every account and profile |
| ▶️ **Continue Watching** | Opens the source the server already has, also for a film started on another device (central server 1.0.8 or newer) |
| 👥 **Profiles** | Those of the account, with their own add-ons |
| ⬇️ **Downloads** | A download manager and a library of local files |
| 🔌 **Integrations** | Trakt, Discord, debrid services and more; the keys stay in Windows Credential Manager |
| 🎨 **Themes** | The same list as in the web player, and a Theme Studio to make your own |

## 🧩 The Stremio Native ecosystem

Five repositories, one system. Each app works alone with the server it has inside, or together with the central server of the house. The highlighted box is this repository.

```mermaid
flowchart TB
    subgraph screens["📺 Where you watch"]
        direction LR
        win["🔵 Windows App"]
        phone["🟢 Android App"]
        tv["🩷 Android TV App"]
        web["🌐 Any browser"]
    end
    central["🟣 Central Server<br/>films, web player, subtitles, conversion"]
    local["🟠 Local Server<br/>shared streaming engine"]

    win & phone & tv -->|"home network"| central
    web -->|"web player"| central
    local -.->|"built into"| win & phone & tv
    local -.->|"base of"| central

    style central fill:#7c3aed,color:#ffffff,stroke:#7c3aed,stroke-width:1px
    style win fill:#1d4ed8,color:#ffffff,stroke:#facc15,stroke-width:5px
    style phone fill:#15803d,color:#ffffff,stroke:#15803d,stroke-width:1px
    style tv fill:#be185d,color:#ffffff,stroke:#be185d,stroke-width:1px
    style local fill:#c2410c,color:#ffffff,stroke:#c2410c,stroke-width:1px
    style web fill:#475569,color:#ffffff,stroke:#475569
```

Solid lines are used while you watch; dotted lines are code shared when each project is built.

| Repository | What it does |
| --- | --- |
| 🟣 [Central Server](https://github.com/emanique/stremio-native-central-server) | Keeps the films on one computer and serves them to the whole house, with a web player for any browser |
| 🔵 **Windows App** (this one) | Desktop app for Windows 10 and 11 |
| 🟢 [Android App](https://github.com/emanique/stremio-native-app-android) | App for phones and tablets |
| 🩷 [Android TV App](https://github.com/emanique/stremio-native-app-androidtv) | App for TVs and TV boxes, used with the remote control |
| 🟠 [Local Server](https://github.com/emanique/stremio-native-local-server) | The streaming engine: inside the three apps, and the base of the central server |

### What each screen can do

| | 🔵 Windows | 🟢 Android | 🩷 Android TV | 🌐 Web player |
| --- | :---: | :---: | :---: | :---: |
| Works without a central server | ✅ | ✅ | ✅ | |
| Finds the central server on the network | ✅ | ✅ | ✅ | comes from it |
| MyPlaylist: the films the server keeps, in every account | ✅ | ✅ | ✅ | ✅ |
| Continue Watching uses the source the server already has | ✅ | ✅ | ✅ | ✅ |
| Server Config: dashboard, cache and settings | ✅ | ✅ | ✅ | ✅ |
| Live Portuguese subtitles, made by the central server | ✅ | ✅ | ✅ | ✅ |
| Video converted by the central server when needed | ✅ | ✅ | ✅ | ✅ |
| Updates | by itself | by itself | by itself | with the server |

## 🚀 Install

You need Windows 10 or 11, 64 bits, a processor with AVX2 (Intel from 2013, AMD from 2015 onwards) and a graphics card with OpenGL 3.3.

1. Download `StremioNativeSetup-v…-x64.exe` from [Releases](https://github.com/emanique/stremio-native-app-windows/releases/latest).
2. Run it. No administrator rights are needed.
3. Sign in with your Stremio account.

> [!NOTE]
> The installer is not signed, so Windows SmartScreen asks for confirmation. After that the app finds new versions by itself.

## 🔗 Use it with the central server

A new installation uses the server inside the app, so there is nothing to set up. To share one library between all your screens:

1. Install the [Central Server](https://github.com/emanique/stremio-native-central-server) on a computer that stays on.
2. In the app, open **Settings → Streaming** and press **Search**, or type the address.
3. Choose the server that was found. The one inside the app then stays off.

## 🛠️ Build

Needs Visual Studio 2022 Build Tools (C++), LLVM (`libclang`), [vcpkg](https://github.com/microsoft/vcpkg) and Inno Setup 6. Rust is chosen by `rust-toolchain.toml`. The exact steps are in [`.github/workflows/release.yml`](.github/workflows/release.yml).

```powershell
git clone --recurse-submodules https://github.com/emanique/stremio-native-app-windows
cd stremio-native-app-windows
vcpkg install --triplet x64-windows-v3-static-md-release --overlay-triplets triplets --overlay-ports vcpkg-overlays --x-install-root vcpkg_installed
setup\create_setup.cmd
```

The installer is written to `artifacts`.

| Folder | |
| --- | --- |
| `app/`, `core-env/`, `playback-mpv/`, … | The app |
| `core/` | Modified copy of [stremio-core](https://github.com/perpetus/stremio-core) |

The streaming server is not here: Cargo fetches it from the [Local Server](https://github.com/emanique/stremio-native-local-server), at the commit written in `Cargo.toml`, and builds it without RAR. To use a newer one, change `rev` there and run `cargo update -p server`.

### Publish a version

GitHub builds only version tags, so compile and test here first. Change the version in `app/Cargo.toml` and `Cargo.lock`, describe it in [`CHANGELOG.md`](CHANGELOG.md), and push the tag `vX.Y.Z`.

## 📄 Licence and credits

The app is under the [GPL-3.0](LICENSE); `core/` is under the MIT licence, in its folder. This is a modified version of [Stremio Native](https://github.com/stremio-native/stremio-native) by perpetus, who does not make or support it. The interface translations come from [Stremio/stremio-translations](https://github.com/Stremio/stremio-translations).

---

<p align="center"><sub>Community project, not affiliated with or endorsed by Stremio.</sub></p>
