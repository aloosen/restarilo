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

The executable is in `src-tauri/target/release/` (`restarilo.exe` on Windows). Copy the [example configuration](#example) into a `config.toml` next to the executable, set the path and password source for your existing repository, then launch Restarilo. See [Configuration](#configuration) for SFTP and network shares.

## Using the Explorer

- **Switch snapshots.** Restarilo opens the newest snapshot first. When you switch snapshots in the same repository, it keeps your current folder if it exists in the new snapshot. Otherwise, it opens the closest parent folder that exists there.
- **Navigate.** Use the folder tree or breadcrumb. In the file list, use the arrow keys to move focus, Enter to open a folder, and Space to select a row.
- **Find a file.** Open **Search** with Ctrl+F or Cmd+F. Choose **Current snapshot** or **All snapshots**, then enter a name or path.
- **Get a file back.** Select an item and choose **Restore**, **Export**, or **Open**. You can press Escape to cancel a running operation.

## Configuration

Search order for `config.toml`:

1. Next to the `restarilo` executable
2. `$XDG_CONFIG_HOME/restarilo/config.toml` when `XDG_CONFIG_HOME` is set
3. `$HOME/.config/restarilo/config.toml` (Windows: `%APPDATA%\restarilo\config.toml`)

Passwords are never stored as plaintext. Each `[[repos]]` entry must set **exactly one** of:

- `password_file`
- `password_command`
- `insecure_no_password = true` (requires restic ≥ 0.17.0)

### Optional tree listing cache

```toml
# Relative to the restarilo executable (portable). Stores filenames and directory
# structure under v1/<restic-repo-id>/<tree-id>.json. Soft cap 256 MiB of those
# entries only; a single oversized entry is not written. Omit or leave empty to disable.
cache_dir = "cache/tree"
```

**Portable restart check:** point `[restic].binary` at a wrapper that logs each
`cat blob <tree_id>` to a file, browse with `cache_dir` set, quit, copy the
portable folder, reopen the same directory — the log should gain no new line for
that tree id; a changed tree in a later snapshot should append its id.

### Optional shared search index

```toml
# Shared SQLite path index for authorized OS users on this machine.
# Layout: v1/<restic-repo-id>/index.sqlite (+ WAL/SHM) and locks/<snapshot_id>.lock.
# Omit or leave empty to keep the current restic find search path.
search_index_dir = "cache/search-index"
```

Place `search_index_dir` on a directory that every authorized account can write:

- **Unix:** shared group (e.g. `restic-index`), mode `2770` (setgid) on the parent,
  and where available default ACLs so new files inherit group read/write
  (`setfacl -d -m g:restic-index:rwx` / `g:restic-index:rw`). Restarilo creates
  each new directory under that root — including intermediate `v1/` — as `2770`
  and index/lock files as `660` at creation (including WAL/SHM right after SQLite
  creates them), so a shared parent with only `2770` (no default ACL) still lets
  peers traverse. Restarilo does **not** re-chmod peer-owned files on later open
  or mid-scan; a second user relies on that group inheritance (and default ACLs
  when present), not on chmod of A’s files. Recipe sketch:
  `groupadd restic-index`, `usermod -aG restic-index …`,
  `chgrp restic-index /path/to/search-index`, `chmod 2770 /path/to/search-index`.
- **Windows:** folder ACL with Modify for the authorized users/group and
  **inheritance enabled** so DB, WAL, SHM, and lock files are openable from the
  first create.
- If different groups may access different repositories, use **separate**
  `search_index_dir` roots (distinct group/ACLs). One world-writable shared root
  for mixed authorization is unsupported.

When enabled, the first search for a scope builds missing snapshot coverage
(details and progressive UI: see Snapshot file search manual once that lands).

### Example

```toml
# top-level (not under [restic])
cache_dir = "cache/tree"
search_index_dir = "cache/search-index"

[restic]
# optional; after ~ expansion this path must be absolute
# binary = "/usr/local/bin/restic"

[[repos]]
name = "local"
path = "/var/backup/restic-repo"
password_file = "repo.pass"
```

### Restic binary

Resolution order:

1. `[restic].binary` if set (must be absolute after `~` expansion)
2. `restic` / `restic.exe` next to the `restarilo` executable
3. `PATH`

### SFTP and SSH keys

Use restic’s `sftp:` backend. Host, user, and port come from the repo URL.

Optional per-repo `ssh_key` (path relative to the executable directory, or absolute). Paths may contain spaces; on Windows, backslashes are fine. restarilo passes the key via restic `-o sftp.args=…` (not `RESTIC_SSH_COMMAND`, which restic does not read). A `.pub` file may sit next to the private key; only the private key is used for auth. For every `sftp:` repo, restarilo also sets `StrictHostKeyChecking=no`, discards `UserKnownHostsFile`, and enables `BatchMode=yes` so SSH never blocks the GUI on host-key or password prompts.

Before each restic run, inherited `RESTIC_PASSWORD`, `RESTIC_PASSWORD_FILE`, `RESTIC_PASSWORD_COMMAND`, and `RESTIC_REPOSITORY_FILE` are cleared so only the repo’s configured location and password mode apply.

```toml
[[repos]]
name = "nas"
path = "sftp:user@nas.local:/restic/repo"
password_file = "nas.pass"
ssh_key = "id_ed25519"

[[repos]]
name = "lab"
path = "/tmp/test-repo"
insecure_no_password = true
```

See also the [restic SFTP documentation](https://restic.readthedocs.io/en/stable/030_preparing_a_new_repo.html#sftp).

### Windows UNC / SMB repositories

On Windows, `[[repos]].path` may be a UNC location. Use a TOML literal string so
backslashes stay intact. Forward-slash UNC is also accepted and normalized for
Win32 and for `RESTIC_REPOSITORY`:

```toml
[[repos]]
name = "team"
path = '\\nas\backups\team-repo'
password_file = "team.pass"

[[repos]]
name = "team-alt"
path = '//nas/backups/team-repo'
password_file = "team.pass"
```

If Windows already has a working session to the share, snapshots load without an
extra dialog or mapped drive. If credentials are required, restarilo shows
**Sign in to network share** (or **Try another account** when access is denied)
and opens the native Windows dialog — it never opens that dialog on its own.
Cancel keeps the repo selected so you can try again. Offline or slow shares
leave loading within a deadline and offer **Retry** (including when a prior
check is still finishing). SMB sign-in is separate from the restic repository
password.

On Linux, mount the SMB share yourself and point `path` at the mount (there is
no interactive Windows SMB dialog).

### MVP verification fixtures

Manual success check (local + SFTP, snapshot without tags):

```bash
FIX=/tmp/restarilo-z1
mkdir -p "$FIX/data" "$FIX/my keys"
echo hello > "$FIX/data/file.txt"
# ~32 MiB so Restore/Dump stay busy long enough to click Cancel
dd if=/dev/urandom of="$FIX/data/large.bin" bs=1M count=32 status=none
ssh-keygen -t ed25519 -f "$FIX/my keys/id_ed25519" -N ""
# add "$FIX/my keys/id_ed25519.pub" to ~/.ssh/authorized_keys for localhost SFTP
restic -r "$FIX/local-repo" init --insecure-no-password
restic -r "$FIX/local-repo" backup "$FIX/data" --insecure-no-password
restic -r "$FIX/sftp-repo" init --insecure-no-password
restic -r "$FIX/sftp-repo" backup "$FIX/data" --insecure-no-password
LOCAL_ID=$(restic -r "$FIX/local-repo" snapshots --insecure-no-password --json | python -c 'import sys,json; print(json.load(sys.stdin)[0]["short_id"])')
SFTP_ID=$(restic -r "$FIX/sftp-repo" snapshots --insecure-no-password --json | python -c 'import sys,json; print(json.load(sys.stdin)[0]["short_id"])')
printf '{"local":"%s","sftp":"%s"}\n' "$LOCAL_ID" "$SFTP_ID" > "$FIX/expected.json"
cd src-tauri && cargo test --lib live_local_and_sftp_snapshots -- --nocapture
```

Missing fixtures fail the live test (no silent skip).

### Explorer path-carry fixtures (#6)

Restic stores the **path argument** as the snapshot path. Backup `Documents` from `$FIX/docs` (not `$FIX/docs/Documents`) so entries appear as `/Documents/Taxes`, not a host-absolute path under `/tmp/…`.

```bash
FIX=/tmp/restarilo-z1
# Assumes local + SFTP repos already initialized and the $FIX/data backup exists
# (fallback: open /Documents/Taxes then switch to the data-only snapshot → /).

mkdir -p "$FIX/docs/Documents/Taxes"
echo v1 > "$FIX/docs/Documents/Taxes/note.txt"
# Snapshot with /Documents/Taxes/note.txt = v1 (both backends)
( cd "$FIX/docs" && restic -r "$FIX/local-repo" backup Documents --insecure-no-password )
( cd "$FIX/docs" && restic -r "$FIX/sftp-repo" backup Documents --insecure-no-password )

echo v2 > "$FIX/docs/Documents/Taxes/note.txt"
# Same path, different contents (restore-after-switch)
( cd "$FIX/docs" && restic -r "$FIX/local-repo" backup Documents --insecure-no-password )
( cd "$FIX/docs" && restic -r "$FIX/sftp-repo" backup Documents --insecure-no-password )

# Empty /Documents/Taxes
rm -f "$FIX/docs/Documents/Taxes/note.txt"
( cd "$FIX/docs" && restic -r "$FIX/local-repo" backup Documents --insecure-no-password )
( cd "$FIX/docs" && restic -r "$FIX/sftp-repo" backup Documents --insecure-no-password )

# /Documents without Taxes (ancestor fallback to /Documents)
rm -rf "$FIX/docs/Documents/Taxes"
( cd "$FIX/docs" && restic -r "$FIX/local-repo" backup Documents --insecure-no-password )
( cd "$FIX/docs" && restic -r "$FIX/sftp-repo" backup Documents --insecure-no-password )
```

Do **not** run `restic backup "$FIX/docs/Documents"` — that embeds the absolute host path in the snapshot.

### Restore / export / open (manual)

With the same `FIX=/tmp/restarilo-z1` repos (local + SFTP) configured in `config.toml`:

1. Browse a snapshot, select a **file**, then Restore / Export / Open (Open uses `restarilo-open-*` under the OS temp dir; restarilo does not clean these up).
2. Select a **directory**, then Restore and Export (zip). Open stays disabled.
3. Folder dialog cancel → no change and no error.
4. **In-progress Cancel** (modal Cancel or Escape, only after Restoring… / Exporting… / Opening…): start Restore / Export / Open on `large.bin`, cancel while busy — modal closes without an error toast; prior success lines clear. Restore may leave partial files under the target. Open may leave a partial `restarilo-open-*` temp.
5. **Export cancel with existing destination:** write known bytes to the export target path, start Export of `large.bin`, cancel — destination bytes unchanged; no leftover `.restarilo-dump-*` in the target folder. Overwrite confirm names source, snapshot, and destination and starts a **new** action id (Cancel enabled again for the second attempt).
6. **Export publish safety (automated):** mid-export destination without overwrite and failed-replace preservation are covered by `cargo test --lib dump_publish` (publish helper); not a manual race.
7. **Export overwrite confirm (manual):** with a file already at the export path, Export → confirm overwrite → succeeds and replaces; decline leaves the existing file unchanged. While the overwrite modal is open, repo/snapshot controls and listing selection are disabled; confirm starts a **new** action id (Cancel enabled again for the second attempt).
8. Repeat Cancel checks on the SFTP repo.

### Snapshot file search (manual)

With the same `FIX=/tmp/restarilo-z1` repos (local + SFTP) configured in `config.toml`:

1. Open search with the **Search** button beside Restore/Export/Open, or **Ctrl/Cmd+F** (Escape closes while idle). Enter runs the query; scope defaults to the **current snapshot** (toggle **All snapshots** for the whole repo).
2. Queries without wildcards are substring-wrapped (`report` → `*report*`). Path-like `documents/report` becomes `**/documents/**/*report*`; a single segment with `/` (`documents/`) wraps like a basename. Explicit globs (`*`, `?`, `[…]`) pass through. Restic `*` does not cross `/`. The backend passes `--` before the pattern so leading-dash globs are not flags. Results are filtered to **direct name hits** (basename matches the query) so searching a folder name does not list every file under that folder. With `search_index_dir` set, path-like queries also require ancestor segments in the indexed filter (same UX intent as find).
3. At most **200** matches are listed; the UI shows “too many matches” from the backend **`truncated`** flag (not from `matches.length > 200` alone). Without an index, find still buffers full stdout and caps for display.
4. **Show** switches snapshot when needed and opens the parent folder; the row is selected only after that listing is ready (no stuck tree spinner).
5. **Export** from a hit uses the same dump flow as the explorer (file → file, directory → `.zip`), including overwrite confirm / busy / cancel.
6. Cancel an in-flight search (BusyModal Cancel or Escape while Searching…) — no error toast. Progress events are scoped by **`actionId`**; cancel clears the listen so a late event cannot overwrite a newer search. A joiner waiting on another user’s build cancels only the wait (does not kill the holder’s `restic ls`).
7. With **`search_index_dir`** configured: first search builds missing snapshot indexes via `restic ls --json --recursive` (progress + **partial**/provisional matches while building). Warm search / second OS user reuses complete snapshots without re-`ls`. Mid-scan, a second account must be able to **open** the DB/WAL/SHM/lock files; after A finishes a scope, B searches without rebuilding those snapshots; B can still index an additional new snapshot (write path). If a holder aborts, the next locker **takeovers** (clears partial + restarts). Pure find (no `search_index_dir`) keeps prior buffering behavior.
8. Repeat on the SFTP repo.

## License

Copyright 2026 Andreas Loosen. Andreas Loosen is the sole developer and rights holder of the original restarilo source code. He developed it with assistance from licensed large language models (LLMs).

The original project code is licensed under the [Apache License 2.0](LICENSE). Third-party components and assets retain their respective licenses and notices.

## Icons (Tabler)

Listing, tree, and action icons are [Tabler Icons](https://github.com/tabler/tabler-icons) (outline), MIT License, Copyright (c) 2020-2026 Paweł Kuna. SVG sources and `LICENSE` / `NOTICE` live under `src/icons/tabler/`; the same license texts are copied into `public/licenses/tabler-icons/` for distributions (`dist/licenses/…` after `npm run build`).

## Dev

```bash
npm install
npm run tauri dev
```

### Folder navigation benchmark

The Explorer prefetches directory listings and loads child directories independently of the file list. This benchmark measures folder navigation with a dedicated temporary Restic cache. Run it from `src-tauri`.

```bash
RESTARILO_Z1_BENCH=1 cargo test --lib z1_click -- --ignored --nocapture --test-threads=1
```

## Build (Linux)

```bash
npm run tauri build
```

Binary: `src-tauri/target/release/restarilo`

## Cross-compile Windows (from Arch)

```bash
sudo pacman -S llvm lld
rustup target add x86_64-pc-windows-msvc
cargo install --locked cargo-xwin
npm run tauri build -- --runner cargo-xwin --target x86_64-pc-windows-msvc
```

Binary: `src-tauri/target/x86_64-pc-windows-msvc/release/restarilo.exe`
