---
name: skhid-release
description: Make, test, ship, resume or roll back a Skhid Survarium 0.26g release with release/plan, release/build, release/play and release/publish. Covers player downloads, game content, server code, maintenance, the way back (also by hand) and the release record.
---

# A release of Skhid 0.26g

A release is a new revision: the one players have + 1, content or not; a number once out is never used
again, and nothing smaller than a revision ships. It is of `main`. What players have is the truth: a
release is that plus what changed. Four commands, each says what it does with `--help`:

| | Command | Writes | Time |
|---|---|---|---|
| 1 | `release/plan <n>` | nothing | 2 min |
| 2 | `release/build <n>` | one folder on this machine: the patch, the exe's ZIP, the server's image, the pages | 15-30 min |
| 3 | `release/play <folder>` | a local game and server of exactly that folder | 2 min |
| 4 | `release/publish <folder>` | the hosts, then the record on GitHub | upload, then the matches |

**The owner's go is needed for anything outside this machine**, and again for the swap. `publish` uploads and
stages (players see nothing), prints what players get, how long the server is away, what happens to matches
and the way back, and stops. Show the owner that text as it is. On the yes: the same command with `--go`.
Start it detached (`setsid nohup release/publish --go <folder> >log 2>&1 </dev/null &`): a run that is a
child of a worker dies with the worker. Stop one with `kill -TERM`, never `-KILL`.

`publish --test <folder>` ships the same folder to the test environment first; put it back with
`release/rollback --test <release folder>`. `--now` ends every match at once: only when the owner says so.

Before building a release that adds or changes baked shade, run
`release/pack-bakes --game <folder> <bake>...` on the finished folders or archives. The game folder
must include the released files and the models the bakes were made from. Each map gets a pack
under `$SKHID_PACKS_DIR`. Commit the updated `release/content.tsv` and share the new packs.
The command keeps released rows and reads earlier bakes from players' files.

## When one says no

- **plan** lists everything missing in one go. Mend it, run it again.
- **build** stops on a released pack or list that was changed (the change goes in a new one), on the exe patches'
  self-test (`release/build-game --no-selftest <folder>` goes without, on the owner's word; the plan and the record
  say so). It does not check the maps' baked shade: after a change to a map, a model on one or a bake, run
  `release/check-bakes` (`tools/check baked-maps`) before building.
- **publish, before the go:** "players have revision x": another release went out, build again over it. "not as
  it was built": a file changed, build again. "the pull request of the last release is not merged": merge it (a
  merge commit). No room: free the disk it names, or ask the owner. A lock whose run is gone: `ssh $SKHID_JUMP
  rm -r <the path it says>`.
- **publish stopped or died**: run the same command again, always. It looks at what is really there: it goes on
  with a half upload, finishes a swap whose server came up, puts back one whose server did not.
- **a failed check after the swap**: it went back by itself, srp.db too. Read srp's log lines above it. The number
  went out for a moment: the same folder may go again, another build takes the next number.
- **the record is not complete**: players have the release. Mend what it names, run the same command again.

## Back by hand

`release/rollback` lists the release folders on the host; `release/rollback <release folder>` puts back what was
there before that release, srp.db too (what players did since is lost; `--keep-db` keeps it, only when nobody
owns a new item and no table changed). When this machine or these scripts are what is broken, on the host itself,
as root, in the server's folder: `sh <release folder>/rollback.sh <release folder>`. When that does not work
either, what it does, line by line (the test environment: `C="docker compose -p srptest"` and its own volume):

```sh
# back by hand
C="docker compose"
R=$(ls -dt release-rev*/image.old | head -n 1 | cut -d/ -f1)
V=$(docker volume inspect -f '{{.Mountpoint}}' srp26_srp26-data)
$C stop srp26
ln -f $R/old-server-game-data.db download/.data.back && mv -f download/.data.back download/server-game-data.db
ln -f $R/old-Survarium-0.26g-srp-files.zip download/.zip.back && mv -f download/.zip.back download/Survarium-0.26g-srp-files.zip
sed -i "s/^SRP_MIN_PATCH_REVISION=.*/SRP_MIN_PATCH_REVISION=$(cat $R/min.old)/; /^SRP_RELEASED_EXE_SHA256=/d" .env
cat $R/released-exe.old >> .env
tar -xzf $R/old-src.tgz
docker tag $(cat $R/image.old) srp-026g:latest
B=$(ls $V/backups | grep -E '^srp-[0-9]+\.db$' | sort | awk -v b="$(sed -n 's/^BACKUP_BEFORE=//p' $R/rollback.env)" '$0 > b' | head -n 1)
if test -n "$B"; then cp $V/backups/$B $V/srp.db && rm -f $V/srp.db-wal $V/srp.db-shm; fi
$C up -d --no-deps --force-recreate srp26
echo rolled-back > $R/state
# end
```

Then `docker compose logs --tail=40 srp26` must show `game data:` and no refusal, and the lock on the jump host
goes (`rm -r skhid-release-live.lock`). A maintenance ends with the restart. If srp refuses the old files because
players own what they lack, do not go back: ship the next revision.

## What is where

Hosts, keys and paths are settings of `private/release/release.env` in the main checkout (their form:
`release.env.example` beside this file). Never print a value of it, nor a `.env`. Everything else a release needs
to know (one base for players' files, the addresses of a file, the bots' maps, how the game gets its content) is
in `srp-026g/docs/notes/release-data.md`. The first run of a release's log is in `<folder>/publish/`, and
`release.log` in the release folder on the host.
