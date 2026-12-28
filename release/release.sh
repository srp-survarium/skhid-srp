#!/usr/bin/env bash
# usage: release/release.sh [--resources <resources.db.patch_<rev>>] [--test]
#                           [--revision <n>] [--server-code auto|yes|no]
#                           [--minutes <n> | --no-maintenance]
#                           [--now | --end-bot-and-private-matches]
#                           [--match-wait <minutes>] [--label <word>]
#                           [--ref <branch>] [--no-bot-data [--pvb-off-ok]]
#                           [--no-selftest] [--dry-run]
#
# A whole release of origin/main in one run, and its record. Its revision
# is the live exe's + 1 (--test: the test exe's + 1; or --revision <n>),
# built so without editing anything (build-zip --revision); after it went
# out live, the release sets REVISION and tags itself (step 7). A feature PR
# never changes REVISION or the revision table. After the preflight everything
# is prepared and staged, which players do not see (a published patch no list
# offers yet, a release folder, an image built here and loaded on the host);
# launching this command authorizes the release. Once staging and checks
# finish, players get a maintenance countdown
# at once, to end 30 seconds after the last running match does (or one of
# --minutes <n>), so Play locks and no match starts after it, and at its
# end, once no match runs, it is all swapped in at once and srp is made
# anew. With --no-maintenance there is no countdown: after staging, swapped
# as soon as no match runs (the downtime is the recreate; lobby players
# reconnect). With --now there is no countdown or match wait: once staged,
# swapped at once, matches running or not (they end without results).
# With --end-bot-and-private-matches only the normal matches are waited for
# (neither against bots nor of a private room): the countdown ends 30 s
# after the last normal one does, the swap comes once none runs, and the
# matches against bots and of private rooms still running end at it,
# without results:
#   1. preflight, nothing players see: ssh to the jump host and through it to
#      the live host, the patches server, nix, $SKHID_GAME (its original
#      launcher, by sha256), $SKHID_STOCK_DB (its sha256), free disk here
#      and there, srp-game-data, the release's revision <n> (the target
#      exe's + 1, or --revision <n> above
#      it), not below main's REVISION; live: main's REVISION (the last
#      release's) not below the live exe's and below <n>, the tag
#      026g-rev<n> and the branch release/record-rev<n> not on origin, a git
#      user here (user.name/email) and gh signed in; the admin page answering the jump
#      host (not with --no-maintenance or --now), no maintenance planned already, no
#      other release running (the lock on the jump host), no release folder
#      left unfinished, download/ on the same file system as the folder;
#      srp26's container, its image ID the one srp-026g:latest names; which
#      of the settings srp takes since #105 the .env sets (names only); the
#      offered-patch list
#      (release/patches.tsv): every row on the patches server with its size
#      and sha256, every URL of it giving that file as the players' updater
#      fetches it (redirects followed, not a web page, the size and sha256:
#      downloaded whole once, then checked by its first bytes; the cache is
#      ~/.cache/skhid-release/patch-urls.checked; 8 rows at a time, beside
#      the patches server's read of the files), none above the release's
#      revision, and patch_12 (the menus) in it from revision 12 on (or the
#      --resources file); with
#      --resources, the file is resources.db.patch_<the release's revision>
#      of release/build-content <rev> --full (no QUICK-BUILD beside it: a
#      quick build's players' files were never checked), srp-game-data reads
#      it, and it is not listed yet (published already
#      with these same bytes: taken as it is, and kept at a stop);
#      live: the site's pages made from the game data (the Maps tab, the
#      calculator, the skills): built from other patches than the list (and the
#      --resources file) on main, they are rebuilt from those in the
#      background from the start of the preflight, beside everything else
#      (release/build-site, 9 to 13 min, in a worktree of the commit; log
#      site.log; watched between the steps as the self-test below: a failure
#      stops the run when it is seen, before maintenance), and the server's
#      source carries them (the server code is then built, its image once
#      they are; --server-code no is refused, the dry run too);
#      the maps' baked shade (release/check-bakes, in the background from the
#      start of the preflight, its result waited for at its end, so nothing is
#      published before it; the dry run too): every map version a player can
#      enter has a whole bake of the game data this release offers, else each
#      is named, with what is wrong and the run that mends it, and the release
#      stops;
#      the bots' data files (release/bot-data.tsv, the benched maps and the
#      routes table; $SKHID_BOT_DATA, a private folder laid out as the data
#      volume): each present there with the sha256 and size the list gives
#      (a missing or different file is a problem: the release stops), and
#      each compared with the data volume's own (a read): those it lacks or
#      has otherwise are put in at the swap (step 2 stages them, step 5
#      puts them in place with srp26 stopped, the old ones kept in the
#      folder for the rollback); srp-build-maps built, for the built maps'
#      check of step 2 (--no-bot-data leaves the files out, said loudly,
#      and checks the volume's built files instead, below);
#      which server code differs between main and the target's tree;
#      whether main changes what a match computes: a `next` row of
#      srp-026g/crates/session/src/v026g/simulation_changes.tsv, which a PR
#      adds (it cannot know its revision): the server takes `next` for its
#      SRP_MIN_PATCH_REVISION, this release's, so recordings of older games
#      are refused from the swap on (the player is told why), and the record
#      writes the number in; with one, the server code must be built (and
#      also when the target's tree still has one: its server would take
#      this release's revision for it); with none, a note when the exe's
#      patches changed since the last tag. From the moment the
#      commit to build is known: the exe patches' self-test of it, in the
#      background, in a worktree of its own
#      (srp-026g/client-patches/selftest_026g.py, its Linux part, on
#      $SKHID_GAME's survarium.exe, about 5 min; release/test.sh:
#      $SKHID_SELFTEST_BIN; --no-selftest: none, said loudly; the dry run
#      too, waiting for its result at the end of step 2): watched between
#      the steps from then on, a failed check stops the run when it comes
#      (the dry run: a problem);
#   2. takes the release lock, then, nothing players see, the independent
#      parts at the same time (each background part's output in a log of its
#      own in the work folder, its result one line here when it ends):
#      release/upload-patch (with --resources: publishes it on the patches
#      server and Dropbox at once and adds its row to the list; no server
#      offers it before the swap), then, in the background,
#      release/build-server-db (of the list; the URLs the preflight checked
#      are not asked again: --urls-checked), beside build-zip and
#      build-torrent below, joined before the checks; the maps' built grids, sight
#      trees and tactics (mapdata/built, keyed by this checkout's rules and the
#      map file; that server data's fastest bot is checked against the grids'
#      fixed level, a WARNING outside its band, and is in no key): each offered
#      map's three files, as srp-build-maps --files names them (SRP_GAME_DATA
#      for that check, and to hold each match's containers, batteries and
#      stations against its bots' file), must be in the list (release/build-bot-maps builds
#      and lists them), or the release stops here, before maintenance, as the
#      server builds nothing at load: a map without them is not offered, and
#      Player vs Bots is off on it until its files are put in (with
#      --no-bot-data: the volume's files by those keys, and the release stops
#      on a map without them unless --pvb-off-ok); release/build-zip (--ref: the
#      commit checked in step 1; --revision: the release's; --patches: the
#      list, with the new patch, whose every patch the exe requires at its
#      start: patch 49), then release/build-torrent over that ZIP's files
#      (skhid-rev<n>.torrent of the whole game folder, which goes into the
#      ZIP as game/torrent/skhid.torrent:
#      srp-026g/docs/notes/torrent-downloads.md); checks the two
#      files as release/deploy does (live:
#      and makes the item tables of the server data, srp-item-tables, so a
#      tool failing on it stops here, before maintenance); makes the release
#      folder $TARGET_DIR/release-rev<rev>-<UTC YYYYMMDD-HHMM>[-<label>] and
#      stages both in it (sha256 checked there, chmod 644), with
#      changed.txt, and the bots' data, the uploads at the same time; with
#      server code to build: its image built HERE from main's source (with
#      the rebuilt pages; rootless podman, lib.sh's build_image: the host's
#      one core keeps the running matches), in the background from the lock
#      on, once that source is complete (the pages taken), beside the
#      upload and the builds above; then the source and the image uploaded
#      beside the rest (sha256 checked there), the running image tagged (by
#      its ID) srp-026g:before-rev<rev>-<stamp> and the new one docker
#      loaded, which srp-026g:latest then names; last, the site's pages and
#      the self-test's result, waited for if they still run (a failed check
#      stops the release; the exe's arena, `.srpx`, must be the one it
#      linked). A failure here (a background part's too, seen at the next
#      check between the steps) stops before maintenance: every background
#      part still running killed, and none of its processes left, before
#      the staged files are removed, the image tag put back, nothing
#      planned;
#   3. records the staged changes and proceeds automatically;
#   4. after staging, plans the maintenance on the admin page, POSTed
#      from the jump host (its address is in the SRP_ADMIN_IPS of the
#      target; the token and the page's path go to curl on stdin), and sees
#      the countdown on $SKHID_SITE/launcher/places/en. Its minutes:
#      ceil((last_match_ends_in + 30) / 60), at least 1 (the admin page
#      takes whole minutes, 1-10080), where last_match_ends_in is what
#      $SKHID_SITE/api/stats says (the seconds until the last running match
#      ends at the latest; 0: none runs). From an srp that does not send it
#      yet: 1 with "matches":0; else the most "Time left" (<= <m> min) on the
#      launcher page's matches + 1 (30 s, rounded up), when the page gives
#      one for every running match; else a whole match and 30 s, 16. With
#      --minutes <n>: <n>. With --end-bot-and-private-matches:
#      last_normal_match_ends_in for last_match_ends_in (the normal matches
#      alone; no answer: a whole match and 30 s, 16). Play locks from the
#      plan on (in the countdown's last 30 min), so no match starts after
#      it. With --no-maintenance or --now: nothing is planned;
#   5. at the planned time, once the launcher page says the server is
#      down and $SKHID_SITE/api/stats says "matches":0 (waiting up to
#      --match-wait more); sooner, once "matches":0 has held 30 s while
#      Play is locked (polled every quarter of a minute while it waits for
#      the planned time): automatically performs the swap of
#      release/deploy. With --no-maintenance: once "matches":0 (waiting up
#      to --match-wait from the end of staging), and "matches":0 once
#      more right before the stop (else it waits again, within the same
#      limit). With --now: after staging, no notice, no wait for
#      "matches":0; right before the stop it says how many matches run,
#      which the stop ends without results (the log keeps the number). With
#      --end-bot-and-private-matches: "normal_matches":0 for "matches":0
#      everywhere above, and right before the stop it says how many matches
#      run, of which kinds (normal, or against bots or of private rooms),
#      which the stop ends without results (the log keeps the numbers).
#      The swap: srp26 stopped; srp.db, the old ZIP and server data (hard
#      links), their sha256, the image ID, the setting (and the source) kept
#      in the folder with its rollback, srp.db copied to the jump host too
#      (live only); the server data (and source) and the ZIP in place,
#      SRP_MIN_PATCH_REVISION=<rev> and SRP_RELEASED_EXE_SHA256=<the sha256
#      of the ZIP's game exe> (the match server reads it at its start and
#      asks no game that reports this exe for its file; any other exe it
#      has not stored is collected), srp26 made anew: the ZIP goes in while
#      srp26 is stopped, so the site never offers the old ZIP beside the new
#      /patches and revision (an updater would enable PLAY for a game the
#      login server refuses);
#   6. checks the container, the log's game data line, /patches and /game
#      (the list's files; any rows of srp's mirrors.tsv after each one's
#      URLs, release/add-mirror) and /api/client-files (the new ZIP and, from an
#      srp that says it, min-revision <rev>), and says what srp's log tells
#      of the release's exe. A failed check prints srp's log and runs the
#      folder's rollback (srp.db, image, data, ZIP, settings, source: as
#      before), with --now too. The run's output is the folder's release.log.
#   7. live only, once it all went out (never after a stop or a rollback):
#      the record. An annotated tag 026g-rev<n> on the commit that was built
#      (the UTC time, the ZIP's and the server data's sha256, the exe's),
#      pushed; then the commit "Release revision <n>" on that commit:
#      REVISION = <n> in patch_026g.py, its row in the revision table of
#      srp-026g/client-patches/README.md (the time, the exe's sha256 with
#      and without the server, the ZIP's, what it shipped: the merged PRs
#      since the tag before), an entry in CHANGELOG-SKHID-026G.md for the
#      owner to word, release/patches.tsv as offered, the pages step 1
#      rebuilt, the item tables of the server data where an item changed
#      (srp-026g/docs/data/; a failure leaves them out, said), and <n> in place of
#      a `next` row of simulation_changes.tsv (step 1); pushed as
#      release/record-rev<n>, its PR opened and merged as a merge commit
#      (gh). What gh could not do (the merge, when the token may not) is said
#      at the end, loudly, and the run ends with 1: players have the
#      release, main does not say so yet.
#   8. live only, after the record: release/publish-dht puts the torrent's
#      signed item on the public DHT (for updaters that cannot reach the
#      site; a failure is a warning: every updater that shares puts it again).
#   9. live only, at the release that ships a base (base.tsv's revision is
#      this release's): release/retire-patches deletes the patches the base
#      is made of on the patches server and Dropbox and puts the base there
#      in their room (release/upload-base --dropbox-only put it on Dropbox
#      alone before the release). From then on a rollback would offer
#      patches that are gone.
# Stopped before the swap (a failure or Ctrl-C) at any point after the
# lock: the maintenance cancelled when it was planned, the staged files
# removed (the folder stays, state stopped), the image tag put back; the
# server is as it was (a published patch stays, with its row in the list:
# none is ever deleted; during staging no server offered it: its row goes,
# the file stays on the patches server, unlisted, which no player is
# offered: a run with the same --resources takes it as it is, one with
# other bytes replaces it, never listed and never offered).
#
# No world check (the owner, 2026-11-27): the release does not run the new
# server's world check (srp-world-check) over the live host's recordings any
# more. Those are today's games' worlds, never what the new exe will send,
# and old ones blocked a release (rev74) for nothing. Worlds are checked at
# the PR: tools/check world-check and world-drift over the private corpus
# (live recordings and local test matches), and a PR that changes what games
# write plays a local test match first (AGENTS.md, "The world format and its
# check"). The planned replacement is a release smoke match: a headless
# local match against bots with the release's own exe and server, every
# world it uploads checked (not built yet).
#
#   --resources <file>  new content: resources.db.patch_<rev>, published first
#                       (made by release/build-content <rev> --full)
#   --revision <n>      the release's revision instead of the target exe's + 1;
#                       live: above it (one released once is never used again);
#                       --test: any from REVISION up
#   --test              to the test environment ($SKHID_TEST in $SKHID_TEST_DIR,
#                       compose project srptest, $SKHID_TEST_SITE), with the
#                       test patches server ($SKHID_TEST_PATCHES_*, never the
#                       production one) and its list release/patches-test.tsv;
#                       its ZIP (build-zip --test); the same steps as live
#   --server-code auto  (default) build when main's srp-026g differs from the
#                       target's tree; yes: build anyway; no: never
#   --minutes <n>       a countdown of <n> minutes, 1-10080, instead of the
#                       one from the matches; planned after staging too
#   --no-maintenance    no countdown, the admin page never asked: once
#                       staged, swapped as soon as $SKHID_SITE/api/stats says
#                       "matches":0
#   --now               no maintenance, no notice, no wait: after staging,
#                       swapped at once, even with matches
#                       running (they end without results; the log says how
#                       many); automatic rollback still applies.
#                       --no-maintenance with it is the same; not with
#                       --minutes
#   --end-bot-and-private-matches
#                       waits for the normal matches alone (neither against
#                       bots nor of a private room): the countdown from the
#                       last normal one (or --minutes, or none with
#                       --no-maintenance), the swap once "normal_matches":0;
#                       the matches against bots and of private rooms
#                       still running then end at the stop, without results
#                       (said right before it, by kind, and kept in the log).
#                       The target's /api/stats must give normal_matches and
#                       last_normal_match_ends_in (an srp from before them:
#                       a preflight problem). Not with --now
#   --match-wait <min>  how long to wait for "matches":0, then stop (nothing
#                       swapped): after the planned time (default
#                       $SKHID_MATCH_WAIT_MINUTES, else 15); with
#                       --no-maintenance, after staging (default 120);
#                       ignored with --now
#   --label <word>      ends the release folder's name
#   --ref <branch>      with --test only: release that pushed branch instead
#                       of main (a branch under review); live is always main
#   --no-bot-data       leaves the bots' data files (release/bot-data.tsv) out:
#                       not checked, not compared, not staged, not put in the
#                       volume; for a release that must go without them (the
#                       plan says so). Without it a release stops when
#                       $SKHID_BOT_DATA is not set, or lacks a listed file, or
#                       has one of another sha256. Player vs Bots needs each
#                       offered map's built files by this release's keys
#                       (its grid, sight and tactics rules and the map
#                       file), and the server builds none at load: step
#                       2 checks the volume's by those keys (the .mapdata
#                       from $SKHID_BOT_DATA, compared with the volume's) and
#                       stops, before maintenance, naming each map Player vs
#                       Bots would be off on, or when it cannot check
#   --pvb-off-ok        with --no-bot-data: releases even so; the maps it
#                       names have no Player vs Bots from the swap until their
#                       files are built (release/build-bot-maps) and put in
#                       (host-bot-data.sh); said in the summary and changed.txt
#   --worlds <folder>   deprecated, ignored with a warning: the release runs
#                       no world check any more (above)
#   --no-selftest       skips the exe patches' self-test (steps 1-2): for a
#                       quick fix release only (the default runs it); said
#                       as a WARNING in the preflight, the plan, the summary,
#                       and written in the tag and the record's commit
#   --dry-run           runs the read-only checks of step 1 (the self-test
#                       too, in a worktree removed after it), prints every
#                       other command; plans no maintenance, writes nothing
#
# Settings: release.env (.claude/skills/skhid-release/release.env.example).
. "$(dirname "$0")/lib.sh"
here=$(cd "$(dirname "$0")" && pwd)

# For release/test.sh only: another checkout, stand-ins for build-zip,
# build-torrent, build-site and check-bakes, a shorter minute, another stock db and launcher.
REPO=${SKHID_TEST_REPO:-$ROOT}
BUILD_ZIP=${SKHID_TEST_BUILD_ZIP:-$here/build-zip}
BUILD_TORRENT=${SKHID_TEST_BUILD_TORRENT:-$here/build-torrent}
PUBLISH_DHT=${SKHID_TEST_PUBLISH_DHT:-$here/publish-dht}
BUILD_SITE=${SKHID_TEST_BUILD_SITE:-$here/build-site}
CHECK_BAKES=${SKHID_TEST_CHECK_BAKES:-$here/check-bakes}
MINUTE=${SKHID_TEST_SECONDS_PER_MINUTE:-60}
STOCK_SHA=${SKHID_TEST_STOCK_SHA256:-$STOCK_DB_SHA256}
# The original 0.26g launcher, which the players' one is built from.
LAUNCHER_SHA=${SKHID_TEST_LAUNCHER_SHA256:-$(sed -n 's/^EXE_SHA256 = "\([0-9a-f]*\)"$/\1/p' "$ROOT/srp-026g/client-patches/launcher/patch_launcher_026g.py")}

