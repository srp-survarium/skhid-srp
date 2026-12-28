# shellcheck shell=bash disable=SC2154,SC2034,SC2016,SC2012,SC2155
# release/build-game, build-server, play and publish against test.sh's stand-ins. Sourced by test.sh, never
# run: $T/repo is the checkout a release is of, $T/live the host, $T/volume srp's data, a minute a second.
#
# More stand-ins, by files of $T:
#   ssh-cut     a number: that many pieces of an upload to a patches server arrive, the next in half, and the
#               line stays dead for uploads while the file is there
#   die-at      a pattern: the ssh command it matches runs, and publish is killed (KILL: no trap, no cleanup)
#   no-room     the patches server's disk has 100 kB free
#   dropbox/    Dropbox: its files; dropbox.cut a number as ssh-cut, dropbox.log what was asked
cat >"$T/bin/ssh" <<'EOF'
#!/usr/bin/env bash
# ssh [-o <option>]... <host> <command>: runs the command here.
printf 'ssh %s\n' "$*" >>"$TEST_ARGS"
while [[ $1 == -o ]]; do shift 2; done
printf '%s\n' "$1" >>"$TEST_LOG"
if [[ -e $TEST_DIR/ssh-fails-$1 ]]; then exit 255; fi
if [[ -e $TEST_DIR/ssh-cut && $2 == 'cat >> '* ]]; then
    left=$(cat "$TEST_DIR/ssh-cut")
    if ((left <= 0)); then
        if ((left == 0)); then head -c 100 | bash -c "$2"; echo -1 >"$TEST_DIR/ssh-cut"; fi
        exit 255
    fi
    echo $((left - 1)) >"$TEST_DIR/ssh-cut"
fi
if [[ -e $TEST_DIR/die-at ]] && grep -qE -- "$(cat "$TEST_DIR/die-at")" <<<"$2"; then
    rm "$TEST_DIR/die-at"
    bash -c "$2"
    kill -KILL "$(sed -n 's/.*pid \([0-9]*\),.*/\1/p' "$TEST_DIR/lock/owner")"
    exit 255
fi
exec bash -c "$2"
EOF
# For the countdown assertions, the launcher and the publisher share a clock.
# Time advances when the publisher waits. A host busy between the POST and the
# next poll can otherwise spend an entire simulated minute on a single request.
mkdir "$T/clock"
export TEST_DATE TEST_SLEEP
TEST_DATE=$(command -v date)
TEST_SLEEP=$(command -v sleep)
cat >"$T/clock/date" <<'EOF'
#!/usr/bin/env bash
if [[ $* == +%s ]]; then cat "$TEST_DIR/state/clock"; else exec "$TEST_DATE" "$@"; fi
EOF
cat >"$T/clock/sleep" <<'EOF'
#!/usr/bin/env bash
if [[ $1 =~ ^[0-9]+$ && -e $TEST_DIR/state/maint ]]; then
    clock=$TEST_DIR/state/clock
    echo "$(( $(cat "$clock") + $1 ))" >"$clock.next"
    mv "$clock.next" "$clock"
else
    exec "$TEST_SLEEP" "$@"
fi
EOF
chmod +x "$T/clock/date" "$T/clock/sleep"
countdown() {
    local status=0
    date +%s >"$T/state/clock"
    PATH="$T/clock:$PATH" SKHID_TEST_SECONDS_PER_MINUTE=60 run "$@" || status=$?
    rm "$T/state/clock"
    return "$status"
}
real_df=$(command -v df)
cat >"$T/bin/df" <<EOF
#!/usr/bin/env bash
if [[ -e \$TEST_DIR/no-room && \$* == *patches* ]]; then printf 'x\nx 1000 900 100 90%% /\n'; else exec $real_df "\$@"; fi
EOF
chmod +x "$T/bin/ssh" "$T/bin/df"
# gh pr list --head <branch> --state open: the PR of it, as the site gives it.
sed -i 's|^"pr merge")$|"pr list")\n    for n in $(ls "$TEST_DIR/gh"); do\n        if [[ " $* " == *" --head $(cat "$TEST_DIR/gh/$n/head") "* \&\& $(cat "$TEST_DIR/gh/$n/state") == open ]]; then echo "https://github.com/srp/skhid-srp/pull/$n"; fi\n    done ;;\n&|' "$T/bin/gh"
# Dropbox: files under $T/dropbox, an upload session's bytes beside them.
mkdir -p "$T/dropbox"
python3 - "$T/dropbox" "$T/dropbox.port" >/dev/null 2>&1 <<'EOF' &
import hashlib, http.server, json, os, sys
root, port_file = sys.argv[1:3]
def content_hash(data):
    return hashlib.sha256(b''.join(hashlib.sha256(data[i:i + (4 << 20)]).digest() for i in range(0, len(data), 4 << 20))).hexdigest()
class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args): pass
    def answer(self, status, value):
        data = json.dumps(value).encode()
        self.send_response(status)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)
    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
        what = self.path.removeprefix("/2/")
        open(root + ".log", "a").write(f"{what} {len(body)}\n")
        argument = json.loads(self.headers.get("Dropbox-API-Arg") or body or b"{}")
        path = argument.get("path") or argument.get("commit", {}).get("path", "")
        file = os.path.join(root, os.path.basename(path)) if path else None
        session = os.path.join(root, ".session")
        if what == "files/get_metadata":
            if not os.path.exists(file):
                return self.answer(409, {"error_summary": "path/not_found/.."})
            data = open(file, "rb").read()
            return self.answer(200, {"size": len(data), "content_hash": content_hash(data)})
        if what == "files/delete_v2":
            os.remove(file)
            return self.answer(200, {})
        if what == "files/upload_session/start":
            open(session, "wb").close()
            return self.answer(200, {"session_id": "s1"})
        if what == "files/upload_session/append_v2":
            there, asked = os.path.getsize(session), argument["cursor"]["offset"]
            if os.path.exists(root + ".cut"):
                left = int(open(root + ".cut").read())
                if left <= 0:
                    return self.answer(503, {"error_summary": "the line is dead"})
                open(root + ".cut", "w").write(str(left - 1))
            if there != asked:
                return self.answer(409, {"error_summary": "incorrect_offset/..", "error": {".tag": "incorrect_offset", "correct_offset": there}})
            open(session, "ab").write(body)
            return self.answer(200, {})
        if what == "files/upload_session/finish":
            os.rename(session, file)
            return self.answer(200, {})
        if what == "sharing/create_shared_link_with_settings":
            return self.answer(200, {"url": f"https://www.dropbox.com/scl/fi/abc123/{os.path.basename(path)}?rlkey=key123&dl=0"})
        self.answer(404, {"error_summary": what})
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
open(port_file, "w").write(str(server.server_address[1]))
server.serve_forever()
EOF
pids+=($!)
for _ in $(seq 50); do [[ -s $T/dropbox.port ]] && break; sleep 0.1; done
export SKHID_TEST_DROPBOX=http://127.0.0.1:$(cat "$T/dropbox.port") SKHID_TEST_NAP=0
cat >>"$T/release.env" <<ENV
SKHID_TEST=test-host
SKHID_TEST_DIR=$T/live
SKHID_TEST_SITE=http://127.0.0.1:$site_port
ENV
on_dropbox=$T/on-dropbox.env
sed 's/^SKHID_DROPBOX=.*/SKHID_DROPBOX_TOKEN=dropbox-t0ken/' "$T/release.env" >"$on_dropbox"

