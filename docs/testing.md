# Testing Restarilo

See the [user guide](user-guide.md#configuration) for repository configuration.

## MVP verification fixtures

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

## Explorer path-carry fixtures (#6)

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

## Restore / export / open (manual)

With the same `FIX=/tmp/restarilo-z1` repos (local + SFTP) configured in `config.toml`:

1. Browse a snapshot, select a **file**, then Restore / Export / Open (Open uses `restarilo-open-*` under the OS temp dir; restarilo does not clean these up).
2. Select a **directory**, then Restore and Export (zip). Open stays disabled.
3. Folder dialog cancel → no change and no error.
4. **In-progress Cancel** (modal Cancel or Escape, only after Restoring… / Exporting… / Opening…): start Restore / Export / Open on `large.bin`, cancel while busy — modal closes without an error toast; prior success lines clear. Restore may leave partial files under the target. Open may leave a partial `restarilo-open-*` temp.
5. **Export cancel with existing destination:** write known bytes to the export target path, start Export of `large.bin`, cancel — destination bytes unchanged; no leftover `.restarilo-dump-*` in the target folder. Overwrite confirm names source, snapshot, and destination and starts a **new** action id (Cancel enabled again for the second attempt).
6. **Export publish safety (automated):** mid-export destination without overwrite and failed-replace preservation are covered by `cargo test --lib dump_publish` (publish helper); not a manual race.
7. **Export overwrite confirm (manual):** with a file already at the export path, Export → confirm overwrite → succeeds and replaces; decline leaves the existing file unchanged. While the overwrite modal is open, repo/snapshot controls and listing selection are disabled; confirm starts a **new** action id (Cancel enabled again for the second attempt).
8. Repeat Cancel checks on the SFTP repo.

## Snapshot file search (manual)

With the same `FIX=/tmp/restarilo-z1` repos (local + SFTP) configured in `config.toml`:

1. Open search with the **Search** button beside Restore/Export/Open, or **Ctrl/Cmd+F** (Escape closes while idle). Enter runs the query; scope defaults to the **current snapshot** (toggle **All snapshots** for the whole repo).
2. Queries without wildcards are substring-wrapped (`report` → `*report*`). Path-like `documents/report` becomes `**/documents/**/*report*`; a single segment with `/` (`documents/`) wraps like a basename. Explicit globs (`*`, `?`, `[…]`) pass through. Restic `*` does not cross `/`. The backend passes `--` before the pattern so leading-dash globs are not flags. Results are filtered to **direct name hits** (basename matches the query) so searching a folder name does not list every file under that folder. With `search_index_dir` set, path-like queries also require ancestor segments in the indexed filter (same UX intent as find).
3. At most **200** matches are listed; the UI shows “too many matches” from the backend **`truncated`** flag (not from `matches.length > 200` alone). Without an index, find still buffers full stdout and caps for display.
4. **Show** switches snapshot when needed and opens the parent folder; the row is selected only after that listing is ready (no stuck tree spinner).
5. **Export** from a hit uses the same dump flow as the explorer (file → file, directory → `.zip`), including overwrite confirm / busy / cancel.
6. Cancel an in-flight search (BusyModal Cancel or Escape while Searching…) — no error toast. Progress events are scoped by **`actionId`**; cancel clears the listen so a late event cannot overwrite a newer search. A joiner waiting on another user’s build cancels only the wait (does not kill the holder’s `restic ls`).
7. With **`search_index_dir`** configured: first search builds missing snapshot indexes by walking restic tree IDs (`cat blob` / `cat_tree`), reusing complete listings already stored in SQLite (progress + **partial**/provisional matches while building). Warm search / second OS user reuses complete snapshots without another tree walk. Mid-scan, a second account must be able to **open** the DB/WAL/SHM/lock files; after A finishes a scope, B searches without rebuilding those snapshots; B can still index an additional new snapshot (write path). If a holder aborts, the next locker **takeovers** (clears partial + restarts). Pure find (no `search_index_dir`) keeps prior buffering behavior.
8. Repeat on the SFTP repo.

## Portable tree cache check

point `[restic].binary` at a wrapper that logs each
`cat blob <tree_id>` to a file, browse with `cache_dir` set, quit, copy the
portable folder, reopen the same directory — the log should gain no new line for
that tree id; a changed tree in a later snapshot should append its id.

## Folder navigation benchmark

The Explorer prefetches directory listings and loads child directories independently of the file list. This benchmark measures folder navigation with a dedicated temporary Restic cache. Run it from `src-tauri`.

```bash
RESTARILO_Z1_BENCH=1 cargo test --lib z1_click -- --ignored --nocapture --test-threads=1
```