ref=main resources='' revision_arg='' test_server=0 server_code=auto minutes='' label=''
no_maint=0 match_wait='' now=0 normal_only=0 no_bot_data=0 pvb_off_ok=0 no_selftest=0 worlds_ignored=''
while (($#)); do
    case $1 in
    -h | --help) usage ;;
    --resources) (($# >= 2)) || usage 1; resources=$2; shift 2 ;;
    --revision) (($# >= 2)) || usage 1; revision_arg=$2; shift 2 ;;
    --test) test_server=1; shift ;;
    --server-code) (($# >= 2)) || usage 1; server_code=$2; shift 2 ;;
    --minutes) (($# >= 2)) || usage 1; minutes=$2; shift 2 ;;
    --no-maintenance) no_maint=1; shift ;;
    --now) now=1; shift ;;
    --end-bot-and-private-matches) normal_only=1; shift ;;
    --no-bot-data) no_bot_data=1; shift ;;
    --pvb-off-ok) pvb_off_ok=1; shift ;;
    --no-selftest) no_selftest=1; shift ;;
    # Deprecated (2026-11-27): taken, and said in the preflight, not used.
    --worlds) (($# >= 2)) || usage 1; worlds_ignored=$2; shift 2 ;;
    --match-wait) (($# >= 2)) || usage 1; match_wait=$2; shift 2 ;;
    --label) (($# >= 2)) || usage 1; label=$2; shift 2 ;;
    --ref) (($# >= 2)) || usage 1; ref=$2; shift 2 ;;
    --dry-run) DRY_RUN=1; shift ;;
    *) die "unknown argument $1 (--help)" ;;
    esac
done
[[ $server_code =~ ^(auto|yes|no)$ ]] || die "--server-code is auto, yes or no"
((!pvb_off_ok || no_bot_data)) || die "--pvb-off-ok goes with --no-bot-data only (without it the release puts the listed bot data in and checks every offered map's files)"
# Absolute, for the steps that run elsewhere (build-site in a worktree).
if [[ -n $resources && -e $resources ]]; then resources=$(realpath -s -- "$resources"); fi
[[ -z $revision_arg ]] || is_revision "$revision_arg" || die "--revision $revision_arg: a revision is a whole number from 1 to 255"
[[ -z $minutes || $no_maint == 0 ]] || die "--minutes is the countdown, and --no-maintenance has none"
[[ -z $minutes || $now == 0 ]] || die "--minutes is the countdown, and --now has none"
# --now: no maintenance at all, the swap as soon as all is staged.
if ((now && no_maint)); then say "note: --now plans no maintenance anyway: --no-maintenance with it says nothing more"; fi
((!now)) || no_maint=1
((!now || !normal_only)) || die "--now waits for no match, --end-bot-and-private-matches for the normal ones: one or the other"
# The matches the release waits for, by their fields of /api/stats: every
# one, or the normal ones alone (neither against bots nor of a private
# room: the others end at the stop). ENDING: what says the stop ends
# matches (none: the release waits for all).
if ((normal_only)); then
    WAITED=normal_matches WAITED_ENDS=last_normal_match_ends_in WAITED_WORD='normal ' ENDING=--end-bot-and-private-matches
elif ((now)); then
    WAITED=matches WAITED_ENDS=last_match_ends_in WAITED_WORD='' ENDING=--now
else
    WAITED=matches WAITED_ENDS=last_match_ends_in WAITED_WORD='' ENDING=''
fi
[[ $ref == main || $test_server == 1 ]] || die "--ref goes with --test only: a live release is of main"
[[ $ref =~ ^[A-Za-z0-9._/-]+$ && $ref != -* ]] || die "$ref: not a branch name"
[[ -z $label || $label =~ ^[A-Za-z0-9._-]+$ ]] || die "$label: a label is letters, digits, . _ -"
need_cmds ssh curl jq sha256sum od git tar awk df
load_env SKHID_JUMP SKHID_SITE SKHID_STOCK_DB SKHID_GAME
step_flags=()
if ((test_server)); then
    use_target test
    use_patches test
    load_env SKHID_TEST_GAME_SERVER
    step_flags=(--test)
    signing_which='test'
else
    use_target live
    use_patches live
    load_env SKHID_GAME_SERVER
    signing_which=live
fi
# The torrents' key pair of this environment (lib.sh signing_key): the test
# environment's is its own, so a test torrent is never a player's.
signing=$(signing_key "$signing_which") signing_pub=$(signing_pub "$signing_which")
read_patch_list
if [[ -n $minutes ]]; then
    if [[ ! $minutes =~ ^[1-9][0-9]{0,4}$ ]] || ((minutes > 10080)); then die "--minutes: a whole number from 1 to 10080"; fi
fi
if [[ -n ${SKHID_MAINT_MINUTES:-} ]]; then
    say "note: SKHID_MAINT_MINUTES is not read any more: the countdown ends 30 s after the last match (or --minutes <n>)"
fi
# SKHID_MATCH_WAIT_MINUTES is the wait after a countdown, when most matches
# have ended; without one a match may have just begun (they last up to 15).
if [[ -n $match_wait ]]; then
    [[ $match_wait =~ ^[0-9]{1,5}$ ]] || die "--match-wait: a whole number of minutes"
    ((!now)) || say "note: --match-wait is ignored with --now (it waits for no match to end)"
elif ((no_maint)); then
    match_wait=120
else
    match_wait=${SKHID_MATCH_WAIT_MINUTES:-15}
    [[ $match_wait =~ ^[0-9]{1,5}$ ]] || die "SKHID_MATCH_WAIT_MINUTES: a whole number"
fi
# What the image is built of at <commit> (the sources of its Dockerfile's
# COPY lines, but --from=), the Dockerfile and the compose file: one path of
# srp-026g a line, those it has.
build_inputs() {
    local path
    {
        printf '%s\n' Dockerfile .dockerignore docker-compose.yml
        git -C "$REPO" show "$1:srp-026g/Dockerfile" | awk 'toupper($1) == "COPY" {
            from = 0; n = 0
            for (i = 2; i <= NF; i++) if ($i ~ /^--from/) from = 1; else if ($i !~ /^--/) word[++n] = $i
            if (!from) for (i = 1; i < n; i++) print word[i]
        }'
    } | sed 's|^\./||; s|/$||' | while read -r path; do
        if [[ $path == . || $path == *[*?]* ]]; then printf '%s\n' '!unsupported'; continue; fi
        if git -C "$REPO" cat-file -e "$1:srp-026g/$path" 2>/dev/null; then printf '%s\n' "$path"; fi
    done | LC_ALL=C sort -u
}

work=$(mktemp -d "${TMPDIR:-/tmp}/skhid-release.XXXXXX")
SWAP_WORK=$work
log_to "$work/release.log"
say "working in $work"

# Where the run is: preflight (up to the lock), planned (the lock taken:
# staging, the countdown; nothing moved: a stop puts things back), swapping (a stop rolls
# back), finished. maint_planned: the maintenance was asked for (a stop
# cancels it). ENDED: with $ENDING, the matches the stop ended, and
# ENDED_KINDS of which kinds (--end-bot-and-private-matches).
phase=preflight start=0 end=0 image_tagged=0 maint_planned=0 past_staging=0 ENDED='' ENDED_KINDS=''
# What the preflight finds, read by the background parts from then on.
build_code=0 site_stale=0
run_start=$(date +%s)

clock() { date -u -d "@$1" +%H:%M:%S; }
span() { local s=$1; printf '%d:%02d' $((s / 60)) $((s % 60)); }
# The clock: before maintenance, the time since the run started (each step's
# length in the log); then to (or past) the planned time; with
# --no-maintenance the time since staging.
progress() {
    local s
    if ((end == 0 && start != 0)); then
        say "== [$(clock "$(date +%s)") UTC, $(span $(($(date +%s) - start))) since staging] $*"
        return
    fi
    if ((end == 0)); then
        say "== [$(clock "$(date +%s)") UTC, $(span $(($(date +%s) - run_start))) since the start] $*"
        return
    fi
    s=$((end - $(date +%s)))
    if ((s >= 0)); then
        say "== [$(clock "$(date +%s)") UTC, $(span "$s") to the planned time] $*"
    else
        say "== [$(clock "$(date +%s)") UTC, $(span $((-s))) past the planned time] $*"
    fi
}
# A sleep a stop ends at once: bash runs a trap only after a foreground
# command, but `wait` returns to it as the signal comes (the sleep is killed
# on the way out).
NAP_PID=''
nap() {
    sleep "$1" >/dev/null 2>&1 &
    NAP_PID=$!
    wait "$NAP_PID"
    NAP_PID=''
}
pause() { nap "$(awk -v m="$MINUTE" -v f="$1" 'BEGIN { print m * f }')"; }
# The run's background parts: the exe patches' self-test and the site's
# pages from the preflight on, the ZIP, server data, image and uploads
# in step 2. Each runs in a process group of its own (set -m: a stop kills
# all of it, on_exit's jobs_stop, before anything is put back; a Ctrl-C
# reaches only this script), its output into $work/<name>.log, its exit
# status into $work/<name>.status when it ends. JOBS: the running ones, by
# name (the PID of its group's leader); JOB_WHAT: what each is; JOB_START:
# when it began. jobs_poll, between the steps: each that ended is taken, its
# result one line here; job_wait <name>: its result, waited for. A failure
# stops the run when it is taken, as any failure (a dry run: a problem, said,
# and it goes on). A part with a function <name>_taken <status> is taken by
# it (its own line, what it leaves for the steps after).
declare -A JOBS=() JOB_WHAT=() JOB_START=()
job_start() { # <name> <what> <command...>
    local name=$1 what=$2
    shift 2
    rm -f "$work/$name.status"
    set -m
    {
        set +e
        if [[ $name == build-zip ]]; then
            # Keep the ZIP's live progress and its own log. pipefail also
            # reports a failed build when tee finished successfully.
            (set -e; "$@") 2>&1 | tee "$work/$name.log"
        else
            (set -e; "$@") >"$work/$name.log" 2>&1
        fi
        echo "$?" >"$work/$name.status"
    } </dev/null &
    JOBS[$name]=$!
    set +m
    JOB_WHAT[$name]=$what JOB_START[$name]=$(date +%s)
}
job_span() { span $(($(date +%s) - JOB_START[$1])); }
job_take() { # <name>
    local name=$1 status
    wait "${JOBS[$name]}" 2>/dev/null || true
    unset 'JOBS[$name]'
    status=$(cat "$work/$name.status" 2>/dev/null || echo none)
    if declare -F "${name}_taken" >/dev/null; then
        "${name}_taken" "$status"
    elif [[ $status == 0 ]]; then
        say "  ok       ${JOB_WHAT[$name]} ($(job_span "$name")): $(tail -n 1 "$work/$name.log")"
    else
        job_failed "${JOB_WHAT[$name]} failed: $(job_tail "$name")(log: $work/$name.log)"
    fi
}
job_tail() { tail -n 3 "$work/$1.log" | tr '\n' ' '; }
# A part's failure: a stop (a dry run: a problem).
job_failed() { # <what went wrong>
    if ((DRY_RUN)); then problem "$1"; else die "$1"; fi
}
jobs_poll() {
    local name
    for name in "${!JOBS[@]}"; do
        if [[ -e $work/$name.status ]]; then job_take "$name"; fi
    done
    image_start
}
job_wait() { # <name>
    [[ -n ${JOBS[$1]:-} ]] || return 0
    [[ -e $work/$1.status ]] || progress "2. waiting for ${JOB_WHAT[$1]} (log: $work/$1.log)"
    job_take "$1"
}
# While the ZIP builds, take the pages as soon as they finish so the
# server image can start. Take a failed job even if its process group
# died before writing a status. Only wait on these jobs (never log_to).
watch_zip() {
    local name finished
    while [[ -n ${JOBS[build-zip]:-} ]]; do
        wait -n -p finished "${JOBS[@]}" 2>/dev/null || true
        if [[ -n ${finished:-} ]]; then
            for name in "${!JOBS[@]}"; do
                if [[ ${JOBS[$name]} == "$finished" ]]; then
                    job_take "$name"
                    break
                fi
            done
        else
            # All done before wait -n, or an older bash without -p.
            job_wait build-zip
        fi
        jobs_poll
    done
}
# A stop: every part still running killed, and waited for until nothing of
# its group is left (a child that outlives its leader: 10 s, then KILL), so
# none writes on after it.
jobs_stop() {
    local pid i
    for pid in "${JOBS[@]}"; do kill -- "-$pid" 2>/dev/null; done
    for pid in "${JOBS[@]}"; do
        wait "$pid" 2>/dev/null
        for ((i = 0; i < 50; i++)); do kill -0 -- "-$pid" 2>/dev/null || break; sleep 0.2; done
        kill -KILL -- "-$pid" 2>/dev/null
    done
    JOBS=()
}

# The exe patches' self-test of the commit to build (selftest_026g.py, its
# Linux part), from the moment the preflight knows that commit, in a
# worktree of it of its own ($work/selftest-src). SELFTEST: none (not
# started: --no-selftest, or no commit), running, passed, failed.
SELFTEST=none
selftest_start() { # <commit>
    local exe=$SKHID_GAME/binaries/x86/survarium.exe
    [[ -f $exe ]] || exe=$SKHID_GAME/game/binaries/x86/survarium.exe
    if [[ ! -f $exe ]]; then
        problem "SKHID_GAME: no binaries/x86/survarium.exe in $SKHID_GAME or its game folder (the exe patches' self-test runs on the original)"
        return
    fi
    job_start selftest "the exe patches' self-test" selftest_run "$1" "$exe"
    SELFTEST=running
    say "  ...      the exe patches' self-test of ${1:0:7} started in the background (selftest_026g.py, about 5 min; log: $work/selftest.log): watched between the steps, a failure stops the run"
}
selftest_run() { # <commit> <exe>
    git -C "$REPO" worktree add --quiet --detach "$work/selftest-src" "$1" || { echo "no worktree of the commit to run it in"; return 1; }
    run_selftest "$work/selftest-src" "$2" - "$work/selftest"
}
selftest_taken() { # <status>
    git -C "$REPO" worktree remove --force "$work/selftest-src" 2>/dev/null || true
    rm -rf "$work/selftest"
    if [[ $1 == 0 ]]; then
        SELFTEST=passed
        say "  ok       the exe patches' self-test ($(job_span selftest)): $(tail -n 1 "$work/selftest.log")"
        return
    fi
    SELFTEST=failed
    if grep -qE '^  FAIL' "$work/selftest.log"; then
        job_failed "the exe patches' self-test failed: $(grep -cE '^  FAIL' "$work/selftest.log") check(s), the first: $(grep -m 1 -E '^  FAIL' "$work/selftest.log" | sed 's/^  FAIL  *//') (log: $work/selftest.log)"
    else
        job_failed "the exe patches' self-test did not run: $(job_tail selftest)(log: $work/selftest.log)"
    fi
}

# The maps' baked shade in the game data this release offers
# (release/check-bakes), beside the preflight, whose end waits for it
# (bakes_wait). Its ao-bake is this checkout's and stands for the exe of the
# commit: both must read one format.
bakes_start() {
    local args=("${step_flags[@]}")
    if ! git -C "$REPO" diff --quiet "$main_commit" -- srp-026g/crates/ao-grid srp-026g/crates/ao-bake srp-026g/crates/surface-data; then
        problem "the maps' baked shade: srp-026g/crates/ao-grid or ao-bake of this checkout is not $ref's, whose exe reads the bakes: release from a checkout of $ref"
        return
    fi
    if [[ -n $resources && -f $resources ]]; then args+=(--with "$resources"); fi
    job_start bakes "the check of the maps' baked shade (release/check-bakes)" "$CHECK_BAKES" "${args[@]}"
    say "  ...      ${JOB_WHAT[bakes]} started in the background (log: $work/bakes.log)"
}
bakes_wait() {
    [[ -n ${JOBS[bakes]:-} ]] || return 0
    [[ -e $work/bakes.status ]] || progress "1. waiting for ${JOB_WHAT[bakes]} (log: $work/bakes.log)"
    job_take bakes
}
bakes_taken() { # <status>
    if [[ $1 == 0 ]]; then
        okay "the maps' baked shade ($(job_span bakes)): $(tail -n 1 "$work/bakes.log")"
        return
    fi
    sed 's/^/           /' "$work/bakes.log"
    problem "the maps' baked shade (release/check-bakes, all it said is above): $(tail -n 1 "$work/bakes.log")"
}

# The site's pages made from the game (the Maps tab, the calculator, the
# skills, the wiki's weapons and icons), rebuilt from exactly the patches the
# release offers, from the moment the preflight knows them (release/build-site,
# 9 to 13 min; seconds from its cache), in a worktree of the commit
# ($work/site). Taken: site_tree, the pages for the server's source and the
# record; each built-from.tsv must name what /patches will offer (site_want).
site_tree='' site_want=''
site_start() {
    local args=(--tree "$work/site")
    if [[ -n $resources ]]; then
        # Step 2 lists this patch while the pages may still be starting.
        # Give the site the preflight list and the new patch exactly once.
        cp "$PATCH_LIST" "$work/site-patches.tsv"
        args+=(--patches "$work/site-patches.tsv" --with "$resources")
    fi
    job_start site "the rebuild of the Maps tab and the calculator (release/build-site)" site_run "${args[@]}"
    say "  ...      ${JOB_WHAT[site]} started in the background (9 to 13 min, seconds from its cache; log: $work/site.log): the server's image is built once it is done"
}
site_run() { # <build-site's arguments>
    git -C "$REPO" worktree add --quiet --detach "$work/site" "$main_commit" || { echo "no worktree of the commit to rebuild them in"; return 1; }
    "$BUILD_SITE" "$@"
}
site_taken() { # <status>
    local page what dir
    if [[ $1 != 0 ]]; then
        job_failed "the Maps tab and the calculator: the rebuild failed (release/build-site; its log: $work/site.log): $(job_tail site)"
        return
    fi
    for page in "the Maps tab:maps" "the calculator:damage" "the skills:skills"; do
        IFS=: read -r what dir <<<"$page"
        if [[ $(built_from "$work/site/srp-026g/servers/web-server/$dir/built-from.tsv") != "$site_want" ]]; then
            job_failed "$what, rebuilt: its built-from.tsv does not name the patches this release offers (log: $work/site.log)"
            return
        fi
    done
    site_tree=$work/site
    okay "the Maps tab and the calculator: rebuilt from the patches this release offers ($(job_span site)); the server's source carries them, the record commits them"
}

# The server's image, built here from main's source with the rebuilt pages
# (lib.sh build_image, podman), once the lock is taken and that source is
# complete: at the first jobs_poll after the site's pages were taken (at
# once without a rebuild); src.tar, what goes to the host, made of the same
# source first. IMAGE_STATE: none (no server code to build, or not yet),
# building, built.
IMAGE_STATE=none
image_start() {
    local page
    [[ $phase == planned && $IMAGE_STATE == none ]] && ((build_code && !DRY_RUN)) || return 0
    if ((site_stale)); then [[ -n $site_tree ]] || return 0; fi
    if [[ -n $site_tree ]]; then
        for page in "${SITE_PAGES[@]}"; do
            rm -rf "$work/src/${page#srp-026g/}"
            cp -a "$site_tree/$page" "$work/src/${page#srp-026g/}"
        done
        tar -cf "$src_tar" -C "$work/src" "${build_paths[@]}"
    fi
    job_start image "the server's image of main's source (podman)" build_image "$work/src" "$image"
    IMAGE_STATE=building
    say "  ...      ${JOB_WHAT[image]}$([[ -n $site_tree ]] && printf ', with the rebuilt pages,') started in the background (log: $work/image.log)"
}
# The server data (release/build-server-db), beside the ZIP and its torrent
# in step 2: its output in its log, its sha256 here.
server_data_taken() { # <status>
    if [[ $1 != 0 ]]; then
        job_failed "build-server-db failed: $(job_tail server_data)(log: $work/server_data.log)"
        return
    fi
    okay "the server data ($(job_span server_data)): $(grep -m 1 -F "$data: sha256" "$work/server_data.log" || echo "$data")"
}
image_taken() { # <status>
    if [[ $1 != 0 ]]; then
        job_failed "the server's image did not build: $(job_tail image)(log: $work/image.log)"
        return
    fi
    IMAGE_STATE=built
    okay "the server's image ($(job_span image)): $(size_of "$image") bytes, sha256 $(sha256_of "$image")"
}

# The admin page's path and token, from the target's .env, into ADMIN_PATH
# and ADMIN_TOKEN; never printed. The command shown in `ps` is a grep.
read_admin() {
    local lines line name value
    lines=$(on_target "cd $D && grep -E '^SRP_ADMIN_(PATH|TOKEN)=' .env" || true)
    ADMIN_PATH='' ADMIN_TOKEN=''
    while IFS= read -r line; do
        [[ -n $line ]] || continue
        name=${line%%=*} value=${line#*=}
        value=${value%$'\r'}
        value=${value#"${value%%[![:space:]]*}"}
        value=${value%"${value##*[![:space:]]}"}
        if ((${#value} >= 2)) && [[ $value == \"*\" || $value == \'*\' ]]; then value=${value:1:-1}; fi
        case $name in
        SRP_ADMIN_PATH) [[ -z $ADMIN_PATH ]] || die "SRP_ADMIN_PATH is in the .env more than once"; ADMIN_PATH=$value ;;
        SRP_ADMIN_TOKEN) [[ -z $ADMIN_TOKEN ]] || die "SRP_ADMIN_TOKEN is in the .env more than once"; ADMIN_TOKEN=$value ;;
        esac
    done <<<"$lines"
    ADMIN_PATH=${ADMIN_PATH#/} ADMIN_PATH=${ADMIN_PATH%/}
    [[ -n $ADMIN_PATH && -n $ADMIN_TOKEN ]] || return 1
    [[ $ADMIN_PATH =~ ^[A-Za-z0-9._~/-]+$ ]] || die "SRP_ADMIN_PATH in the .env has characters this script does not send (not shown)"
    [[ $ADMIN_TOKEN != *[\"\\]* ]] || die "SRP_ADMIN_TOKEN in the .env has a quote or a backslash (not shown)"
}

# The admin page, asked from the jump host (the address in SRP_ADMIN_IPS):
# curl there reads its URL (the secret path) and the form (the token, then
# <name=value>...) from a config on stdin, so neither is in a command line.
# No fields: a GET. Prints the answer's body, then its HTTP status on a line
# of its own. The body holds the token: never print it.
admin_request() {
    local field
    {
        printf 'url = "%s/%s"\n' "$TARGET_SITE" "$ADMIN_PATH"
        if (($#)); then
            printf 'data-urlencode = "token=%s"\n' "$ADMIN_TOKEN"
            for field; do printf 'data = "%s"\n' "$field"; done
        fi
    } | ssh "$SKHID_JUMP" "curl -sS --max-time 30 -w '\n%{http_code}' -K -"
}
# The admin page's answer to a form, without the body: what it said.
admin_said() {
    local answer=$1 status body
    status=${answer##*$'\n'} body=${answer%$'\n'*}
    case $body in
    *"Maintenance starts in"*) say planned ;;
    *"Maintenance cancelled."*) say cancelled ;;
    *"No maintenance was planned."*) say none ;;
    *"Wrong token."*) say "wrong token" ;;
    *"Too many wrong tokens"*) say "locked: too many wrong tokens" ;;
    *) say "HTTP $status, no answer of the maintenance tab" ;;
    esac
}
plan_command() {
    say "POST $TARGET_SITE/<SRP_ADMIN_PATH> token=<SRP_ADMIN_TOKEN> tab=maint $1 (ssh $SKHID_JUMP curl -K - < the form)"
}

cancel_maintenance() {
    local answer said
    answer=$(admin_request tab=maint cancel=1 lang=en) || true
    said=$(admin_said "$answer")
    case $said in
    cancelled) say "maintenance: cancelled" ;;
    none) say "maintenance: none was planned any more" ;;
    *) say "maintenance: NOT cancelled ($said): cancel it on the admin page (tab Maintenance)" ;;
    esac
}

# The public launcher page: `planned <minutes>`, `down`, `none` or `unknown`.
maintenance_state() {
    local page
    page=$(curl -sS --max-time 20 "$TARGET_SITE/launcher/places/en" 2>/dev/null || true)
    if [[ $page =~ Maintenance\ in\ ([0-9]+)\ min ]]; then
        say "planned ${BASH_REMATCH[1]}"
    elif [[ $page == *"Maintenance: the server is down"* ]]; then
        say down
    elif [[ $page == *"On the server now"* ]]; then
        say none
    else
        say unknown
    fi
}

# The count of /api/stats's <field>, by default of the matches the release
# waits for ($WAITED); empty without an answer.
matches_now() {
    curl -sS --max-time 20 "$TARGET_SITE/api/stats" 2>/dev/null | jq -r --arg field "${1:-$WAITED}" '.[$field] | numbers' 2>/dev/null || true
}

# The maintenance's minutes into MAINT_MINUTES, and where they come from
# into MAINT_WHY: --minutes <n>; else 30 s after the last running
# match it waits for ends at the latest, as /api/stats says
# ($WAITED_ENDS, seconds), rounded up to whole minutes (the admin page
# takes those), at least 1. Without it, with
# --end-bot-and-private-matches (the preflight saw the field: no answer
# now), a whole match and 30 s, 16. From an srp that does not send
# last_match_ends_in: 1 with "matches":0; else the
# launcher page's most "Time left" + 1 (its minutes are rounded up, so
# + 30 s is a minute more), when the page gives a time left for every
# running match; else a whole match and 30 s, 16.
LAST_MATCH_MARGIN=30 WHOLE_MATCH_MINUTES=15
maintenance_minutes() {
    local stats ends matches page cell count=0 most=0 older why
    local re='^<td class=e>&le; ([0-9]+) min</td>$'
    if [[ -n $minutes ]]; then
        MAINT_MINUTES=$minutes MAINT_WHY="--minutes $minutes"
        return 0
    fi
    stats=$(curl -sS --max-time 20 "$TARGET_SITE/api/stats" 2>/dev/null || true)
    ends=$(jq -r --arg field "$WAITED_ENDS" '.[$field] | numbers | ceil' <<<"$stats" 2>/dev/null || true)
    if [[ $ends =~ ^[0-9]{1,9}$ ]]; then
        MAINT_MINUTES=$(((ends + LAST_MATCH_MARGIN + 59) / 60))
        ((MAINT_MINUTES >= 1)) || MAINT_MINUTES=1
        if ((ends)); then
            MAINT_WHY="/api/stats: the last ${WAITED_WORD}match ends in $(span "$ends") at the latest ($WAITED_ENDS $ends), then 30 s, rounded up to whole minutes"
        else
            MAINT_WHY="/api/stats: no ${WAITED_WORD}match runs ($WAITED_ENDS 0), then 30 s, rounded up to a minute"
        fi
        return 0
    fi
    if ((normal_only)); then
        MAINT_MINUTES=$((WHOLE_MATCH_MINUTES + 1))
        MAINT_WHY="/api/stats gives no $WAITED_ENDS now (no answer?): a whole match, $WHOLE_MATCH_MINUTES min, then 30 s, rounded up to a minute"
        return 0
    fi
    matches=$(jq -r '.matches | numbers' <<<"$stats" 2>/dev/null || true)
    older="/api/stats has no last_match_ends_in (an srp from before it)"
    if [[ $matches == 0 ]]; then
        MAINT_MINUTES=1 MAINT_WHY="$older; \"matches\":0: no match runs, then 30 s, rounded up to a minute"
        return 0
    fi
    page=$(curl -sS --max-time 20 "$TARGET_SITE/launcher/places/en" 2>/dev/null || true)
    why=''
    while read -r cell; do
        count=$((count + 1))
        if [[ $cell =~ $re ]]; then
            ((BASH_REMATCH[1] <= most)) || most=${BASH_REMATCH[1]}
        else
            why="a match with no time left yet (still loading)"
        fi
    done < <(grep -o '<td class=e>[^<]*</td>' <<<"$page" || true)
    if [[ -z $why && ! $matches =~ ^[1-9][0-9]*$ ]]; then
        why="no match count"
    elif [[ -z $why ]] && ((count != matches)); then
        why="$count time(s) left for $matches match(es)"
    fi
    if [[ -z $why ]]; then
        MAINT_MINUTES=$((most + 1))
        MAINT_WHY="$older; the launcher page's \"Time left\": $count match(es), the last ending in <= $most min, then 30 s, rounded up to a minute"
    else
        MAINT_MINUTES=$((WHOLE_MATCH_MINUTES + 1))
        MAINT_WHY="$older, and the launcher page's \"Time left\" does not say ($why): a whole match, $WHOLE_MATCH_MINUTES min, then 30 s, rounded up to a minute"
    fi
}

plan_maintenance() {
    local answer said state seen='' _
    state=$(maintenance_state)
    case $state in planned* | down) die "the launcher page says \"$state\" before this run planned anything: a maintenance planned meanwhile (the admin page)? Nothing was swapped" ;; esac
    maintenance_minutes
    progress "4. planning the maintenance in $MAINT_MINUTES min ($MAINT_WHY)"
    end=$(($(date +%s) + MAINT_MINUTES * MINUTE))
    maint_planned=1
    answer=$(admin_request tab=maint "minutes=$MAINT_MINUTES" lang=en) || answer=000
    said=$(admin_said "$answer")
    [[ $said == planned ]] || die "the admin page did not plan the maintenance: $said"
    for _ in 1 2 3 4 5; do
        state=$(maintenance_state)
        if [[ $state == planned* ]]; then seen=${state#planned }; break; fi
        nap 2
    done
    [[ -n $seen ]] || die "$TARGET_SITE/launcher/places/en does not show the maintenance ($state)"
    progress "4. maintenance planned: the launcher says \"Maintenance in $seen min\"$( ((MAINT_MINUTES > 30)) || printf '; Play is locked'); everything is staged; the swap at $(clock "$end") UTC"
}

# Back once $TARGET_SITE/api/stats says "$WAITED":0; at $limit (a time) a
# stop, "... match(es) still running <when>: nothing was swapped".
wait_no_match() {
    local matches
    while :; do
        matches=$(matches_now)
        [[ $matches == 0 ]] && return 0
        (($(date +%s) < limit)) || die "${matches:-an unknown number of} ${WAITED_WORD}match(es) still running $1: nothing was swapped"
        progress "5. ${matches:-? (no answer from /api/stats)} ${WAITED_WORD}match(es) still running; waiting (until $(clock "$limit") UTC at most)"
        pause 0.25
    done
}
# --no-maintenance: swap_prepare runs it right before it stops srp26, so the
# stop follows a "$WAITED":0 as closely as it can (a match may have begun
# between the two checks).
match_check_before_stop() {
    if ((DRY_RUN)); then
        say "[dry run] GET $TARGET_SITE/api/stats: \"$WAITED\":0 once more right before the stop (else wait for it, within the same limit)"
    else
        wait_no_match "$match_wait min after the wait began (--match-wait), at the check before the stop"
        say "\"$WAITED\":0 once more: stopping srp26 now"
    fi
    if [[ -n $ENDING ]]; then count_ended_matches; fi
}

# $ENDING: right before the stop, the matches it ends (without results),
# said and kept in ENDED, and with --end-bot-and-private-matches of which
# kinds in ENDED_KINDS.
count_ended_matches() {
    local stats normal
    if ((DRY_RUN)); then
        say "[dry run] GET $TARGET_SITE/api/stats: the matches running now, which the stop ends without results ($ENDING)"
        return 0
    fi
    stats=$(curl -sS --max-time 20 "$TARGET_SITE/api/stats" 2>/dev/null || true)
    ENDED=$(jq -r '.matches | numbers' <<<"$stats" 2>/dev/null || true)
    if ((normal_only)); then
        normal=$(jq -r '.normal_matches | numbers' <<<"$stats" 2>/dev/null || true)
        if [[ $ENDED =~ ^[0-9]+$ && $normal =~ ^[0-9]+$ ]]; then
            ENDED_KINDS=" ($((ENDED - normal)) against bots or of private rooms, $normal normal)"
        else
            ENDED_KINDS=" (of kinds unknown: no answer from /api/stats)"
        fi
    fi
    if [[ $ENDED == 0 ]]; then
        say "$ENDING: no match is running: the stop ends none"
    else
        say "$ENDING: ${ENDED:-an unknown number of (no answer from /api/stats)} match(es) running$ENDED_KINDS: the stop ends them now, WITHOUT RESULTS"
    fi
}

# 7. The record of a live release, once it went out: the tag on the commit
# that was built, and the commit "Release revision <n>" (REVISION, the
# revision table's row, a changelog entry to word, the offered-patch list)
# on a branch, its PR merged as a merge commit. Nothing of it before the
# release went out: a stop or a rollback leaves none. What could not be done
# is said in RECORD_PROBLEMS (the run then ends with 1).
release_tag() { printf '026g-rev%s' "$1"; }
record_branch() { printf 'release/record-rev%s' "$1"; }
# The changes of what a match computes, by revision (a PR adds `next`).
SIMULATION_CHANGES=srp-026g/crates/session/src/v026g/simulation_changes.tsv
# The files the exe is built from (tools/check --exe-inputs: client-patches'
# and the crates its arena builds) changed from <a> to <b>, one a line: not
# the notes, tests and checks, nor patch_026g.py when only its REVISION line
# changed (a record's).
exe_patch_changes() { # <a> <b>
    local path specs
    specs=$(cd "$REPO" && tools/check --exe-inputs 2>/dev/null) || specs=$'srp-026g/client-patches/**\nsrp-026g/crates/**\ntools/re-kit/v026g/*.tsv'
    mapfile -t specs <<<"$specs"
    git -C "$REPO" diff --name-only "$1" "$2" -- "${specs[@]/#/:(glob)}" 2>/dev/null | while read -r path; do
        case ${path##*/} in
        *.md | *.txt | test_* | check_* | selftest_*) continue ;;
        patch_026g.py)
            git -C "$REPO" diff -U0 "$1" "$2" -- "$path" | grep -E '^[-+][^-+]' | grep -qvE '^[-+]REVISION = [0-9]+$' || continue ;;
        esac
        printf '%s\n' "${path#srp-026g/client-patches/}"
    done || true
}
RECORD_PROBLEMS=() RECORDING=0
record_problem() {
    RECORD_PROBLEMS+=("$*")
    say "  NOT DONE  $*"
}

# The merged PRs of main from the last release's tag (before the first tag:
# from the last change of REVISION on main) to <commit>, oldest first: one
# `#<n> <title>` a line, the record PRs left out. SHIPPED_SINCE: that start.
SHIPPED_SINCE=''
shipped_prs() {
    local commit=$1 sha name n best=0
    declare -A tags=()
    while read -r sha name; do
        [[ $name =~ ^refs/tags/026g-rev([0-9]+)(\^\{\})?$ ]] || continue
        n=${BASH_REMATCH[1]}
        # An annotated tag's commit is the peeled (^{}) line.
        if [[ -n ${BASH_REMATCH[2]} || -z ${tags[$n]:-} ]]; then tags[$n]=$sha; fi
    done < <(git -C "$REPO" ls-remote origin 'refs/tags/026g-rev*' 2>/dev/null || true)
    SHIPPED_SINCE=''
    for n in "${!tags[@]}"; do
        if ((n < rev && n > best)); then best=$n SHIPPED_SINCE=${tags[$n]}; fi
    done
    if [[ -z $SHIPPED_SINCE ]] || ! git -C "$REPO" cat-file -e "$SHIPPED_SINCE^{commit}" 2>/dev/null; then
        SHIPPED_SINCE=$(git -C "$REPO" log --first-parent --diff-merges=first-parent -s -1 --format=%H \
            -G '^REVISION = ' "$commit" -- srp-026g/client-patches/patch_026g.py 2>/dev/null || true)
    fi
    # A merge commit "Merge pull request #<n> from <branch>", its title the
    # body's first line; a squash merge is one commit "<title> (#<n>)".
    git -C "$REPO" log --first-parent --format='%P%x1f%s%x1f%b%x1e' "${SHIPPED_SINCE:+$SHIPPED_SINCE..}$commit" |
        awk 'BEGIN { RS = "\036"; FS = "\037" }
            {
                parents = $1; sub(/^\n+/, "", parents)
                subject = $2
                if (parents !~ / /) {
                    if (subject !~ / \(#[0-9]+\)$/ || subject ~ /^Release revision [0-9]+ \(#/) next
                    n = subject; sub(/.* \(#/, "", n); sub(/\)$/, "", n)
                    sub(/ \(#[0-9]+\)$/, "", subject)
                    print "#" n " " subject
                    next
                }
                if (subject !~ /^Merge pull request #[0-9]+ from [^ ]+/) next
                n = subject; sub(/^Merge pull request #/, "", n); sub(/ .*/, "", n)
                from = subject; sub(/^Merge pull request #[0-9]+ from /, "", from); sub(/ .*/, "", from)
                if (from ~ /\/release\/record-rev[0-9]+$/) next
                title = $3; sub(/^\n+/, "", title); sub(/\n.*/, "", title)
                if (title == "") title = from
                print "#" n " " title
            }' | tac
}

# The row of the revision table (client-patches/README.md) of this release.
readme_row() { # <shipped: lines>
    local shipped='' line content
    while IFS= read -r line; do
        [[ -n $line ]] || continue
        shipped+="${shipped:+; }${line//|/\\|}"
    done <<<"$1"
    if [[ -n ${published:-} ]]; then
        content="Its content: \`${resources##*/}\` ($(size_of "$resources") bytes, sha256 \`$(sha256_of "$resources")\`)"
    else
        content="No content patch of its own"
    fi
    # shellcheck disable=SC2016 # the backticks are Markdown
    printf '| Revision %s | Released %s UTC (tag `%s`, `main` %s). Shipped: %s. Without a server sha256 `%s`, with `--server=%s` `%s`, the arena (`.srpx`) `%s`. The ZIP: %s bytes, sha256 `%s`; the server data: sha256 `%s`. %s |\n' \
        "$rev" "$(date -u -d "@$released_at" '+%Y-%m-%d %H:%M')" "$(release_tag "$rev")" "${main_commit:0:7}" \
        "${shipped:-nothing merged since the release before}" "$EXE_WITHOUT" "$SKHID_GAME_SERVER" "$EXE_WITH" "$EXE_ARENA" \
        "$ZIP_SIZE" "$ZIP_SHA" "$DATA_SHA" "$content"
}

# The record's files in the worktree <wt>: REVISION, the table's row, the
# changelog's entry, the list. False when one cannot be written.
record_files() { # <wt> <shipped>
    local wt=$1 shipped=$2 file line stub
    file=$wt/srp-026g/client-patches/patch_026g.py
    sed -i "s/^REVISION = [0-9][0-9]*\$/REVISION = $rev/" "$file" &&
        [[ $(sed -n 's/^REVISION = \([0-9][0-9]*\)$/\1/p' "$file") == "$rev" ]] || {
        record_problem "REVISION = $rev could not be written in patch_026g.py"
        return 1
    }
    # A change of what a match computes: this revision for its `next`.
    file=$wt/$SIMULATION_CHANGES
    if [[ -n $SIM_NEXT ]]; then
        if ! { sed -i "s/^next\t/$rev\t/" "$file" 2>/dev/null && ! grep -q $'^next\t' "$file" && grep -q "^$rev"$'\t' "$file"; }; then
            record_problem "revision $rev could not be written for \`next\` in $SIMULATION_CHANGES (the next release's server would take its own revision for it)"
            return 1
        fi
    fi
    file=$wt/srp-026g/client-patches/README.md
    if [[ -f $file ]]; then
        ROW=$(readme_row "$shipped") awk '{ line[NR] = $0 }
            /^\| Revision [0-9]+ \|/ { if ($3 + 0 >= best) { best = $3 + 0; at = NR } }
            END {
                for (i = 1; i <= NR; i++) { print line[i]; if (i == at) print ENVIRON["ROW"] }
                if (!at) print ENVIRON["ROW"]
            }' "$file" >"$file.new" && mv "$file.new" "$file"
    else
        record_problem "no srp-026g/client-patches/README.md: the revision table's row is not written"
    fi
    file=$wt/CHANGELOG-SKHID-026G.md
    stub="## $(LC_ALL=C date -u -d "@$released_at" '+%-d %b, %H:%M') — TODO: the owner's words (update required)"$'\n\n'
    stub+="<!-- Revision $rev ($(release_tag "$rev")), released $(date -u -d "@$released_at" '+%Y-%m-%d %H:%M') UTC. To be worded for players; what it shipped: -->"$'\n\n'
    while IFS= read -r line; do
        [[ -z $line ]] || stub+="- TODO: $line"$'\n'
    done <<<"$shipped"
    [[ -n $shipped ]] || stub+="- TODO: nothing was merged since the release before (the server and the ZIP as they were, a new revision)"$'\n'
    [[ -f $file ]] || printf '# Skhid 0.26g — what changed\n\n---\n' >"$file"
    STUB=$stub awk '{ print } $0 == "---" && !done { print ""; printf "%s", ENVIRON["STUB"]; done = 1 }
        END { if (!done) { print ""; printf "%s", ENVIRON["STUB"] } }' "$file" >"$file.new" && mv "$file.new" "$file"
    mkdir -p "$wt/release"
    LIST_RECORDED=0
    if ! cmp -s "$PATCH_LIST" "$wt/release/patches.tsv"; then
        cp "$PATCH_LIST" "$wt/release/patches.tsv"
        LIST_RECORDED=1
    fi
    # The item tables of the server data the release ships: only where an
    # item changed (the record carries no table otherwise). Step 2 made them
    # once; a failure here leaves them out of the record, not the record.
    if ! ITEM_TABLES_REPORT=$("$ITEM_TABLES" "$data" --dir "$wt/$ITEM_TABLES_DIR" 2>&1); then
        record_problem "the item tables: $(tail -n 3 <<<"$ITEM_TABLES_REPORT" | tr '\n' ' ')— the record goes without them; by hand, on a branch of main: $(q "$ITEM_TABLES") $(q "$data") --dir $ITEM_TABLES_DIR, then a PR of what it wrote"
        ITEM_TABLES_REPORT=''
        git -C "$wt" checkout --quiet -- "$ITEM_TABLES_DIR" 2>/dev/null || true
        git -C "$wt" clean --quiet -fd -- "$ITEM_TABLES_DIR" 2>/dev/null || true
    fi
    # The site's pages the preflight rebuilt, as the server has them now.
    if [[ -n $site_tree ]]; then
        for page in "${SITE_PAGES[@]}"; do
            if ! { rm -rf "${wt:?}/$page" && cp -a "$site_tree/$page" "$wt/$page"; }; then
                record_problem "the rebuilt $page could not be copied into the record"
                return 1
            fi
        done
    fi
}

# The lines of the item tables' changes the record's message shows.
ITEM_TABLES_SHOWN=${SKHID_TEST_ITEM_TABLES_SHOWN:-50}
record_release() {
    local tag branch wt shipped url answer line lines
    tag=$(release_tag "$rev") branch=$(record_branch "$rev") wt=$work/record
    progress "7. the record: tag $tag on $(git -C "$REPO" log -1 --format=%h "$main_commit"), the commit \"Release revision $rev\" on main"
    EXE_WITH=$(awk '$2 == "with-server" { print $1 }' "$work/zip/exe.sha256" 2>/dev/null || true)
    EXE_WITHOUT=$(awk '$2 == "without-server" { print $1 }' "$work/zip/exe.sha256" 2>/dev/null || true)
    EXE_ARENA=$(awk '$2 == "arena" { print $1 }' "$work/zip/exe.sha256" 2>/dev/null || true)
    EXE_WITH=${EXE_WITH:-unknown} EXE_WITHOUT=${EXE_WITHOUT:-unknown} EXE_ARENA=${EXE_ARENA:-unknown}
    shipped=$(shipped_prs "$main_commit")
    say "  shipped (merged PRs since ${SHIPPED_SINCE:0:7}): $(if [[ -n $shipped ]]; then tr '\n' ';' <<<"$shipped" | sed 's/;$//; s/;/; /g'; else printf 'none'; fi)"
    # The tag, on the commit that was built.
    {
        say "Revision $rev, released $(date -u -d "@$released_at" '+%Y-%m-%d %H:%M:%S') UTC"
        say
        say "The players' ZIP, $ZIP_NAME: $ZIP_SIZE bytes, sha256 $ZIP_SHA"
        say "The server data, $DATA_NAME: sha256 $DATA_SHA"
        say "The torrent, skhid-rev$rev.torrent (in the ZIP): info hash (btmh) 1220${TORRENT_SHA:-unknown}"
        say "The exe: sha256 $EXE_WITH (--server=$SKHID_GAME_SERVER), $EXE_WITHOUT without a server; its arena (.srpx) $EXE_ARENA"
        if [[ -n ${published:-} ]]; then say "Its content: ${resources##*/}, sha256 $(sha256_of "$resources")"; fi
        say
        say "Built from this commit with patch revision $rev (release/build-zip --revision $rev);"
        say "patch_026g.py here says REVISION $main_rev, the release before."
        if ((no_selftest)); then
            say
            say "Shipped WITHOUT the exe patches' self-test (release.sh --no-selftest)."
        fi
    } >"$work/tag.msg"
    if ! git -C "$REPO" tag -a "$tag" "$main_commit" -F "$work/tag.msg" 2>"$work/tag.log"; then
        record_problem "the tag $tag: $(tr '\n' ' ' <"$work/tag.log")— by hand: git -C $(q "$REPO") tag -a $tag $main_commit -F $(q "$work/tag.msg") && git -C $(q "$REPO") push origin refs/tags/$tag"
    elif git -C "$REPO" push --quiet origin "refs/tags/$tag" 2>>"$work/tag.log"; then
        say "  done     tag $tag on ${main_commit:0:7}, pushed"
    else
        # The tag is made here: only its push is left.
        record_problem "the push of the tag $tag: $(tr '\n' ' ' <"$work/tag.log")— by hand: git -C $(q "$REPO") push origin refs/tags/$tag"
    fi
    # The commit, on a branch from the commit that was built, and its PR.
    if ! git -C "$REPO" worktree add --quiet --detach "$wt" "$main_commit" 2>"$work/record.log"; then
        record_problem "the record's worktree: $(tr '\n' ' ' <"$work/record.log")"
        return 0
    fi
    record_files "$wt" "$shipped" || { git -C "$REPO" worktree remove --force "$wt"; return 0; }
    {
        say "Release revision $rev"
        say
        say "Released $(date -u -d "@$released_at" '+%Y-%m-%d %H:%M') UTC by release/release.sh from main ${main_commit:0:7} (tag $tag):"
        say "REVISION $rev in patch_026g.py, its row in the revision table of"
        if ((LIST_RECORDED)); then
            say "srp-026g/client-patches/README.md, a changelog entry for the owner to word,"
            say "the offered-patch list (release/patches.tsv) as the server offers it now."
        else
            say "srp-026g/client-patches/README.md, a changelog entry for the owner to word."
        fi
        if [[ -n $site_tree ]]; then
            say
            say "The Maps tab and the calculator (srp-026g/servers/web-server/maps/ and"
            say "damage/) rebuilt from the offered patches by release/build-site, as the"
            say "server has them now."
        fi
        if grep -q ' change(s)$' <<<"$ITEM_TABLES_REPORT"; then
            say
            say "The item tables ($ITEM_TABLES_DIR/) of the server data it ships:"
            # The message is the PR's body too (at most 65536 characters).
            head -n "$ITEM_TABLES_SHOWN" <<<"$ITEM_TABLES_REPORT"
            lines=$(grep -c . <<<"$ITEM_TABLES_REPORT")
            if ((lines > ITEM_TABLES_SHOWN)); then
                say "  ... and $((lines - ITEM_TABLES_SHOWN)) more lines: git diff shows them all"
            fi
        fi
        if [[ -n $SIM_NEXT ]]; then
            say
            say "It changes what a match computes ($SIM_NEXT): $rev in place of"
            say "\`next\` in $SIMULATION_CHANGES; recordings of games before"
            say "revision $rev are no longer given (the player is told why)."
        fi
        if ((no_selftest)); then
            say
            say "Shipped WITHOUT the exe patches' self-test (release.sh --no-selftest)."
        fi
        say
        say "Shipped:"
        if [[ -n $shipped ]]; then while IFS= read -r line; do say "- $line"; done <<<"$shipped"; else say "- nothing merged since the release before"; fi
        say
        say "The ZIP: sha256 $ZIP_SHA; the server data: sha256 $DATA_SHA."
    } >"$work/record.msg"
    if ! { git -C "$wt" add -A && git -C "$wt" commit --quiet -F "$work/record.msg"; } >>"$work/record.log" 2>&1; then
        record_problem "the record's commit: $(tail -n 3 "$work/record.log" | tr '\n' ' ')"
    elif ! git -C "$wt" push --quiet origin "HEAD:refs/heads/$branch" >>"$work/record.log" 2>&1; then
        record_problem "the push of $branch: $(tail -n 3 "$work/record.log" | tr '\n' ' ')— the commit is $(git -C "$wt" rev-parse HEAD) (in $REPO); by hand: git -C $(q "$REPO") push origin $(git -C "$wt" rev-parse HEAD):refs/heads/$branch && gh pr create --base main --head $branch --title $(q "Release revision $rev") --body-file $(q "$work/record.msg") && gh pr merge $branch --merge"
    else
        say "  done     the commit \"Release revision $rev\" ($(git -C "$wt" log -1 --format=%h)) on $branch, pushed"
        if ! answer=$(cd "$wt" && gh pr create --base main --head "$branch" --title "Release revision $rev" --body-file "$work/record.msg" 2>&1); then
            record_problem "the record's PR: gh pr create: $(tail -n 2 <<<"$answer" | tr '\n' ' ')— open it by hand: $branch to main"
        else
            url=$(grep -Eo 'https?://[^ ]+' <<<"$answer" | tail -n 1)
            say "  done     the PR: ${url:-$answer}"
            if answer=$(cd "$wt" && gh pr merge "${url:-$branch}" --merge 2>&1); then
                say "  done     the PR merged (a merge commit): main has REVISION $rev"
            else
                record_problem "the record's PR ${url:-$branch} is OPEN, NOT MERGED: gh could not merge it ($(tail -n 2 <<<"$answer" | tr '\n' ' ')): merge it (a merge commit) before the next release"
            fi
        fi
    fi
    git -C "$REPO" worktree remove --force "$wt" 2>/dev/null || true
}

# A stop during staging: the row upload-patch added goes from the list (no
# server offered the patch). The file stays on the patches server, unlisted
# (no player is offered it): the next run with the same --resources takes it
# as it is, without uploading it again; one with other bytes replaces it
# (REPLACE_UNOFFERED: never listed, never offered).
REPLACE_UNOFFERED=0
unlist_patch() {
    local name=$1
    if awk -F '\t' -v n="$name" '$1 != n' "$PATCH_LIST" >"$PATCH_LIST.new" && mv "$PATCH_LIST.new" "$PATCH_LIST"; then
        say "$name: its row is out of $PATCH_LIST again (stopped during staging, never offered)"
    else
        say "$name: its row is NOT out of $PATCH_LIST: take it out by hand before the next run with --resources"
    fi
    say "$name: the file stays on $PATCHES_LABEL, unlisted (never offered): a run with the same --resources takes it as it is, one with other bytes replaces it"
}

# What a stop does, by phase.
on_exit() {
    local status=$?
    set +e
    # The cleanup must finish: a second Ctrl-C, a closed terminal (HUP to
    # the whole group) or the death of the release.log copy must not cut it
    # short (a maintenance left planned would put the server down with
    # nothing swapped).
    trap 'printf "release.sh: cleaning up, wait\n" >&2' INT TERM HUP
    trap '' PIPE
    if [[ -n $LOG_PID ]] && ! kill -0 "$LOG_PID" 2>/dev/null; then exec 1>&8 2>&9; fi
    if [[ -n $NAP_PID ]]; then kill "$NAP_PID" 2>/dev/null; fi
    # The background parts still running (the self-test, the site's pages,
    # ZIP, server data, image, uploads to the host): each whole process group, before
    # their worktrees go and before anything is put back (no upload writes
    # on into the release folder once its staged files are removed).
    jobs_stop
    case $phase in
    planned)
        say
        say "STOPPED before the swap; putting the $TARGET server back as it was:"
        swap_failed
        if [[ -z $SWAP_STATE ]]; then stage_abandon; fi
        if ((image_tagged)); then
            if on_target "docker tag $(q "$RUN_IMAGE") $IMAGE && docker rmi $BEFORE_TAG >/dev/null"; then
                say "image: $IMAGE is the running one again ($RUN_IMAGE)"
            else
                say "image: NOT put back: docker tag $RUN_IMAGE $IMAGE"
            fi
        fi
        if ((maint_planned)); then cancel_maintenance; fi
        if [[ -n $resources && -n ${published:-} ]] && ((!past_staging)); then
            # During staging no server offered it: its row goes; the file
            # stays, unlisted (unlist_patch).
            unlist_patch "${resources##*/}"
        elif [[ -n $resources && -n ${published:-} ]]; then
            say "${resources##*/} stays published on $PATCHES_LABEL, with its row in $PATCH_LIST (patches are never deleted); the server does not offer it yet. Next time: no --resources."
        fi
        ;;
    swapping) swap_failed ;;
    finished)
        if ((RECORDING)); then
            say
            say "RELEASED, BUT THE RECORD IS NOT COMPLETE: stopped during step 7 (players have revision $rev). On origin, see what is there of the tag $(release_tag "$rev"), the branch $(record_branch "$rev") and its PR, and finish the record by hand (the PR merged as a merge commit) before the next release."
        fi
        ;;
    esac
    case $phase in
    planned | swapping | finished) save_release_log "$work/release.log" ;;
    esac
    lock_drop
    # (killed while it was being made: gone by hand, and pruned)
    if [[ -d $work/selftest-src ]] && ! git -C "$REPO" worktree remove --force "$work/selftest-src" 2>/dev/null; then
        rm -rf "$work/selftest-src"
        git -C "$REPO" worktree prune 2>/dev/null
    fi
    if [[ -d $work/zip/src ]]; then git -C "$REPO" worktree remove --force "$work/zip/src" 2>/dev/null; fi
    if [[ -d $work/record ]]; then git -C "$REPO" worktree remove --force "$work/record" 2>/dev/null; fi
    if [[ -d $work/site ]]; then git -C "$REPO" worktree remove --force "$work/site" 2>/dev/null; fi
    exit "$status"
}
trap on_exit EXIT
trap 'die "interrupted"' INT TERM HUP

# 1. Preflight.
problems=()
problem() {
    problems+=("$*")
    say "  MISSING  $*"
}
okay() { say "  ok       $*"; }
ssh_check() { ssh -o BatchMode=yes -o ConnectTimeout=20 "$@" </dev/null >/dev/null 2>&1; }
free_mb() { df -Pk "$1" | awk 'NR == 2 { print int($4 / 1024) }'; }

progress "1. preflight (nothing players see)"
# The commit to build, first: its self-test and the site's pages run in the
# background from here on, beside every check below.
main_rev='' main_commit='' live_rev=unknown rev='' SERVED_ZIPS=''
if git -C "$REPO" fetch --quiet origin "$ref:refs/remotes/origin/$ref" 2>"$work/fetch.log"; then
    main_commit=$(git -C "$REPO" rev-parse "origin/$ref")
    ((no_selftest)) || selftest_start "$main_commit"
else
    problem "git fetch origin $ref failed ($(tr '\n' ' ' <"$work/fetch.log"))"
fi
# The site's pages built from the game (the Maps tab, the calculator, the
# skills, and the wiki's weapons and icons the calculator's build makes): each
# from exactly the patches the release offers (with --resources, that one
# too), so neither shows stale data. Built from others on main (a release
# with new content always is): rebuilt in the background from here on
# (release/build-site, in a worktree of the commit: site_start), nothing
# players see; the server's source carries them (so the server code is
# built; its image waits for them) and the record commits them. A ref
# without them has nothing to build.
SITE_PAGES=(srp-026g/servers/web-server/maps srp-026g/servers/web-server/damage srp-026g/servers/web-server/skills
    srp-026g/servers/web-server/wiki)
if ((!test_server)) && [[ -n $main_commit ]]; then
    site_with=''
    if [[ -n $resources && -f $resources ]]; then site_with=$resources; fi
    site_want=$(site_wants "$site_with")
    for page in "the Maps tab:maps" "the calculator:damage" "the skills:skills"; do
        IFS=: read -r what dir <<<"$page"
        built=srp-026g/servers/web-server/$dir/built-from.tsv
        if ! git -C "$REPO" cat-file -e "$main_commit:$built" 2>/dev/null; then
            say "  note     no $built on $ref: nothing to build"
        elif [[ $(built_from <(git -C "$REPO" show "$main_commit:$built")) == "$site_want" ]]; then
            okay "$what: built from the patches this release offers"
        else
            say "  note     $what ($built on $ref) was built from other patches than this release offers: the release rebuilds it"
            site_stale=1
        fi
    done
    if ((site_stale)) && [[ $server_code == no ]]; then
        problem "the Maps tab and the calculator are rebuilt by this release, and --server-code no builds no server code: the site would go on showing the old ones (leave --server-code out)"
    elif ((site_stale)); then
        site_start
    fi
fi
[[ -z $main_commit ]] || bakes_start
jump_ok=0 target_ok=0 patches_ok=0
if ssh_check "$SKHID_JUMP" true; then jump_ok=1; okay "ssh to the jump host ($SKHID_JUMP)"; else problem "ssh to the jump host ($SKHID_JUMP) fails (ssh -o BatchMode=yes $SKHID_JUMP true)"; fi
if [[ -n $TARGET_VIA && $TARGET_VIA != "$SKHID_JUMP" ]]; then
    if ssh_check "$TARGET_VIA" true; then okay "ssh to $TARGET_VIA"; else problem "ssh to $TARGET_VIA (the way to the $TARGET host) fails"; fi
fi
if [[ -n $TARGET_VIA ]]; then
    ssh_check "$TARGET_VIA" "ssh -o BatchMode=yes -o ConnectTimeout=20 $(q "$TARGET_SSH") true" && target_ok=1
else
    ssh_check "$TARGET_SSH" true && target_ok=1
fi
if ((target_ok)); then okay "ssh to the $TARGET host ($TARGET_SSH${TARGET_VIA:+ through $TARGET_VIA})"; else problem "ssh to the $TARGET host ($TARGET_SSH${TARGET_VIA:+ through $TARGET_VIA}) fails"; fi
if ssh_check "$PATCHES_SSH" true; then patches_ok=1; okay "ssh to $PATCHES_LABEL"; else problem "ssh to $PATCHES_LABEL fails"; fi
if ((jump_ok)); then
    owner=$(lock_owner || echo "unknown (the lock could not be read)")
    if [[ -z $owner ]]; then okay "no other release to the $TARGET server is running (the lock on the jump host is free)"; else problem "a release to the $TARGET server holds the lock on the jump host: $owner. Gone? ssh $SKHID_JUMP rm -r $(lock_path)"; fi
fi
if command -v nix >/dev/null; then okay "nix"; else problem "nix is not installed here (the ZIP and srp-game-data are built with it)"; fi
command -v python3 >/dev/null || command -v nix >/dev/null || problem "python3 (or nix to get it)"
launcher=$SKHID_GAME/binaries/x86/survarium_launcher.exe
[[ -f $launcher ]] || launcher=$SKHID_GAME/game/binaries/x86/survarium_launcher.exe
if [[ ! -d $SKHID_GAME ]]; then
    problem "SKHID_GAME: $SKHID_GAME is not a folder (the original 0.26g install)"
elif [[ ! -f $launcher ]]; then
    problem "SKHID_GAME: no binaries/x86/survarium_launcher.exe in $SKHID_GAME or its game folder (make_client_026g.py builds the players' launcher from it)"
elif launcher_sha=$(sha256_of "$launcher"); [[ $launcher_sha != "$LAUNCHER_SHA" ]]; then
    problem "SKHID_GAME: $launcher has sha256 $launcher_sha, not the original 0.26g launcher's ($LAUNCHER_SHA)"
else
    okay "SKHID_GAME: $SKHID_GAME, with the original launcher"
fi
if [[ -f $SKHID_STOCK_DB ]]; then
    stock=$(cached_sha256 "$SKHID_STOCK_DB")
    if [[ $stock == "$STOCK_SHA" ]]; then okay "SKHID_STOCK_DB: the stock resources.db (sha256 ${STOCK_SHA:0:12}…)"; else problem "SKHID_STOCK_DB: $SKHID_STOCK_DB has sha256 $stock, not the stock 0.26g one ($STOCK_SHA)"; fi
else
    problem "SKHID_STOCK_DB: $SKHID_STOCK_DB: no such file (the stock 0.26g resources.db)"
fi
# The torrent's signing key (build-torrent signs every torrent with it; its
# public key in the commit to build: below).
signing_hex=''
if [[ -f $signing && $(stat -c %a "$signing") == 600 ]]; then
    okay "the signing key: there, mode 600"
    signing_hex=$(public_hex "$(openssl_program)" "$signing" 2>/dev/null) || signing_hex=''
    [[ $signing_hex =~ ^[0-9a-f]{64}$ ]] || { problem "the signing key $signing: openssl reads no Ed25519 key in it"; signing_hex=''; }
else
    problem "the signing key $signing: missing or not mode 600 (release/make-signing-key$([[ $signing_which == test ]] && printf ' --test'), once)"
fi
need=${SKHID_MIN_FREE_MB:-4096}
have=$(free_mb "$work")
if ((have >= need)); then okay "free here: $have MB in ${work%/*}"; else problem "free here: $have MB in ${work%/*}, $need wanted (SKHID_MIN_FREE_MB)"; fi
if bin=$(game_data_bin 2>"$work/game-data-build.log"); then okay "srp-game-data: $bin"; else bin=''; problem "srp-game-data does not build (log: $work/game-data-build.log)"; fi

# The revision of this release: the target exe's + 1 (or --revision), built
# so (build-zip --revision); main's REVISION is the last release's, which
# the record of this one sets (live only).
if [[ -n $main_commit ]]; then
    main_rev=$(revision_at "$REPO" "$main_commit")
    # The commit's public key is the one its updater is built with: the
    # signing key must be its pair, or every player refuses the torrent.
    if ! committed=$(git -C "$REPO" show "$main_commit:$signing_pub" 2>/dev/null); then
        problem "$signing_pub: not in the commit to build (release/make-signing-key$([[ $signing_which == test ]] && printf ' --test') writes it: commit it)"
    elif [[ -z $signing_hex ]]; then
        say "  note     $signing_pub: in the commit to build (the signing key is not read: above)"
    elif [[ $(tr -d '[:space:]' <<<"$committed") == "$signing_hex" ]]; then
        okay "$signing_pub: in the commit to build, the signing key's public key"
    else
        problem "$signing_pub of the commit to build is not the public key of $signing: the torrent would be refused by the updater built with it"
    fi
    if is_revision "${main_rev:-x}"; then okay "origin/$ref: $(git -C "$REPO" log -1 --format='%h %s' "$main_commit"), REVISION $main_rev (the last release's)"; else problem "no REVISION in patch_026g.py of origin/$ref"; main_rev=''; fi
    # The site serves the committed Skhid-get.bat: it must be what its pins and body make.
    if git -C "$REPO" cat-file -e "$main_commit:$BOOTSTRAP_SCRIPT" 2>/dev/null; then
        mkdir -p "$work/get"
        for f in "$BOOTSTRAP_TORRENT" "$BOOTSTRAP_LIST" release/bootstrap.ps1 "$BOOTSTRAP_SCRIPT"; do
            git -C "$REPO" show "$main_commit:$f" >"$work/get/${f##*/}" 2>/dev/null || true
        done
        if python -I "$here/build_torrent.py" bootstrap --torrent "$work/get/${BOOTSTRAP_TORRENT##*/}" \
            --list "$work/get/${BOOTSTRAP_LIST##*/}" --body "$work/get/bootstrap.ps1" --out "$work/get/made.bat" >/dev/null 2>&1 &&
            cmp -s "$work/get/made.bat" "$work/get/${BOOTSTRAP_SCRIPT##*/}"; then
            okay "$BOOTSTRAP_SCRIPT: what $BOOTSTRAP_TORRENT, $BOOTSTRAP_LIST and release/bootstrap.ps1 make"
        else
            problem "$BOOTSTRAP_SCRIPT of the commit to build is not what its pins and release/bootstrap.ps1 make: release/build-bootstrap (or add-mirror) again, and commit it"
        fi
    fi
fi
if (fetch_site_zip "$TARGET_SITE" "$work/live.zip") 2>"$work/live-zip.log"; then
    live_rev=$(zip_revision "$work/live.zip" "$work/live.exe")
    if [[ $live_rev == unknown ]]; then
        problem "the exe in $TARGET_SITE/download says no revision this script can read"
    elif [[ -n $revision_arg ]] && ((revision_arg <= live_rev && !test_server)); then
        problem "--revision $revision_arg is not above the live exe's $live_rev: a release's revision is above it (without --revision: $((live_rev + 1)))"
    elif ((live_rev >= 255)) && [[ -z $revision_arg ]]; then
        problem "the $TARGET exe is revision 255, the last one a byte holds"
    else
        rev=${revision_arg:-$((live_rev + 1))}
        if [[ -n $revision_arg ]] && ((rev <= live_rev)); then
            okay "the test exe is revision $live_rev; this release --revision $rev (not above it: fine for the test environment)"
        else
            okay "the $TARGET exe is revision $live_rev: this release is revision $rev$([[ -n $revision_arg ]] && printf ' (--revision)')"
        fi
    fi
else
    problem "$(cat "$work/live-zip.log")"
fi
if [[ -n $rev && -n $main_rev ]]; then
    if ((rev < main_rev)); then
        problem "revision $rev is below REVISION $main_rev of $ref, the last release's (patch_026g.py builds none below it): --revision $((main_rev + 1))"
    elif ((!test_server && main_rev >= rev)); then
        problem "main's REVISION $main_rev says revision $main_rev went out already, and the live exe says $live_rev (rolled back since?): a revision once released is never used again: --revision $((main_rev + 1))"
    elif ((!test_server && main_rev < live_rev)); then
        problem "main's REVISION $main_rev is below the live exe's $live_rev: the record of revision $live_rev is not on main (its PR still open? the end of that release's log says what was not done): merge it, or finish it by hand, first"
    fi
fi
# The record of a live release: its tag and branch free, gh signed in.
if ((!test_server)) && [[ -n $rev && -n $main_commit ]]; then
    taken=$(git -C "$REPO" ls-remote origin "refs/tags/$(release_tag "$rev")" "refs/heads/$(record_branch "$rev")" 2>"$work/ls-remote.log") ||
        taken="(git ls-remote origin failed: $(tr '\n' ' ' <"$work/ls-remote.log"))"
    if [[ -n $taken ]]; then
        problem "the record of revision $rev is on origin already: $(awk '{ print $NF }' <<<"$taken" | tr '\n' ' ')— released before? --revision $((rev + 1))"
    elif git -C "$REPO" rev-parse -q --verify "refs/tags/$(release_tag "$rev")" >/dev/null; then
        problem "a tag $(release_tag "$rev") is in $REPO, not on origin (left by a run?): git -C $REPO tag -d $(release_tag "$rev")"
    else
        okay "the record: tag $(release_tag "$rev") and branch $(record_branch "$rev") are free on origin"
    fi
    if ! git -C "$REPO" var GIT_COMMITTER_IDENT >/dev/null 2>&1; then
        problem "git in $REPO has no user.name and user.email: the record's tag and commit are made as the git user (git config user.name/user.email)"
    fi
    if ! command -v gh >/dev/null; then
        problem "gh is not installed here: the record of a release is a PR it opens and merges"
    elif ! (cd "$REPO" && gh auth status) >"$work/gh-auth.log" 2>&1; then
        problem "gh is not signed in (gh auth status): the record of a release is a PR it opens and merges"
    else
        okay "gh is signed in (the record's PR)"
    fi
fi

# The offered patches: the list, each on the patches server and at every
# URL of its row; and the game's archive, at each URL of its row by its
# first bytes (the 2.9 GB are downloaded whole by release/add-mirror only).
# Each URL that gives its file is written down (URLS_CHECKED_LOG, lib.sh
# check_file_urls): step 2's build-server-db does not ask those again
# (--urls-checked), only the new patch's. All at once (urls_at_once).
jobs_poll
URLS_CHECKED=$work/urls-checked URLS_CHECKED_LOG=$work/urls-checked
: >"$URLS_CHECKED_LOG"
# Every row's URLs (check_file_urls), 8 rows at a time, and beside them the
# sizes and sha256 of the listed files on the patches server (every file read
# there: a minute or more), instead of one after the other: in $work/urls/,
# the server's answer in `there`, each row's lines in <n>.out and its result
# in <n>.res (`<status> <URLs giving it> <the problem>`), the game's archive's
# as row `game`. In a subshell, so that its `wait -n` waits for its own.
urls_at_once() {
    rm -rf "$work/urls"
    mkdir -p "$work/urls"
    (
        names=$(cut -d' ' -f1 <<<"$LIST" | tr '\n' ' ')
        if [[ -n $names ]]; then
            { on_patches "cd $(q "$PATCHES_DIR") && for f in $names; do if test -f \"\$f\"; then echo \"\$f \$(stat -c %s \"\$f\") \$(sha256sum < \"\$f\" | cut -d' ' -f1)\"; else echo \"\$f missing\"; fi; done" || echo "unreadable"; } >"$work/urls/there" &
        fi
        n=0 running=0
        while read -r row name sha size urls; do
            [[ -n $name ]] || continue
            case $row in
            game) how=quick needed='' ;;
            # The base of this release's own revision is on Dropbox alone until
            # release/retire-patches (step 9) puts it on the patches server.
            base) how='' needed=$( ((BASE_REV == ${rev:-0})) || printf '%s' "$PATCHES_URL/$name") ;;
            *) n=$((n + 1)) row=$n how='' needed=$PATCHES_URL/$name ;;
            esac
            {
                if check_file_urls "$name" "$sha" "$size" "$urls" "$work" "$how" "$needed"; then
                    echo "0 $URLS_GOOD" >"$work/urls/$row.res"
                else
                    echo "1 $URLS_GOOD $URL_PROBLEM" >"$work/urls/$row.res"
                fi
            } >"$work/urls/$row.out" 2>&1 &
            running=$((running + 1))
            if ((running >= 8)); then
                wait -n || true
                running=$((running - 1))
            fi
        done < <(awk 'NF { print "row " $0 }' <<<"$LIST"; if [[ -n $GAME_ROW ]]; then printf 'game %s\n' "$GAME_ROW"; fi
            if [[ -n $BASE_ROW ]]; then printf 'base %s\n' "$BASE_ROW"; fi)
        wait
    )
}
published=''
listed=$(grep -c . <<<"$LIST" || true)
if ((patches_ok)); then urls_at_once; fi
if ((patches_ok && listed)); then
    there=$(cat "$work/urls/there" 2>/dev/null || echo "unreadable")
    bad=0 urls_checked=0 n=0
    while read -r name sha size urls; do
        [[ -n $name ]] || continue
        n=$((n + 1))
        if ! grep -qx "$name $size $sha" <<<"$there"; then
            bad=1
            problem "$PATCH_LIST: $name ($size bytes, sha256 ${sha:0:12}…) is not so on $PATCHES_LABEL: $(grep "^$name " <<<"$there" || echo "$there")"
            continue
        fi
        cat "$work/urls/$n.out"
        read -r status good why <"$work/urls/$n.res" || status=1 good=0 why="not checked (no result; $work/urls/$n.out)"
        if [[ $status == 0 ]]; then
            urls_checked=$((urls_checked + good))
        else
            bad=1
            problem "$PATCH_LIST: $name: $why"
        fi
    done <<<"$LIST"
    ((bad)) || okay "the offered-patch list: $listed patch(es), each on $PATCHES_LABEL with its sha256, and its $urls_checked URL(s) giving it"
elif ((patches_ok)); then
    okay "the offered-patch list ($PATCH_LIST) is empty"
fi
# The game's archive: one URL that fails is a warning, none that works a
# problem.
if ((patches_ok)) && [[ -n $GAME_ROW ]]; then
    read -r name _ <<<"$GAME_ROW"
    cat "$work/urls/game.out"
    read -r status good why <"$work/urls/game.res" || status=1 good=0 why="not checked (no result; $work/urls/game.out)"
    if [[ $status == 0 ]]; then
        okay "the game's archive ($name): $good URL(s) giving it, by its first bytes"
    else
        problem "$GAME_LIST: $name: $why"
    fi
fi
# The base (release/base.tsv): the players' resources.db, which a new player
# downloads; the patches server's URL must give it (the server data is built
# of it), whole once and by its first bytes after.
if ((patches_ok)) && [[ -n $BASE_ROW ]]; then
    read -r name _ <<<"$BASE_ROW"
    cat "$work/urls/base.out"
    read -r status good why <"$work/urls/base.res" || status=1 good=0 why="not checked (no result; $work/urls/base.out)"
    if [[ $status == 0 ]]; then
        okay "the base ($name, revision $BASE_REV): $good URL(s) giving it; the offered patches go over it"
    else
        problem "$BASE_LIST: $name: $why"
    fi
    if [[ -n $rev ]] && ((BASE_REV > rev)); then
        problem "$BASE_LIST: the base holds revision $BASE_REV, above this release's $rev"
    fi
    # A base of this release's own revision (build-base --revision) is its content: a folder not
    # made the base yet still has every file of it (and the files the base leaves out), so its game
    # runs as the base's would. A base of an earlier revision needs this release's patch over it.
    if [[ -z $LIST && -z $resources ]] && { [[ -z $rev ]] || ((BASE_REV < rev)); }; then
        problem "$PATCH_LIST offers no patch over the base and this release brings none (--resources): a base's exe requires a patch over it (a folder that was not made the base has none, and its game stops)"
    fi
    if [[ -n $rev && -n $resources ]] && ((BASE_REV == rev)); then
        problem "$BASE_LIST: the base holds this release's revision $rev already: its patch (--resources) cannot go over it"
    fi
fi
URLS_CHECKED_LOG=''
jobs_poll
if [[ -n $rev ]] && ((LIST_TOP > rev)); then
    problem "$PATCH_LIST offers resources.db.patch_$LIST_TOP, above this release's revision $rev"
fi
if ((!test_server)) && [[ -n $main_commit ]] && ! git -C "$REPO" show "$main_commit:release/patches.tsv" 2>/dev/null | cmp -s - "$PATCH_LIST"; then
    say "  note     $PATCH_LIST is not main's release/patches.tsv: this release's record commits it"
fi

# The new patch.
if [[ -n $resources ]]; then
    name=${resources##*/}
    if ((!test_server)); then
        case $(dropbox_setting) in
        on) okay "the new patch goes to Dropbox too (release/dropbox-upload)" ;;
        off) say "  note     the new patch does NOT go to Dropbox: SKHID_DROPBOX=off in release.env" ;;
        *) problem "--resources: $DROPBOX_FORGOTTEN" ;;
        esac
    fi
    if [[ -n $(list_row "$name") ]]; then
        problem "--resources: $name is in $PATCH_LIST already: run without --resources (the list is what is offered)"
    elif [[ -n $rev && $name != "resources.db.patch_$rev" ]]; then
        problem "--resources: $name must be called resources.db.patch_$rev (this release's revision; the game mounts patch_<n> of revision n)"
    elif [[ ! -f $resources ]]; then
        problem "--resources: $resources: no such file"
    elif [[ -e $(dirname -- "$resources")/$QUICK_MARK ]]; then
        problem "--resources: $resources is a quick build (release/build-content without --full: $QUICK_MARK beside it), for local tests: players' files with it were never checked; build it again with release/build-content ${rev:-<revision>} --full"
    elif [[ $(head -c 13 "$resources") != little-endian ]]; then
        problem "--resources: $resources is not an archive of the game (no \"little-endian\" header)"
    elif [[ -n $bin && -f $SKHID_STOCK_DB ]]; then
        if "$bin" build --db "$SKHID_STOCK_DB" --patch "$resources=$PATCHES_URL/$name" \
            --out "$work/patch-check.db" >"$work/patch-check.log" 2>&1; then
            okay "--resources: $name, $(size_of "$resources") bytes, sha256 $(sha256_of "$resources"); srp-game-data reads it"
        else
            problem "--resources: srp-game-data cannot read $resources over the stock db: $(tail -n 3 "$work/patch-check.log" | tr '\n' ' ')"
        fi
        rm -f "$work/patch-check.db"
        # It carries only what players lack: no file with the bytes they have at its path, no
        # bytes twice (build-content checks it when it makes the patch; again here, on its bytes).
        fresh=(--db "$(players_db)") fresh_cached=1
        while read -r row _; do
            [[ -z $row ]] || fresh+=(--patch "$PATCH_CACHE/$row")
            [[ -z $row || -f $PATCH_CACHE/$row ]] || fresh_cached=0
        done <<<"$LIST"
        if ((!fresh_cached)) || [[ ! -f ${fresh[1]} ]]; then
            okay "--resources: what players lack: not checked here (players' archives not all in $PATCH_CACHE; build-content checked it)"
        elif fresh_out=$("$bin" fresh "${fresh[@]}" --as "$resources" 2>&1); then
            okay "--resources: only what players lack: ${fresh_out#fresh: }"
        else
            problem "--resources: $(head -n 4 <<<"$fresh_out" | tr '\n' ' ')"
        fi
    fi
    if ((patches_ok)) && [[ -f $resources ]]; then
        there=$(on_patches "cd $(q "$PATCHES_DIR") && if test -e $(q "$name"); then sha256sum < $(q "$name"); else echo none; fi" || echo "unknown")
        if [[ $there == none ]]; then
            okay "--resources: not on $PATCHES_LABEL yet"
        elif [[ ${there%% *} == "$(sha256_of "$resources")" ]]; then
            okay "--resources: on $PATCHES_LABEL already, these same bytes, not in $PATCH_LIST: taken as it is (and kept at a stop)"
        elif [[ -z $(list_row "$name") && $(served_patches) != *"\"patch_${name##*_}\""* ]]; then
            REPLACE_UNOFFERED=1
            okay "--resources: on $PATCHES_LABEL with other bytes (${there%% *}), never listed or offered (a stopped run's): replaced at the publish"
        else
            problem "--resources: $name is already published with OTHER bytes (${there%% *}); a published patch is never replaced: make the next revision"
        fi
    fi
fi
# The menus: from revision 12 on, patch_12 must be offered.
if [[ -n $rev ]] && ((rev >= MENUS_PATCH && BASE_REV < MENUS_PATCH)) && [[ -z $(list_row "resources.db.patch_$MENUS_PATCH") &&
    ${resources##*/} != "resources.db.patch_$MENUS_PATCH" ]]; then
    problem "revision $rev needs resources.db.patch_$MENUS_PATCH (the menus) offered, and $PATCH_LIST has no row of it: release it (--resources) first"
fi
# The target: disk, leftovers, settings, the container, the admin page.
if ((target_ok)); then
    have=$(on_target "df -Pk $D | awk 'NR == 2 { print int(\$4 / 1024) }'" || echo 0)
    need=${SKHID_LIVE_MIN_FREE_MB:-2048}
    if ((have >= need)); then okay "free on the $TARGET host: $have MB"; else problem "free on the $TARGET host: $have MB in $TARGET_DIR, $need wanted (SKHID_LIVE_MIN_FREE_MB)"; fi
    left=$(on_target "cd $D && for f in release-rev*/state; do if test -f \"\$f\"; then case \$(cat \"\$f\") in staging | swapping) echo \"\${f%/state} (\$(cat \"\$f\"))\" ;; esac; fi; done; ls -d download/.*.new 2>/dev/null; true")
    if [[ -z $left ]]; then okay "no release folder left unfinished"; else problem "left unfinished in $TARGET_DIR: $(tr '\n' ' ' <<<"$left")— look at it (its release.log), finish or roll it back (release/rollback${step_flags[*]:+ ${step_flags[*]}} <folder>), then set its state to stopped"; fi
    # A revision whose files were handed out (srp came up on them: the
    # swap's `served`), then rolled back, is never released again with other
    # files: players may have its signed torrent, and would take either. Its
    # ZIP of then (new.sha): this one must be the same (step 2), or
    # --revision <next>.
    if ((!test_server)) && [[ -n $rev ]]; then
        SERVED_ZIPS=$(on_target "cd $D && for f in release-rev$rev-*/served; do if test -f \"\$f\"; then echo \"\${f%/served} \$(sed -n 's/^\\([0-9a-f]\\{64\\}\\)  $ZIP_NAME\$/\\1/p' \"\${f%/served}/new.sha\")\"; fi; done; true")
        if [[ -n $SERVED_ZIPS ]]; then say "  note     revision $rev went out before (srp came up on its files: $(cut -d' ' -f1 <<<"$SERVED_ZIPS" | tr '\n' ' ')): this release stops after its build unless its ZIP is the same (else --revision $((rev + 1)))"; fi
    fi
    fs=$(on_target "cd $D && stat -L -c %d . download" || true)
    if [[ $(sort -u <<<"$fs" | grep -c .) == 1 ]]; then okay "download/ is on the file system of $TARGET_DIR (a release folder's files go in by rename)"; else problem "download/ is not on the file system of $TARGET_DIR (or not there): the swap hard-links the release folder's files into it"; fi
    present=$(on_target "cd $D && for f in download/$ZIP_NAME download/$DATA_NAME; do if test -f \$f; then echo \$f; fi; done")
    [[ $present == *"$ZIP_NAME"* ]] && HAVE_ZIP=1
    [[ $present == *"$DATA_NAME"* ]] && HAVE_DATA=1
    if OLD_MIN=$(current_min_revision 2>"$work/min.log"); then
        okay "SRP_MIN_PATCH_REVISION now: $OLD_MIN"
    else
        OLD_MIN=none
        problem "$(cat "$work/min.log")"
    fi
    if inspect_target; then
        if [[ $LATEST_IMAGE == "$RUN_IMAGE" ]]; then
            okay "srp26: image $RUN_IMAGE (what $IMAGE names), data volume $RUN_VOLUME"
        else
            problem "$IMAGE is $LATEST_IMAGE, but srp26 runs $RUN_IMAGE: a restart would run an image no release made (built by hand?); tag the running one back (docker tag $RUN_IMAGE $IMAGE) or release that one first"
        fi
    else
        problem "srp26's container on the $TARGET host cannot be read (docker compose ps / docker inspect)"
    fi
    compose_text=$(if [[ -n $main_commit ]]; then git -C "$REPO" show "$main_commit:srp-026g/docker-compose.yml" 2>/dev/null; fi || true)
    set_now=$(env_settings_set "$compose_text" || echo "(not readable)")
    if [[ -n $set_now ]]; then say "  note     main's compose file now passes on $set_now, which the $TARGET .env sets (names only): those values take effect at the recreate"; fi
    # Voice chat: srp binds the match port + 1 and the games send there; the
    # compose file publishes SRP26_VOICE_PORT, which cannot be worked out
    # from the match port there. A mismatch would leave voice silent.
    ports=$(on_target "cd $D && grep -E '^SRP26_(MATCH|VOICE)_PORT=' .env" || true)
    match_port=$(sed -n 's/^SRP26_MATCH_PORT=//p' <<<"$ports" | tail -n 1)
    voice_port=$(sed -n 's/^SRP26_VOICE_PORT=//p' <<<"$ports" | tail -n 1)
    match_port=${match_port:-2236} voice_port=${voice_port:-2237}
    if [[ $match_port =~ ^[0-9]+$ && $voice_port =~ ^[0-9]+$ ]] && ((voice_port == match_port + 1)); then
        okay "the voice port: SRP26_VOICE_PORT $voice_port is SRP26_MATCH_PORT + 1 (UDP $voice_port must be open in the host's firewall)"
    else
        want='the match port + 1'
        if [[ $match_port =~ ^[0-9]+$ ]]; then want=$((match_port + 1)); fi
        problem "the voice port: SRP26_VOICE_PORT is ${voice_port}, SRP26_MATCH_PORT ${match_port}: srp binds the match port + 1: set SRP26_VOICE_PORT=$want in the $TARGET .env and open that UDP port in the host's firewall"
    fi
    # The admin page plans the maintenance: --no-maintenance never asks it.
    if ((no_maint)); then
        okay "the admin page: not needed ($( ((now)) && printf -- '--now' || printf -- '--no-maintenance'))"
    else
        proxy=$(on_target "cd $D && grep -E '^SRP_WEB_TRUST_PROXY=' .env | tail -n 1" || true)
        if [[ ${proxy#*=} != on ]]; then
            problem "SRP_WEB_TRUST_PROXY is not on in the $TARGET .env: the admin page would see Caddy's address, not the jump host's"
        fi
        if read_admin; then
            answer=$(admin_request) || answer=000
            if [[ ${answer##*$'\n'} == 200 ]]; then
                okay "the admin page answers the jump host"
            else
                problem "the admin page does not answer the jump host (HTTP ${answer##*$'\n'}): its address must be in SRP_ADMIN_IPS"
            fi
        else
            problem "SRP_ADMIN_PATH and SRP_ADMIN_TOKEN are not both set in the $TARGET .env (the admin page is off)"
        fi
    fi
fi

# The bots' data files (release/bot-data.tsv): the benched maps and routes
# table, from $SKHID_BOT_DATA, each as the list says (else the release stops);
# compared with the data volume's own, the ones it lacks or has otherwise to
# be put in at the swap. And the built maps (F5): said, not done (below).
bd_dir=${SKHID_BOT_DATA:-} bd_ok=0 bd_bytes=0 bd_line=''
if ((no_selftest)); then
    say "  WARNING  --no-selftest: the exe patches' self-test is NOT run (a quick fix release): the exe ships unchecked against its general rules; the tag and the record say so"
fi
if [[ -n $worlds_ignored ]]; then
    say "  WARNING  --worlds $worlds_ignored: ignored, the release runs no world check any more (the owner, 2026-11-27); worlds are checked at the PR (tools/check world-check and world-drift; a local test match for a change of what games write)"
fi
pvb_maps=''
if ((no_bot_data)); then
    say "  WARNING  --no-bot-data: the bots' data files (release/bot-data.tsv) are neither checked nor put in the volume: the bots run on what the volume holds now"
    bd_line="NOT TOUCHED (--no-bot-data): the bots run on what the volume holds now"
    # Player vs Bots after the swap: the volume's built files by this
    # release's keys (step 2, pvb_volume_check), from the offered maps'
    # .mapdata in $SKHID_BOT_DATA. Without them it cannot be checked.
    read_bot_data_list
    if [[ -z $bd_dir ]]; then
        pvb_maps="SKHID_BOT_DATA is not set in $RELEASE_ENV (the offered maps' .mapdata)"
    elif [[ ! -d $bd_dir/mapdata ]]; then
        pvb_maps="$bd_dir/mapdata is not a folder (the offered maps' .mapdata)"
    elif ((!target_ok)) || [[ -z $RUN_VOLUME_DIR ]]; then
        pvb_maps="the $TARGET volume is not known (the target's check above)"
    fi
else
    read_bot_data_list
    if ((${#BD_PATH[@]} == 0)); then
        okay "the bots' data list (release/bot-data.tsv) is empty"
        bd_line="none listed"
    elif [[ -z $bd_dir ]]; then
        problem "SKHID_BOT_DATA is not set in $RELEASE_ENV: the folder of the benched bots' data files, laid out as the data volume (release/bot-data check <folder>), or --no-bot-data"
    elif [[ ! -d $bd_dir ]]; then
        problem "SKHID_BOT_DATA: $bd_dir is not a folder"
    elif bd_out=$(bot_data_check_folder "$bd_dir"); then
        bd_ok=1
        okay "the bots' data: ${#BD_PATH[@]} file(s) in $bd_dir, each with the sha256 and size of release/bot-data.tsv (what was benched)"
        while IFS= read -r p; do
            say "  note     release/bot-data.tsv does not list $p: the volume's stays as it is, unchecked (release/bot-data add \$SKHID_BOT_DATA $p lists it, once benched)"
        done < <(bot_data_unlisted)
    else
        while IFS= read -r line; do problem "the bots' data: $line"; done <<<"$bd_out"
    fi
    if ((bd_ok && target_ok)) && [[ -n $RUN_VOLUME_DIR ]]; then
        bot_data_volume_state
        if ((${#BD_TODO[@]})); then
            for i in "${BD_TODO[@]}"; do bd_bytes=$((bd_bytes + BD_SIZE[i])); done
            okay "the bots' data on the $TARGET volume ($RUN_VOLUME_DIR): $BD_SAME file(s) as listed already, ${#BD_TODO[@]} to put in ($((bd_bytes / 1048576)) MB) at the swap:"
            printf '             %s\n' "${BD_REPORT[@]}"
            bd_line="${#BD_TODO[@]} file(s) put in the volume at the swap, with srp26 stopped ($BD_SAME already as listed); the old ones kept in the folder for the rollback"
            have=$(on_target "df -Pk $D | awk 'NR == 2 { print int(\$4 / 1024) }'" || echo 0)
            need=$((${SKHID_LIVE_MIN_FREE_MB:-2048} + 2 * bd_bytes / 1048576))
            if ((have < need)); then problem "free on the $TARGET host: $have MB in $TARGET_DIR, $need wanted with the bots' data (staged, and the old files kept)"; fi
            have=$(on_target "df -Pk $(q "$RUN_VOLUME_DIR") | awk 'NR == 2 { print int(\$4 / 1024) }'" || echo 0)
            need=$((bd_bytes / 1048576 + 100))
            if ((have < need)); then problem "free in the $TARGET data volume ($RUN_VOLUME_DIR): $have MB, $need wanted for the bots' data"; fi
        else
            okay "the bots' data on the $TARGET volume ($RUN_VOLUME_DIR): all $BD_SAME file(s) are as listed already"
            bd_line="nothing to put: all $BD_SAME file(s) in the volume are as listed"
        fi
    elif ((bd_ok)); then
        bd_line="the volume could not be read (above): its files are put in as listed"
        BD_TODO=("${!BD_PATH[@]}")
        BOT_DATA=1
        for i in "${BD_TODO[@]}"; do bd_bytes=$((bd_bytes + BD_SIZE[i])); done
        if ((target_ok)); then
            have=$(on_target "df -Pk $D | awk 'NR == 2 { print int(\$4 / 1024) }'" || echo 0)
            need=$((${SKHID_LIVE_MIN_FREE_MB:-2048} + 2 * bd_bytes / 1048576))
            if ((have < need)); then problem "free on the $TARGET host: $have MB in $TARGET_DIR, $need wanted with the bots' data (all $((bd_bytes / 1048576)) MB: the volume could not be read, so every file is put)"; fi
        fi
    fi
fi
# The maps' built grids, sight trees and tactics (mapdata/built, srp's own
# cache, keyed by the grid, sight and tactics rules of this checkout and the
# map file): every offered map of the bots' data list must have its three
# files in the list (release/build-bot-maps builds and lists them), or the
# release stops. The server builds nothing at load (A197, AtLoad::Refuse: a
# build takes hours on the host's one core): a map without them is not
# offered, and Player vs Bots is off on it until they are put in (revision
# 84, 2026-12-04: released with --no-bot-data, a content patch had moved the
# fastest bot and so every key: 0 of 16 maps offered). With --no-bot-data
# the volume's own files are checked by those keys instead, and a map
# without them stops the release unless --pvb-off-ok.
# Since then the grids fly a fixed fastest bot (GRID_FASTEST_LEVEL) and no
# key reads the server data. The keys are checked in step 2 all the same,
# with the server data the release ships ($data, from release/build-server-db),
# whose fastest bot srp-build-maps checks against that level's band (a
# WARNING outside it, repeated there), before anything players feel: here
# srp-build-maps is built.
built_note='' BUILD_MAPS=''
if ((no_bot_data)) && [[ -n $pvb_maps ]]; then
    if ((pvb_off_ok)); then
        built_note="PLAYER VS BOTS NOT CHECKED (--no-bot-data --pvb-off-ok): $pvb_maps; every offered map whose key this release moves (its grid, sight or tactics rules, the map file) is off from the swap until its files are built (release/build-bot-maps) and put in"
        say "  WARNING  $built_note"
    else
        problem "--no-bot-data: Player vs Bots after the swap cannot be checked: $pvb_maps. The server builds no map at load: every offered map whose key this release moves (its grid, sight or tactics rules, the map file) would have no Player vs Bots from the swap. Set it, or add --pvb-off-ok to release with that"
    fi
elif ((no_bot_data)); then
    if ! BUILD_MAPS=$(build_maps_bin 2>"$work/build-maps-build.log"); then
        BUILD_MAPS=''
        problem "the built maps: srp-build-maps did not build (--no-bot-data: the volume's files are checked with it): $(tail -n 3 "$work/build-maps-build.log" | tr '\n' ' ')"
    else
        built_note="the built maps: --no-bot-data: the $TARGET volume's checked in step 2 by this release's keys (a map without its files stops the release)"
        if ((pvb_off_ok)); then built_note="the built maps: --no-bot-data --pvb-off-ok: the $TARGET volume's checked in step 2 by this release's keys (a map without its files: the release goes on, Player vs Bots off there)"; fi
        okay "srp-build-maps built; $built_note"
    fi
elif ((bd_ok)); then
    if ! BUILD_MAPS=$(build_maps_bin 2>"$work/build-maps-build.log"); then
        BUILD_MAPS=''
        problem "the built maps: srp-build-maps did not build: $(tail -n 3 "$work/build-maps-build.log" | tr '\n' ' ')"
    else
        built_note="the built maps: checked in step 2 against the server data it builds (every offered map's grid, sight tree and tactics in the list, by this checkout's keys)"
        okay "srp-build-maps built; $built_note"
    fi
fi

# The site.
state=$(maintenance_state)
case $state in
none) okay "no maintenance planned on $TARGET_SITE" ;;
planned*) problem "a maintenance is planned already on $TARGET_SITE (${state#planned } min): another release? cancel it first" ;;
*) problem "$TARGET_SITE/launcher/places/en: maintenance state $state" ;;
esac
stats=$(curl -sS --max-time 20 "$TARGET_SITE/api/stats" 2>/dev/null || true)
matches=$(jq -r '.matches | numbers' <<<"$stats" 2>/dev/null || true)
if [[ -n $matches ]]; then okay "$TARGET_SITE/api/stats: $matches match(es) now"; else problem "$TARGET_SITE/api/stats gives no match count"; fi
# The release waits on the srp running now: it must tell the normal matches
# apart, or the option could wait for nothing or for every match.
if ((normal_only)) && [[ -n $matches ]]; then
    normal=$(jq -r '.normal_matches | numbers' <<<"$stats" 2>/dev/null || true)
    normal_ends=$(jq -r '.last_normal_match_ends_in | numbers' <<<"$stats" 2>/dev/null || true)
    if [[ -n $normal && -n $normal_ends ]]; then
        okay "$TARGET_SITE/api/stats: $normal of them normal (the last ends in $(span "$normal_ends") at the latest), $((matches - normal)) against bots or of private rooms (--end-bot-and-private-matches ends those at the swap)"
    else
        problem "--end-bot-and-private-matches: $TARGET_SITE/api/stats does not tell the normal matches apart (no normal_matches and last_normal_match_ends_in: its srp is from before them); release without it (waiting for every match) or with --now"
    fi
fi
OLD_PATCHES=$(served_patches)
say "  now      /patches: ${OLD_PATCHES:-(no list: a server from before patches)}"

# The item tables' tool (a live release's): step 2 runs it on the server
# data before anything is staged, the record writes the tables of it
# (srp-026g/docs/data/, only where an item changed). --test has no record.
ITEM_TABLES='' ITEM_TABLES_REPORT=''
if ((!test_server)) && ! ITEM_TABLES=$(item_tables_bin 2>"$work/item-tables.log"); then
    problem "the item tables' tool (srp-item-tables) did not build: $(tail -n 3 "$work/item-tables.log" | tr '\n' ' ')"
fi

# The server code: main's srp-026g build inputs against the live tree.
build_code=0 code_report=''
src_tar=$work/src.tar
if [[ -n $main_commit ]]; then
    mapfile -t build_paths < <(build_inputs "$main_commit")
    if [[ " ${build_paths[*]} " == *" !unsupported "* ]]; then
        problem "main's Dockerfile copies the whole folder or a pattern: say --server-code yes or no"
    elif git -C "$REPO" archive --format=tar -o "$src_tar" "$main_commit:srp-026g" "${build_paths[@]}" 2>"$work/archive.log"; then
        mkdir -p "$work/src"
        tar -xf "$src_tar" -C "$work/src"
        # The site's pages, when they are rebuilt, go into this source in step
        # 2 (image_start), before its image is built and src.tar goes up.
        inputs=$(printf '%q ' "${build_paths[@]}")
        list="find $inputs -type f ! -path '*/__pycache__/*' ! -path '*/target/*' -print0 2>/dev/null | LC_ALL=C sort -z | xargs -0 -r sha256sum"
        (cd "$work/src" && bash -c "$list") >"$work/src-main.sha256"
        if ((target_ok)); then
            on_target "cd $D && $list" >"$work/src-live.sha256" || true
            # The pages rebuilt (site_stale) are not main's: one line for them
            # all, which always differ from the live ones (built-from.tsv
            # names other patches).
            pages=''
            if ((site_stale)); then pages=$(printf '%s/ ' "${SITE_PAGES[@]#srp-026g/}"); fi
            code_report=$({
                awk -v pages="$pages" 'function page(p,  n, i, each) {
                        n = split(pages, each, " ")
                        for (i = 1; i <= n; i++) if (index(p, each[i]) == 1) return 1
                        return 0
                    }
                    NR == FNR { if (!page($2)) main[$2] = $1; next } { if (!page($2)) live[$2] = $1 }
                    END {
                        for (p in main) if (!(p in live)) print "ADDED     " p; else if (main[p] != live[p]) print "CHANGED   " p
                        for (p in live) if (!(p in main)) print "only live " p
                    }' "$work/src-main.sha256" "$work/src-live.sha256"
                if [[ -n $pages ]]; then printf 'REBUILT   %s(release/build-site, from what /patches will offer)\n' "$pages"; fi
            } | LC_ALL=C sort -k2)
            code_changes=$(grep -cE '^(ADDED|CHANGED|REBUILT)' <<<"$code_report" || true)
            if ((code_changes)); then
                okay "server code: $code_changes file(s) of main differ from the live tree:"
                grep -E '^(ADDED|CHANGED|REBUILT)' <<<"$code_report" | sed -n '1,30s/^/             /p'
                ((code_changes <= 30)) || say "             ... ($code_changes in all)"
            else
                okay "server code: the live tree is main's"
            fi
            if grep -q '^only live' <<<"$code_report"; then
                say "             (and $(grep -c '^only live' <<<"$code_report") file(s) only in the live tree, left as they are)"
            fi
            case $server_code in
            auto) ((code_changes == 0)) || build_code=1 ;;
            yes) build_code=1 ;;
            no) ((code_changes == 0)) || say "  WARNING  --server-code no: the image is NOT built although the code differs" ;;
            esac
        fi
    else
        problem "git archive of main's srp-026g failed: $(cat "$work/archive.log")"
    fi
fi
# The admin pages' country table (DB-IP's, too big to commit), when main's
# Dockerfile takes it: fetched now, into the image's source, so a release
# never stops late on it and the image build stays offline.
if ((build_code)) && grep -q '^COPY countries.tsv ' "$work/src/Dockerfile"; then
    if bash "$work/src/servers/web-server/networks/build" countries "$work/src/countries.tsv" >"$work/countries.log" 2>&1; then
        okay "the admin pages' countries: $(tail -n 1 "$work/countries.log")"
    else
        problem "the admin pages' country table (DB-IP) was not fetched: $(tail -n 2 "$work/countries.log" | tr '\n' ' ')"
    fi
fi

# Replays: a change of what a match computes (a `next` row of the list,
# which a PR adds) makes this release's revision the oldest whose
# recordings are given; its server takes `next` for its
# SRP_MIN_PATCH_REVISION, and the record writes the number in.
SIM_NEXT='' sim_last=''
if [[ -n $main_commit ]]; then
    if sim=$(git -C "$REPO" show "$main_commit:$SIMULATION_CHANGES" 2>/dev/null); then
        SIM_NEXT=$(awk -F '\t' '$1 == "next" { print $2 }' <<<"$sim")
        sim_last=$(awk -F '\t' '$1 ~ /^[0-9]+$/ { n = $1 } END { print n }' <<<"$sim")
        if [[ -n $SIM_NEXT ]]; then
            okay "replays: this release changes what a match computes ($SIM_NEXT): recordings of games before revision ${rev:-<n>} are refused from it on (the player is told why); the record writes ${rev:-<n>} for \`next\` in $SIMULATION_CHANGES"
            if ((target_ok && !build_code)); then
                problem "replays: $SIMULATION_CHANGES has a \`next\` row, but the server code is not built (--server-code no): the server would go on giving recordings of older games to the new one"
            fi
        else
            okay "replays: no change of what a match computes is marked ($SIMULATION_CHANGES): recordings from revision ${sim_last:-?} on stay watchable"
            # The running server was built from a tree with `next` (the
            # release before changed what a match computes; its record
            # wrote the number on main since): made anew with this
            # release's SRP_MIN_PATCH_REVISION and not rebuilt, it would
            # take this revision for `next`.
            if ((target_ok && !build_code)) &&
                on_target "cd $D && awk -F '\t' '\$1 == \"next\" { found = 1 } END { exit !found }' ${SIMULATION_CHANGES#srp-026g/}" 2>/dev/null; then
                problem "replays: the live server was built with a \`next\` row of $SIMULATION_CHANGES, and the server code is not built (--server-code no): made anew with SRP_MIN_PATCH_REVISION=${rev:-<n>}, it would take ${rev:-<n>} for \`next\` and refuse the recordings of the games before it, which stay watchable"
            fi
            # The exe's patches changed since the last release: said, in
            # case a change of the simulation was not marked.
            if [[ -n $main_rev ]] && since=$(git -C "$REPO" rev-parse -q --verify "refs/tags/$(release_tag "$main_rev")^{commit}"); then
                exe_changed=$(exe_patch_changes "$since" "$main_commit")
                if [[ -n $exe_changed ]]; then
                    say "  note     the exe's patches changed since $(release_tag "$main_rev") ($(tr '\n' ' ' <<<"$exe_changed" | sed 's/ $//')), and no change of what a match computes is marked: if a match plays out otherwise now, stop, and have a PR add a \`next\` row to $SIMULATION_CHANGES first"
                fi
            fi
        fi
    else
        problem "no $SIMULATION_CHANGES in origin/$ref (the changes of what a match computes, for the replays)"
    fi
fi

jobs_poll
bakes_wait
if ((${#problems[@]})); then
    say
    say "preflight: ${#problems[@]} problem(s), nothing was done:"
    printf '  - %s\n' "${problems[@]}"
    # A dry run goes on, to show the rest, when it knows what to release.
    ((DRY_RUN)) && [[ -n $rev && -n $main_commit ]] || exit 1
    say "dry run: a real run stops here; what it would do after:"
fi
release_folder "$rev" "$(date -u +%Y%m%d-%H%M)" "$label"
# What step 2 makes here (the image from the lock on, in the background).
data=$work/$DATA_NAME
zip=$work/zip/$ZIP_NAME
image=$work/image.tar.zst
SWAP_SRC=$build_code SWAP_SRC_INPUTS=${inputs:-}
new_row=''
if [[ -n $resources && -f $resources ]]; then
    new_row="${resources##*/} $(sha256_of "$resources") $(size_of "$resources") $PATCHES_URL/${resources##*/}"
fi
OFFERED=$(offered_of_list "$new_row")
say
say "the release: revision $live_rev -> $rev to the $TARGET server ($TARGET_SITE), its folder $TARGET_DIR/$REL"
say "  new content: ${resources:-none}"
say "  /patches will offer:"
say_offered
say "  server code: $(if ((build_code)); then say "its image built here and loaded on the host before the swap"; else say "not built"; fi)"
say "  the bots' data (release/bot-data.tsv): ${bd_line:-not checked (the preflight stopped before it)}"
if ((${#BD_TODO[@]})); then printf '    %s\n' "${BD_REPORT[@]:-put in as listed}"; fi
if ((no_selftest)); then
    say "  the exe patches' self-test: NOT RUN (--no-selftest)"
elif [[ $SELFTEST == running ]]; then
    say "  the exe patches' self-test: running since the preflight, beside the rest; a failure stops the run when it comes, its result before maintenance"
else
    say "  the exe patches' self-test: $SELFTEST (above)"
fi
if [[ -n $built_note ]]; then say "  ${built_note#WARNING }"; fi
if ((build_code)) || [[ -n $resources ]]; then
    say "  bot gate (AGENTS.md): verify tools/check bot-skills-live + match-server-features + toolchain-enum-tags, 96-pair A/B verdict: PASS (no deaths-dry regression, zone deaths == 0, no stuck lockout), and clean JOBS=4 16-map CPU <= 50 ms/s (srp-026g/scripts/bot-bench/baseline.md)"
fi
if [[ -n $site_tree ]]; then
    say "  the Maps tab and the calculator: rebuilt from what /patches will offer (in the server's source; the record commits them)"
elif ((site_stale)); then
    say "  the Maps tab and the calculator: being rebuilt from what /patches will offer, in the background since the preflight; the server's image is built once they are; a failure stops the run when it comes, their result before maintenance"
fi
if [[ -n $SIM_NEXT ]]; then
    say "  replays: what a match computes changes ($SIM_NEXT): recordings of games before revision $rev are refused from the swap on"
else
    say "  replays: what a match computes does not change (recordings from revision ${sim_last:-?} on stay watchable)"
fi
scale=""
((MINUTE == 60)) || scale=" (a minute here is $MINUTE s)"
if ((now)); then
    say "  maintenance: NONE, NO NOTICE (--now)$scale: after staging, the swap at once, matches running or not (they end without results; it says how many); lobby players get a ~30 s \"server sync\" and reconnect"
elif ((no_maint)); then
    say "  maintenance: none (--no-maintenance)$scale; after staging, the swap as soon as $TARGET_SITE/api/stats says \"$WAITED\":0 (up to $match_wait min, --match-wait); lobby players get a ~30 s \"server sync\" and reconnect"
elif [[ -n $minutes ]]; then
    say "  maintenance: in $minutes min (--minutes)$scale, planned after staging; players see the countdown, Play is locked in its last 30 min; the swap at its end, once \"$WAITED\":0, or sooner once \"$WAITED\":0 has held 30 s while Play is locked"
else
    say "  maintenance: planned after staging, to start 30 s after the last running ${WAITED_WORD}match ends$scale; players see the countdown, Play is locked from then on; the swap at its end, once \"$WAITED\":0, or sooner once \"$WAITED\":0 has held 30 s"
fi
if ((normal_only)); then
    say "  matches: only the normal ones are waited for (--end-bot-and-private-matches); those against bots and of private rooms still running at the stop end WITHOUT RESULTS (it says how many, by kind)"
fi
# 2. The lock, then everything prepared and staged, which players do not
# see (a patch no list offers yet, a release folder, an image built here and
# loaded on the host); a stop from here removes what is staged.
if ((DRY_RUN)); then
    say
    say "[dry run] 2. take the release lock on the jump host ($(lock_path)); then, nothing players see:"
else
    jobs_poll
    lock_take
    phase=planned
    # The release command authorizes its child scripts' writes.
    export SKHID_RELEASE_GO_AHEAD=1
fi
dry=()
((DRY_RUN)) && dry=(--dry-run)
jobs_poll
if [[ -n $resources ]]; then
    progress "2. publishing ${resources##*/} on $PATCHES_LABEL"
    if ((REPLACE_UNOFFERED)); then
        # A stopped run's upload of other bytes, never listed or offered.
        write_on patches "cd $(q "$PATCHES_DIR") && rm -f $(q "${resources##*/}")"
    fi
    "$here/upload-patch" "${step_flags[@]}" "${dry[@]}" "$resources" </dev/null || die "upload-patch failed"
    if ((!DRY_RUN)); then
        published=1
        # The row is upload-patch's now: the patch's Dropbox address before
        # the patches server's when it went there too. What the server data
        # must offer is that row, not the one planned before it was published.
        new_row=$(awk -F '\t' -v n="${resources##*/}" '$1 == n { print $1, $2, $3, $4 }' "$PATCH_LIST")
        [[ -n $new_row ]] || die "upload-patch added no row of ${resources##*/} to $PATCH_LIST"
        OFFERED=$(offered_of_list "$new_row")
        say "${resources##*/} will be offered at: ${new_row#* * * }"
    fi
fi
build_zip=("$BUILD_ZIP" --ref "$main_commit" --revision "$rev" --patches "$PATCH_LIST" --work "$work/zip" "${step_flags[@]}")
if ((DRY_RUN)); then
    say "[dry run] 2. build here: release/build-server-db${step_flags[*]:+ ${step_flags[*]}} --urls-checked $URLS_CHECKED --out $data (the URLs the preflight checked are not asked again), in the background"
    say "[dry run]    beside it: ${build_zip[*]}"
    say "[dry run]    then: $BUILD_TORRENT${step_flags[*]:+ ${step_flags[*]}} --patches $PATCH_LIST --zip $zip --out $work/skhid-rev$rev.torrent --zip-out <the ZIP with it> --revision $rev --public-key <the commit's $signing_pub>$(git -C "$REPO" cat-file -e "$main_commit:$BOOTSTRAP_TORRENT" 2>/dev/null && printf ' --bootstrap <the commit'"'"'s %s> --bootstrap-list <its %s>' "$BOOTSTRAP_TORRENT" "$BOOTSTRAP_LIST"), which replaces the ZIP"
    if [[ -n $BUILD_MAPS ]] && ((no_bot_data)); then
        say "[dry run]    then the built maps with the server data: SRP_GAME_DATA=$data srp-build-maps --files $bd_dir/mapdata <the offered maps whose .mapdata is the volume's>, against the $TARGET volume's mapdata/built (a map without its files: Player vs Bots off there; the release stops$( ((pvb_off_ok)) && printf ' unless --pvb-off-ok, given'))"
    elif [[ -n $BUILD_MAPS ]]; then
        say "[dry run]    then the built maps with the server data: SRP_GAME_DATA=$data srp-build-maps --files $bd_dir/mapdata <the offered maps> (a file the list lacks stops the release)"
    fi
    if ((build_code)); then say "[dry run]    and from the lock on, in the background once its source is complete$( ((!site_stale)) || printf ' (the rebuilt pages)'): the server's image of main's source (podman): $image"; fi
    if ((no_selftest)); then
        say "[dry run]    WARNING no exe patches' self-test (--no-selftest)"
    fi
    say "[dry run]    then the checks of release/deploy on both$( ((test_server)) || printf ", the item tables of the server data (srp-item-tables: a failure stops here)"), and the release folder, its uploads at the same time:"
    stage_begin
    write_on live "cat > $REL_DIR/changed.txt" "$work/changed.txt"
    stage_upload "$data" "$DATA_NAME" "<its sha256>"
    stage_upload "$zip" "$ZIP_NAME" "<its sha256>"
    stage_bot_data "$bd_dir"
    if ((build_code)); then
        say "[dry run]    and, the image built:"
        stage_file "$src_tar"
        stage_file "$image"
    fi
else
    jobs_poll
    # The server data beside the ZIP and its torrent: each reads the list
    # alone (with the new patch's row), and the checks after need both.
    job_start server_data "the server data (release/build-server-db)" \
        "$here/build-server-db" "${step_flags[@]}" --urls-checked "$URLS_CHECKED" --out "$data"
    say "  ...      ${JOB_WHAT[server_data]} started in the background, beside the ZIP (log: $work/server_data.log)"
    progress "2. building the ZIP of $(git -C "$REPO" log -1 --format=%h "$main_commit") (release/build-zip)"
    job_start build-zip build-zip "${build_zip[@]}"
    watch_zip
    # The torrent of the whole game folder over that ZIP's files (the
    # original game's, the ZIP's, the list's patches), then the ZIP with it
    # in: what players get (srp-026g/docs/notes/torrent-downloads.md).
    progress "2. building the torrent of the game folder into the ZIP (release/build-torrent)"
    torrent=$work/skhid-rev$rev.torrent
    # Signed with the release's key, checked with the public key the
    # commit's updater is built with.
    git -C "$REPO" show "$main_commit:$signing_pub" >"$work/signing.pub" ||
        die "$signing_pub is not in the commit built: make the key (release/make-signing-key) and commit it"
    # The bootstrap torrent the ZIP carries, and its pinned files the ZIP has
    # no more: the commit's, as its key.
    bootstrap=()
    if git -C "$REPO" show "$main_commit:$BOOTSTRAP_TORRENT" >"$work/bootstrap.torrent" 2>/dev/null &&
        git -C "$REPO" show "$main_commit:$BOOTSTRAP_LIST" >"$work/bootstrap.tsv"; then
        bootstrap=(--bootstrap "$work/bootstrap.torrent" --bootstrap-list "$work/bootstrap.tsv")
    fi
    "$BUILD_TORRENT" "${step_flags[@]}" --patches "$PATCH_LIST" --zip "$zip" --out "$torrent" --zip-out "$zip.torrent" \
        --revision "$rev" --public-key "$work/signing.pub" "${bootstrap[@]}" </dev/null 2>&1 |
        grep -v ': in the cache$' | tee "$work/build-torrent.log" || die "build-torrent failed"
    TORRENT_SHA=$(sed -n 's/^btmh 1220\([0-9a-f]\{64\}\)$/\1/p' "$work/build-torrent.log")
    [[ -n $TORRENT_SHA && -s $torrent && -s $zip.torrent ]] || die "build-torrent made no torrent, or said no info hash ($work/build-torrent.log)"
    mv "$zip.torrent" "$zip"
    jobs_poll
    job_wait server_data
    # The built maps by the keys a server with this data computes (lib.sh
    # bot_maps_built_check): the server builds none at load, so a map
    # without its files has no Player vs Bots. With --no-bot-data, the
    # volume's (pvb_volume_check).
    if [[ -n $BUILD_MAPS ]] && ((no_bot_data)); then
        progress "2. Player vs Bots after the swap: the $TARGET volume's built maps, by this data's keys (srp-build-maps --files)"
        if pvb_out=$(pvb_volume_check "$BUILD_MAPS" "$bd_dir/mapdata" "$data" "$work/build-maps-files.log"); then
            built_note="the built maps: the $TARGET volume has every offered map's grid, sight tree and tactics by this release's keys (--no-bot-data): Player vs Bots on all of them after the swap"
            say "$built_note; $(grep -m1 'walk cap' "$work/build-maps-files.log" || true)"
        else
            while IFS= read -r line; do say "  PLAYER VS BOTS: $line"; done <<<"$pvb_out"
            pvb_off=$(grep -c . <<<"$pvb_out" || true)
            if ((!pvb_off_ok)); then
                die "--no-bot-data: Player vs Bots would be OFF from the swap on the map(s) above (the server builds no map at load). Build them (release/build-bot-maps), commit release/bot-data.tsv and release without --no-bot-data; or add --pvb-off-ok to release with Player vs Bots off there until their files are put in"
            fi
            built_note="PLAYER VS BOTS OFF from the swap (--pvb-off-ok): $pvb_off line(s) above, until the files are built (release/build-bot-maps) and put in (host-bot-data.sh): $(tr '\n' ';' <<<"$pvb_out")"
            say "WARNING  $built_note"
        fi
    elif [[ -n $BUILD_MAPS ]]; then
        progress "2. the built maps, by this data's keys (srp-build-maps --files)"
        if built_out=$(bot_maps_built_check "$BUILD_MAPS" "$bd_dir/mapdata" "$data" "$work/build-maps-files.log"); then
            built_note="the built maps: every offered map's grid, sight tree and tactics are listed (mapdata/built), by this checkout's keys and this server data"
            say "$built_note; $(grep -m1 'walk cap' "$work/build-maps-files.log" || true)"
        else
            while IFS= read -r line; do say "  the built maps: $line"; done <<<"$built_out"
            die "the built maps: refused (above; log $work/build-maps-files.log). A file is not in the list: run release/build-bot-maps (it builds the offered maps with the server data the release ships and lists their files), commit release/bot-data.tsv, release again. A match has other objectives than its bots' file: no build mends that; give the map a row of its own in bot-projects.tsv and its own files, or dump the file again if the map changed"
        fi
    fi
    if [[ -n $BUILD_MAPS ]]; then fastest_band_warning "$work/build-maps-files.log"; fi
    if ((no_selftest)); then say "WARNING the exe patches' self-test: NOT RUN (--no-selftest)"; fi
    planned_offer=$OFFERED
    check_release_files "$zip" "$data" "$rev" "$work"
    [[ $OFFERED == "$planned_offer" ]] ||
        die "$data does not offer what the preflight said (the list and the new patch): $(tr '\n' ' ' <<<"$OFFERED")"
    [[ $OFFERED_GAME == "$GAME_ROW" ]] ||
        die "$data does not name the game's archive of $GAME_LIST: ${OFFERED_GAME:-none}"
    check_exe_requires "$zip" "$work"
    # A revision that went out once never names other files (the preflight's
    # note): its signed torrent may be with players.
    while read -r folder sha; do
        [[ -z $folder || $sha == "$ZIP_SHA" ]] ||
            die "revision $rev went out before with another ZIP (sha256 ${sha:-unknown}, $folder): its number never names other files: --revision $((rev + 1))"
    done <<<"$SERVED_ZIPS"
    # The record's item tables of this data: made once now, so a tool that
    # fails on it stops the release here, not after the swap.
    if ((!test_server)); then
        rm -rf "$work/item-tables"
        if ! answer=$("$ITEM_TABLES" "$data" --dir "$work/item-tables" 2>&1); then
            die "the item tables (srp-item-tables) of $data: $(tail -n 3 <<<"$answer" | tr '\n' ' ')— the record could not write them after the swap"
        fi
        say "the item tables of it: made (the record writes them)"
    fi
    say "ZIP: $ZIP_SIZE bytes, sha256 $ZIP_SHA, revision $rev; server data: sha256 $DATA_SHA; /patches will offer:"
    say_offered
    jobs_poll
    progress "2. staging in the release folder $TARGET_DIR/$REL (not in place yet), its uploads at the same time"
    {
        say "release $REL: origin/$ref $(git -C "$REPO" log -1 --format='%h %s' "$main_commit"), revision $live_rev -> $rev"
        say
        say "server source, main's srp-026g against the $TARGET tree$( ((build_code)) || printf ' (not built)'):"
        if [[ -n $code_report ]]; then say "$code_report"; else say "  (the same)"; fi
        say
        say "the players' ZIP, against the one the site hands out now:"
        grep -E '^  (CHANGED|ADDED|REMOVED) |^updater_skhid.exe' "$work/build-zip.log" || say "  (no entry changed)"
        say "  the torrents (release/build-torrent, not compared): game/torrent/skhid.torrent, btmh 1220$TORRENT_SHA$([[ ${#bootstrap[@]} -gt 0 ]] && printf ', and the commit'"'"'s skhid-bootstrap.torrent')"
        say
        say "the bots' data (release/bot-data.tsv), against the $TARGET volume: ${bd_line:-not checked}"
        if ((${#BD_TODO[@]})); then printf '  %s\n' "${BD_REPORT[@]:-put in as listed}"; fi
        if [[ -n $built_note ]]; then say "${built_note#WARNING }"; fi
    } >"$work/changed.txt"
    stage_begin
    write_on live "cat > $REL_DIR/changed.txt" "$work/changed.txt"
    # Each upload beside the others (its lines in its own log, its result one
    # line here), the image's once it is built; every one checked by its
    # sha256 on the host.
    uploads=(up_data up_zip)
    job_start up_data "the upload of $DATA_NAME" stage_upload "$data" "$DATA_NAME" "$DATA_SHA"
    job_start up_zip "the upload of $ZIP_NAME" stage_upload "$zip" "$ZIP_NAME" "$ZIP_SHA"
    if ((${#BD_TODO[@]})); then
        job_start up_bot_data "the upload of the bots' data, ${#BD_TODO[@]} file(s)" stage_bot_data "$bd_dir"
        uploads+=(up_bot_data)
    fi
    if ((build_code)); then
        job_wait site
        image_start
        job_wait image
        job_start up_src "the upload of the server's source (src.tar)" stage_file "$src_tar"
        job_start up_image "the upload of the server's image (image.tar.zst)" stage_file "$image"
        uploads+=(up_src up_image)
    fi
    for job in "${uploads[@]}"; do job_wait "$job"; done
fi
jobs_poll
if ((build_code)); then
    progress "2. the server's image loaded on the host"
    write_on live "cd $REL_DIR && docker tag $(q "$RUN_IMAGE") $BEFORE_TAG"
    ((DRY_RUN)) || image_tagged=1
    write_on live "cd $REL_DIR && zstd -dc image.tar.zst | docker load -q && rm image.tar.zst"
fi
# The site's pages and the self-test, before maintenance (waited for, if
# they still run): a failure stops the release here, as any failure of step
# 2 (the staged files removed, the image tag put back, the new patch's row
# out of the list again). The dry run reports them (a failure: a problem).
job_wait site
if ((!no_selftest)); then job_wait selftest; fi
if ((!DRY_RUN && !no_selftest)); then
    [[ $SELFTEST == passed ]] || die "the exe patches' self-test did not run ($SELFTEST, log: $work/selftest.log)"
    # The arena the self-test ran on is the one the exe ships.
    tested_arena=$(sed -n 's/^arena sha256 \([0-9a-f]\{64\}\)$/\1/p' "$work/selftest.log")
    shipped_arena=$(awk '$2 == "arena" { print $1 }' "$work/zip/exe.sha256")
    [[ -n $tested_arena && $tested_arena == "$shipped_arena" ]] ||
        die "the exe's arena (.srpx, sha256 ${shipped_arena:-unknown}) is not the one the self-test ran on (${tested_arena:-none in $work/selftest.log})"
    say "the exe patches' self-test: $(tail -n 1 "$work/selftest.log")"
fi
if [[ -d $work/zip/src ]]; then git -C "$REPO" worktree remove --force "$work/zip/src"; fi


# 3. Report the staged changes, then 4. the maintenance.
if ((DRY_RUN)); then
    if ((!no_selftest)); then
        say "[dry run]    the exe patches' self-test: $SELFTEST$([[ $SELFTEST == passed ]] && printf ' (%s); a real run checks here, before maintenance, that its arena is the one build-zip shipped (exe.sha256)' "$(tail -n 1 "$work/selftest.log")")"
    fi
    say "[dry run] 3. report the staged changes"
    if ((!no_maint)); then
        maintenance_minutes
        say "[dry run] 4. after staging: plan the maintenance in $MAINT_MINUTES min (now: $MAINT_WHY), from the jump host:"
        say "  $(plan_command "minutes=$MAINT_MINUTES")"
        say "[dry run] then: $TARGET_SITE/launcher/places/en must say \"Maintenance in $MAINT_MINUTES min\""
    elif ((now)); then
        say "[dry run] 4. no maintenance planned (--now: the admin page is never asked)"
    else
        say "[dry run] 4. no maintenance planned (--no-maintenance: the admin page is never asked)"
    fi
else
    say
    if ((now)); then
        say "Next, with NO maintenance and NO notice (--now): the swap at once:"
        say "running matches end WITHOUT RESULTS."
    elif ((no_maint)); then
        say "Next, with no maintenance: the swap as soon as $TARGET_SITE/api/stats says \"$WAITED\":0"
        say "(up to $match_wait min)."
    else
        say "Next: the maintenance planned on $TARGET_SITE at once, $(if [[ -n $minutes ]]; then printf 'in %s min (--minutes)' "$minutes"; else printf 'to start 30 s after the last running %smatch ends' "$WAITED_WORD"; fi): Play locks;"
        say "the swap at its end, once no ${WAITED_WORD}match runs (sooner once none has run for 30 s). From the plan on, a stop cancels it."
    fi
    # Show the staged changes before maintenance.
    say
    say "On the $TARGET host now:"
    on_target "cd $D && ls -l download/$ZIP_NAME download/$DATA_NAME 2>&1; sha256sum download/$ZIP_NAME download/$DATA_NAME 2>&1; true" | sed 's/^/  /'
    say "It becomes:"
    say "  download/$ZIP_NAME: $ZIP_SIZE bytes, sha256 $ZIP_SHA (revision $live_rev -> $rev)"
    say "  download/$DATA_NAME: sha256 $DATA_SHA"
    say "  the ZIP's game/torrent/skhid.torrent: skhid-rev$rev.torrent, info hash (btmh) 1220$TORRENT_SHA"
    say "  .env: SRP_MIN_PATCH_REVISION $OLD_MIN -> $rev"
    say "  .env: SRP_RELEASED_EXE_SHA256 -> $EXE_SHA (the ZIP's game exe: no game that reports it is asked for its file)"
    if ((${#BD_TODO[@]})); then
        say "  the bots' data in the volume ($RUN_VOLUME_DIR), ${#BD_TODO[@]} file(s) (the old ones kept in $TARGET_DIR/$REL/old-bot-data):"
        printf '    %s\n' "${BD_REPORT[@]:-put in as listed}"
    fi
    say "  /patches: ${OLD_PATCHES:-(no list)} -> $EXPECTED"
    if ((build_code)); then say "  the image: main's source, built (the running one, $RUN_IMAGE, is tagged $BEFORE_TAG)"; fi
    say "  the ZIP's entries, against the live ZIP:"
    grep -E '^  (CHANGED|ADDED|REMOVED) |^updater_skhid.exe' "$work/build-zip.log" | sed 's/^ */    /' || say "    (no entry changed)"
    say "At the swap: srp26 stopped, the old files kept in the release folder, the server data and the ZIP in place, the revision set,"
    say "srp26 made anew (every lobby link drops; its start copies srp.db to backups/), checked; srp.db's copy kept."
    say "A failed check rolls it all back."
    if ((now)); then
        say "(--now: every match running at the stop ends WITHOUT RESULTS; how many is said right before it)"
    elif ((no_maint)); then
        say "(--no-maintenance: \"$WAITED\":0 once more right before the stop; a ${WAITED_WORD}match begun meanwhile is waited for, within the limit)"
    fi
    if ((normal_only)); then
        say "(--end-bot-and-private-matches: every match against bots or of a private room running at the stop ends WITHOUT RESULTS; how many is said right before it)"
    fi
    past_staging=1
    start=$(date +%s)
    if ((no_maint)); then
        progress "3. staging complete: swapping next$( ((now)) && printf ' (--now: NO maintenance, NO notice)' || printf ' (--no-maintenance)')"
    else
        progress "3. staging complete: planning the maintenance now"
        plan_maintenance
    fi
fi

# 5. The swap, at the planned time at the latest, once no match runs
# (--no-maintenance: no planned time; --now: at once).
if ((DRY_RUN && now)); then
    say "[dry run] 5. after staging: the swap at once, NO wait for matches (--now: the running ones end without results), then:"
    SWAP_BEFORE_STOP=count_ended_matches
elif ((DRY_RUN && no_maint)); then
    say "[dry run] 5. after staging: wait for \"$WAITED\":0 on $TARGET_SITE/api/stats (up to $match_wait min), then:"
    SWAP_BEFORE_STOP=match_check_before_stop
elif ((DRY_RUN)); then
    say "[dry run] 5. at the planned time: the launcher page saying the server is down, and \"$WAITED\":0 on $TARGET_SITE/api/stats (up to $match_wait min more); sooner, polling $TARGET_SITE/api/stats while it waits: once \"$WAITED\":0 has held $LAST_MATCH_MARGIN s while Play is locked (the countdown's last 30 min), the swap at once:"
    if ((normal_only)); then SWAP_BEFORE_STOP=count_ended_matches; fi
elif ((now)); then
    progress "5. --now: the swap at once, NO wait for matches, NO notice was given"
elif ((no_maint)); then
    progress "5. waiting for \"$WAITED\":0"
    limit=$(($(date +%s) + match_wait * MINUTE))
    wait_no_match "after $match_wait min of waiting (--match-wait)"
else
    # The planned time is the latest: once no match has run for
    # LAST_MATCH_MARGIN s (the plan's own margin after the last match),
    # while Play is locked (the countdown's last 30 min), the swap comes
    # at once (the margin as long as the minute is: 30 s, or half of a
    # test's minute).
    said=- idle_since='' margin=$((LAST_MATCH_MARGIN * MINUTE / 60))
    while (($(date +%s) < end)); do
        matches=$(matches_now)
        if [[ $matches != "$said" ]]; then
            progress "5. waiting for the planned time ($(clock "$end") UTC): ${matches:-? (no answer from /api/stats)} ${WAITED_WORD}match(es) running"
            said=$matches
        fi
        now_s=$(date +%s)
        if [[ $matches != 0 ]] || ((end - now_s > 30 * MINUTE)); then
            idle_since=''
        elif ((now_s - ${idle_since:=$now_s} >= margin)); then
            progress "5. no ${WAITED_WORD}match has run for $LAST_MATCH_MARGIN s: swapping now, $(((end - now_s + MINUTE - 1) / MINUTE)) min before the planned time"
            break
        fi
        left=$((end - $(date +%s)))
        if ((left * 4 > MINUTE)); then pause 0.25; elif ((left > 0)); then nap "$left"; fi
    done
    # The launcher page says the server is down from the planned time on
    # (not before it, after an early swap).
    limit=$(($(date +%s) + 5 * MINUTE))
    while (($(date +%s) >= end)); do
        state=$(maintenance_state)
        [[ $state == down ]] && break
        [[ $state != none ]] || die "the maintenance is no longer planned on $TARGET_SITE (cancelled on the admin page, or srp restarted)"
        (($(date +%s) < limit)) || die "the launcher page still says \"$state\" 5 min after the planned time (the clocks?)"
        pause 0.25
    done
    limit=$(($(date +%s) + match_wait * MINUTE))
    wait_no_match "$match_wait min after the planned time (--match-wait)"
fi
if ((!DRY_RUN)); then
    if ((now)); then
        progress "5. --now: no wait for matches; $(m=$(matches_now || true); printf %s "${m:-?}") match(es) running now (counted again right before the stop)"
    elif ((normal_only)); then
        progress "5. no normal match is running; $(m=$(matches_now matches || true); printf %s "${m:-?}") match(es) against bots or of private rooms (counted again right before the stop)"
    else
        progress "5. no match is running"
    fi

    if ((now)); then
        SWAP_BEFORE_STOP=count_ended_matches
    elif ((no_maint)); then
        SWAP_BEFORE_STOP=match_check_before_stop
    elif ((normal_only)); then
        SWAP_BEFORE_STOP=count_ended_matches
    fi
fi

progress "5. the swap"
swap_prepare "$rev"
((DRY_RUN)) || phase=swapping
swap_server "$rev"
progress "6. the server is up on the new data and offers the new ZIP"
swap_finish

# 6. After.
if ((DRY_RUN)); then
    say "[dry run] 6. after the restart: srp26 running, its log's \"game data:\" line, GET $TARGET_SITE/patches is exactly the list's, GET $TARGET_SITE/api/client-files names the ZIP (put in before the restart) and min-revision $rev; srp's new backup of srp.db kept in the folder$( [[ $TARGET == live ]] && printf ' and copied to the jump host')"
    say "[dry run] a failed check: srp's log, then sh $TARGET_DIR/$REL/rollback.sh $TARGET_DIR/$REL on the $TARGET host (srp.db, image, files, setting back)"
    if ((test_server)); then
        say "[dry run] 7. no record (--test: no commit, no tag)"
    else
        say "[dry run] 7. once it went out, the record: git tag -a $(release_tag "$rev") ${main_commit:0:7} (the UTC time, the ZIP's and the server data's sha256) and git push origin refs/tags/$(release_tag "$rev");"
        say "[dry run]    the commit \"Release revision $rev\" on ${main_commit:0:7} (REVISION = $rev, the README revision table's row, a changelog entry to word, release/patches.tsv as offered, the item tables of the server data where an item changed$( ((!site_stale)) || printf ", the rebuilt Maps tab and calculator")$([[ -z $SIM_NEXT ]] || printf ", %s for \`next\` in %s" "$rev" "$SIMULATION_CHANGES")), pushed as $(record_branch "$rev"), gh pr create, gh pr merge --merge"
        say "[dry run]    it would ship (merged PRs): $(shipped_prs "$main_commit" | tr '\n' ';' | sed 's/;$//; s/;/; /g')"
        say "[dry run] 8. then: release/publish-dht <the torrent>: its signed item put on the public DHT (the newest release, for updaters without the site)"
    fi
    say
    say "dry run: nothing was planned, uploaded or changed"
    if ((${#problems[@]})); then
        say "dry run: preflight found ${#problems[@]} problem(s) (above): a real run would stop before the lock"
        exit 1
    fi
    exit 0
fi
phase=finished
released_at=$(date -u +%s)
say
if [[ -n $ENDING ]]; then say "$ENDING: the stop ended ${ENDED:-an unknown number of} match(es) without results$ENDED_KINDS"; fi
say "released revision $rev to the $TARGET server. Its folder: $TARGET_DIR/$REL (the files before it, srp.db before it, the image IDs, the bots' data files it replaced (old-bot-data), changed.txt, release.log); the old image is $BEFORE_TAG ($RUN_IMAGE)"
if ((no_selftest)); then say "WARNING: shipped WITHOUT the exe patches' self-test (--no-selftest): the tag and the record say so"; fi
if [[ -n $built_note ]]; then say "${built_note#WARNING }"; fi
if ((test_server)); then
    say "No record (--test): no commit, no tag."
else
    say
    # RECORDING: a stop in the middle of it (Ctrl-C, a closed terminal) is
    # said loudly too (on_exit).
    RECORDING=1
    if ! record_release; then record_problem "the record stopped part way (above)"; fi
    RECORDING=0
    # A failure is no stop: every updater that shares puts the item again.
    progress "8. the newest release's item on the public DHT (release/publish-dht)"
    if ! "$PUBLISH_DHT" --public-key "$work/signing.pub" "$work/skhid-rev$rev.torrent"; then
        say "WARNING: the DHT item was not put: release/publish-dht --public-key $work/signing.pub $work/skhid-rev$rev.torrent again by hand (the updaters that share put it too)"
    fi
    # The release that ships a base retires the patches it is made of: deleted on the patches
    # server and Dropbox, then the base put on the patches server in their room (it was on
    # Dropbox alone). Only now: a rollback before it still finds them.
    if [[ -n $BASE_ROW ]] && ((BASE_REV == rev)); then
        progress "9. the old patches retired, the base on $PATCHES_LABEL (release/retire-patches)"
        if ! "$here/retire-patches" </dev/null; then
            record_problem "the old patches are not all retired, or the base is not on $PATCHES_LABEL: release/retire-patches again (players have the base from Dropbox meanwhile)"
        fi
    fi
fi
say
say "Rollback: release/rollback${step_flags[*]:+ ${step_flags[*]}} $REL (on the $TARGET host: sh $TARGET_DIR/$REL/rollback.sh $TARGET_DIR/$REL)"
say "  (srp.db back as it was before the release; --keep-db keeps today's)"
say "Kept here: $zip, $data."
if ((test_server)) && [[ -n ${published:-} ]]; then say "$PATCH_LIST has the new row of ${resources##*/}: commit it (a test release makes no record)."; fi
if ((DB_COPY_FAILED)); then say "WARNING: srp.db's copy is NOT on the jump host (above): copy it by hand."; fi
say "Now: a game updates, downloads the patches, signs in; an old game is refused."
if ((${#RECORD_PROBLEMS[@]})); then
    say
    say "RELEASED, BUT THE RECORD IS NOT COMPLETE (players have revision $rev; main and the tags do not say so yet):"
    printf '  - %s\n' "${RECORD_PROBLEMS[@]}"
    exit 1
fi
