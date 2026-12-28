# Delete the data as well

Uninstalling the app keeps its data on the computer. These steps delete it, and **it cannot be recovered**: accounts, library and profiles kept on this computer, settings, cache, and the films in the downloads folder of the app. What is kept on a central server is not touched.

1. [Uninstall the app](../README.md#%EF%B8%8F-uninstall) first.
2. Press **Windows + R**, paste this and press Enter:

   ```
   %LOCALAPPDATA%\stremio-native
   ```

3. Copy to another folder whatever you want to keep, such as `downloads`. Then go up one folder and delete `stremio-native`.
4. The keys of debrid services and other integrations are in Windows: open **Control Panel → Credential Manager → Windows Credentials** and remove the entries with `stremio-native` in the name.

The folder keeps the name it had in the first versions, so that nobody loses their data in an update. Pictures taken in the player stay in **Pictures → KriKas Player**.

## 🇵🇹 Apagar também os dados

1. [Desinstale a app](../README.md#%EF%B8%8F-uninstall) primeiro.
2. Carregue em **Windows + R**, cole `%LOCALAPPDATA%\stremio-native` e carregue em Enter.
3. Copie para outra pasta o que quiser guardar, por exemplo `downloads`. Depois suba uma pasta e apague `stremio-native`.
4. Em **Painel de Controlo → Gestor de Credenciais → Credenciais do Windows**, remova as entradas com `stremio-native` no nome.

Isto não se pode desfazer. O que está num servidor central não é apagado.
