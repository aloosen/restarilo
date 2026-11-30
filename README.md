# Restarilo

Restarilo is a desktop app for browsing, searching, and restoring files from existing [Restic](https://restic.net/) backups.

- Browse snapshots in an Explorer-style folder tree with file sizes and modification dates.
- Search by name or path in one snapshot or across all snapshots.
- Restore, export, or open files from local and SFTP repositories.

![Restarilo browsing the Documents folder in a Restic snapshot](docs/restarilo-explorer.png)

The name *restarilo* means “restoration tool” in Esperanto (`restarigi` + `-ilo`).

## Getting started

Build Restarilo from source. You need Git, Node.js 22.12 or later with npm, the [Tauri build prerequisites](https://v2.tauri.app/start/prerequisites/) for your platform, and the `restic` command on your PATH.

```sh
git clone https://github.com/aloosen/restarilo.git
cd restarilo
npm ci
npm run tauri build
```

The executable is in `src-tauri/target/release/` (`restarilo.exe` on Windows). Copy the [example configuration](docs/user-guide.md#example) into a `config.toml` next to the executable, set the path and password source for your existing repository, then launch Restarilo.

## Documentation

- [User guide](docs/user-guide.md) for Explorer controls, repository setup, SFTP, and cache settings
- [Development](docs/development.md) for building and running locally
- [Testing](docs/testing.md) for fixtures, manual checks, and the folder navigation benchmark

## License

[Apache License 2.0](LICENSE). See the [third-party notices](docs/development.md#icons-tabler).
