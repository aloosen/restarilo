# Restarilo user guide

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

### Optional shared SQLite tree + search index

```toml
# Shared SQLite DB for authorized OS users on this machine.
# Layout: v1/<restic-repo-id>/index.sqlite (+ WAL/SHM) and locks/<snapshot_id>.lock.
# Stores complete directory listings by restic tree ID and the file search index.
# Omit or leave empty to keep restic find for search and no persistent tree store.
search_index_dir = "cache/search-index"
```

When `search_index_dir` is set, Explorer listings and search share that database.
Fetched trees are stored there so indexed (and previously browsed) folders can
reload without calling Restic again.

### Legacy JSON tree cache

```toml
# Used only when search_index_dir is unset. Portable JSON listings under
# v1/<restic-repo-id>/<tree-id>.json (soft cap 256 MiB). Ignored when
# search_index_dir is configured — Restarilo does not write JSON in that mode.
cache_dir = "cache/tree"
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

When enabled, the first search for a scope builds missing snapshot coverage by
walking tree IDs (reusing stored directory listings across snapshots). See the
[snapshot search checks](testing.md#snapshot-file-search-manual) for the expected
progress and results.

### Example

```toml
# top-level (not under [restic])
search_index_dir = "cache/search-index"
# cache_dir = "cache/tree"  # legacy JSON only; unused when search_index_dir is set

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
