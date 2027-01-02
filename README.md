<p align="center">
  <img src=".github/readme/banner.png" alt="KriKas Player Windows App" width="100%">
</p>

<p align="center">
  <a href="https://github.com/emanique/krikasplayer-app-windows/releases/latest"><img alt="Latest version" src="https://img.shields.io/github/v/release/emanique/krikasplayer-app-windows?style=for-the-badge&label=version&color=1d4ed8"></a>
  <img alt="Windows 10 · 11" src="https://img.shields.io/badge/Windows-10_%C2%B7_11-334155?style=for-the-badge">
  <img alt="Rust Slint + libmpv" src="https://img.shields.io/badge/Rust-Slint_%2B_libmpv-334155?style=for-the-badge&logo=rust&logoColor=white">
  <img alt="Licence GPL-3.0" src="https://img.shields.io/badge/Licence-GPL--3.0-334155?style=for-the-badge">
</p>

<p align="center">
  <a href="https://github.com/emanique/krikasplayer-central-server">🟣 Central Server</a> ·
  <b>🔵 Windows App</b> ·
  <a href="https://github.com/emanique/krikasplayer-app-android">🟢 Android App</a> ·
  <a href="https://github.com/emanique/krikasplayer-app-androidtv">🩷 Android TV App</a> ·
  <a href="https://github.com/emanique/krikasplayer-local-server">🟠 Local Server</a>
</p>

**A native player for Windows**, written in Rust with Slint and libmpv, with its own streaming server inside.

> **🇵🇹 Português:** app nativa para Windows, com servidor próprio incluído e textos em português. Também funciona com o servidor central na rede de casa: no ecrã de entrada ou em Definições → Reprodução e app, carregue em “Procurar na rede”. Os addons dele (MyPlaylist, Central Subtitle e IPTV) instalam-se sozinhos.

## ✨ Features

| | |
| --- | --- |
| ⚡ **Native** | No browser inside: Rust, Slint and libmpv, drawn on the graphics card |
| 🎬 **Player** | Picture-in-picture, HDR modes, timeline previews, two subtitles at once, Anime4K and AMD FSR upscaling |
| ⏭️ **Skip segments** | Intros, recaps and credits, with TheIntroDB |
| 🎞️ **MyPlaylist** | The films kept by the chosen server, as a catalogue in every account and profile |
| ▶️ **Continue Watching** | Goes on where you stopped, with the same source, also when you started on the phone, on the TV or in the web player |
| 🧹 **Tidy rows** | Remove a title from Continue Watching with the three dots of the card; live channels have a row of their own |
| 📡 **Live TV** | The IPTV channels of the central server, with their guide in the player; go back in the broadcast and return to live |
| 👤 **Accounts** | Kept by your own server: there is no outside service. Several main accounts, each with its profiles |
| 👥 **Profiles** | Those of the account; sub-profiles get the add-ons of the main one and keep their own |
| ⬇️ **Downloads** | A download manager and a library of local files |
| 🔌 **Integrations** | Discord, debrid services and more; the keys stay in Windows Credential Manager |
| 🎨 **Themes** | The same list as in the web player, and a Theme Studio to make your own |

## 🧰 Add-ons that come with the server

The central server brings its own add-ons. The apps and the web player ask it which ones it has and install them by themselves: there is no address to copy. They sit beside the add-ons of your account, which stay as they are.

| Add-on | What it gives you | Where it shows up |
| --- | --- | --- |
| 🎞️ **MyPlaylist** | The films and series the server already has, ready to play without looking for a source again | A catalogue in Home and Discover |
| 💬 **Central Subtitle** | Portuguese subtitles made from English films: live while you watch, or for the whole film. Also the subtitles you upload | The subtitle menu of the player |
| 📡 **IPTV** | The live channels of your own lists, with their programme guide | Discover, with one entry for each list and its groups as a filter |

<details>
<summary><b>📡 More about IPTV</b></summary>

