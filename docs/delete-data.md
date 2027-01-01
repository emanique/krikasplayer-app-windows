# Delete the data as well

Uninstalling the app keeps its data on the computer. These steps delete it, and **it cannot be recovered**: accounts, library and profiles kept on this computer, settings, cache, and the films in the downloads folder of the app. What is kept on a central server is not touched.

1. [Uninstall the app](../README.md#%EF%B8%8F-uninstall) first.
2. Press **Windows + R**, paste this and press Enter:

   ```
   %LOCALAPPDATA%\KriKas Player
   ```

3. Copy to another folder whatever you want to keep, such as `downloads`. Then go up one folder and delete `KriKas Player`.
4. The keys of debrid services and other integrations are in Windows: open **Control Panel → Credential Manager → Windows Credentials** and remove the entries with `stremio-native` in the name.

Until version 1.3.2 the folder was called `stremio-native`. The app gives it the new name the first time it opens after the update, with everything in it. Pictures taken in the player stay in **Pictures → KriKas Player**.

## 🇵🇹 Apagar também os dados

1. [Desinstale a app](../README.md#%EF%B8%8F-uninstall) primeiro.
2. Carregue em **Windows + R**, cole `%LOCALAPPDATA%\KriKas Player` e carregue em Enter.
3. Copie para outra pasta o que quiser guardar, por exemplo `downloads`. Depois suba uma pasta e apague `KriKas Player`.
4. Em **Painel de Controlo → Gestor de Credenciais → Credenciais do Windows**, remova as entradas com `stremio-native` no nome.

Até à versão 1.3.2 a pasta chamava-se `stremio-native`. A app muda-lhe o nome na primeira vez que abre depois da actualização, com tudo o que lá está.

Isto não se pode desfazer. O que está num servidor central não é apagado.