# The git identity is the checkout's own, whatever this machine's is.
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null
# The lists are the commit's: patch_3 and patch_12.
mkdir -p "$T/repo/release" "$src/servers/web-server" "$src/docs/data"
cp "$T/patches.tsv" "$T/repo/release/patches.tsv"
cp "$T/bot-data.tsv" "$T/repo/release/bot-data.tsv"
printf 'item\tweight_kg\nitem_a\t3\n' >"$src/docs/data/equipment.tsv"
for dir in maps damage skills wiki; do
    mkdir -p "$src/servers/web-server/$dir"
    echo "built by hand" >"$src/servers/web-server/$dir/page.js"
done
commit "the lists, the pages"

# <revision> <over> [<patch file>]: the folder release/build makes, but for game/, server/ and site/.
start_folder() {
    local rev=$1 over=$2 new=${3:-} dir=$T/f$1 args=() name urls
    rm -rf "$dir"
    mkdir -p "$dir/content/item-tables"
    while IFS=$'\t' read -r name _ _ urls; do
        [[ -z $name || $name == \#* ]] || args+=(--patch "$T/patches/$name=$urls")
    done < <(git -C "$T/repo" show HEAD:release/patches.tsv)
    if [[ -n $new ]]; then
        cp "$new" "$dir/content/"
        args+=(--patch "$new=$P/${new##*/}")
    fi
    "$bin" build --db "$T/resources.db" "${args[@]}" --out "$dir/content/server-game-data.db" >/dev/null
    printf 'item\tweight_kg\nitem_a\t%s\n' "$rev" >"$dir/content/item-tables/equipment.tsv"
    printf 'New: the item of %s\n' "$rev" >"$dir/changes.txt"
    printf '%s\t%s\n' revision "$rev" over "$over" commit "$(git -C "$T/repo" rev-parse HEAD)" made 2026-12-28T12:00:00Z \
        patch "${new:+${new##*/}}" >"$dir/release.tsv"
    [[ -n $new ]] || sed -i 's/^patch\t$/patch\tnone/' "$dir/release.tsv"
}
seal() { bash -c ". '$here/lib.sh'; . '$here/folder.sh'; F=$1; seal_folder"; }
make_folder() {
    start_folder "$@"
    out=$("$here/build-server" "$T/f$1" 2>&1) || fail "build-server $1: $out"
    out=$("$here/build-game" "$T/f$1" 2>&1) || fail "build-game $1: $out"
}
new_patch() { # <revision>: a patch of one new file
    mkdir -p "$T/p$1/gameplay/items" "$T/r$1"
    head -c 3000 /dev/urandom >"$T/p$1/gameplay/items/new-$1.txt"
    "$bin" pack --dir "$T/p$1" --out "$T/r$1/resources.db.patch_$1" >/dev/null
}
place() { ls -d "$T/live/release-rev$1-"* 2>/dev/null | tail -n 1; } # the last release folder of a revision
in_place() { cmp -s "$T/f$1/game/Survarium-0.26g-srp-files.zip" "$T/live/download/Survarium-0.26g-srp-files.zip" && cmp -s "$T/f$1/content/server-game-data.db" "$T/live/download/server-game-data.db" && grep -qx "SRP_MIN_PATCH_REVISION=$1" "$T/live/.env"; }
says() { if has "$out" "$2"; then ok "$1"; else fail "$1: $(tail -n 12 <<<"$out")"; fi; }
refused() { # <what> <pattern> <folder> [<setting to change>]: not released, and nothing done
    local before
    before=$(tree)
    if SKHID_RELEASE_ENV=$(changed_env "${4:-}") run --go "$3"; then fail "$1: released"; else says "$1" "$2"; fi
    check "$1: ... nothing done" test "$(tree)|$(admin_log)|$(ls "$T/lock" 2>/dev/null)" = "$before||${lock_there:-}"
}

# ------------------------------------------------------------------------ building the folder's parts
start_folder 12 11
"$here/build-server" "$T/f12" >/dev/null 2>&1 || fail "build-server alone"
check "build-server alone: the folder is not whole, so it has no sums" test ! -e "$T/f12/SHA256SUMS"
expect_refused "build-game: no launcher in SKHID_GAME" "MISSING  SKHID_GAME: no binaries/x86/survarium_launcher.exe" \
    env SKHID_RELEASE_ENV="$(changed_env "s|^SKHID_GAME=.*|SKHID_GAME=$T/no-launcher|")" "$here/build-game" "$T/f12"
chmod 644 "$T/torrent-signing.pem"
expect_refused "build-game: a signing key others may read" "MISSING  the signing key .*: missing or not mode 600" "$here/build-game" "$T/f12"
chmod 600 "$T/torrent-signing.pem"
touch "$T/check-bakes-fails"
expect_refused "build-game: a map without its baked shade, named" "level_01/day_4: never baked" "$here/build-game" "$T/f12"
rm "$T/check-bakes-fails"
touch "$T/selftest-fails"
expect_refused "build-game: a failed check of the exe patches' self-test" "FAIL  the default build: nothing of the original aims inside" "$here/build-game" "$T/f12"
rm "$T/selftest-fails"
check "build-game: ... no game/, no worktree left" bash -c "test ! -e $T/f12/game && test \$(git -C $T/repo worktree list | wc -l) = 1"
touch "$T/build-zip-stale-required"
expect_refused "build-game: an exe that does not require every offered patch" "its exe requires the patches 3, the server data offers 3 12" "$here/build-game" --no-selftest "$T/f12"
rm "$T/build-zip-stale-required"
cp "$T/f12/release.tsv" "$T/release.tsv.kept"
sed -i 's/^commit\t.*/&-dirty/' "$T/f12/release.tsv"
expect_refused "build-game: a folder built of uncommitted changes" "a checkout with uncommitted changes" "$here/build-game" "$T/f12"
mv "$T/release.tsv.kept" "$T/f12/release.tsv"
touch "$T/build-site-wrong"
new_patch 13
start_folder 13 12 "$T/r13/resources.db.patch_13"
expect_refused "build-server: pages of other patches than the release offers" "site/maps is not of the patches this release offers" "$here/build-server" "$T/f13"
rm "$T/build-site-wrong"
make_folder 12 11
check "build-game: the ZIP, its torrent, and what they are" bash -c \
    "test -s $T/f12/game/Survarium-0.26g-srp-files.zip && test -s $T/f12/game/skhid-rev12.torrent && grep -qx 'selftest'\$'\t''passed' $T/f12/game/game.tsv && grep -q 'CHANGED  game/binaries' $T/f12/game/zip-changes.txt"
check "build-game: built of the folder's commit and revision" bash -c "tail -n 1 $T/build-zip.args | grep -q -- '--ref $(git -C "$T/repo" rev-parse HEAD) --revision 12 '"
check "build-server: the image, its source with the pages" bash -c \
    "test -s $T/f12/server/image.tar.zst && tar -xOf $T/f12/server/src.tar servers/web-server/maps/page.js | grep -q '^built from resources.db.patch_3 resources.db.patch_12'"
check "build-server: the bots' files new since the last release, by their paths, and what each map needs" bash -c \
    "cmp -s $T/bot-data/bot-routes/routes-t.json $T/f12/server/bot-data/mapdata/bot-routes.json && grep -q '^level_t/day_2'\$'\t' $T/f12/server/bot-maps.tsv"
# A map whose file is not on this machine: it keeps its built files while neither it nor the builders changed.
mkdir -p "$src/crates/mapdata"
printf 'SRC_GRID\tone\n' >"$src/crates/mapdata/built-keys.tsv"
commit "the builders of the bots' maps"
git_t -C "$T/repo" tag 026g-rev11
mv "$T/bot-data/mapdata/level_t_day_2.mapdata" "$T/map.away"
start_folder 12 11
"$here/build-server" "$T/f12" >/dev/null 2>&1 || fail "build-server without a map's file"
check "build-server: a map not here, nothing that names its files changed: as it is" grep -qx "level_t/day_2"$'\t'"=" "$T/f12/server/bot-maps.tsv"
printf 'SRC_GRID\ttwo\n' >"$src/crates/mapdata/built-keys.tsv"
commit "a builder changed"
start_folder 12 11
"$here/build-server" "$T/f12" >/dev/null 2>&1 || fail "build-server without a map's file"
check "build-server: ... the builders changed: not known" grep -qx "level_t/day_2"$'\t'"?" "$T/f12/server/bot-maps.tsv"
git -C "$T/repo" tag -d 026g-rev11 >/dev/null
mv "$T/map.away" "$T/bot-data/mapdata/level_t_day_2.mapdata"
make_folder 12 11
check "both: no worktree left" test "$(git -C "$T/repo" worktree list | wc -l)" = 1

# ------------------------------------------------------------------------ a folder that is not whole
: >"$T/state/admin.log"
cp -a "$T/f12" "$T/broken"
rm "$T/broken/SHA256SUMS"
refused "publish: a folder without SHA256SUMS" "not finished: no SHA256SUMS" "$T/broken"
cp "$T/f12/SHA256SUMS" "$T/broken/"
echo x >>"$T/broken/game/zip-changes.txt"
refused "publish: a file changed since the build" "game/zip-changes.txt: FAILED" "$T/broken"
cp "$T/f12/game/zip-changes.txt" "$T/broken/game/"
echo x >"$T/broken/content/more.txt"
refused "publish: a file more than the build made" "content/more.txt: not in SHA256SUMS" "$T/broken"
rm "$T/broken/content/more.txt"
echo x >"$T/broken/content/SHA256SUMS"
refused "publish: an unlisted checksums file in a part" "content/SHA256SUMS: not in SHA256SUMS" "$T/broken"
rm "$T/broken/content/SHA256SUMS"
sed -i 's/^commit\t.*/commit\tother/' "$T/broken/server/made-of.tsv"
seal "$T/broken"
refused "publish: a part made of another commit" "server/ was made of another commit" "$T/broken"
rm -rf "$T/broken/game"
seal "$T/broken"
refused "publish: a part that is missing" "game/ is empty: release/build-game" "$T/broken"
rm -rf "$T/broken"

# ------------------------------------------------------------------------ hosts that are not ready
make_folder 14 13
refused "publish: a folder over another revision than players have" "players have revision 11, and this folder goes over 13: build it again" "$T/f14"
rm -rf "$T/f14"
touch "$T/ssh-fails-live"
refused "publish: the live host not reached" "ssh to the live host through the jump host fails" "$T/f12"
rm "$T/ssh-fails-live"
mkdir "$T/lock" && echo "someone@else, since then" >"$T/lock/owner"
lock_there=owner refused "publish: another release runs" "another release to the live server runs: someone@else" "$T/f12"
rm -r "$T/lock"
python3 -c 'import time; print(time.time() + 600)' >"$T/state/maint"
refused "publish: a maintenance planned already" "a maintenance is planned already" "$T/f12"
rm "$T/state/maint"
touch "$T/gh-no-auth"
refused "publish: gh not signed in (the record)" "gh is not signed in" "$T/f12"
rm "$T/gh-no-auth"
git -C "$T/repo" config user.useConfigOnly true
git -C "$T/repo" config --unset user.email
refused "publish: no git user (the record)" "has no user.name and user.email" "$T/f12"
git -C "$T/repo" config user.email owner@example.org
cp "$T/docker/latest" "$T/latest.kept"
echo "sha256:$(echo hand | sha256sum | cut -c1-64)" >"$T/docker/latest"
refused "publish: srp-026g:latest is not the image that runs" "a restart would run one no release made" "$T/f12"
cp "$T/latest.kept" "$T/docker/latest"
echo stopped >"$T/docker/state"
refused "publish: the server does not run" "srp26 is not running on the live host" "$T/f12"
echo running >"$T/docker/state"
refused "publish: too little room on the host" "room on the live host: [0-9]* MB in .*, [0-9]* wanted" "$T/f12" 's/^SKHID_LIVE_MIN_FREE_MB=.*/SKHID_LIVE_MIN_FREE_MB=999999999/'
echo SRP26_VOICE_PORT=9999 >>"$T/live/.env"
refused "publish: a voice port that is not the match port + 1" "voice chat would be silent" "$T/f12"
sed -i '/VOICE_PORT/d' "$T/live/.env"
mv "$T/patches/resources.db.patch_3" "$T/patch_3.away"
refused "publish: an offered patch that is not at its address" "resources.db.patch_3 .* is not so on the patches server" "$T/f12"
mv "$T/patch_3.away" "$T/patches/resources.db.patch_3"
mkdir "$T/live/release-rev11-20261201-0000" && echo swapping >"$T/live/release-rev11-20261201-0000/state"
refused "publish: another release left in the middle of its swap" "release-rev11-20261201-0000 was left in the middle of its swap" "$T/f12"
rm -r "$T/live/release-rev11-20261201-0000"

# ------------------------------------------------------------------------ the first release: 12, no patch
# A dry run: everything said, nothing written.
before=$(tree)
: >"$T/state/admin-seen.log"
before_logs=$(ls -lR "$T/f12")
run --dry-run "$T/f12" || fail "publish --dry-run: $out"
check "publish --dry-run: leaves the folder alone" test "$(ls -lR "$T/f12")" = "$before_logs"
check "publish --dry-run: writes nothing on the host, plans nothing, takes no lock" test "$(tree)|$(ls -d "$T"/live/release-rev12-* 2>/dev/null)|$(admin_log)|$(ls "$T/lock" 2>/dev/null)" = "$before|||"
check "publish --dry-run: runs no docker but reads" bash -c "! grep -qE '^docker (compose .* (up|stop|start) |tag |load|rmi )' $T/log"
says "publish --dry-run: shows the swap" "docker compose up -d --no-deps --force-recreate srp26"
says "publish --dry-run: ... and what the owner will read" "^WHAT PLAYERS GET"

# No terminal and no --go: everything is staged, and it waits.
merge_pr 7 "A feature | with a bar"
make_folder 12 11
released=$(git -C "$T/repo" rev-parse HEAD)
running_before=$(cat "$T/docker/running")
printf '3 1\n' >"$T/state/matches"
echo 300 >"$T/state/normal-ends-in"
status=0
run "$T/f12" || status=$?
check "publish: without a yes it ends with 3" test "$status" = 3
check "publish: ... nothing in place, nothing planned, the lock free" test "$(tree)|$(admin_log)|$(ls "$T/lock" 2>/dev/null)" = "$before||"
check "publish: ... the files staged, the image loaded under its own name, the running one's as it was" bash -c \
    "F=$(place 12); grep -qx staging \$F/state && cmp -s \$F/server-game-data.db $T/f12/content/server-game-data.db && test ! -e \$F/image.tar.zst && grep -qx 'docker load -q' $T/log && test \"\$(cat $T/docker/latest)\" = \"\$1\"" _ "$running_before"
plan=$(sed -n '/^REVISION 12 IS READY/,/^Not released/p' <<<"$out")
check "publish: the plan says what players get, the download, how long, the matches, the way back, in at most 20 lines" bash -c \
    'grep -q "New: the item of 12" <<<"$1" && grep -q "^DOWNLOAD     .* for whoever has 11; .* for a new player" <<<"$1" && grep -q "^SERVER       away for about 2 minutes, after a countdown in the launcher (6 min if it began now)" <<<"$1" && grep -q "^MATCHES      3 running now. 1 normal: waited for. The others (against bots, private rooms) end without results" <<<"$1" && grep -q "^WAY BACK     by itself to 11 when a check fails" <<<"$1" && test "$(wc -l <<<"$1")" -le 20' _ "$plan"
check "publish: ... no hash, no address, no setting in it" bash -c '! grep -qE "[0-9a-f]{40}|https?://|SKHID_" <<<"$1"' _ "$plan"
says "publish: ... and how to go on" "On the yes: release/publish --go $T/f12"

# --go: on from there; nothing is staged twice. A match is waited for; two of other kinds end.
{ for _ in $(seq 9); do echo 3 1; done; echo 2 0; } >"$T/state/matches"
echo 0 >"$T/state/normal-ends-in"
first=$(place 12)
# The one-minute mock countdown must leave a stats poll between its start and its end,
# even if the request to plan it crosses the wall clock's next second.
countdown --go "$T/f12" || fail "publish --go: $out"
rm "$T/state/matches" "$T/state/normal-ends-in"
F=$(place 12)
check "publish --go: goes on in the same folder, uploads nothing again" bash -c "test '$F' = '$first' && ! grep -q 'cat > $F/.*zip.part\|docker load' <<<\"\$1\"" _ "$out"
check "publish --go: plans the maintenance from the jump host, once everything is staged" test "$(admin_log)|$(cat "$T/state/admin-staged.log")" = "plan 1|plan 1 staged"
says "publish --go: waits for the normal match" "1 match(es) waited for"
check "publish --go: ... then says what the stop ends, before it stops" in_order "$out" '1 match(es) waited for' '2 match(es) running now: they end WITHOUT RESULTS' 'compose stop srp26'
check "publish: the new files are in place, the revision set" in_place 12
check "publish: the ZIP goes in while the server is stopped" test "$(tail -n 1 "$T/zip-at-start")" = "$(sha256sum <"$T/f12/game/Survarium-0.26g-srp-files.zip" | cut -c1-64)"
check "publish: the new image runs, under the name a restart runs" bash -c "test \"\$(cat $T/docker/running)\" = \"\$(cat $T/docker/latest)\" && test \"\$(cat $T/docker/running)\" != '$running_before'"
check "publish: the settings: the exe's sum set, the rest as it was" bash -c "grep -qx '$(exe_line "$T/live/download/Survarium-0.26g-srp-files.zip")' $T/live/.env && test \$(grep -Evc '^SRP_(MIN_PATCH_REVISION|RELEASED_EXE_SHA256)=' $T/live/.env) = 5"
check "publish: srp.db of before the release is kept, on the jump host too" bash -c "name=\$(cat $F/srp-db.name) && test -s $F/\$name && cmp -s $F/\$name $T/backups/\$name"
check "publish: the bots' files are in the volume" cmp -s "$T/bot-data/bot-routes/routes-t.json" "$T/volume/mapdata/bot-routes.json"
check "publish: the folder on the host says released, and has the log" bash -c "grep -qx released $F/state && grep -q 'REVISION 12 IS OUT' $F/release.log"
says "publish: checks /patches and what the site hands out" "/api/client-files: the new ZIP .* min-revision 12"
check "publish: frees the lock, leaves nothing half done" bash -c "test ! -e $T/lock && ! ls $T/live/download/.*.new $F/*.part 2>/dev/null"
# The record.
record=$(git -C "$T/origin.git" log -1 --format=%B 'main^2')
check "publish: the tag is on the commit built, and marks its rows as released" bash -c \
    "test \"\$(git -C $T/origin.git rev-parse '026g-rev12^{commit}')\" = $released && git -C $T/origin.git cat-file tag 026g-rev12 | grep -q 'The rows of release/content.tsv here are released' && git -C $T/origin.git cat-file tag 026g-rev12 | grep -q '^tagger the owner <owner@example.org>'"
check "publish: the record is merged: REVISION, the table's row after the last, the changelog's entry" bash -c \
    "test \"\$(git -C $T/origin.git log -1 --format=%s main)\" != '' && git -C $T/origin.git show main:srp-026g/client-patches/patch_026g.py | grep -qx 'REVISION = 12' && git -C $T/origin.git show main:srp-026g/client-patches/README.md | grep -A1 '^| Revision 11 |' | grep -q '^| Revision 12 | Released .*Shipped: #7 A feature .| with a bar\. .*No content patch of its own |' && git -C $T/origin.git show main:CHANGELOG-SKHID-026G.md | grep -qx -- '- TODO: #7 A feature | with a bar'"
check "publish: ... with the pages and the item tables of the folder, the list as it was" bash -c \
    "git -C $T/origin.git show main:srp-026g/servers/web-server/maps/page.js | grep -q '^built from' && git -C $T/origin.git show main:srp-026g/docs/data/equipment.tsv | grep -q 'item_a.12' && cmp -s <(git -C $T/origin.git show main:release/patches.tsv) $T/patches.tsv"
check "publish: ... \"Release revision 12\" by the owner, no other name in it" bash -c \
    "test \"\$(git -C $T/origin.git log -1 --format='%s|%an' 'main^2')\" = 'Release revision 12|the owner' && ! grep -qi 'co-authored\|claude' <<<\"\$1\"" _ "$record"
check "publish: the torrent's item goes on the DHT" bash -c "tail -n 1 $T/publish-dht.args | grep -q '/f12/game/skhid-rev12.torrent'"
says "publish: names what is left to do" "Left to do: word the entry of 12"
run --go "$T/f12" || fail "publish, again after it all: $out"
check "publish: the same command once more changes nothing" bash -c "grep -q 'what is left is its record' <<<\"\$1\" && ! grep -q ' up -d\|cat >>\|docker load' <<<\"\$1\"" _ "$out"

# ------------------------------------------------------------------------ 13: a patch, Dropbox, a cut line
echo "crates 2" >"$src/crates/a/src/lib.rs"
printf 'next\ta new kit before the start (#8)\n' >>"$sim"
commit "server code"
merge_pr 8 "Another feature"
make_folder 13 12 "$T/r13/resources.db.patch_13"
new13=$T/f13/content/resources.db.patch_13
touch "$T/no-room"
: >"$T/state/admin.log"
refused "publish: no room for the patch on the patches server" "room on the patches server: under 1 MB free, and the patch wants" "$T/f13"
rm "$T/no-room"
refused "publish: no Dropbox account and no word about it" "a new patch must go to Dropbox too" "$T/f13" '/^SKHID_DROPBOX=/d'
export SKHID_TEST_PIECE=1024 SKHID_RELEASE_ENV
SKHID_RELEASE_ENV=$on_dropbox
size13=$(stat -c %s "$new13")
echo 1 >"$T/ssh-cut"
run --go "$T/f13" && fail "publish: released over a dead line"
says "publish: a line that stays dead ends the run" "the upload of resources.db.patch_13 was cut ten times in a row"
got=$(stat -c %s "$T/patches/resources.db.patch_13.tmp")
check "publish: ... what arrived stays, more than a piece, less than the whole" test "$got" -gt 1024 -a "$got" -lt "$size13"
check "publish: ... offered to nobody, nothing planned, the lock free" test "$(ls "$T/patches/resources.db.patch_13" 2>/dev/null)|$(admin_log)|$(ls "$T/lock" 2>/dev/null)" = "||"
rm "$T/ssh-cut"
: >"$T/args"
run "$T/f13" || true
says "publish: the next run goes on from what arrived" "the patch is there in part ($got bytes): the upload goes on from there"
check "publish: ... only the rest is sent" test "$(grep -c 'patches cat >> ' "$T/args")" -le $(((size13 - got + 1023) / 1024))
check "publish: ... the patch is whole, no part left" bash -c "cmp -s $new13 $T/patches/resources.db.patch_13 && test ! -e $T/patches/resources.db.patch_13.tmp"
check "publish: ... and on Dropbox" cmp -s "$new13" "$T/dropbox/resources.db.patch_13"
says "publish: the plan says replays are cut" "Replays recorded before revision 13 can no longer be watched (a new kit before the start (#8))"
# A build mended after that: never offered, so replaced in both places.
printf 'z' >"$T/p13/gameplay/items/more.txt"
"$bin" pack --dir "$T/p13" --out "$T/r13/resources.db.patch_13" >/dev/null 2>&1 || { rm "$T/r13/resources.db.patch_13" && "$bin" pack --dir "$T/p13" --out "$T/r13/resources.db.patch_13" >/dev/null; }
old_place=$(place 13)
sleep 1
make_folder 13 12 "$T/r13/resources.db.patch_13"
echo 1 >"$T/dropbox.cut"
run --go "$T/f13" && fail "publish: released without Dropbox"
rm "$T/dropbox.cut"
says "publish: a line to Dropbox that stays dead ends the run" "resources.db.patch_13 is not on Dropbox: .*the next run goes on from 1024 bytes"
: >"$T/dropbox.log"
run --go "$T/f13" || fail "publish 13: $out"
check "publish: ... and the next goes on with that upload" bash -c "grep -q 'an earlier run got to 1024 of' $T/f13/publish/dropbox.log && ! grep -q upload_session/start $T/dropbox.log"
check "publish: a patch of an earlier build, never offered, is replaced in both places" bash -c "cmp -s $new13 $T/patches/resources.db.patch_13 && cmp -s $new13 $T/dropbox/resources.db.patch_13"
check "publish: ... what that build had staged is gone" bash -c "grep -qx stopped $old_place/state && test ! -e $old_place/server-game-data.db"
check "publish: 13 is in place" in_place 13
address='https://dl.dropboxusercontent.com/scl/fi/abc123/resources.db.patch_13?rlkey=key123&dl=1'
check "publish: srp has the patch's Dropbox address to give first" grep -qxF "$(printf 'resources.db.patch_13\t%s\t1' "$address")" "$T/volume/mirrors.tsv"
check "publish: the record lists the patch, Dropbox before the patches server" bash -c \
    "git -C $T/origin.git show main:release/patches.tsv | tail -n 1 | grep -qxF \"\$1\"" _ "$(printf 'resources.db.patch_13\t%s\t%s\t%s %s' "$(sha256sum <"$new13" | cut -d' ' -f1)" "$(stat -c %s "$new13")" "$address" "$P/resources.db.patch_13")"
check "publish: ... shipped since 12 only, 13 for \`next\`" bash -c \
    "git -C $T/origin.git show main:srp-026g/client-patches/README.md | grep '^| Revision 13 |' | grep -q 'Shipped: #8 Another feature\. ' && git -C $T/origin.git show main:srp-026g/crates/session/src/v026g/simulation_changes.tsv | grep -qx \$'13\ta new kit before the start (#8)'"
check "publish: the new source is in the live tree, the old one kept" bash -c "grep -qx 'crates 2' $T/live/crates/a/src/lib.rs && tar -xzOf $(place 13)/old-src.tgz crates/a/src/lib.rs | grep -qx 'crates/a/src/lib.rs 1'"

# ------------------------------------------------------------------------ 14: a failed check, and back
next_release() { # <revision>: main as the record left it, a patch, a folder over the last
    git -C "$T/repo" pull -q --ff-only origin main
    commit "for $1"
    new_patch "$1"
    make_folder "$1" "$(($1 - 1))" "$T/r$1/resources.db.patch_$1"
}
SKHID_RELEASE_ENV=$T/release.env
next_release 14
: >"$T/state/admin.log"
before=$(tree) data_before=$(cat "$T/volume/srp.db") running_before=$(cat "$T/docker/running") starts=$(cat "$T/docker/starts")
echo "ERROR srp: cannot load the 0.26g accounts: the kept accounts name what the server's game data (x) lacks; item 99" >"$T/refuse-start"
run --go "$T/f14" && fail "publish: a refused start is released"
says "publish: the server refusing to start: why" "  > ERROR srp: cannot load the 0.26g accounts"
says "publish: ... put back by itself" "rolled back: srp26 .*/patches .* as before"
check "publish: ... every file, the settings, the image as before" test "$(tree)|$(cat "$T/docker/running")|$(cat "$T/docker/latest")" = "$before|$running_before|$running_before"
check "publish: ... srp.db as before the release, started once more" test "$(cat "$T/volume/srp.db")" = "$data_before"$'\n'"start $((starts + 1)) $running_before"
check "publish: ... the folder says so, the lock is free, no record" bash -c "grep -qx rolled-back $(place 14)/state && test ! -e $T/lock && ! git -C $T/origin.git rev-parse -q --verify refs/tags/026g-rev14 >/dev/null"
# What the site hands out is not the release's.
echo 13 >"$T/state/client-files-min"
sleep 1
run --go "$T/f14" && fail "publish: a site without the release is released"
rm "$T/state/client-files-min"
says "publish: the site not handing out the new files: put back too" "/api/client-files says min-revision 13, not 14"
check "publish: ... as before" test "$(tree)" = "$before"
# srp making no copy of srp.db.
touch "$T/no-backup"
run --go "$T/f14" && fail "publish: released without a copy of srp.db"
rm "$T/no-backup"
says "publish: no copy of srp.db, no release" "srp made no backup of srp.db at its start"
check "publish: ... as before" test "$(tree)" = "$before"

# The way back by hand, as the skill gives it, for the day publish itself is broken: publish killed right after
# the new server started, then the lines between the skill's marks, run on the host.
echo ' up -d --no-deps' >"$T/die-at"
run --go "$T/f14" && fail "publish: killed, and it says released"
F=$(place 14)
check "by hand: publish died in the swap: the new files in place, the lock left" bash -c "grep -qx swapping $F/state && grep -qx SRP_MIN_PATCH_REVISION=14 $T/live/.env && test -e $T/lock"
sed -n '/^# back by hand$/,/^# end$/p' "$root/.claude/skills/skhid-release/SKILL.md" >"$T/by-hand.sh"
check "by hand: the skill has the commands" test "$(wc -l <"$T/by-hand.sh")" -ge 8
(cd "$T/live" && sed "s|^R=.*|R=${F##*/}|; s|^V=.*|V=$T/volume|" "$T/by-hand.sh" | bash -e) >"$T/by-hand.log" 2>&1 || fail "by hand: $(cat "$T/by-hand.log")"
check "by hand: ... every file, the settings, the image as before" test "$(tree)|$(cat "$T/docker/running")|$(cat "$T/docker/state")" = "$before|$running_before|running"
check "by hand: ... srp.db as before the release" bash -c "! grep -q 'start .* $(cat "$F/image.new" 2>/dev/null || echo none)' $T/volume/srp.db"
rm -rf "$T/lock"

# The same, but put back by other hands, without the mark: the next run touches nothing of it.
echo swapping >"$F/state"
printf 'a match since\n' >>"$T/volume/srp.db"
starts=$(cat "$T/docker/starts")
status=0
run "$T/f14" || status=$?
says "publish: a server put back by hand since is left alone" "it was put back since, by hand: revision 13 runs. Nothing is touched"
check "publish: ... srp.db keeps what players did, no start, and it goes on to the question" bash -c \
    "grep -qx 'a match since' $T/volume/srp.db && test $(cat "$T/docker/starts") = $starts && test $status = 3 && grep -qx rolled-back $F/state"

# A run that died in the swap, looked at by the next: down, so it is put back; up, so it is finished.
check "by hand: ... the folder says so" grep -qx rolled-back "$F/state"
sleep 1
echo 'mv -f download/.Survarium-0.26g-srp-files.zip.new' >"$T/die-at"
run --go "$T/f14" && fail "publish: killed before the start, and it says released"
rm -rf "$T/lock"
run --go "$T/f14" && fail "publish: a server that is down is taken for released"
says "publish: after a death with the server down: put back" "rolled back: srp26"
check "publish: ... as before" test "$(tree)|$(cat "$T/docker/state")" = "$before|running"
sleep 1
echo ' up -d --no-deps' >"$T/die-at"
run --go "$T/f14" && fail "publish: killed after the start, and it says released"
rm -rf "$T/lock"
starts=$(cat "$T/docker/starts")
touch "$T/gh-merge-fails"
run --go "$T/f14" && fail "publish: an open record is no success"
rm "$T/gh-merge-fails"
says "publish: after a death with the new server up: finished, not swapped again" "it is: the release is out"
check "publish: ... no second start, srp.db of before kept" bash -c "test $(cat "$T/docker/starts") = $starts && test -s \$(ls -d $T/live/release-rev14-* | tail -n 1)/srp-db.name"
check "publish: ... 14 is in place" in_place 14
says "publish: a record gh may not merge: said" "is OPEN, NOT MERGED"
: >"$T/gh.log"
run "$T/f14" || fail "publish, for the record alone: $out"
check "publish: the next run merges it, opens no second one, touches no server" bash -c \
    "grep -q '^gh pr merge' $T/gh.log && ! grep -q '^gh pr create' $T/gh.log && test $(cat "$T/docker/starts") = $starts && git -C $T/origin.git show main:srp-026g/client-patches/patch_026g.py | grep -qx 'REVISION = 14'"

# ------------------------------------------------------------------------ 15: the maintenance
next_release 15
: >"$T/state/admin.log"
before=$(tree)
echo 1000 >"$T/state/busy"
countdown --go "$T/f15" && fail "publish: released over a match that does not end"
says "publish: a match that does not end stops it" "match(es) still running 15 min after the planned time"
check "publish: ... the maintenance cancelled, nothing in place, what is staged kept" bash -c "test '$(admin_log)' = 'plan 16 cancel' && test \"\$1\" = \"\$2\" && grep -qx staging $(place 15)/state" _ "$(tree)" "$before"
# Ctrl-C while it waits.
: >"$T/state/admin.log"
: >"$T/log"
python3 -c 'import os, signal, sys
for s in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP): signal.signal(s, signal.SIG_DFL)
os.execvp(sys.argv[1], sys.argv[1:])' setsid -w "$here/publish" --go "$T/f15" </dev/null >"$T/out" 2>&1 &
waiting=$!
for _ in $(seq 300); do if grep -q 'match(es) waited for' "$T/out"; then break; fi; sleep 0.1; done
kill -INT "$(sed -n 's/.*pid \([0-9]*\),.*/\1/p' "$T/lock/owner")"
status=0
wait "$waiting" || status=$?
out=$(cat "$T/out") && cat "$T/out" >>"$T/outputs"
check "publish: Ctrl-C while it waits: cancels the maintenance, says so, frees the lock" bash -c \
    "test $status = 1 && test '$(admin_log)' = 'plan 16 cancel' && test ! -e $T/lock && test \"\$1\" = \"\$2\" && grep -q 'interrupted' <<<\"\$3\"" _ "$(tree)" "$before" "$out"
rm "$T/state/busy"
# No match: the swap comes 30 s after the look, not at the countdown's end.
: >"$T/state/admin.log"
echo 600 >"$T/state/normal-ends-in"
countdown --go "$T/f15" || fail "publish 15: $out"
rm "$T/state/normal-ends-in"
says "publish: no match for 30 s: the swap at once" "none has run for 30 s: the swap now"
check "publish: 15 is in place, planned once" bash -c "test '$(admin_log)' = 'plan 11'"
check "publish: ... the files" in_place 15

# ------------------------------------------------------------------------ 16: --now, and what players lose
touch "$T/built-missing"
next_release 16
rm "$T/built-missing"
cp -a "$T/f16" "$T/kept-map"
printf 'level_t/day_2\t=\n' >"$T/kept-map/server/bot-maps.tsv"
seal "$T/kept-map"
mv "$T/volume/mapdata/level_t_day_2.mapdata" "$T/away"
run --dry-run "$T/kept-map" || fail "publish without the earlier map: $out"
says "publish: an unchanged map is missing on the server" "level_t/day_2 (the server has not its map file as listed)"
mv "$T/away" "$T/volume/mapdata/level_t_day_2.mapdata"
: >"$T/state/admin.log"
printf '4 2\n' >"$T/state/matches"
run --now "$T/f16" || true
says "publish --now: the plan says every match ends, at once" "^MATCHES      all 4 end at once, WITHOUT RESULTS"
says "publish: a map that will have no bots is named before the yes" "NO PLAYER VS BOTS from the swap on 1 map(s): level_t/day_2"
says "publish --now: ... and how to go on keeps it" "On the yes: release/publish --go --now $T/f16"
run --now --go "$T/f16" || fail "publish --now: $out"
rm "$T/state/matches"
check "publish --now: no maintenance; 16 is in place" bash -c "test -z '$(admin_log)' && $(declare -f in_place); T=$T; in_place 16"
says "publish --now: ... says how many matches it ended" "4 match(es) running now: they end WITHOUT RESULTS"

# ------------------------------------------------------------------------ --test: the same folder, elsewhere
next_release 17
refs=$(git -C "$T/origin.git" for-each-ref) published=$(ls "$T/patches")
: >"$T/gh.log"
: >"$T/publish-dht.args"
expect_refused "publish --test refuses the live patches server's address" "is the production patches URL" \
    env SKHID_RELEASE_ENV="$(changed_env "s|^SKHID_TEST_PATCHES_URL=.*|SKHID_TEST_PATCHES_URL=$P/|")" "$here/publish" --test --go "$T/f17"
expect_refused "publish --test refuses the live patches server's folder" "is the production patches folder" \
    env SKHID_RELEASE_ENV="$(changed_env "s|^SKHID_TEST_PATCHES_SSH=.*|SKHID_TEST_PATCHES_SSH=patches|; s|^SKHID_TEST_PATCHES_DIR=.*|SKHID_TEST_PATCHES_DIR=$T/patches/|")" "$here/publish" --test --go "$T/f17"
python3 -c 'import sys, zipfile; zipfile.ZipFile(sys.argv[1], "a").writestr("game/torrent/skhid.torrent", "signed")' "$T/f17/game/Survarium-0.26g-srp-files.zip"
seal "$T/f17"
SKHID_RELEASE_ENV=$on_dropbox
run --test "$T/f17" || true
says "publish --test: says where it goes" "REVISION 17 IS READY (THE TEST ENVIRONMENT, NOT THE PLAYERS)"
run --test --go "$T/f17" || fail "publish --test: $out"
SKHID_RELEASE_ENV=$T/release.env
check "publish --test: the patch on the test patches server alone, not on Dropbox" bash -c "cmp -s $T/r17/resources.db.patch_17 $T/patches-test/resources.db.patch_17 && test \"\$(ls $T/patches)\" = \"\$1\" && test ! -e $T/dropbox/resources.db.patch_17" _ "$published"
says "publish --test: its own compose project" "docker compose -p srptest up -d --no-deps --force-recreate srp26"
check "publish --test: the ZIP there has no torrent of the players'" bash -c "! python3 -c 'import sys, zipfile; print(zipfile.ZipFile(sys.argv[1]).namelist())' $T/live/download/Survarium-0.26g-srp-files.zip | grep -q torrent"
check "publish --test: the patch's address through mirrors.tsv, as live" grep -q "^resources.db.patch_17"$'\t'"http://127.0.0.1:$test_patches_port/resources.db.patch_17"$'\t1' "$T/volume/mirrors.tsv"
check "publish --test: no tag, no pull request, no DHT" test "$(git -C "$T/origin.git" for-each-ref)|$(cat "$T/gh.log")|$(cat "$T/publish-dht.args")" = "$refs||"
check "publish --test: no copy of srp.db to the jump host" bash -c "! ls $T/backups | grep -qxF \"\$(cat $(place 17)/srp-db.name)\""

# ------------------------------------------------------------------------ release/rollback, by hand later
refresh=$(basename "$(place 17)")
out=$("$here/rollback" --test 2>&1) || fail "rollback (the list): $out"
check "rollback lists the release folders with their state" has "$out" "$refresh  released"
out=$(yes_to "$here/rollback" --test --keep-db "$refresh") || fail "rollback --keep-db: $out"
check "rollback: the release before is in place" in_place 16
expect_refused "rollback refuses what is not a release folder" "not the name of a release folder" "$here/rollback" "../etc"
# srp.db of a newer step: it says which script takes it back.
echo "ERROR srp: cannot load the 0.26g accounts: the database is version 40, newer than this srp knows (39); run a newer srp or restore a backup" >"$T/refuse-start"
out=$(yes_to "$here/rollback" --test --keep-db "$refresh" || true)
rm -f "$T/refuse-start"
check "rollback --keep-db: a newer step of srp.db: names the script" has "$out" "python3 db-back-to-39.py $T/volume/srp.db "
check "rollback --keep-db: ... which the repository has" test -f "$here/db-back-to-39.py"
check "rollback --keep-db: ... srp26 stopped, not looping" test "$(cat "$T/docker/state")" = stopped
# Players own items the old data lacks: forward then, and the way to the release again.
echo "ERROR srp: cannot load the 0.26g accounts: the kept accounts name what the server's game data (x) lacks; item 14" >"$T/refuse-start"
out=$(yes_to "$here/rollback" --test --keep-db "$refresh" || true)
rm -f "$T/refuse-start"
check "rollback: srp refusing the old files: roll forward" has "$out" "roll forward with a fixed patch"
back=$(grep -A1 'To put the release back as it was:' <<<"$out" | tail -n 1)
(bash -c "$back") >/dev/null 2>&1 || fail "the way back to the release: $back"
check "rollback: ... its way back puts the release in place again" bash -c "grep -qx SRP_MIN_PATCH_REVISION=17 $T/live/.env && test \$(cat $T/docker/state) = running"

# ------------------------------------------------------------------------ no secret anywhere
for secret in "$token" "$admin_path" dropbox-t0ken SRP_DAILY_BONUS=5; do
    check "publish: no secret in an output, a log or a command line ($(cut -c1-3 <<<"$secret")...)" bash -c \
        "! grep -rqF -- '$secret' $T/outputs $T/args $T/log $T/f*/publish && ! grep -qF -- '$secret' $T/live/release-rev*/release.log"
done
check "publish: the admin page was asked through curl's stdin, on the jump host" grep -qE "^ssh (-o [^ ]+ )*jump curl .* -K -$" "$T/args"
check "publish: no other container was ever run on a host" bash -c "! grep -q '^docker run' $T/log"
unset SKHID_TEST_PIECE GIT_CONFIG_GLOBAL GIT_CONFIG_SYSTEM
SKHID_RELEASE_ENV=$T/release.env
