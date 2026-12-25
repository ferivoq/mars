# util/steam

Steam's own files under `$XDG_DATA_HOME/Steam` (`~/.local/share/Steam`), read for the launcher's
game rows and game mode's launch options. Read only; nothing here talks to Steam.

## What is read (installed.rs, key_values.rs, app_info.rs, app_info_shards.rs, binary_values.rs)

- `steamapps/libraryfolders.vdf` names every library folder (`"path"`, two levels down). Each
  has a `steamapps/appmanifest_<appid>.acf` per installed app: `appid`, `name` and `LastPlayed`
  (Unix seconds, `0` when never) at the first level.
- Both are Valve's text KeyValues: quoted keys and values, `{ }` sections, `\"` `\\` `\n` `\t`
  escapes. Steam writes everything quoted, so unquoted tokens and `//` comments aren't read.
- A manifest doesn't say what kind of app it is, and the runtimes Steam installs beside games
  (Proton, the Steam Linux Runtimes, the redistributables) have manifests too. The kind is in
  `appcache/appinfo.vdf`, Steam's binary cache of every app the account knows:
  `appinfo.common.type` (`Game`, `Tool`, `Application`, `Demo`, `Beta`, `Config`, `DLC`,
  `Music`; the case varies) and `appinfo.common.icon`. Launched (`is_launched`) are the kinds a
  person starts: game, application, demo, beta. An app with no known kind counts too, unless
  its name says it is something games run on (`Proton ...`, `Steam Linux Runtime ...`,
  `Steamworks ...`): when the cache can't be read, the runtimes still don't show up as games.
- `appinfo.vdf` (magic `0x07564429`, June 2024 to November 2026): magic, universe, the offset of
  a key table (a count, then that many NUL-terminated names); then one record per app until an
  app id of 0: app id, size, 60 bytes of state (change number, hashes, token), and binary
  KeyValues whose keys are indices into the table. A value is one type byte, the key, then: 0 a
  section (to byte 8), 1 a NUL-terminated string, 2 3 4 6 four bytes, 7 10 eight.
- `appcache/appinfo/appinfo_XX.vdf` (magic `0x0756442a`, from November 2026): Steam reads
  `appinfo.vdf` if it is there, splits it into 256 of these and deletes it, so they are read when
  it is gone. Eleven 32-bit numbers (magic, universe, shard, shard count, app count, index size,
  key count, key table size, data size, two checksums), then the index (app id, data offset, data
  size, summary size, then that many bytes of summary), the key table with no count, and the data:
  a 20-byte hash and the same binary KeyValues, per app.
- Valve has changed this format before (2022, 2024, 2026). A file with another magic is not read.