- **Your lists:** an M3U link, an M3U file or an Xtream account. The guide comes with the list, or from an XMLTV address of your choice.
- **Your order:** hide groups or channels, rename them and put the favourites first.
- **Private:** the address and the account stay on the server. The players only ever talk to it.
- **One connection for each channel:** several people on the same channel count as one for the provider, and the connection closes soon after the last one leaves.
- **Original quality:** the channel is only converted when the player cannot show it as it comes.
- **Where to set it up:** in the web player, **Settings → Server Config → IPTV**. After that you can watch in all the apps.

No channels or lists are included: a new installation starts empty.

</details>

## 🧩 The KriKas Player ecosystem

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
    central["🟣 Central Server<br/>films, live TV, subtitles,<br/>web player, conversion"]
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
| 🟣 [Central Server](https://github.com/emanique/krikasplayer-central-server) | Keeps the films on one computer and serves them to the whole house, with a web player for any browser |
| 🔵 **Windows App** (this one) | Desktop app for Windows 10 and 11 |
| 🟢 [Android App](https://github.com/emanique/krikasplayer-app-android) | App for phones and tablets |
| 🩷 [Android TV App](https://github.com/emanique/krikasplayer-app-androidtv) | App for TVs and TV boxes, used with the remote control |
| 🟠 [Local Server](https://github.com/emanique/krikasplayer-local-server) | The streaming engine: inside the three apps, and the base of the central server |

### What each screen can do

| | 🔵 Windows | 🟢 Android | 🩷 Android TV | 🌐 Web player |
| --- | :---: | :---: | :---: | :---: |
| Works without a central server | ✅ | ✅ | ✅ | |
| Finds the central server on the network | ✅ | ✅ | ✅ | comes from it |
| MyPlaylist: the films the server keeps, in every account | ✅ | ✅ | ✅ | ✅ |
| Continue Watching: same source and same minute on any screen of the account | ✅ | ✅ | ✅ | ✅ |
| Continue Watching: remove a title, and a row of its own for live TV | ✅ | ✅ | ✅ | ✅ |
| Accounts and profiles kept by your own server | ✅ | ✅ | ✅ | ✅ |
| Live TV with programme guide (IPTV) | ✅ | ✅ | ✅ | ✅ |
| Installs the add-ons of the server by itself | ✅ | ✅ | ✅ | ✅ |
| Server Config: dashboard, cache and settings | ✅ | ✅ | ✅ | ✅ |
| Server Config: IPTV lists | | | | ✅ |
| Live Portuguese subtitles, made by the central server | ✅ | ✅ | ✅ | ✅ |
| Video converted by the central server when needed | ✅ | ✅ | ✅ | ✅ |
| Updates | by itself | by itself | by itself | with the server |

> [!IMPORTANT]
> **Phone and TV apps, version 1.5.1 or older:** version 1.5.2 installs beside the old app instead of replacing it, only this once. Before you uninstall the old one, follow the steps for the [Android App](https://github.com/emanique/krikasplayer-app-android#-coming-from-an-older-version) or the [Android TV App](https://github.com/emanique/krikasplayer-app-androidtv#-coming-from-an-older-version).
>
> **🇵🇹 Apps de telemóvel e TV, 1.5.1 ou anterior:** a 1.5.2 instala-se ao lado da antiga, só desta vez. Antes de desinstalar a antiga, siga os passos do [telemóvel](https://github.com/emanique/krikasplayer-app-android#-vir-da-151-ou-anterior) ou da [TV](https://github.com/emanique/krikasplayer-app-androidtv#-vir-da-151-ou-anterior).

## 🚀 Install

You need Windows 10 or 11, 64 bits, a processor with AVX2 (Intel from 2013, AMD from 2015 onwards) and a graphics card with OpenGL 3.3.

1. Download `KriKasPlayerSetup-v…-x64.exe` from [Releases](https://github.com/emanique/krikasplayer-app-windows/releases/latest).
2. Run it. The installer is not signed: if Windows SmartScreen shows a warning, choose **More info → Run anyway**. No administrator rights are needed.
3. Tick what you want: a shortcut on the desktop, starting with Windows, or opening magnet links with the app. Then press **Install**.
4. Open **KriKas Player** and create your account. It is kept in the server you chose, or on the computer itself: there is no outside service.

### ⬆️ Update

The app finds new versions by itself. You can also run the new installer over the old version. The account, the settings and the downloads stay. **Do not uninstall before updating.**

## 🔁 Coming from an older version

The installed app updates itself and keeps the settings, the local profiles and the downloads. From 1.3.2 or older, the folders of the app also take the name KriKas Player, by themselves: there is nothing to do and nothing to uninstall. Accounts are now kept by your own server, so the first time you create one, or log in with the one you already have there.

## 🔗 Use it with the central server

A new installation uses the server inside the app, so there is nothing to set up. To share one library between all your screens:

1. Install the [Central Server](https://github.com/emanique/krikasplayer-central-server) on a computer that stays on.
2. In the app, press **Search the network** on the first screen or in **Settings → Playback & app**, or type the address.
3. Choose the server that was found. The one inside the app then stays off. The app keeps the certificate of that server by itself, and warns you if it ever changes.

When you change to another server, the app asks if you want to bring the library, the add-ons and the profiles. Nothing is deleted from the old one.

## 🗑️ Uninstall

1. Close the app.
2. Open **Settings → Apps** (**Installed apps** on Windows 11), find **KriKas Player** and choose **Uninstall**.

| What | After uninstalling |
| --- | --- |
| The app, the server inside it and the shortcuts | Removed |
| Accounts, library, settings, cache and downloads **kept on this computer** | Stay, so that a new installation finds everything as it was. To delete them too, follow [Delete the data as well](docs/delete-data.md) |
| Accounts and library **kept on a central server** | Stay on that server |

<details>
<summary><b>🇵🇹 Instalar e desinstalar, em português</b></summary>

**Instalar:** descarregue `KriKasPlayerSetup-v…-x64.exe` em [Releases](https://github.com/emanique/krikasplayer-app-windows/releases/latest) e abra-o. Se o SmartScreen avisar, escolha **Mais informações → Executar mesmo assim**. Não precisa de ser administrador.

**Actualizar:** a app encontra as versões novas sozinha. Não é preciso desinstalar a antiga. Ao vir da 1.3.2 ou anterior, as pastas da app passam sozinhas a ter o nome KriKas Player.

**Desinstalar:** feche a app e vá a **Definições → Aplicações**, **KriKas Player**, **Desinstalar**.

As contas, a biblioteca, as definições e as transferências guardadas neste computador ficam, para o caso de voltar a instalar. Para as apagar também, siga [estes passos](docs/delete-data.md). O que está no servidor central fica lá.

</details>

## 🛠️ Build

Needs Visual Studio 2022 Build Tools (C++), LLVM (`libclang`), [vcpkg](https://github.com/microsoft/vcpkg) and Inno Setup 6. Rust is chosen by `rust-toolchain.toml`. The exact steps are in [`.github/workflows/release.yml`](.github/workflows/release.yml).

```powershell
git clone --recurse-submodules https://github.com/emanique/krikasplayer-app-windows
cd krikasplayer-app-windows
vcpkg install --triplet x64-windows-v3-static-md-release --overlay-triplets triplets --overlay-ports vcpkg-overlays --x-install-root vcpkg_installed
setup\create_setup.cmd
```

The installer is written to `artifacts`.

| Folder | |
| --- | --- |
| `app/`, `core-env/`, `playback-mpv/`, … | The app |
| `core/` | The core that keeps the library, the add-ons and the player state |
| `app/assets/i18n/` | The texts in each language |

The streaming server is not here: Cargo fetches it from the [Local Server](https://github.com/emanique/krikasplayer-local-server), at the commit written in `Cargo.toml`, and builds it without RAR. To use a newer one, change `rev` there and run `cargo update -p server`.

### Publish a version

GitHub builds only version tags, so compile and test here first. Change the version in `app/Cargo.toml` and `Cargo.lock`, describe it in [`CHANGELOG.md`](CHANGELOG.md), and push the tag `vX.Y.Z`.

## 📄 Licences and credits

[Licences and credits](THIRD-PARTY.md).

---

<p align="center"><sub>Independent community project.</sub></p>
