#!/usr/bin/env bash
# The release scripts against stand-ins, on this machine only: ssh runs the
# command here (so the jump host, the live host and the patches servers are
# folders under a temporary one), caddy and systemctl only log, docker plays
# srp26 (a container that stops, starts and is made anew from an image ID,
# its volume a folder holding srp.db; a start writes to srp.db, makes the
# site's /patches that of the server data in place and ends the maintenance,
# or refuses, as srp does when the data does not suit it), and small HTTP
# servers stand for the patches servers and the site with its admin page.
# Nothing is sent anywhere. Every confirmation is answered by a pipe (setsid:
# no terminal to ask). ssh, curl and docker log their arguments, to check
# that no secret is in a command line.
#
#   nix shell nixpkgs#python3 nixpkgs#shellcheck -c release/test.sh
#
# Needs python3 (the HTTP servers, a ZIP) and the release srp-game-data
# (built if missing); shellcheck runs if there is one. SRP_026G_EXE (the
# original 0.26g survarium.exe) adds a real exe build in the dev shell.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(dirname "$here")
command -v python3 >/dev/null || { echo "test.sh: python3 is needed" >&2; exit 1; }

if command -v shellcheck >/dev/null; then
    (cd "$here" && shellcheck -x -s bash lib.sh build-patch build-content upload-patch dropbox-upload add-mirror build-server-db build-base upload-base build-site check-bakes pack-bakes plan build-zip build-torrent build-bootstrap publish-dht make-signing-key deploy rollback setup-patches-server release.sh bot-data world-corpus precheck test.sh &&
        shellcheck -s sh host-rollback.sh host-bot-data.sh)
    echo "ok   shellcheck"
else
    echo "skip shellcheck (none here)"
fi

# Skhid-get.bat's making (build_torrent.py bootstrap), without pwsh; its
# PowerShell runs in test_bootstrap.py with pwsh.
if out=$(python3 -I "$here/test_bootstrap.py" Script 2>&1); then echo "ok   the bootstrap script is made (test_bootstrap.py Script)"; else
    echo "FAIL the bootstrap script is made (test_bootstrap.py Script): $out"
    exit 1
fi
# build-content's memory budget: the grass world's size and the MEMORY_KNOWN rows.
if out=$(python3 -I "$here/test_memory_budget.py" 2>&1); then echo "ok   the memory budget (test_memory_budget.py)"; else
    echo "FAIL the memory budget (test_memory_budget.py): $out"
    exit 1
fi
# build-content's compaction of binary configs (config_compact.py): the same tree, no unreached bytes.
if out=$(python3 -I "$here/test_config_compact.py" 2>&1); then echo "ok   the configs' compaction (test_config_compact.py)"; else
    echo "FAIL the configs' compaction (test_config_compact.py): $out"
    exit 1
fi

bin=${SRP_GAME_DATA_BIN:-$root/srp-026g/target/release/srp-game-data}
if [[ ! -x $bin ]]; then
    (cd "$root" && nix develop ./srp-026g -c bash -c \
        'cd srp-026g && cargo build --quiet --release -p resources-db --bin srp-game-data')
fi
export SRP_GAME_DATA_BIN=$bin
# This machine's nix and dirname, before the stand-ins (build-zip's exe step
# runs for real with them alone, below).
real_nix=$(command -v nix) real_dirname=$(command -v dirname)

T=$(mktemp -d)
pids=()
cleanup() {
    local pid
    for pid in "${pids[@]}"; do kill "$pid" 2>/dev/null || true; done
    rm -rf "$T"
}
trap cleanup EXIT
mkdir -p "$T/bin" "$T/patches" "$T/patches-test" "$T/site/api" "$T/live/download" "$T/work" "$T/volume" "$T/docker/tags"
# The scripts' cache (the URLs checked, the stock db's sha256) is the test's.
export XDG_CACHE_HOME=$T/cache

# The stand-ins.
# srp-check-game-data: the test's stock db is no game data; it says yes
# unless $TEST_DIR/check-data-fails is there.
cat >"$T/bin/srp-check-game-data" <<'EOF'
#!/usr/bin/env bash
if [[ -e $TEST_DIR/check-data-fails ]]; then
    echo "$1: srp would not start on it: golden weapons with default modifications" >&2
    exit 1
fi
echo "$1: srp starts on it"
EOF
chmod +x "$T/bin/srp-check-game-data"
export SRP_CHECK_GAME_DATA_BIN=$T/bin/srp-check-game-data
# srp-item-tables <data> --dir <dir>: the tables are $TEST_DIR/item-tables/*
# (a file there that differs from <dir>'s is written and its change said),
# none there: every table unchanged; its arguments a line of
# $TEST_DIR/item-tables.args. $TEST_DIR/item-tables-panics: it panics;
# $TEST_DIR/item-tables-record-fails: it fails writing into a record.
cat >"$T/bin/srp-item-tables" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"$TEST_DIR/item-tables.args"
dir=$3
if [[ -e $TEST_DIR/item-tables-panics ]]; then
    echo "thread 'main' panicked at src/item_tables.rs: a weapon config" >&2
    exit 101
fi
if [[ -e $TEST_DIR/item-tables-record-fails && $dir == */record/srp-026g/docs/data ]]; then
    echo "$dir/weapons.tsv: Permission denied" >&2
    exit 1
fi
mkdir -p "$dir"
for f in equipment.tsv weapons.tsv; do
    new=$TEST_DIR/item-tables/$f
    if [[ ! -f $new ]] || cmp -s "$new" "$dir/$f"; then
        echo "$f: unchanged"
    else
        echo "$f: 1 change(s)"
        echo "  item_a: weight_kg 3 -> 2.5"
        cp "$new" "$dir/$f"
    fi
done
EOF
chmod +x "$T/bin/srp-item-tables"
export SRP_ITEM_TABLES_BIN=$T/bin/srp-item-tables
# srp-world-check: the release runs none (the owner, 2026-11-27). A call is
# a line of $TEST_DIR/world-check.args, and fails: none is expected.
cat >"$T/bin/srp-world-check" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"$TEST_DIR/world-check.args"
echo "FAILED: release.sh runs no world check" >&2
exit 1
EOF
chmod +x "$T/bin/srp-world-check"
export SRP_WORLD_CHECK_BIN=$T/bin/srp-world-check
# srp-build-maps --files <mapdata> <project>...: its arguments and its
# SRP_GAME_DATA a line of $TEST_DIR/build-maps.args, its start log on stderr
# (which must not be read as names); each project's line names no built
# file (the list has none to find), unless $TEST_DIR/built-missing is there:
# then three names the list lacks. srp-build-maps <mapdata> <built>
# <project>... (release/build-bot-maps): its grid memo settings a line of
# $TEST_DIR/build-maps.memo, a file a project in <built>, and with a memo
# a segment in the memo's folder.
cat >"$T/bin/srp-build-maps" <<'EOF'
#!/usr/bin/env bash
printf '%s SRP_GAME_DATA=%s\n' "$*" "${SRP_GAME_DATA:-}" >>"$TEST_DIR/build-maps.args"
if [[ $1 != --files && $# -ge 3 ]]; then
    printf 'SRP_GRID_MEMO=%s SRP_GRID_MEMO_DIR=%s\n' "${SRP_GRID_MEMO:-}" "${SRP_GRID_MEMO_DIR:-}" >>"$TEST_DIR/build-maps.memo"
    built=$2
    shift 2
    for project in "$@"; do
        printf 'grid of %s\n' "$project" >"$built/grid-${project//\//_}.bin"
    done
    if [[ ${SRP_GRID_MEMO:-off} != off ]]; then
        mkdir -p "$SRP_GRID_MEMO_DIR/world" && : >"$SRP_GRID_MEMO_DIR/world/rim.line.$RANDOM.seg"
    fi
    exit 0
fi
[[ $1 == --files ]] || exit 2
echo "srp-build-maps --files: game data: ${SRP_GAME_DATA:-unset}; walk cap the grids fly 4.0810 m/s (rim jumps on)" >&2
shift 2
for project in "$@"; do
    if [[ -e $TEST_DIR/built-missing ]]; then
        printf '%s\tgrid-00000000000000aa.bin\tsight-00000000000000bb.bin\ttactics-00000000000000cc.bin\n' "$project"
    else
        printf '%s\n' "$project"
    fi
done
# With $TEST_DIR/fastest-outside: the server data's fastest bot is outside the
# grids' band, a WARNING in the start log (bots/tuning/grid.rs).
if [[ -e $TEST_DIR/fastest-outside ]]; then
    echo "srp-build-maps --files: WARNING: fastest bot movement level 0.9000 (the game data's; the grids fly a fixed 1.11, band 1.00-1.20, in no key): OUTSIDE the band: the grids' fastest-kit flight no longer stands for the fastest bot's speed; a new GRID_FASTEST_LEVEL renames every file" >&2
fi
EOF
chmod +x "$T/bin/srp-build-maps"
export SRP_BUILD_MAPS_BIN=$T/bin/srp-build-maps
# The exe patches' self-test (release.sh, from the preflight on, as soon as
# it knows the commit): its arguments (the commit's checkout, the original exe) a line of
# $TEST_DIR/selftest.args; $TEST_DIR/selftest-fails: a check fails;
# $TEST_DIR/selftest-hangs: it runs on (a sleep of its own; both PIDs in
# $TEST_DIR/selftest.pids). It links the stand-in build-zip's arena.
cat >"$T/bin/selftest" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"$TEST_DIR/selftest.args"
echo "  ok    the PE parses"
echo "arena sha256 $(printf arena | sha256sum | cut -c1-64)"
if [[ -e $TEST_DIR/selftest-hangs ]]; then
    sleep 300 &
    printf '%s %s\n' "$$" "$!" >"$TEST_DIR/selftest.pids"
    wait
fi
if [[ -e $TEST_DIR/selftest-fails ]]; then
    echo "  FAIL  the default build: nothing of the original aims inside the bytes a write changed in .text; 0x265e73 -> (0x2845bf, 0x2845c3)"
    printf '\n1 FAILED\n'
    exit 1
fi
printf '\nall checks passed\n'
EOF
chmod +x "$T/bin/selftest"
export SKHID_SELFTEST_BIN=$T/bin/selftest
cat >"$T/bin/ssh" <<'EOF'
#!/usr/bin/env bash
# ssh [-o <option>]... <host> <command>: runs the command here.
printf 'ssh %s\n' "$*" >>"$TEST_ARGS"
while [[ $1 == -o ]]; do shift 2; done
printf '%s\n' "$1" >>"$TEST_LOG"
if [[ -e $TEST_DIR/ssh-fails-$1 ]]; then exit 255; fi
exec bash -c "$2"
EOF
cat >"$T/bin/curl" <<EOF
#!/usr/bin/env bash
printf 'curl %s\n' "\$*" >>"\$TEST_ARGS"
exec $(command -v curl) "\$@"
EOF
for tool in caddy systemctl; do
    cat >"$T/bin/$tool" <<EOF
#!/usr/bin/env bash
printf '$tool %s\n' "\$*" >>"\$TEST_LOG"
if [[ -e \$TEST_DIR/$tool-fails ]]; then exit 1; fi
EOF
done
# docker: srp26. $TEST_DIR/docker: `latest` (the ID srp-026g:latest names),
# `running` (the container's image), `state` (running, stopped,
# restarting), `starts` (a count), tags/ (the other tags). A start of srp
# (`up`, `start`) first copies srp.db to the volume's backups/srp-<unix>.db
# (not with $TEST_DIR/no-backup), then appends `start <n> <image>` to it and
# makes the site's /patches that of the data in place (not with
# $TEST_DIR/patches-stale); with $TEST_DIR/refuse-start (once) it keeps
# restarting and logs that file's line (why), backing srp.db up first only
# when the accounts are the reason. `exec` runs in the running container
# (the volume is $TEST_DIR/volume); `run` is refused (no other container is
# ever run on a release's hosts). `load` (of an image built here) names a
# new ID srp-026g:latest; it fails with $TEST_DIR/load-fails.
cat >"$T/bin/docker" <<'EOF'
#!/usr/bin/env bash
printf 'docker %s\n' "$*" >>"$TEST_LOG"
printf 'docker %s\n' "$*" >>"$TEST_ARGS"
live=$TEST_DIR/live/download
state=$TEST_DIR/docker
offered() {
    if [[ -f $live/server-game-data.db ]]; then
        "$SRP_GAME_DATA_BIN" info "$live/server-game-data.db" |
            sed -n 's/^  resources\.db\.\(patch_[0-9]*\) [0-9]* bytes sha256 \([0-9a-f]*\) urls \(.*\)$/\1 \2 \3/p'
    fi
}
backup() { # what srp does when it opens srp.db: VACUUM INTO backups/srp-<unix>.db
    local n max
    [[ -e $TEST_DIR/no-backup ]] && return 0
    mkdir -p "$TEST_DIR/volume/backups"
    n=$(date +%s)
    max=$(ls "$TEST_DIR/volume/backups" | sed -n 's/^srp-\([0-9]*\)\.db$/\1/p' | sort -n | tail -n 1)
    if ((n <= ${max:-0})); then n=$((max + 1)); fi
    cp "$TEST_DIR/volume/srp.db" "$TEST_DIR/volume/backups/srp-$n.db"
}
started() { # the container runs: what srp does at a start
    local n
    backup
    n=$(($(cat "$state/starts") + 1))
    echo "$n" >"$state/starts"
    echo running >"$state/state"
    echo "start $n $(cat "$state/running")" >>"$TEST_DIR/volume/srp.db"
    # The ZIP the site offers from this start on.
    { sha256sum <"$live/Survarium-0.26g-srp-files.zip" 2>/dev/null || echo none; } | cut -c1-64 >>"$TEST_DIR/zip-at-start"
    if [[ ! -e $TEST_DIR/patches-stale ]]; then
        offered | jq -Rn '[inputs | split(" ") | {key: .[0], value: {sha256: .[1], urls: .[2:]}}] | from_entries' >"$TEST_DIR/site/patches"
    fi
    rm -f "$TEST_DIR/state/maint"
}
case $1 in
compose)
    case " $* " in
    *" ps "*) echo c0ffee ;;
    *" stop "*) echo stopped >"$state/state" ;;
    *" start "*) started ;;
    *" logs "*)
        if [[ -s $state/refused ]]; then
            cat "$state/refused"
        else
            echo "INFO game data: /srv/srp/download/server-game-data.db (2 gameplay files, 1 projects; made of resources.db; $(offered | grep -c .) patch(es) offered at /patches)"
            # The match server, of the setting it read at its start.
            sed -n "s/^SRP_RELEASED_EXE_SHA256=\(.*\)$/INFO Executables: the release's own is sha256 \1; a game that reports it is not asked for its file/p" "$TEST_DIR/live/.env"
        fi ;;
    *" up "*)
        cp "$state/latest" "$state/running"
        if [[ -e $TEST_DIR/refuse-start ]]; then
            # srp exits 1 and says why; it never becomes healthy. It opened
            # srp.db (and so backed it up) only when the accounts are the
            # reason.
            if grep -q "cannot load the 0.26g accounts" "$TEST_DIR/refuse-start"; then backup; fi
            { echo "INFO srp starting"; cat "$TEST_DIR/refuse-start"; } >"$state/refused"
            rm "$TEST_DIR/refuse-start"
            echo restarting >"$state/state"
            rm -f "$TEST_DIR/state/maint"
        else
            rm -f "$state/refused"
            started
        fi ;;
    esac ;;
inspect)
    case "$*" in
    *"{{.Image}}"*)
        if [[ "$*" == *"image {{.Image}}"* ]]; then echo "image $(cat "$state/running")"; else cat "$state/running"; fi ;;
    *".Mounts"*) echo "srp26_srp26-data" ;;
    *".State.Status"*)
        case $(cat "$state/state") in
        running) line="running healthy 0" ;;
        restarting) line="restarting starting 3" ;;
        *) line="exited none 0" ;;
        esac
        if [[ "$*" == *".State.StartedAt"* ]]; then line+=" 2026-10-16T12:00:00Z"; fi
        echo "$line" ;;
    esac ;;
volume) echo "mount $TEST_DIR/volume" ;;
image)
    if [[ "$*" == *"latest {{.Id}}"* ]]; then echo "latest $(cat "$state/latest")"; fi ;;
tag)
    if [[ $3 == srp-026g:latest ]]; then echo "$2" >"$state/tags/latest"; cp "$state/tags/latest" "$state/latest"; else echo "$2" >"$state/tags/${3//[:\/]/_}"; fi ;;
rmi) rm -f "$state/tags/${2//[:\/]/_}" ;;
load)
    cat >/dev/null
    if [[ -e $TEST_DIR/load-fails ]]; then echo "Error: unexpected EOF" >&2; exit 1; fi
    echo "sha256:$(date +%s%N | sha256sum | cut -c1-64)" >"$state/latest"
    echo "Loaded image: srp-026g:latest" ;;
exec) # exec <id> <command> <path in /srv/srp/data>...: a running container only
    [[ $(cat "$state/state") == running ]] || { echo "Error response from daemon: container is not running" >&2; exit 1; }
    shift 2
    exec "${@//\/srv\/srp\/data/$TEST_DIR/volume}" ;;
run) echo "docker run: not on a release's hosts" >&2; exit 1 ;;
esac
EOF
# The image built here (lib.sh's build_image): its bytes are the source's
# listing; it fails with $TEST_DIR/build-fails. zstd -dc: cat.
cat >"$T/bin/build-image" <<'EOF'
#!/usr/bin/env bash
printf 'build-image %s\n' "$*" >>"$TEST_LOG"
if [[ -e $TEST_DIR/build-fails ]]; then echo "build: cargo failed" >&2; exit 1; fi
find "$1" -type f | sort >"$2"
EOF
export SKHID_BUILD_IMAGE_BIN=$T/bin/build-image
cat >"$T/bin/zstd" <<'EOF'
#!/usr/bin/env bash
[[ $1 == -dc ]] && exec cat "$2"
echo "zstd $*: not in the stand-in" >&2
exit 1
EOF
chmod +x "$T/bin/"*
export PATH="$T/bin:$PATH" TEST_LOG=$T/log TEST_ARGS=$T/args TEST_DIR=$T
# release.sh and the site: a minute is a second.
export SKHID_TEST_SECONDS_PER_MINUTE=1
: >"$T/log"
: >"$T/args"
mkdir -p "$T/state"
echo "sha256:$(echo one | sha256sum | cut -c1-64)" >"$T/docker/latest"
cp "$T/docker/latest" "$T/docker/running"
echo running >"$T/docker/state"
echo 0 >"$T/docker/starts"
printf 'srp.db schema 1\n' >"$T/volume/srp.db"
# Kept match recordings on the host, which the release no longer reads (it
# runs no world check), and one being written (.part) and another file.
mkdir -p "$T/volume/recordings"
for n in 1 2 3 4; do
    printf 'SRPREC01 match %s\n' "$n" >"$T/volume/recordings/rec026g_20261107-00000${n}_0000000${n}.srprec"
    touch -d "2026-11-07 00:0$n" "$T/volume/recordings/rec026g_20261107-00000${n}_0000000${n}.srprec"
done
: >"$T/volume/recordings/rec026g_20261107-000009_00000009.srprec.part"
: >"$T/volume/recordings/notes.txt"

serve() { # <folder> <port file>: a port answering from it, with "Server: Caddy"
    local port_file=$2
    python3 - "$1" "$port_file" >/dev/null 2>&1 <<'EOF' &
import functools, http.server, sys
class Handler(http.server.SimpleHTTPRequestHandler):
    server_version, sys_version = "Caddy", ""
    def log_message(self, *args): pass
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Handler, directory=sys.argv[1]))
open(sys.argv[2], "w").write(str(server.server_address[1]))
server.serve_forever()
EOF
    pids+=($!)
    local _
    for _ in $(seq 50); do [[ -s $port_file ]] && break; sleep 0.1; done
}
serve "$T/patches" "$T/patches.port"
serve "$T/patches-test" "$T/patches-test.port"
# A mirror: /files/<name> of $T/mirror; /hop/<k>/<name> redirects k times
# (on this host) before it is /files/<name>; /page/<name> is a web page
# (Google Drive's virus-scan page). Each request is a line of
# $T/mirror.log: its path and its Range header (- for none).
mkdir -p "$T/mirror"
python3 - "$T/mirror" "$T/mirror.port" "$T/mirror.log" >/dev/null 2>&1 <<'EOF' &
import http.server, os, sys
root, port_file, log = sys.argv[1:4]
class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args): pass
    def answer(self, status, body, kind="application/octet-stream", location=None):
        self.send_response(status)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        if location:
            self.send_header("Location", location)
        self.end_headers()
        try:
            self.wfile.write(body)
        except OSError:
            pass
    def do_GET(self):
        open(log, "a").write(f"{self.path} {self.headers.get('Range', '-')}\n")
        parts = self.path.split("/")
        if len(parts) == 4 and parts[1] == "hop":
            hops = int(parts[2])
            target = f"/hop/{hops - 1}/{parts[3]}" if hops > 1 else f"/files/{parts[3]}"
            # As Google's: a redirect says it is a web page; only the last
            # answer is the file's.
            return self.answer(302, b"<html>Moved</html>", "text/html; charset=UTF-8", location=target)
        if len(parts) == 3 and parts[1] == "page":
            return self.answer(200, b"<!DOCTYPE html><html><title>Google Drive - Virus scan warning</title></html>",
                               "text/html; charset=utf-8")
        if len(parts) == 3 and parts[1] == "files" and os.path.isfile(os.path.join(root, parts[2])):
            body = open(os.path.join(root, parts[2]), "rb").read()
            asked = self.headers.get("Range", "")
            # Ranges only while root/../mirror.ranges is there (as Google
            # Drive answers them): 206 and Content-Range.
            if asked.startswith("bytes=") and os.path.exists(root + ".ranges"):
                first, last = (int(n) for n in asked[6:].split("-"))
                part = body[first:last + 1]
                self.send_response(206)
                self.send_header("Content-Type", "application/octet-stream")
                self.send_header("Content-Range", f"bytes {first}-{first + len(part) - 1}/{len(body)}")
                self.send_header("Content-Length", str(len(part)))
                self.end_headers()
                return self.wfile.write(part)
            return self.answer(200, body)
        return self.answer(404, b"not found\n", "text/plain")
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
open(port_file, "w").write(str(server.server_address[1]))
server.serve_forever()
EOF
pids+=($!)
for _ in $(seq 50); do [[ -s $T/mirror.port ]] && break; sleep 0.1; done
M=http://127.0.0.1:$(cat "$T/mirror.port")
# The site: its files, and as srp does, the launcher's places (the
# maintenance countdown of $T/state/maint), the admin page at
# /$(cat $T/state/admin-path) (its maintenance tab; the token of
# $T/state/admin-token; the answer holds the token, as the real page's
# does; every request of it, GET or POST, is a line of
# $T/state/admin-seen.log; a plan is a line of $T/state/admin-staged.log,
# saying whether a release folder was staged then), /api/stats saying a
# match runs for the first $T/state/busy asks, or (with $T/state/matches)
# the next line of that file for each ask (its last line once it is the only
# one; "<all> <normal>": that many of them normal), with "last_match_ends_in"
# of $T/state/ends-in when there is one (an srp from before it without),
# with "normal_matches" (all of them unless the line says) and
# "last_normal_match_ends_in" of $T/state/normal-ends-in when there is one
# (an srp from before them without), the launcher's matches with the "Time left"
# of each line of $T/state/page-left (minutes, or - for none yet),
# /api/client-files of the ZIP in place when asked.
python3 - "$T/site" "$T/site.port" "$T/state" "$T/live/download/Survarium-0.26g-srp-files.zip" >/dev/null 2>&1 <<'EOF' &
import functools, glob, hashlib, http.server, math, os, sys, time, urllib.parse
root, port_file, state, zip_path = sys.argv[1:5]
live = os.path.dirname(os.path.dirname(zip_path))
minute = float(os.environ.get("SKHID_TEST_SECONDS_PER_MINUTE", "60"))
def read(name, default=None):
    try:
        return open(os.path.join(state, name)).read().strip()
    except FileNotFoundError:
        return default
class Handler(http.server.SimpleHTTPRequestHandler):
    server_version, sys_version = "Caddy", ""
    def log_message(self, *args): pass
    def stats(self, online, matches, normal=None):
        body = '{"online":%d,"registered":3,"matches":%d,"queued":0' % (online, matches)
        if read("ends-in") is not None:
            body += ',"last_match_ends_in":%d' % int(read("ends-in"))
        if read("normal-ends-in") is not None:
            body += ',"normal_matches":%d,"last_normal_match_ends_in":%d' % (
                matches if normal is None else normal, int(read("normal-ends-in")))
        return self.answer(200, body + "}")
    def answer(self, status, body):
        data = body.encode()
        self.send_response(status)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)
    def do_GET(self):
        if self.path == "/launcher/places/en":
            at = read("maint")
            if at is None:
                text = '<div class="cap">On the server now</div>'
            else:
                # The first poll observes the plan. With a one-second test
                # minute, a busy runner can take longer than the entire
                # countdown to get here from the POST. Start the clock here.
                if at.startswith("plan "):
                    left = int(at.split()[1])
                    with open(os.path.join(state, "maint"), "w") as file:
                        file.write(str(time.time() + left * minute))
                else:
                    left = math.ceil(max(0.0, float(at) - time.time()) / minute)
                text = '<div class="cap warn">' + (f"Maintenance in {left} min" if left else "Maintenance: the server is down") + "</div>"
            rows = "".join("<tr><td class=m>Rudnya</td><td class=e>"
                           + ("&mdash;" if each == "-" else f"&le; {each} min") + "</td></tr>"
                           for each in (read("page-left") or "").split())
            return self.answer(200, "<table><tr><th class=m>Match</th><th class=e>Time left</th></tr>" + rows + "</table>" + text)
        if self.path == "/api/stats" and read("matches"):
            lines = read("matches").split("\n")
            if len(lines) > 1:
                open(os.path.join(state, "matches"), "w").write("\n".join(lines[1:]) + "\n")
            counts = [int(each) for each in lines[0].split()]
            return self.stats(3, counts[0], counts[1] if len(counts) > 1 else None)
        if self.path == "/api/stats" and read("busy"):
            busy = int(read("busy"))
            open(os.path.join(state, "busy"), "w").write(str(busy - 1))
            if busy > 0:
                return self.stats(3, 1)
            return self.stats(0, 0)
        if self.path == "/api/stats" and (read("ends-in") is not None or read("normal-ends-in") is not None):
            return self.stats(0, 0)
        if self.path == "/api/client-files":
            try:
                data = open(zip_path, "rb").read()
            except FileNotFoundError:
                return self.answer(404, "no client files are offered here\n")
            # As srp: the least revision it lets in, its .env's.
            least = ""
            try:
                for line in open(os.path.join(live, ".env")):
                    if line.startswith("SRP_MIN_PATCH_REVISION="):
                        least = "min-revision " + line.split("=", 1)[1].strip() + "\n"
            except FileNotFoundError:
                pass
            # An srp that did not take the setting: $T/state/client-files-min.
            if read("client-files-min") is not None:
                least = "min-revision " + read("client-files-min") + "\n"
            return self.answer(200, f"skhid-client-files 1\nsha256 {hashlib.sha256(data).hexdigest()}\nsize {len(data)}\n{least}")
        if self.path == "/" + read("admin-path", "-"):
            open(os.path.join(state, "admin-seen.log"), "a").write("GET\n")
            return self.answer(200, "<form>the admin page</form>")
        return super().do_GET()
    def do_POST(self):
        open(os.path.join(state, "admin-seen.log"), "a").write(f"POST {self.path}\n")
        if self.path != "/" + read("admin-path", "-"):
            return self.answer(404, "Not found.")
        length = int(self.headers.get("Content-Length", 0))
        form = urllib.parse.parse_qs(self.rfile.read(length).decode())
        field = lambda name: form.get(name, [""])[0]
        log = open(os.path.join(state, "admin.log"), "a")
        token = read("admin-token")
        if field("token") != token:
            log.write("wrong token\n")
            return self.answer(200, "Wrong token.")
        page = f'<input type=hidden name=token value="{token}">'
        if field("tab") != "maint":
            return self.answer(200, page)
        if field("cancel"):
            was = read("maint") is not None
            if was:
                os.remove(os.path.join(state, "maint"))
            log.write("cancel\n")
            return self.answer(200, page + ("Maintenance cancelled." if was else "No maintenance was planned."))
        minutes = int(field("minutes"))
        open(os.path.join(state, "maint"), "w").write(f"plan {minutes}")
        log.write(f"plan {minutes}\n")
        staged = any(open(os.path.join(folder, "state")).read().strip() == "staging"
                     and os.path.isfile(os.path.join(folder, "server-game-data.db"))
                     and os.path.isfile(os.path.join(folder, "Survarium-0.26g-srp-files.zip"))
                     for folder in glob.glob(os.path.join(live, "release-rev*")) if os.path.isfile(os.path.join(folder, "state")))
        open(os.path.join(state, "admin-staged.log"), "a").write(f"plan {minutes} {'staged' if staged else 'NOT staged'}\n")
        return self.answer(200, page + f"Maintenance starts in {minutes} min, at 12:00 UTC.")
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Handler, directory=root))
open(port_file, "w").write(str(server.server_address[1]))
server.serve_forever()
EOF
pids+=($!)
for _ in $(seq 50); do [[ -s $T/site.port ]] && break; sleep 0.1; done
patches_port=$(cat "$T/patches.port")
test_patches_port=$(cat "$T/patches-test.port")
site_port=$(cat "$T/site.port")
P=http://127.0.0.1:$patches_port

# The lists start empty (their comment lines only), whatever the real ones hold.
grep "^#" "$here/game.tsv" >"$T/game.tsv"
grep "^#" "$here/patches.tsv" >"$T/patches.tsv"
grep "^#" "$here/patches-test.tsv" >"$T/patches-test.tsv"
cat >"$T/release.env" <<EOF
SKHID_JUMP=jump
SKHID_LIVE=live
SKHID_LIVE_DIR=$T/live
SKHID_SITE=http://127.0.0.1:$site_port
SKHID_PATCHES_SSH=patches
SKHID_PATCHES_DIR=$T/patches
SKHID_PATCHES_URL=$P
SKHID_PATCHES_CADDYFILE=$T/Caddyfile
SKHID_PATCH_LIST=$T/patches.tsv
SKHID_TEST_PATCH_LIST=$T/patches-test.tsv
SKHID_BASE_LIST=$T/base.tsv
SKHID_TEST_BASE_LIST=$T/base-test.tsv
SKHID_GAME_LIST=$T/game.tsv
SKHID_STOCK_DB=$T/resources.db
SKHID_RELEASE_LOCK=$T/lock
SKHID_BACKUP_DIR=$T/backups
SKHID_DROPBOX=off
EOF
export SKHID_RELEASE_ENV=$T/release.env

failures=0
ok() { echo "ok   $*"; }
fail() { echo "FAIL $*"; failures=$((failures + 1)); }
# expect <what> <pattern> <command...>: the command fails, saying <pattern>.
expect_refused() {
    local what=$1 pattern=$2 out
    shift 2
    if out=$(setsid -w "$@" </dev/null 2>&1); then
        fail "$what: ran ($out)"
    elif grep -q -- "$pattern" <<<"$out"; then
        ok "$what"
    else
        fail "$what: $out"
    fi
}
yes_to() { { yes || true; } | setsid -w "$@" 2>&1; }
check() { # <what> <test...>
    local what=$1
    shift
    if "$@"; then ok "$what"; else fail "$what"; fi
}
has() { grep -q -- "$2" <<<"$1"; }
# The sha256 of a ZIP's game exe, and the line of .env that names it.
exe_sha() { python3 -c 'import hashlib, sys, zipfile; print(hashlib.sha256(zipfile.ZipFile(sys.argv[1]).read("game/binaries/x86/survarium_skhid.exe")).hexdigest())' "$1"; }
exe_line() { echo "SRP_RELEASED_EXE_SHA256=$(exe_sha "$1")"; }
quiet() { "$@" >/dev/null; }
rows() { grep -v '^#' "$1" | cut -f1 | tr '\n' ' ' | sed 's/ $//'; }
changed=0
changed_env() { # <sed expressions>: a copy of release.env changed so; prints its path
    changed=$((changed + 1))
    sed "$1" "$T/release.env" >"$T/changed-$changed.env"
    printf '%s\n' "$T/changed-$changed.env"
}

# build-zip's exe step for real, not its stand-in: client_patches_python
# runs a client-patches script in the checkout's dev shell, here with nothing
# on PATH but nix (and dirname, for lib.sh), so python3 and the arena's gcc,
# ld and NASM must be the dev shell's. The exe itself too when SRP_026G_EXE
# names the original 0.26g survarium.exe (the self-test's variable).
mkdir -p "$T/nix-only"
ln -s "$real_nix" "$T/nix-only/nix"
ln -s "$real_dirname" "$T/nix-only/dirname"
"$real_nix" develop "$root/srp-026g" --profile "$T/dev" -c true
dev_shell() { # <script and arguments, quoted for bash>
    env PATH="$T/nix-only" "$BASH" -c ". $(printf '%q' "$here/lib.sh") && client_patches_python $(printf '%q %q' "$root" "$T/dev") $1" 2>&1
}
out=$(dev_shell "make_client_026g.py" || true)
check "build-zip's client-patches step: python3 in the dev shell with only nix on PATH, make_client_026g.py starts there (its usage)" \
    has "$out" "--pack-zip"
if [[ -f ${SRP_026G_EXE:-} ]]; then
    out=$(dev_shell "patch_026g.py $(printf '%q' "$SRP_026G_EXE") $(printf '%q' "$T/dev-shell.exe")" || true)
    check "... patch_026g.py builds the exe there, its arena linked from source" has "$out" "Research (mode 5"
else
    echo "skip patch_026g.py in the dev shell (SRP_026G_EXE names no original survarium.exe)"
fi

# The stock db: an archive of a dictionary and a project, each of nothing: a
# binary config of an empty table (srp-game-data keeps a project cut to its
# server objects, and refuses one that is not a config; build-content reads
# the dictionary's items).
mkdir -p "$T/stock/gameplay/items" "$T/stock/projects/p/day"
printf '\x18\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\x03\0\0\0' >"$T/stock/projects/p/day/client_project"
cp "$T/stock/projects/p/day/client_project" "$T/stock/gameplay/db_static_dictionaries"
echo "old item" >"$T/stock/gameplay/items/a.txt"
"$bin" pack --dir "$T/stock" --out "$T/resources.db" >/dev/null

# build-patch
mkdir -p "$T/p3/gameplay/items"
echo "new item" >"$T/p3/gameplay/items/a.txt"
echo "added" >"$T/p3/gameplay/items/b.txt"
out=$(cd "$T/work" && "$here/build-patch" "$T/p3" 3 2>&1)
check "build-patch packs a folder" test -f "$T/work/resources.db.patch_3"
check "build-patch prints its sha256" has "$out" "sha256 $(sha256sum <"$T/work/resources.db.patch_3" | cut -d' ' -f1)"
expect_refused "build-patch never overwrites" "never overwritten" bash -c "cd $T/work && $here/build-patch $T/p3 3"
for bad in 0 256 03 x; do
    expect_refused "build-patch refuses revision $bad" "1 to 255" "$here/build-patch" "$T/p3" "$bad" --out "$T/x"
done
expect_refused "build-patch refuses another name" "must be called resources.db.patch_3" \
    "$here/build-patch" "$T/p3" 3 --out "$T/work/patch3.db"
check "--help is the usage" has "$("$here/build-patch" --help)" "usage: release/build-patch"

# upload-patch
patch=$T/work/resources.db.patch_3
sha3=$(sha256sum <"$patch" | cut -d' ' -f1)
out=$(echo n | setsid -w "$here/upload-patch" "$patch" 2>&1 || true)
check "upload-patch: a no uploads nothing" test ! -e "$T/patches/resources.db.patch_3.tmp" -a ! -e "$T/patches/resources.db.patch_3"
check "upload-patch shows the command" has "$out" "cat > $T/patches/resources.db.patch_3.tmp"
check "upload-patch: a no adds no row" test -z "$(rows "$T/patches.tsv")"
out=$("$here/upload-patch" --dry-run "$patch" 2>&1)
check "upload-patch --dry-run writes nothing" test -z "$(ls -A "$T/patches")"
check "upload-patch --dry-run adds no row" test -z "$(rows "$T/patches.tsv")"
out=$(yes_to "$here/upload-patch" "$patch")
check "upload-patch publishes" cmp -s "$patch" "$T/patches/resources.db.patch_3"
check "upload-patch: mode 644" test "$(stat -c %a "$T/patches/resources.db.patch_3")" = 644
check "upload-patch: no .tmp left" test ! -e "$T/patches/resources.db.patch_3.tmp"
check "upload-patch checks the URL" has "$out" "published: $P/resources.db.patch_3 (200"
check "upload-patch adds the row to the list" grep -qxF "$(printf 'resources.db.patch_3\t%s\t%s\t%s' "$sha3" "$(stat -c %s "$patch")" "$P/resources.db.patch_3")" "$T/patches.tsv"
expect_refused "upload-patch: the same file again" "with these same bytes" "$here/upload-patch" "$patch"
mkdir -p "$T/other" && echo other >"$T/p3/gameplay/items/c.txt"
"$bin" pack --dir "$T/p3" --out "$T/other/resources.db.patch_3" >/dev/null
expect_refused "upload-patch never replaces a patch" "OTHER bytes" "$here/upload-patch" "$T/other/resources.db.patch_3"
check "the published patch is the first one" cmp -s "$patch" "$T/patches/resources.db.patch_3"
mkdir -p "$T/p2/gameplay" && echo two >"$T/p2/gameplay/two" && "$bin" pack --dir "$T/p2" --out "$T/other/resources.db.patch_2" >/dev/null
expect_refused "upload-patch refuses a patch below the list's last" "not above every patch" "$here/upload-patch" "$T/other/resources.db.patch_2"
cp "$patch" "$T/work/resources.db.patch_03"
expect_refused "upload-patch refuses a name the game does not mount" "must be resources.db.patch_<n>" \
    "$here/upload-patch" "$T/work/resources.db.patch_03"
head -c 100 /dev/zero >"$T/work/resources.db.patch_4"
expect_refused "upload-patch refuses what is not an archive" "not an archive" "$here/upload-patch" "$T/work/resources.db.patch_4"
# patch_12 (the menus): on the patches server already, not in the list (a
# run that stopped): upload-patch adds only the row.
mkdir -p "$T/p12/gameplay/menus" "$T/r12"
echo "menus" >"$T/p12/gameplay/menus/main"
"$bin" pack --dir "$T/p12" --out "$T/r12/resources.db.patch_12" >/dev/null
cp "$T/r12/resources.db.patch_12" "$T/patches/"
out=$(yes_to "$here/upload-patch" "$T/r12/resources.db.patch_12")
check "upload-patch: published, not listed: adds the row only" bash -c "grep -q 'published already, with these same bytes' <<<\"\$1\" && ! grep -q 'cat >' <<<\"\$1\"" _ "$out"
check "upload-patch: the list is 3, 12" test "$(rows "$T/patches.tsv")" = "resources.db.patch_3 resources.db.patch_12"
# --test: its own settings, never the production patches.
expect_refused "upload-patch --test needs the test patches server" "SKHID_TEST_PATCHES_SSH is not set" \
    "$here/upload-patch" --test "$T/r12/resources.db.patch_12"
cat >>"$T/release.env" <<EOF
SKHID_TEST_PATCHES_SSH=patches-test
SKHID_TEST_PATCHES_DIR=$T/patches-test
SKHID_TEST_PATCHES_URL=http://127.0.0.1:$test_patches_port
EOF
expect_refused "upload-patch --test refuses the production URL" "is the production patches URL" \
    env SKHID_RELEASE_ENV="$(changed_env "s|^SKHID_TEST_PATCHES_URL=.*|SKHID_TEST_PATCHES_URL=$P/|")" "$here/upload-patch" --test "$T/r12/resources.db.patch_12"
expect_refused "upload-patch --test refuses the production folder" "is the production patches folder" \
    env SKHID_RELEASE_ENV="$(changed_env "s|^SKHID_TEST_PATCHES_SSH=.*|SKHID_TEST_PATCHES_SSH=patches|; s|^SKHID_TEST_PATCHES_DIR=.*|SKHID_TEST_PATCHES_DIR=$T/patches/|")" \
    "$here/upload-patch" --test "$T/r12/resources.db.patch_12"
published_live=$(ls "$T/patches")
out=$(yes_to "$here/upload-patch" --test "$T/r12/resources.db.patch_12")
check "upload-patch --test publishes on the test patches server" cmp -s "$T/r12/resources.db.patch_12" "$T/patches-test/resources.db.patch_12"
check "upload-patch --test: its row in the test list" test "$(rows "$T/patches-test.tsv")" = "resources.db.patch_12"
check "upload-patch --test: the production list and folder as they were" \
    test "$(rows "$T/patches.tsv")|$(ls "$T/patches")" = "resources.db.patch_3 resources.db.patch_12|$published_live"
check "upload-patch --test says so" has "$out" "On the TEST patches server"

# build-server-db
sha12=$(sha256sum <"$T/r12/resources.db.patch_12" | cut -d' ' -f1)
"$bin" pack --dir "$T/p2" --out "$T/patches/resources.db.patch_9" >/dev/null
out=$(cd "$T/work" && "$here/build-server-db" --out "$T/work/sgd.db" 2>&1) || fail "build-server-db: $out"
check "build-server-db builds" test -f "$T/work/sgd.db"
check "build-server-db prints the offered list" \
    has "$out" "  patch_3 sha256 $sha3 urls $P/resources.db.patch_3"
check "build-server-db: a published file not in the list is not offered" bash -c "! grep -q patch_9 <<<\"\$1\"" _ "$out"
check "the data is made of the stock db and the listed patches" quiet "$bin" check "$T/work/sgd.db" --db "$T/resources.db" \
    --patch "$patch=$P/resources.db.patch_3" --patch "$T/r12/resources.db.patch_12=$P/resources.db.patch_12"
rm "$T/patches/resources.db.patch_9"
: >"$TEST_ARGS"
cached_out=$("$here/build-server-db" --out "$T/work/sgd-cached.db" 2>&1) || fail "build-server-db cached: $cached_out"
check "build-server-db: cached build is byte-identical" cmp -s "$T/work/sgd.db" "$T/work/sgd-cached.db"
# shellcheck disable=SC2016 # $1 belongs to the child shell.
check "build-server-db: warm cache requests only first bytes" \
    bash -c 'test "$(grep -c "^curl " "$1")" = 2 && ! grep "^curl " "$1" | grep -v -- "-r 0-12"' _ "$TEST_ARGS"
cached_patch=$T/cache/skhid-release/patches/resources.db.patch_3
python3 - "$cached_patch" <<'PY'
import pathlib, sys
p = pathlib.Path(sys.argv[1])
data = bytearray(p.read_bytes())
data[-1] ^= 1
p.write_bytes(data)
PY
"$here/build-server-db" --out "$T/work/sgd-repaired-cache.db" >"$T/cache-repair.log" 2>&1 || fail "build-server-db corrupt cache"
check "build-server-db: corrupt cache is downloaded again" grep -q 'resources.db.patch_3: downloading' "$T/cache-repair.log"
check "build-server-db: repaired cache gives the same data" cmp -s "$T/work/sgd.db" "$T/work/sgd-repaired-cache.db"
mv "$T/patches/resources.db.patch_3" "$T/patches/resources.db.patch_3.saved"
expect_refused "build-server-db: valid cache cannot hide an unavailable primary URL" "answers 404" \
    "$here/build-server-db" --out "$T/work/sgd-missing-primary.db"
mv "$T/patches/resources.db.patch_3.saved" "$T/patches/resources.db.patch_3"
expect_refused "build-server-db never overwrites" "never overwritten" "$here/build-server-db" --out "$T/work/sgd.db"
expect_refused "build-server-db refuses another server's list" "no URL is http://127.0.0.1:$site_port/resources.db.patch_3" \
    env SKHID_RELEASE_ENV="$(changed_env "s|^SKHID_PATCHES_URL=.*|SKHID_PATCHES_URL=http://127.0.0.1:$site_port|")" "$here/build-server-db" --out "$T/work/sgd2.db"
printf 'resources.db.patch_7\t%s\t5\t%s\n' "$sha3" "$P/resources.db.patch_7" >"$T/bad.tsv"
expect_refused "build-server-db needs each listed patch at 200" "answered 404, not 200" \
    env SKHID_RELEASE_ENV="$(changed_env "s|^SKHID_PATCH_LIST=.*|SKHID_PATCH_LIST=$T/bad.tsv|")" "$here/build-server-db" --out "$T/work/sgd2.db"
printf 'resources.db.patch_3\t%s\t%s\t%s\n' "$sha12" "$(stat -c %s "$patch")" "$P/resources.db.patch_3" >"$T/bad.tsv"
expect_refused "build-server-db checks the served sha256 against the list" "sha256 $sha12" \
    env SKHID_RELEASE_ENV="$(changed_env "s|^SKHID_PATCH_LIST=.*|SKHID_PATCH_LIST=$T/bad.tsv|")" "$here/build-server-db" --out "$T/work/sgd2.db"
printf 'resources.db.patch_12\t%s\t1\t%s\nresources.db.patch_3\t%s\t1\t%s\n' "$sha12" "$P/resources.db.patch_12" "$sha3" "$P/resources.db.patch_3" >"$T/bad.tsv"
expect_refused "build-server-db refuses a list out of order" "not above the row before it" \
    env SKHID_RELEASE_ENV="$(changed_env "s|^SKHID_PATCH_LIST=.*|SKHID_PATCH_LIST=$T/bad.tsv|")" "$here/build-server-db" --out "$T/work/sgd2.db"
check "build-server-db: no file left by a refusal" test ! -e "$T/work/sgd2.db"
check "build-server-db: srp's start check on the data" has "$out" "srp starts on it"
touch "$T/check-data-fails"
expect_refused "build-server-db refuses data srp would not start on" \
    "srp would not start on the built data; $T/work/sgd2.db not written: .*golden weapons" \
    "$here/build-server-db" --out "$T/work/sgd2.db"
rm "$T/check-data-fails"
check "build-server-db: no file left by a refused check" test ! -e "$T/work/sgd2.db"
out=$("$here/build-server-db" --test --out "$T/work/sgd-test.db" 2>&1) || fail "build-server-db --test: $out"
check "build-server-db --test: the test list, the test URLs" has "$out" "  patch_12 sha256 $sha12 urls http://127.0.0.1:$test_patches_port/resources.db.patch_12"

# Mirrors: add-mirror puts a row into srp's mirrors.tsv (the stand-in
# volume) at once; a list of several URLs, build-server-db of it (on a copy
# of the list: the live one stays that of sgd.db, which deploy takes).
size3=$(stat -c %s "$patch")
cp "$patch" "$T/mirror/resources.db.patch_3"
# The patch's size, other bytes: an older file under the mirror's name.
{ head -c $((size3 - 1)) "$patch"; printf '\377'; } >"$T/mirror/wrong_3"
wrong3=$(sha256sum <"$T/mirror/wrong_3" | cut -d' ' -f1)
cp "$T/patches.tsv" "$T/list.before"
am=("$here/add-mirror")
check "--help is the usage" has "$("$here/add-mirror" --help)" "usage: release/add-mirror"
expect_refused "add-mirror: a patch not in the list" "is not in $T/patches.tsv" "${am[@]}" resources.db.patch_5 "$M/files/x"
expect_refused "add-mirror: not a file's name" "a file of the list is resources.db.patch_<n>" "${am[@]}" patch_3 "$M/files/x"
expect_refused "add-mirror: the game's archive when the list has none" "survarium-026g.7z is not in $T/game.tsv" \
    "${am[@]}" survarium-026g.7z "$M/files/g.7z"
for bad in "ftp://127.0.0.1/x" "http://user:pw@127.0.0.1/x" "http://127.0.0.1/a b" "http://127.0.0.1/a#b" "http://127.0.0.1/" "127.0.0.1/x"; do
    expect_refused "add-mirror: a URL the updater does not take ($bad)" "is not a URL the players' updater takes" \
        "${am[@]}" resources.db.patch_3 "$bad"
done
expect_refused "add-mirror: a URL of the list's row" "is a URL of resources.db.patch_3 in $T/patches.tsv already" \
    "${am[@]}" resources.db.patch_3 "$P/resources.db.patch_3"
expect_refused "add-mirror: a web page in the place of the file" "answers with a web page (text/html; charset=utf-8)" \
    "${am[@]}" resources.db.patch_3 "$M/page/resources.db.patch_3"
expect_refused "add-mirror: other bytes" "gave sha256 $wrong3, not $sha3" "${am[@]}" resources.db.patch_3 "$M/files/wrong_3"
expect_refused "add-mirror: no such file" "answers 404, not 200" "${am[@]}" resources.db.patch_3 "$M/files/none"
expect_refused "add-mirror: six redirects, as the updater refuses them" "hop/6/resources.db.patch_3 answers" \
    "${am[@]}" resources.db.patch_3 "$M/hop/6/resources.db.patch_3"
check "add-mirror: a refusal writes no mirrors.tsv" test ! -e "$T/volume/mirrors.tsv"
check "add-mirror: a refusal is not in the cache" bash -c "! grep -q 127.0.0.1:${M##*:}/ $T/cache/skhid-release/patch-urls.checked 2>/dev/null"
out=$(yes_to "${am[@]}" resources.db.patch_3 "$M/hop/5/resources.db.patch_3") || fail "add-mirror: $out"
check "add-mirror: five redirects are followed, the row put into srp's mirrors.tsv" test \
    "$(cat "$T/volume/mirrors.tsv")" = "$(printf 'resources.db.patch_3\t%s' "$M/hop/5/resources.db.patch_3")"
check "add-mirror: asked first, on the live host" has "$out" "On the live host (live through jump), about to run:"
check "add-mirror: the list is as it was" cmp -s "$T/patches.tsv" "$T/list.before"
check "add-mirror: the URL is in the cache" grep -qxF "$sha3 $size3 $M/hop/5/resources.db.patch_3" "$T/cache/skhid-release/patch-urls.checked"
check "add-mirror: says so when the site does not list it" has "$out" "does not list $M/hop/5/resources.db.patch_3"
check "add-mirror: the release lock is free after" test ! -e "$T/lock"
out=$(yes_to "${am[@]}" --first resources.db.patch_3 "$M/files/resources.db.patch_3") || fail "add-mirror --first: $out"
check "add-mirror --first: a row of place 1, the first of all the file's URLs" test "$(cat "$T/volume/mirrors.tsv")" = \
    "$(printf 'resources.db.patch_3\t%s\nresources.db.patch_3\t%s\t1' "$M/hop/5/resources.db.patch_3" "$M/files/resources.db.patch_3")"
expect_refused "add-mirror: a row there already" "is a row of resources.db.patch_3 in the live host's mirrors.tsv already" \
    "${am[@]}" resources.db.patch_3 "$M/files/resources.db.patch_3"
expect_refused "add-mirror --remove: no such row" "is not a row of resources.db.patch_3" \
    "${am[@]}" --remove resources.db.patch_3 "$M/files/none"
expect_refused "add-mirror --remove: a URL of the list" "take it out of the list's row in a PR" \
    "${am[@]}" --remove resources.db.patch_3 "$P/resources.db.patch_3"
out=$(yes_to "${am[@]}" --remove resources.db.patch_3 "$M/files/resources.db.patch_3") || fail "add-mirror --remove: $out"
check "add-mirror --remove: the row is out, the other kept" test \
    "$(cat "$T/volume/mirrors.tsv")" = "$(printf 'resources.db.patch_3\t%s' "$M/hop/5/resources.db.patch_3")"
out=$("${am[@]}" --dry-run --at 1 resources.db.patch_3 "$M/files/resources.db.patch_3" 2>&1) || fail "add-mirror --dry-run: $out"
check "add-mirror --dry-run: writes nothing" test "$(cut -f2 "$T/volume/mirrors.tsv")" = "$M/hop/5/resources.db.patch_3"
rm "$T/volume/mirrors.tsv"
# The list with mirrors, as a PR writes it.
printf 'resources.db.patch_3\t%s\t%s\t%s %s %s\nresources.db.patch_12\t%s\t%s\t%s\n' "$sha3" "$size3" \
    "$P/resources.db.patch_3" "$M/hop/5/resources.db.patch_3" "$M/files/resources.db.patch_3" \
    "$sha12" "$(stat -c %s "$T/r12/resources.db.patch_12")" "$P/resources.db.patch_12" >"$T/mirrored.tsv"
menv=$(changed_env "s|^SKHID_PATCH_LIST=.*|SKHID_PATCH_LIST=$T/mirrored.tsv|")
: >"$T/mirror.log"
out=$(env SKHID_RELEASE_ENV="$menv" "$here/build-server-db" --out "$T/work/sgd-mirrors.db" 2>&1) || fail "build-server-db, mirrors: $out"
check "build-server-db: the data offers the mirrors in their order" has "$out" \
    "  patch_3 sha256 $sha3 urls $P/resources.db.patch_3 $M/hop/5/resources.db.patch_3 $M/files/resources.db.patch_3"
check "build-server-db: a mirror checked before is asked for its first bytes only" \
    bash -c "test -s $T/mirror.log && ! grep -v ' bytes=0-12\$' $T/mirror.log"
check "build-server-db: says so" has "$out" "ok       resources.db.patch_3 at $M/files/resources.db.patch_3: as checked before"
check "the data is made of the list with its mirrors" quiet "$bin" check "$T/work/sgd-mirrors.db" --db "$T/resources.db" \
    --patch "$patch=$P/resources.db.patch_3 $M/hop/5/resources.db.patch_3 $M/files/resources.db.patch_3" \
    --patch "$T/r12/resources.db.patch_12=$P/resources.db.patch_12"
mv "$T/mirror/resources.db.patch_3" "$T/mirror/kept_3"
out=$(env SKHID_RELEASE_ENV="$menv" "$here/build-server-db" --out "$T/work/sgd-m2.db" 2>&1) || fail "build-server-db, a mirror down: $out"
check "build-server-db: a mirror that no longer gives the patch is a warning" has "$out" \
    "WARNING  resources.db.patch_3: $M/hop/5/resources.db.patch_3 answers 404 now (it gave the file before)"
mv "$T/patches/resources.db.patch_3" "$T/patches/kept_3"
expect_refused "build-server-db: ... the patches server's copy is needed" \
    "resources.db.patch_3: $P/resources.db.patch_3 answers 404 now" \
    env SKHID_RELEASE_ENV="$menv" "$here/build-server-db" --out "$T/work/sgd-m3.db"
mv "$T/patches/kept_3" "$T/patches/resources.db.patch_3"
mv "$T/mirror/kept_3" "$T/mirror/resources.db.patch_3"
# The game's archive: a row of the list, its URLs asked for their first
# bytes alone at build time, named in the data, offered at /game; add-mirror
# takes it too (here a small stand-in that starts as a 7z archive does).
{ printf '7z\274\257\047\034'; head -c 4000 /dev/urandom; } >"$T/mirror/g.7z"
cp "$T/mirror/g.7z" "$T/mirror/g2.7z"
gsha=$(sha256sum <"$T/mirror/g.7z" | cut -d' ' -f1) gsize=$(stat -c %s "$T/mirror/g.7z")
printf 'survarium-026g.7z\t%s\t%s\t%s\n' "$gsha" "$gsize" "$M/files/g.7z" >"$T/gamed.tsv"
genv=$(changed_env "s|^SKHID_PATCH_LIST=.*|SKHID_PATCH_LIST=$T/mirrored.tsv|; s|^SKHID_GAME_LIST=.*|SKHID_GAME_LIST=$T/gamed.tsv|")
: >"$T/mirror.log"
out=$(env SKHID_RELEASE_ENV="$genv" "$here/build-server-db" --out "$T/work/sgd-game.db" 2>&1) || fail "build-server-db, the game's archive: $out"
check "build-server-db: the game's archive by its first bytes alone" bash -c "grep -qx '/files/g.7z bytes=0-12' $T/mirror.log && ! grep -q '^/files/g.7z -' $T/mirror.log"
check "build-server-db: the data names the game's archive" bash -c \
    "'$bin' info $T/work/sgd-game.db | grep -qxF '  game survarium-026g.7z $gsize bytes sha256 $gsha urls $M/files/g.7z'"
check "build-server-db: says what /game offers" has "$out" "/game will offer: {\"sha256\":\"$gsha\",\"size\":$gsize,\"urls\":\[\"$M/files/g.7z\"\]}"
check "lib: /game as the data says it" test "$(bash -c ". $(printf '%q' "$here/lib.sh") && offered_game_in \"\$('$bin' info $T/work/sgd-game.db)\"")" = \
    "survarium-026g.7z $gsha $gsize $M/files/g.7z"
printf 'survarium-026g.7z\t%s\t%s\t%s\n' "$gsha" "$gsize" "$M/files/none.7z" >"$T/bad.tsv"
expect_refused "build-server-db: no URL of the game's archive gives it" \
    "survarium-026g.7z: none of its URLs gives it (the last: $M/files/none.7z answers 404 now)" \
    env SKHID_RELEASE_ENV="$(changed_env "s|^SKHID_GAME_LIST=.*|SKHID_GAME_LIST=$T/bad.tsv|")" "$here/build-server-db" --out "$T/work/sgd2.db"
printf 'survarium-026g.7z\t%s\t%s\t%s %s\n' "$gsha" "$gsize" "$M/files/none.7z" "$M/files/g.7z" >"$T/bad.tsv"
out=$(env SKHID_RELEASE_ENV="$(changed_env "s|^SKHID_GAME_LIST=.*|SKHID_GAME_LIST=$T/bad.tsv|")" "$here/build-server-db" --out "$T/work/sgd-g2.db" 2>&1) ||
    fail "build-server-db, one URL of the game's archive down: $out"
check "build-server-db: one URL of the game's archive down is a warning" has "$out" "WARNING  survarium-026g.7z: $M/files/none.7z answers 404 now"
printf 'resources.db.patch_3\t%s\t%s\t%s\n' "$gsha" "$gsize" "$M/files/g.7z" >"$T/bad.tsv"
expect_refused "the game's list: its one row is the game's archive" "one row, of survarium-026g.7z" \
    env SKHID_RELEASE_ENV="$(changed_env "s|^SKHID_GAME_LIST=.*|SKHID_GAME_LIST=$T/bad.tsv|")" "$here/build-server-db" --out "$T/work/sgd2.db"
# (changed_env runs in a subshell: each call writes the same file.)
genv=$(changed_env "s|^SKHID_PATCH_LIST=.*|SKHID_PATCH_LIST=$T/mirrored.tsv|; s|^SKHID_GAME_LIST=.*|SKHID_GAME_LIST=$T/gamed.tsv|")
out=$(SKHID_RELEASE_ENV="$genv" yes_to "$here/add-mirror" survarium-026g.7z "$M/files/g2.7z") || fail "add-mirror, the game's archive: $out"
check "add-mirror: the game's archive, downloaded whole, its row in mirrors.tsv" test \
    "$(cat "$T/volume/mirrors.tsv")" = "$(printf 'survarium-026g.7z\t%s' "$M/files/g2.7z")"
rm "$T/volume/mirrors.tsv"
check "lib: /patches with mirrors after the release's URLs is as the data says" bash -c \
    ". $(printf '%q' "$here/lib.sh") && served_as '{\"patch_3\":{\"sha256\":\"a\",\"urls\":[\"u1\",\"m1\"]}}' '{\"patch_3\":{\"sha256\":\"a\",\"urls\":[\"u1\"]}}'"
check "lib: ... or before them (add-mirror --first), but not without one of them, or another file" bash -c \
    ". $(printf '%q' "$here/lib.sh") && served_as '{\"patch_3\":{\"sha256\":\"a\",\"urls\":[\"m1\",\"u1\",\"u2\"]}}' '{\"patch_3\":{\"sha256\":\"a\",\"urls\":[\"u1\",\"u2\"]}}' && ! served_as '{\"patch_3\":{\"sha256\":\"a\",\"urls\":[\"m1\",\"u2\"]}}' '{\"patch_3\":{\"sha256\":\"a\",\"urls\":[\"u1\",\"u2\"]}}' && ! served_as '{\"patch_4\":{\"sha256\":\"a\",\"urls\":[\"u1\"]}}' '{\"patch_3\":{\"sha256\":\"a\",\"urls\":[\"u1\"]}}'"
# The list's own rules for a row's URLs.
nine=$(for n in 1 2 3 4 5 6 7 8; do printf ' %s/files/m%s' "$M" "$n"; done)
for case in "$P/resources.db.patch_3  $M/x|one space apart" "$P/resources.db.patch_3 $M/x $M/x|is there twice" \
    "$P/resources.db.patch_3$nine|9 URLs; the players' updater takes at most 8" \
    "$P/resources.db.patch_3 ftp://127.0.0.1/x|ftp://127.0.0.1/x is not a URL the players' updater takes" \
    "$M/x|no URL is $P/resources.db.patch_3"; do
    printf 'resources.db.patch_3\t%s\t%s\t%s\n' "$sha3" "$size3" "${case%%|*}" >"$T/bad.tsv"
    expect_refused "the list refuses a row: ${case#*|}" "${case#*|}" \
        env SKHID_RELEASE_ENV="$(changed_env "s|^SKHID_PATCH_LIST=.*|SKHID_PATCH_LIST=$T/bad.tsv|")" "$here/build-server-db" --out "$T/work/sgd2.db"
done

# setup-patches-server
printf 'other.example {\n\timport stalker\n}\n' >"$T/Caddyfile"
cp "$T/Caddyfile" "$T/Caddyfile.before"
mv "$T/patches" "$T/patches.kept"
expect_refused "setup --check: something to do" "would do the above" "$here/setup-patches-server" --check
check "setup --check changes nothing" cmp -s "$T/Caddyfile" "$T/Caddyfile.before"
check "setup --check makes no folder" test ! -e "$T/patches"
mv "$T/patches.kept" "$T/patches"
touch "$T/caddy-fails"
out=$(yes_to "$here/setup-patches-server" || true)
check "setup: a failed caddy validate puts the Caddyfile back" cmp -s "$T/Caddyfile" "$T/Caddyfile.before"
rm "$T/caddy-fails"
touch "$T/systemctl-fails"
out=$(yes_to "$here/setup-patches-server" || true)
check "setup: a failed reload puts the Caddyfile back" cmp -s "$T/Caddyfile" "$T/Caddyfile.before"
check "setup: ... and says so" has "$out" "validate or reload failed: the backup is back"
rm "$T/systemctl-fails"
: >"$T/log"
out=$(yes_to "$here/setup-patches-server")
check "setup appends the block" test "$(grep -cxF "$P {" "$T/Caddyfile")" = 1
check "setup keeps the other site as it was" cmp -s "$T/Caddyfile.before" <(head -n 3 "$T/Caddyfile")
check "setup keeps a dated backup" bash -c "ls $T/Caddyfile.bak-*-before-skhid-patches >/dev/null"
check "setup reloads caddy" grep -q "systemctl reload caddy" "$T/log"
check "setup probes the patches" has "$out" "patches there: 2, each at 200"
out=$("$here/setup-patches-server" --check 2>&1)
check "setup --check after: nothing to do" has "$out" "nothing to do"
out=$(echo n | setsid -w "$here/setup-patches-server" 2>&1)
check "setup again: nothing to do, nothing asked" bash -c "! grep -q 'Go ahead' <<<'$out' && grep -q 'nothing to do' <<<'$out'"
expect_refused "setup --test --check: the test site is another block" "would do the above" \
    env SKHID_RELEASE_ENV="$(changed_env "s|^SKHID_PATCHES_CADDYFILE=.*||; \$aSKHID_TEST_PATCHES_CADDYFILE=$T/Caddyfile")" "$here/setup-patches-server" --test --check
cp "$T/Caddyfile" "$T/Caddyfile.good"
printf 'http://127.0.0.1:%s {\n\tfile_server\n}\n' "$patches_port" >>"$T/Caddyfile"
expect_refused "setup refuses the block twice" "2 times" "$here/setup-patches-server" --check
printf 'other.example {\n}\n:%s {\n\tfile_server\n}\n' "$patches_port" >"$T/Caddyfile"
expect_refused "setup refuses another site on the port" "another site on port" "$here/setup-patches-server" --check

# deploy
# requiring.py <zip> [<n> ...]: the ZIP's exe made to require these patches
# (patch 49: the patches' mount's "Cannot open" text with its bitmap after
# it, at the exe's end), in place; nothing written when it already does.
# `requiring.py <zip> old`: an exe from before patch 49 (no text).
cat >"$T/requiring.py" <<'EOF'
import sys, zipfile
TEXT = b"Cannot open resources.db.patch_%u (error %u). Please run the Skhid launcher again.\0"
EXE = "game/binaries/x86/survarium_skhid.exe"
path = sys.argv[1]
with zipfile.ZipFile(path) as z:
    entries = {info.filename: z.read(info) for info in z.infolist()}
exe = entries[EXE]
at = exe.find(TEXT)
old = exe if at < 0 else exe[:at]
if sys.argv[2:] == ["old"]:
    new = old
else:
    bitmap = bytearray(32)
    for n in map(int, sys.argv[2:]):
        bitmap[n >> 3] |= 1 << (n & 7)
    new = old + TEXT + bytes(bitmap)
if new != exe:
    entries[EXE] = new
    with zipfile.ZipFile(path, "w") as z:
        for name, data in entries.items():
            z.writestr(name, data)
EOF
python3 - "$T/work" <<'EOF'
import sys, zipfile
at = 0x380862 - 0x11000 + 0x400
for revision in range(2, 21):
    exe = bytearray(at + 16)
    exe[at:at + 6] = bytes([0xC6, 0x44, 0x24, 0x27, revision, 0x90])
    with zipfile.ZipFile(f"{sys.argv[1]}/r{revision}.zip", "w") as z:
        z.writestr("game/binaries/x86/survarium_skhid.exe", bytes(exe))
        z.writestr("game/binaries/x86/updater_skhid.exe", b"updater")
EOF
# Each requires the patches of the list (patch_3, patch_12), as a release's
# exe does (release 13's stand-in build makes its own require 13 too).
for revision in $(seq 2 20); do python3 "$T/requiring.py" "$T/work/r$revision.zip" 3 12; done
# lib.sh's fastest_band_warning: the WARNING of srp-build-maps' start line
# repeated, nothing when the fastest bot is inside the band.
cat >"$T/band-in.log" <<'EOF'
srp-build-maps --files: game data: x; fastest bot movement level 1.1060 (the game data's; the grids fly a fixed 1.11, band 1.00-1.20, in no key); walk cap the grids fly 4.1181 m/s (rim jumps on)
EOF
cat >"$T/band-out.log" <<'EOF'
srp-build-maps --files: game data: x; WARNING: fastest bot movement level 1.2500 (the game data's; the grids fly a fixed 1.11, band 1.00-1.20, in no key): OUTSIDE the band: the grids' fastest-kit flight no longer stands for the fastest bot's speed; a new GRID_FASTEST_LEVEL renames every file; walk cap the grids fly 4.1181 m/s (rim jumps on)
EOF
band_of() { bash -c ". $(printf '%q' "$here/lib.sh") && fastest_band_warning $(printf '%q' "$1")" 2>&1; }
check "lib: fastest_band_warning: inside the band, nothing" test -z "$(band_of "$T/band-in.log")"
check "lib: fastest_band_warning: outside, the WARNING" has "$(band_of "$T/band-out.log")" \
    "WARNING  the server data's fastest bot movement level 1.2500 .*OUTSIDE the band: the grids' fastest-kit flight no longer stands for the fastest bot's speed\$"

# The required patches: lib.sh's exe_required_patches and list_numbers.
lib_eval() { bash -c ". $(printf '%q' "$here/lib.sh") && $1" 2>&1; }
# What the exe of the ZIP <zip> requires, or `fails: <what it said>`.
required_of() {
    lib_eval "zip_extract $(printf '%q' "$1") \$ZIP_EXE $T/work/req.exe && { exe_required_patches $T/work/req.exe || echo fails; }"
}
cp "$T/work/r12.zip" "$T/work/req.zip"
check "exe_required_patches: a release's exe requires the list's patches" test "$(required_of "$T/work/req.zip")" = "3 12"
python3 "$T/requiring.py" "$T/work/req.zip" 1 13 255
check "exe_required_patches: 1, 13 and 255" test "$(required_of "$T/work/req.zip")" = "1 13 255"
python3 "$T/requiring.py" "$T/work/req.zip"
check "exe_required_patches: none, an empty line" test -z "$(required_of "$T/work/req.zip")"
python3 "$T/requiring.py" "$T/work/req.zip" old
check "exe_required_patches: an exe from before patch 49 fails" has "$(required_of "$T/work/req.zip")" \
    "no list of required patches (an exe from before patch 49?)"
python3 "$T/requiring.py" "$T/work/req.zip" 12
python3 -c 'import sys, zipfile; open(sys.argv[2], "wb").write(zipfile.ZipFile(sys.argv[1]).read("game/binaries/x86/survarium_skhid.exe") * 2)' \
    "$T/work/req.zip" "$T/work/req2.exe"
check "exe_required_patches: the text twice fails (not one of ours)" has \
    "$(lib_eval "exe_required_patches $T/work/req2.exe || echo fails")" "fails$"
check "list_numbers: the list's patches, as --required-patches= takes them" test \
    "$(lib_eval "use_patches live && read_patch_list && list_numbers")" = "3,12"
cp "$T/work/r11.zip" "$T/live/download/Survarium-0.26g-srp-files.zip"
echo "old data" >"$T/live/download/server-game-data.db"
printf 'SRP_ADMIN_TOKEN=very-secret\nSRP_MIN_PATCH_REVISION=11\nOTHER=1' >"$T/live/.env"
zip12=$T/work/r12.zip
printf '{"patch_3": {"url": "%s/resources.db.patch_3", "sha256": "%s"}}' "$P" "$sha3" >"$T/site/patches"
echo '{"online":0,"registered":3,"matches":0,"queued":0}' >"$T/site/api/stats"
"$bin" build --db "$T/resources.db" --patch "$patch=$P/resources.db.patch_3" --out "$T/work/sgd-no12.db" >/dev/null
tree() { (cd "$T/live" && find . -path "./release-rev*" -prune -o -type f -exec sha256sum {} + | sort); }
folder() { find "$T/live" -maxdepth 1 -name "release-rev$1-*-$2" | head -n 1; } # <revision> <label>
before=$(tree)
db_before=$(cat "$T/volume/srp.db")
: >"$T/log"
out=$("$here/deploy" --dry-run --zip "$zip12" --server-data "$T/work/sgd.db" --revision 12 2>&1) || fail "deploy --dry-run: $out"
check "deploy --dry-run changes nothing" test "$(tree)" = "$before"
check "deploy --dry-run runs nothing there" test ! -s "$T/log"
check "deploy --dry-run shows the restart" has "$out" "docker compose up -d --no-deps --force-recreate srp26"
check "deploy --dry-run shows the release folder" has "$out" "mkdir release-rev12-[0-9]\{8\}-[0-9]\{4\} "
expect_refused "deploy refuses a ZIP of another revision" "says patch revision 12, not 13" \
    "$here/deploy" --zip "$zip12" --server-data "$T/work/sgd.db" --revision 13
expect_refused "deploy refuses data offering a later patch" "offers patch_3, above revision 2" \
    "$here/deploy" --zip "$T/work/r2.zip" --server-data "$T/work/sgd.db" --revision 2
expect_refused "deploy refuses revision 12 without patch_12 (the menus)" "does not offer patch_12 (the menus)" \
    "$here/deploy" --zip "$zip12" --server-data "$T/work/sgd-no12.db" --revision 12
expect_refused "deploy refuses data that is not the list's" "does not offer exactly the patches of" \
    "$here/deploy" --zip "$T/work/r11.zip" --server-data "$T/work/sgd-no12.db" --revision 11
# Patch 49: the ZIP's exe requires exactly the patches the data offers.
cp "$zip12" "$T/work/req.zip"
python3 "$T/requiring.py" "$T/work/req.zip" 12
expect_refused "deploy refuses a ZIP whose exe requires fewer patches than the data offers" \
    "its exe requires the patches 12, the server data offers 3 12" \
    "$here/deploy" --zip "$T/work/req.zip" --server-data "$T/work/sgd.db" --revision 12
python3 "$T/requiring.py" "$T/work/req.zip" 3 12 13
expect_refused "deploy refuses a ZIP whose exe requires a patch the data does not offer" \
    "its exe requires the patches 3 12 13, the server data offers 3 12" \
    "$here/deploy" --zip "$T/work/req.zip" --server-data "$T/work/sgd.db" --revision 12
python3 "$T/requiring.py" "$T/work/req.zip" old
expect_refused "deploy refuses a ZIP whose exe is from before patch 49" "its exe holds no list of required patches" \
    "$here/deploy" --zip "$T/work/req.zip" --server-data "$T/work/sgd.db" --revision 12
check "deploy: the refusals changed nothing" test "$(tree)" = "$before"
: >"$T/args"
out=$(yes_to "$here/deploy" --zip "$zip12" --server-data "$T/work/sgd.db" --revision 12 --label test) || fail "deploy: $out"
F=$(folder 12 test)
check "deploy makes the release folder release-rev12-<UTC YYYYMMDD-HHMM>-test" bash -c "[[ \${1##*/} =~ ^release-rev12-[0-9]{8}-[0-9]{4}-test$ ]]" _ "$F"
check "deploy puts the ZIP" cmp -s "$zip12" "$T/live/download/Survarium-0.26g-srp-files.zip"
check "deploy puts the server data" cmp -s "$T/work/sgd.db" "$T/live/download/server-game-data.db"
check "deploy: the new files stay in the folder (hard links)" test "$F/Survarium-0.26g-srp-files.zip" -ef "$T/live/download/Survarium-0.26g-srp-files.zip" -a "$F/server-game-data.db" -ef "$T/live/download/server-game-data.db"
check "deploy keeps the old ZIP in the folder" cmp -s "$T/work/r11.zip" "$F/old-Survarium-0.26g-srp-files.zip"
check "deploy keeps the old data in the folder" grep -q 'old data' "$F/old-server-game-data.db"
check "deploy: old.sha and new.sha" bash -c "grep -q ' download/server-game-data.db$' $F/old.sha && grep -q \"^$(sha256sum <"$zip12" | cut -d' ' -f1)  Survarium-0.26g-srp-files.zip$\" $F/new.sha"
check "deploy keeps the image IDs" test "$(cat "$F/image.old")|$(cat "$F/image.new")" = "$(cat "$T/docker/running")|$(cat "$T/docker/running")"
check "deploy keeps srp's backup from the new start: srp.db before the release" bash -c "test -f $F/\$(cat $F/srp-db.name) && cmp -s $F/\$(cat $F/srp-db.name) <(printf '%s\n' \"\$1\")" _ "$db_before"
name=$(cat "$F/srp-db.name" 2>/dev/null || echo none)
check "deploy copies it to the jump host (folder 700, file 600)" bash -c "cmp -s $F/$name $T/backups/$name && test \$(stat -c %a $T/backups) = 700 -a \$(stat -c %a $T/backups/$name) = 600"
check "deploy: ... with its line in SHA256SUMS there" grep -q "  $name\$" "$T/backups/SHA256SUMS"
check "deploy: ... the sha256 compared on both ends" has "$out" "srp.db off the live host: jump:$T/backups/$name, sha256 [0-9a-f]* on both ends"
check "deploy runs no other container" bash -c "! grep -q '^docker run' $T/log"
check "deploy writes the rollback in the folder" test -f "$F/rollback.sh" -a -f "$F/rollback.env"
check "deploy: the folder's state is released" grep -qx released "$F/state"
check "deploy: the folder's release.log, without .env" bash -c "grep -q 'deployed revision 12' $F/release.log && ! grep -q very-secret $F/release.log"
check "deploy tags the running image by its ID" test "$(cat "$T"/docker/tags/srp-026g_before-rev12-*-test)" = "$(cat "$T/docker/running")"
check "deploy sets the revision" grep -qx "SRP_MIN_PATCH_REVISION=12" "$T/live/.env"
check "deploy sets the sha256 of the ZIP's game exe" grep -qx "$(exe_line "$zip12")" "$T/live/.env"
check "deploy: ... there was no such line before: the folder keeps none" test -e "$F/released-exe.old" -a ! -s "$F/released-exe.old"
check "deploy: ... and says what srp's log tells of it" has "$out" "log: INFO Executables: the release's own is sha256 $(exe_sha "$zip12")"
check "deploy keeps the rest of .env" test "$(grep -Ev '^SRP_(MIN_PATCH_REVISION|RELEASED_EXE_SHA256)=' "$T/live/.env")" = $'SRP_ADMIN_TOKEN=very-secret\nOTHER=1'
check "deploy never prints .env" bash -c "! grep -q very-secret <<<\"\$1\"" _ "$out"
check "deploy makes srp26 anew" grep -q "docker compose up -d --no-deps --force-recreate srp26" "$T/log"
check "deploy: the ZIP goes in while srp26 is stopped, before its start" bash -c "s=\$(grep -n 'compose stop srp26' $T/args | head -n1 | cut -d: -f1); a=\$(grep -n 'up -d --no-deps' $T/args | head -n1 | cut -d: -f1); z=\$(grep -n 'mv -f download/.Survarium-0.26g-srp-files.zip.new' $T/args | head -n1 | cut -d: -f1); test -n \"\$s\" -a -n \"\$a\" -a -n \"\$z\" && ((s < z && z < a))"
check "deploy: srp26 started with the new ZIP in place" test "$(tail -n 1 "$T/zip-at-start")" = "$(sha256sum <"$zip12" | cut -c1-64)"
check "deploy: ... and the site says the new least revision" has "$out" "/api/client-files: the new ZIP (sha256 [0-9a-f]*, [0-9]* bytes), min-revision 12"
check "deploy checks /patches and /api/client-files" has "$out" "/api/client-files: the new ZIP"
check "deploy goes through the jump host" bash -c "grep -qx jump $T/log && grep -qx live $T/log"
check "deploy leaves nothing half-done" bash -c "! ls $T/live/download/.*.new $F/*.part 2>/dev/null"
check "deploy frees the lock" test ! -e "$T/lock"
sed -i '/^SRP_MIN_PATCH_REVISION=/d' "$T/live/.env"
out=$(yes_to "$here/deploy" --zip "$zip12" --server-data "$T/work/sgd.db" --revision 12 --label again) || fail "deploy again: $out"
check "deploy adds the setting when missing, on a line of its own" grep -qx "SRP_MIN_PATCH_REVISION=12" "$T/live/.env"
mkdir "$T/lock" && echo "someone@else, since then" >"$T/lock/owner"
expect_refused "deploy waits for no other release (the lock)" "holds the lock on the jump host: someone@else" \
    "$here/deploy" --zip "$T/work/r13.zip" --server-data "$T/work/sgd.db" --revision 13
check "deploy: ... and leaves the other's lock" test -f "$T/lock/owner"
rm -r "$T/lock"
# /patches that is not the data's: srp's log, then the rollback.
touch "$T/patches-stale"
echo '{}' >"$T/site/patches"
starts=$(cat "$T/docker/starts")
out=$(yes_to "$here/deploy" --zip "$T/work/r13.zip" --server-data "$T/work/sgd.db" --revision 13 --label wrong || true)
rm "$T/patches-stale"
F=$(folder 13 wrong)
check "deploy says when /patches is not the data's" has "$out" "/patches is {}, not"
check "deploy: ... shows srp's log" has "$out" "srp26's last log lines:"
check "deploy: ... rolls back" has "$out" "ROLLING BACK"
check "deploy: ... the old ZIP back in place" cmp -s "$zip12" "$T/live/download/Survarium-0.26g-srp-files.zip"
check "deploy: ... the setting back" grep -qx "SRP_MIN_PATCH_REVISION=12" "$T/live/.env"
check "deploy: ... the game exe's line back, once" test "$(grep '^SRP_RELEASED_EXE_SHA256=' "$T/live/.env")" = "$(exe_line "$zip12")"
check "deploy: ... srp.db back from the new start's backup (its writes gone)" bash -c "! grep -q '^start $((starts + 1)) ' $T/volume/srp.db && grep -q '^start $((starts + 2)) ' $T/volume/srp.db"
check "deploy: ... srp26 running again" test "$(cat "$T/docker/state")" = running
check "deploy: ... the folder says rolled-back" grep -qx rolled-back "$F/state"
check "deploy: ... and served (srp came up on its files: 13 went out)" test -e "$F/served"
check "deploy: ... nothing half-done" bash -c "! ls $T/live/download/.*.new 2>/dev/null"
# /api/client-files that is not the release's after the start (the ZIP in
# place before it): the rollback puts the old ZIP back.
echo 11 >"$T/state/client-files-min"
# A server the release before gave no game exe's sha256.
sed -i '/^SRP_RELEASED_EXE_SHA256=/d' "$T/live/.env"
out=$(yes_to "$here/deploy" --zip "$T/work/r13.zip" --server-data "$T/work/sgd.db" --revision 13 --label notsaid || true)
rm "$T/state/client-files-min"
F=$(folder 13 notsaid)
check "deploy says when /api/client-files is not the release's" has "$out" "/api/client-files says min-revision 11, not 13: srp26 did not take the new setting"
check "deploy: ... srp started with the new ZIP, and again with the old one by the rollback" test "$(tail -n 2 "$T/zip-at-start" | tr '\n' ' ')" = "$(sha256sum <"$T/work/r13.zip" | cut -c1-64) $(sha256sum <"$zip12" | cut -c1-64) "
check "deploy: ... rolls back" has "$out" "ROLLING BACK"
check "deploy: ... the old ZIP back in place" cmp -s "$zip12" "$T/live/download/Survarium-0.26g-srp-files.zip"
check "deploy: ... the setting back" grep -qx "SRP_MIN_PATCH_REVISION=12" "$T/live/.env"
check "deploy: ... no line of the game exe, as before" bash -c "! grep -q '^SRP_RELEASED_EXE_SHA256=' $T/live/.env"
check "deploy: ... the rest of .env as it was" test "$(grep -v '^SRP_MIN_PATCH_REVISION=' "$T/live/.env")" = $'SRP_ADMIN_TOKEN=very-secret\nOTHER=1'
check "deploy: ... srp26 running again" test "$(cat "$T/docker/state")" = running
check "deploy: ... the folder says rolled-back" grep -qx rolled-back "$F/state"
out=$(echo n | setsid -w "$here/deploy" --zip "$zip12" --server-data "$T/work/sgd.db" --revision 12 2>&1 || true)
check "deploy: a no stops before any write" has "$out" "stopped: not confirmed"

# release.sh
# main: a checkout of its own (its origin a bare repository here, which the
# release's record goes to: its tag, its branch, the merge of its PR) with
# the REVISION, the srp-026g files the image is built of, the revision
# table and the changelog; the live tree is main's. build-zip is a stand-in
# (the ZIP of the revision it is given); gh is one too (a PR is a file, its
# merge a merge commit pushed to the bare repository's main); a minute is a
# second.
git_t() { git -c user.name=test -c user.email=test@example.org -c init.defaultBranch=main "$@"; }
git_t init -q --bare "$T/origin.git"
git_t clone -q "$T/origin.git" "$T/repo" 2>/dev/null
git -C "$T/repo" config user.name "the owner"
git -C "$T/repo" config user.email owner@example.org
src=$T/repo/srp-026g
mkdir -p "$src/client-patches" "$src/crates/a/src" "$src/resources/binary-config-examples" \
    "$src/resources/game-026g" "$src/scripts" "$src/servers/srp/src" "$src/docs" "$src/crates/session/src/v026g"
# The changes of what a match computes (the replays' list), none to come.
sim=$src/crates/session/src/v026g/simulation_changes.tsv
printf '# revision\twhat changed\n11\tthe TDM end\n' >"$sim"
for f in Cargo.toml Cargo.lock Dockerfile .dockerignore docker-compose.yml crates/a/src/lib.rs \
    resources/binary-config-examples/a.cfg resources/game-026g/README scripts/run.sh servers/srp/src/main.rs docs/notes.md; do
    echo "$f 1" >"$src/$f"
done
# The built maps' key: mapdata's algorithm constants.
mkdir -p "$src/crates/mapdata/src"
printf 'pub const GRID_ALGO: u32 = 3;\npub const SIGHT_ALGO: u32 = 1;\n' >"$src/crates/mapdata/src/lib.rs"
cat >"$src/Dockerfile" <<'DOCKERFILE'
FROM rust:1-slim-bookworm AS build
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY servers servers
COPY scripts scripts
COPY resources/binary-config-examples resources/binary-config-examples
COPY resources/game-026g resources/game-026g
COPY resources/not-in-main resources/not-in-main
FROM debian:bookworm-slim
COPY --from=build /srp /usr/local/bin/srp
DOCKERFILE
commit() { # <message>: a commit on main, after the records merged there
    git_t -C "$T/repo" pull -q --ff-only origin main 2>/dev/null || true
    git_t -C "$T/repo" add -A && git_t -C "$T/repo" commit -q --allow-empty -m "$1" && git_t -C "$T/repo" push -q origin HEAD:main 2>/dev/null
}
merge_pr() { # <number> <title>: a feature PR merged into main as GitHub does
    git_t -C "$T/repo" pull -q --ff-only origin main 2>/dev/null || true
    git_t -C "$T/repo" checkout -q -b "feat-$1"
    echo "feature $1" >"$src/docs/feature-$1.md"
    git_t -C "$T/repo" add -A && git_t -C "$T/repo" commit -qm "$2, the work"
    git_t -C "$T/repo" checkout -q main
    git_t -C "$T/repo" merge -q --no-ff "feat-$1" -m "Merge pull request #$1 from srp/feat-$1" -m "$2"
    git_t -C "$T/repo" branch -q -D "feat-$1"
    git_t -C "$T/repo" push -q origin HEAD:main 2>/dev/null
}
# REVISION is the last release's: the live exe's, 11.
echo "REVISION = 11" >"$src/client-patches/patch_026g.py"
printf '# Client patches\n\n| | |\n|---|---|\n| Revision 10 | ten |\n| Revision 11 | eleven |\n| Revision 4 | four |\n| The players'"'"' download | the zip |\n' \
    >"$src/client-patches/README.md"
printf '# Skhid 0.26g — what changed\n\nNewest first.\n\n---\n\n## 15 Oct, 20:02 — an older entry\n\n- something\n' >"$T/repo/CHANGELOG-SKHID-026G.md"
# The torrents' signing keys, live and test: each public key committed, the
# keys beside release.env (the stand-in build-torrent signs nothing; the
# preflight reads each key's public key).
mkdir -p "$T/repo/release"
openssl=$(command -v openssl || printf '%s/bin/openssl\n' "$("$real_nix" build --no-link --print-out-paths nixpkgs#openssl.bin | head -n 1)")
for pair in torrent-signing:signing torrent-signing-test:signing-test; do
    (umask 077 && "$openssl" genpkey -algorithm ed25519 -out "$T/${pair%%:*}.pem")
    "$openssl" pkey -in "$T/${pair%%:*}.pem" -pubout -outform DER | tail -c 32 | od -An -v -tx1 | tr -d ' \n' >"$T/repo/release/${pair#*:}.pub"
    echo >>"$T/repo/release/${pair#*:}.pub"
done
commit "revision 11, as released"
git -C "$T/repo" archive HEAD:srp-026g Cargo.toml Cargo.lock Dockerfile .dockerignore docker-compose.yml crates \
    resources/binary-config-examples resources/game-026g scripts servers | tar -x -C "$T/live"
cat >"$T/build-zip" <<'STANDIN'
#!/usr/bin/env bash
# build-zip --ref <commit> --revision <n> --patches <list> --work <dir>
# [--test]: the ZIP of r<n>.zip, its exe made to require the list's patches
# (in r<n>.zip itself: that revision's ZIP is that one from then on; with
# $TEST_DIR/build-zip-stale-required, all but the last), and the exe's two
# sha256 and their arena's (exe.sha256); its arguments are the last line of
# $TEST_DIR/build-zip.args.
printf '%s\n' "$*" >>"$TEST_DIR/build-zip.args"
while (($#)); do
    case $1 in
    --work) work=$2; shift 2 ;;
    --ref) ref=$2; shift 2 ;;
    --revision) revision=$2; shift 2 ;;
    --patches) patches=$2; shift 2 ;;
    *) shift ;;
    esac
done
if [[ -e $TEST_DIR/build-zip-fails ]]; then echo "build-zip: the build failed" >&2; exit 1; fi
# The site builder waits for this ZIP to begin. Its result must start
# the image while the ZIP is still building.
if [[ -e $TEST_DIR/build-zip-wait-image ]]; then
    until grep -q '^build-image ' "$TEST_LOG"; do
        ((SECONDS < 60)) || { echo "timed out waiting for the image build" >&2; exit 1; }
        sleep 0.1
    done
    echo "ZIP saw the image build start"
fi
# A slow build: the seconds of $TEST_DIR/build-zip-sleep.
if [[ -s $TEST_DIR/build-zip-sleep ]]; then sleep "$(cat "$TEST_DIR/build-zip-sleep")"; fi
git -C "$TEST_DIR/repo" cat-file -e "$ref^{commit}" || exit 1
mkdir -p "$work"
numbers=$(grep -v '^#' "$patches" | cut -f1 | sed -n 's/^resources\.db\.patch_//p')
if [[ -e $TEST_DIR/build-zip-stale-required ]]; then numbers=$(head -n -1 <<<"$numbers"); fi
# shellcheck disable=SC2086 # one argument a number
python3 "$TEST_DIR/requiring.py" "$TEST_DIR/work/r$revision.zip" $numbers
cp "$TEST_DIR/work/r$revision.zip" "$work/Survarium-0.26g-srp-files.zip"
# $TEST_DIR/build-zip-other: another ZIP of the revision (one more file).
if [[ -e $TEST_DIR/build-zip-other ]]; then
    python3 -c 'import sys, zipfile; zipfile.ZipFile(sys.argv[1], "a").writestr("other.txt", "other")' "$work/Survarium-0.26g-srp-files.zip"
fi
printf '%s with-server\n%s without-server\n%s arena\n' "$(printf 'with %s' "$revision" | sha256sum | cut -c1-64)" \
    "$(printf 'without %s' "$revision" | sha256sum | cut -c1-64)" "$(printf arena | sha256sum | cut -c1-64)" >"$work/exe.sha256"
echo "  CHANGED  game/binaries/x86/survarium_skhid.exe"
echo "updater_skhid.exe: unchanged (the same file as live)"
STANDIN
chmod +x "$T/build-zip"
# build-torrent [--test] --patches <list> --zip <zip> --out <file>
# --zip-out <zip> --revision <n> --public-key <file>: a file naming the ZIP's
# sha256 and the list, and the ZIP as it was (the checks here compare the
# ZIP in place with r<n>.zip; test_build_torrent.py checks the real one's
# entry); its arguments are a line of $TEST_DIR/build-torrent.args.
cat >"$T/build-torrent" <<'STANDIN'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"$TEST_DIR/build-torrent.args"
while (($#)); do
    case $1 in
    --zip) zip=$2; shift 2 ;;
    --out) out=$2; shift 2 ;;
    --zip-out) zip_out=$2; shift 2 ;;
    --patches) patches=$2; shift 2 ;;
    *) shift ;;
    esac
done
{ sha256sum <"$zip"; grep -v '^#' "$patches" | cut -f1; } >"$out"
cp "$zip" "$zip_out"
echo "btmh 1220$(sha256sum <"$out" | cut -c1-64)"
STANDIN
chmod +x "$T/build-torrent"
# publish-dht <torrent>: its argument a line of $TEST_DIR/publish-dht.args.
cat >"$T/publish-dht" <<'STANDIN'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"$TEST_DIR/publish-dht.args"
STANDIN
chmod +x "$T/publish-dht"
# build-site --tree <dir> [--patches <list>] [--with <patch>]: the site's
# pages in <dir> from the preflight list and --with's patch:
# each built-from.tsv, and a page.js naming them; its arguments are a line of
# $TEST_DIR/build-site.args. $TEST_DIR/build-site-fails: it fails;
# $TEST_DIR/build-site-wrong: it leaves --with's patch out;
# $TEST_DIR/build-site-wait-zip: finish in step 2, once the ZIP starts.
cat >"$T/build-site" <<'STANDIN'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$*" >>"$TEST_DIR/build-site.args"
tree='' with='' patches=''
while (($#)); do
    case $1 in
    --tree) tree=$2; shift 2 ;;
    --patches) patches=$2; shift 2 ;;
    --with) with=$2; shift 2 ;;
    *) shift ;;
    esac
done
if [[ -e $TEST_DIR/build-site-wait-zip ]]; then
    until [[ -s $TEST_DIR/build-zip.args ]]; do
        ((SECONDS < 300)) || { echo "timed out waiting for the ZIP build" >&2; exit 1; }
        sleep 0.1
    done
fi
if [[ -e $TEST_DIR/build-site-fails ]]; then echo "build.py: the Maps tab's build failed" >&2; exit 1; fi
. "$SKHID_RELEASE_ENV"
rows=$(grep -v '^#' "${patches:-$SKHID_PATCH_LIST}" | cut -f1,2)
if [[ -n $with && ! -e $TEST_DIR/build-site-wrong ]]; then rows+=$'\n'"${with##*/}"$'\t'"$(sha256sum <"$with" | cut -c1-64)"; fi
for dir in maps damage skills; do
    mkdir -p "$tree/srp-026g/servers/web-server/$dir"
    { echo "# The patches the $dir page was built from: name, sha256."; grep . <<<"$rows"; } >"$tree/srp-026g/servers/web-server/$dir/built-from.tsv"
    printf 'built from %s\n' "$(cut -f1 <<<"$rows" | tr '\n' ' ')" >"$tree/srp-026g/servers/web-server/$dir/page.js"
done
# The wiki's files the calculator's build makes.
mkdir -p "$tree/srp-026g/servers/web-server/wiki"
printf 'built from %s\n' "$(cut -f1 <<<"$rows" | tr '\n' ' ')" >"$tree/srp-026g/servers/web-server/wiki/page.js"
echo "the Maps tab and the calculator: built"
STANDIN
chmod +x "$T/build-site"
: >"$T/build-site.args"
# check-bakes [--test] [--with <patch>]: its arguments a line of
# $TEST_DIR/check-bakes.args; $TEST_DIR/check-bakes-fails: a map has no bake.
cat >"$T/check-bakes" <<'STANDIN'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"$TEST_DIR/check-bakes.args"
if [[ -e $TEST_DIR/check-bakes-fails ]]; then
    echo "level_01/day_4: never baked"
    echo "1 of 2 map versions have no whole bake of this game data" >&2
    exit 1
fi
echo "2 bakes, all whole and of this game data"
STANDIN
chmod +x "$T/check-bakes"
: >"$T/check-bakes.args"
# gh: `auth status` (not with $TEST_DIR/gh-no-auth), `pr create` (a PR is
# $TEST_DIR/gh/<n>: its head branch, title and body; it prints its URL),
# `pr merge <url> --merge` (a merge commit of the head branch pushed to the
# bare repository's main, as GitHub makes it; refused with
# $TEST_DIR/gh-merge-fails). Its calls are lines of $TEST_DIR/gh.log.
cat >"$T/bin/gh" <<'STANDIN'
#!/usr/bin/env bash
printf 'gh %s\n' "$*" >>"$TEST_DIR/gh.log"
mkdir -p "$TEST_DIR/gh"
case "$1 $2" in
"auth status")
    if [[ -e $TEST_DIR/gh-no-auth ]]; then echo "You are not logged into any GitHub hosts. To log in, run: gh auth login" >&2; exit 1; fi
    echo "Logged in to github.com account the-owner" ;;
"pr create")
    shift 2
    while (($#)); do
        case $1 in
        --head) head=$2; shift 2 ;;
        --base) base=$2; shift 2 ;;
        --title) title=$2; shift 2 ;;
        --body-file) body=$(cat "$2"); shift 2 ;;
        *) shift ;;
        esac
    done
    [[ $base == main && -n $head && -n $title ]] || { echo "gh pr create: not a PR to main" >&2; exit 1; }
    git -C "$TEST_DIR/origin.git" rev-parse -q --verify "refs/heads/$head" >/dev/null || { echo "no branch $head on origin" >&2; exit 1; }
    n=$(($(ls "$TEST_DIR/gh" | grep -c '^[0-9]*$') + 150))
    mkdir "$TEST_DIR/gh/$n"
    printf '%s\n' "$head" >"$TEST_DIR/gh/$n/head"
    printf '%s\n' "$title" >"$TEST_DIR/gh/$n/title"
    printf '%s\n' "$body" >"$TEST_DIR/gh/$n/body"
    echo open >"$TEST_DIR/gh/$n/state"
    echo "https://github.com/srp/skhid-srp/pull/$n" ;;
"pr merge")
    n=${3##*/}
    [[ -d $TEST_DIR/gh/$n && " $* " == *" --merge "* ]] || { echo "gh pr merge: no PR $3, or not --merge" >&2; exit 1; }
    if [[ -e $TEST_DIR/gh-merge-fails ]]; then
        echo "GraphQL: Repository rule violations found: Changes must be made through a pull request with an approving review (mergePullRequest)" >&2
        exit 1
    fi
    clone=$(mktemp -d "$TEST_DIR/tmp/gh-merge.XXXXXX")
    git clone -q "$TEST_DIR/origin.git" "$clone/r" 2>/dev/null &&
        git -C "$clone/r" -c user.name=GitHub -c user.email=noreply@github.com merge -q --no-ff "origin/$(cat "$TEST_DIR/gh/$n/head")" \
            -m "Merge pull request #$n from srp/$(cat "$TEST_DIR/gh/$n/head")" -m "$(cat "$TEST_DIR/gh/$n/title")" &&
        git -C "$clone/r" push -q origin HEAD:main 2>/dev/null || exit 1
    rm -rf "$clone"
    echo merged >"$TEST_DIR/gh/$n/state" ;;
*) echo "gh $*: not in the stand-in" >&2; exit 1 ;;
esac
STANDIN
chmod +x "$T/bin/gh"
# The record on the bare repository: a tag's object, main's file at <path>.
origin_tag() { git -C "$T/origin.git" rev-parse -q --verify "refs/tags/$1" 2>/dev/null; }
origin_branch() { git -C "$T/origin.git" rev-parse -q --verify "refs/heads/$1" 2>/dev/null; }
on_main() { git -C "$T/origin.git" show "main:$1"; }
main_revision() { on_main srp-026g/client-patches/patch_026g.py | sed -n 's/^REVISION = //p'; }
no_record() { # <revision>: neither the tag, nor the branch, nor REVISION <revision> on main
    ! origin_tag "026g-rev$1" >/dev/null && ! origin_branch "release/record-rev$1" >/dev/null &&
        test "$(main_revision)" != "$1" && ! git -C "$T/repo" rev-parse -q --verify "refs/tags/026g-rev$1" >/dev/null
}
# The original install: its launcher a stand-in, of its own sha256.
mkdir -p "$T/game/binaries/x86" "$T/tmp" "$T/no-launcher"
echo "the original launcher" >"$T/game/binaries/x86/survarium_launcher.exe"
# The original exe the self-test reads (its stand-in reads nothing of it).
echo "the original exe" >"$T/game/binaries/x86/survarium.exe"
SKHID_TEST_LAUNCHER_SHA256=$(sha256sum <"$T/game/binaries/x86/survarium_launcher.exe" | cut -d' ' -f1)
export SKHID_TEST_LAUNCHER_SHA256
cat >>"$T/release.env" <<ENV
SKHID_GAME=$T/game
SKHID_GAME_SERVER=127.0.0.1:1234
SKHID_MIN_FREE_MB=1
SKHID_LIVE_MIN_FREE_MB=1
SKHID_BOT_DATA=$T/bot-data
SKHID_BOT_DATA_LIST=$T/bot-data.tsv
ENV
# The bots' data: two files, the second under another name in the owner's
# folder (as the routes table is), listed by the tool that keeps the list.
mkdir -p "$T/bot-data/mapdata" "$T/bot-data/bot-routes"
echo 'map one' >"$T/bot-data/mapdata/level_t_day_2.mapdata"
echo '{"routes": 1}' >"$T/bot-data/bot-routes/routes-t.json"
grep '^#' "$here/bot-data.tsv" >"$T/bot-data.tsv"
out=$(SKHID_BOT_DATA_LIST=$T/bot-data.tsv "$here/bot-data" add "$T/bot-data" mapdata/level_t_day_2.mapdata mapdata/bot-routes.json=bot-routes/routes-t.json 2>&1) || fail "bot-data add: $out"
# release/build-bot-maps keeps the grids' job memo in its folder: write-only
# while the folder is empty, then verify=0.02; SRP_GRID_MEMO as given. A
# folder, a list and a release.env of their own (the scripts read the list
# release.env names), a stock map and a versioned weather project.
mkdir -p "$T/bm-data/mapdata"
echo 'map nine' >"$T/bm-data/mapdata/level_09_day_2.mapdata"
echo 'versioned' >"$T/bm-data/mapdata/v011w_level_03_evn_evening_4.mapdata"
grep '^#' "$here/bot-data.tsv" >"$T/bm-list.tsv"
bm_env=$T/bm-release.env
sed "s|^SKHID_BOT_DATA_LIST=.*|SKHID_BOT_DATA_LIST=$T/bm-list.tsv|" "$T/release.env" >"$bm_env"
out=$(SKHID_RELEASE_ENV=$bm_env SKHID_BOT_DATA_LIST=$T/bm-list.tsv "$here/bot-data" add "$T/bm-data" mapdata/level_09_day_2.mapdata mapdata/v011w_level_03_evn_evening_4.mapdata 2>&1) ||
    fail "bot-data add: $out"
echo 'server data' >"$T/bm-game.db"
build_bot_maps() {
    SKHID_RELEASE_ENV=$bm_env SKHID_BOT_DATA_LIST=$T/bm-list.tsv SKHID_GRID_MEMO_DIR=$T/bm-memo SRP_GAME_DATA=$T/bm-game.db \
        "$here/build-bot-maps" "$T/bm-data" 2>&1
}
memo_line() { tail -n 1 "$T/build-maps.memo"; }
out=$(build_bot_maps) || fail "build-bot-maps: $out"
check "build-bot-maps: an empty memo folder: write-only" test "$(memo_line)" = "SRP_GRID_MEMO=write-only SRP_GRID_MEMO_DIR=$T/bm-memo"
check "build-bot-maps says the memo's mode" has "$out" "the grids' job memo: write-only (the folder is empty"
check "build-bot-maps lists the built file" grep -q "^mapdata/built/grid-level_09_day_2.bin"$'\t' "$T/bm-list.tsv"
check "build-bot-maps keeps the versioned project folder" grep -qxF 'grid of v011w_level_03_evn/evening_4' "$T/bm-data/mapdata/built/grid-v011w_level_03_evn_evening_4.bin"
sleep 1 # the second moves the first's mapdata/built aside, by the second
out=$(build_bot_maps) || fail "build-bot-maps again: $out"
check "build-bot-maps: a filled memo folder: verify=0.02" test "$(memo_line)" = "SRP_GRID_MEMO=verify=0.02 SRP_GRID_MEMO_DIR=$T/bm-memo"
sleep 1
out=$(SRP_GRID_MEMO=off build_bot_maps) || fail "build-bot-maps SRP_GRID_MEMO=off: $out"
check "build-bot-maps: SRP_GRID_MEMO as given" test "$(memo_line)" = "SRP_GRID_MEMO=off SRP_GRID_MEMO_DIR=$T/bm-memo"
export SKHID_TEST_REPO=$T/repo SKHID_TEST_BUILD_ZIP=$T/build-zip SKHID_TEST_BUILD_TORRENT=$T/build-torrent SKHID_TEST_PUBLISH_DHT=$T/publish-dht SKHID_TEST_BUILD_SITE=$T/build-site SKHID_TEST_CHECK_BAKES=$T/check-bakes XDG_CACHE_HOME=$T/cache TMPDIR=$T/tmp
SKHID_TEST_STOCK_SHA256=$(sha256sum <"$T/resources.db" | cut -d' ' -f1)
export SKHID_TEST_STOCK_SHA256
# The base: one archive of the stock db and the list's patches (build-base:
# the updater's own compaction, then srp-game-data same), published and
# recorded with the list emptied (upload-base), and the server data of it.
# Lists and a folder of the patches server of its own ($T/base.tsv is no
# file: every other run here is over the stock db).
compact=${SKHID_COMPACT_BIN:-$root/client/updater/target/release/skhid-compact}
if [[ ! -x $compact ]]; then
    (cd "$root" && "$real_nix" develop ./srp-026g -c bash -c \
        'cd client/updater/logic && cargo build --quiet --locked --release --bin skhid-compact')
fi
export SKHID_COMPACT_BIN=$compact
mkdir -p "$T/b/one/gameplay/items" "$T/b/two/gameplay/items" "$T/b/three/gameplay" "$T/patches/b"
echo "the first patch's" >"$T/b/one/gameplay/items/replaced"
echo "the same bytes at two paths" >"$T/b/one/gameplay/items/shared"
echo "the second patch's" >"$T/b/two/gameplay/items/replaced"
echo "the same bytes at two paths" >"$T/b/two/gameplay/items/copy"
echo "over the base" >"$T/b/three/gameplay/over"
echo "no longer live" >"$T/b/one/gameplay/items/dropped"
printf 'drop\tgameplay/items/dropped\t-\tthe test\n' >"$T/b/content.tsv"
grep "^#" "$here/patches.tsv" >"$T/b/patches.tsv"
for n in 201 202 203; do
    case $n in 201) from=one ;; 202) from=two ;; 203) from=three ;; esac
    quiet "$here/build-patch" "$T/b/$from" "$n" --out "$T/b/resources.db.patch_$n"
done
for n in 201 202; do
    cp "$T/b/resources.db.patch_$n" "$T/patches/b/"
    printf 'resources.db.patch_%s\t%s\t%s\t%s\n' "$n" "$(sha256sum <"$T/b/resources.db.patch_$n" | cut -d' ' -f1)" \
        "$(stat -c %s "$T/b/resources.db.patch_$n")" "$P/b/resources.db.patch_$n" >>"$T/b/patches.tsv"
done
benv=$(changed_env "s|^SKHID_PATCH_LIST=.*|SKHID_PATCH_LIST=$T/b/patches.tsv|; s|^SKHID_BASE_LIST=.*|SKHID_BASE_LIST=$T/b/base.tsv|; s|^SKHID_PATCHES_DIR=.*|SKHID_PATCHES_DIR=$T/patches/b|; s|^SKHID_PATCHES_URL=.*|SKHID_PATCHES_URL=$P/b|")
before=$(cat "$T/b/patches.tsv")
out=$(env SKHID_RELEASE_ENV="$benv" "$here/build-base" --manifest "$T/b/content.tsv" --out "$T/b/out" 2>&1) || true
base=$T/b/out/resources.db.base_202
check "build-base makes the base of the list's highest revision" test -f "$base"
check "build-base: it is checked against the archives file by file" has "$out" "^same: "
check "build-base leaves out what a drop row covers" bash -c "! '$bin' files --db '$base' | grep -q '^gameplay/items/dropped	'"
check "build-base: one archive is smaller than the stock db and the patches" \
    test "$(stat -c %s "$base")" -lt "$(($(stat -c %s "$T/resources.db") + $(stat -c %s "$T/b/resources.db.patch_201") + $(stat -c %s "$T/b/resources.db.patch_202")))"
check "build-base: its record names the base, the db, the patches it is made of and what it leaves out" \
    test "$(rows "$T/b/out/base.tsv")" = "resources.db.base_202 resources.db resources.db.patch_201 resources.db.patch_202 leave-out"
check "build-base: the record has the base's sha256 and its URL on the patches server" grep -qP \
    "^resources\\.db\\.base_202\t$(sha256sum <"$base" | cut -d' ' -f1)\t$(stat -c %s "$base")\t$P/b/resources\\.db\\.base_202\$" "$T/b/out/base.tsv"
check "build-base publishes nothing and changes no list" test ! -e "$T/patches/b/resources.db.base_202" -a ! -e "$T/b/base.tsv" -a "$(cat "$T/b/patches.tsv")" = "$before"
check "build-base: the same archives give the same bytes" bash -c \
    "env SKHID_RELEASE_ENV='$benv' '$here/build-base' --manifest '$T/b/content.tsv' --out '$T/b/again' >/dev/null 2>&1 && cmp -s '$base' '$T/b/again/resources.db.base_202'"
expect_refused "build-base never writes over a folder" "already there" env SKHID_RELEASE_ENV="$benv" "$here/build-base" --out "$T/b/out"
out=$(env SKHID_RELEASE_ENV="$benv" "$here/upload-base" --dry-run "$T/b/out" 2>&1) || fail "upload-base --dry-run: $out"
check "upload-base --dry-run writes nothing" test ! -e "$T/patches/b/resources.db.base_202" -a ! -e "$T/b/base.tsv" -a "$(cat "$T/b/patches.tsv")" = "$before"
out=$(yes_to env SKHID_RELEASE_ENV="$benv" "$here/upload-base" "$T/b/out") || fail "upload-base: $out"
check "upload-base publishes the base" cmp -s "$base" "$T/patches/b/resources.db.base_202"
check "upload-base asks its URL for its first bytes" has "$out" "published: $P/b/resources.db.base_202 (by its first bytes (status, type, size, start))"
check "upload-base records the base and what it is made of" \
    test "$(rows "$T/b/base.tsv")" = "resources.db.base_202 resources.db resources.db.patch_201 resources.db.patch_202 leave-out"
check "upload-base takes every row out of the list" test -z "$(rows "$T/b/patches.tsv")"
check "upload-base: the base is in the patch cache" cmp -s "$base" "$XDG_CACHE_HOME/skhid-release/patches/resources.db.base_202"
expect_refused "build-base refuses a base over a base" "a base over a base is not built" env SKHID_RELEASE_ENV="$benv" "$here/build-base" --out "$T/b/over"
# A patch over the base, and the server data of both.
cp "$T/b/resources.db.patch_203" "$T/patches/b/"
printf 'resources.db.patch_203\t%s\t%s\t%s\n' "$(sha256sum <"$T/b/resources.db.patch_203" | cut -d' ' -f1)" \
    "$(stat -c %s "$T/b/resources.db.patch_203")" "$P/b/resources.db.patch_203" >>"$T/b/patches.tsv"
out=$(env SKHID_RELEASE_ENV="$benv" "$here/build-server-db" --out "$T/b/sgd.db" 2>&1) || true
info=$("$bin" info "$T/b/sgd.db" 2>&1 || true)
check "build-server-db over a base: the data is made of the base" has "$info" "^  resources.db.base_202 $(stat -c %s "$base") bytes sha256 $(sha256sum <"$base" | cut -d' ' -f1)"
check "build-server-db over a base: it offers the patch over it and no patch the base holds" \
    test "$(sed -n 's/^  resources\.db\.\(patch_[0-9]*\) .*/\1/p' <<<"$info" | tr '\n' ' ')" = "patch_203 "
check "build-server-db over a base: it says who is given the list" has "$out" "/patches answers only to ?base=202"
check "the base's file for the updater: its revision, the db's size, three lists, what it leaves out" bash -c \
    ". '$here/lib.sh'; SKHID_RELEASE_ENV='$benv'; load_env; use_patches live; read_patch_list; text=\$(base_file_text);
     [[ \$(sed -n 1,3p <<<\"\$text\") == \$'skhid-base 2\\nrevision 202\\nfrom '$(stat -c %s "$T/resources.db") && \$(wc -l <<<\"\$text\") == 7 ]] &&
     [[ \$(sed -n 7p <<<\"\$text\") == 'leave-out gameplay/items/dropped' ]] &&
     sed -n 5p <<<\"\$text\" | grep -q '\"patch_201\"' && sed -n 6p <<<\"\$text\" | grep -q '\"size\":'"
# The site's pages over a base: their record (name and sha256 of the players' list's rows, as the
# builds write built-from.tsv) names what the base leaves out, or the release rebuilds them.
check "the site's pages over a base name its patches, the list's and what it leaves out" bash -c \
    ". '$here/lib.sh'; SKHID_RELEASE_ENV='$benv'; load_env; use_patches live; read_patch_list;
     cut -f1,2 \"\$(players_list '$T/b/players.tsv')\" >'$T/b/built-from.tsv'; want=\$(site_wants);
     [[ \$(built_from '$T/b/built-from.tsv') == \"\$want\" && \$(cut -d' ' -f1 <<<\"\$want\" | tr '\\n' ' ') == 'leave-out resources.db.patch_201 resources.db.patch_202 resources.db.patch_203 ' ]] &&
     grep -v '^leave-out' '$T/b/built-from.tsv' >'$T/b/built-from-patches.tsv' && [[ \$(built_from '$T/b/built-from-patches.tsv') != \"\$want\" ]]"
printf 'resources.db.patch_150\t%s\t1\t%s\n' "$(printf 'a%.0s' {1..64})" "$P/b/resources.db.patch_150" >"$T/b/below.tsv"
expect_refused "a list's patch not above the base is refused" "is not above the base" \
    env SKHID_RELEASE_ENV="$(sed "s|^SKHID_PATCH_LIST=.*|SKHID_PATCH_LIST=$T/b/below.tsv|" "$benv" >"$T/b/below.env"; echo "$T/b/below.env")" \
    "$here/build-server-db" --out "$T/b/sgd-below.db"

token=tok3n-$RANDOM$RANDOM$RANDOM
admin_path=hidden-$RANDOM$RANDOM
printf '%s\n' "$token" >"$T/state/admin-token"
printf '%s\n' "$admin_path" >"$T/state/admin-path"
cp "$T/work/r11.zip" "$T/live/download/Survarium-0.26g-srp-files.zip"
# The first release with server data: there is none on the live host yet,
# nor /patches.
rm "$T/live/download/server-game-data.db" "$T/site/patches"
printf 'SRP_ADMIN_PATH=%s\nSRP_ADMIN_TOKEN="%s"\nSRP_WEB_TRUST_PROXY=on\nSRP_MIN_PATCH_REVISION=11\nSRP_DAILY_BONUS=5\nOTHER=1\n' \
    "$admin_path" "$token" >"$T/live/.env"
ln -sf "$T/live/download/Survarium-0.26g-srp-files.zip" "$T/site/download"
echo '{"online":0,"registered":3,"matches":0,"queued":0}' >"$T/site/api/stats"
touch "$T/state/admin.log"
: >"$T/outputs"
touch "$T/fastest-outside" # this release's step 2 repeats the WARNING (below)
run() { # release.sh <args...> with no terminal or further input
    : >"$T/log"
    : >"$T/args.run"
    out=$(setsid -w "$here/release.sh" "$@" </dev/null 2>&1)
    local status=$?
    printf '%s\n' "$out" >>"$T/outputs"
    return "$status"
}
line_of() { grep -n -m1 -- "$2" <<<"$1" | cut -d: -f1; } # <text> <pattern>
in_order() { # <text> <pattern>...: each found, each after the one before
    local text=$1 at last=0
    shift
    for pattern; do
        at=$(line_of "$text" "$pattern")
        [[ -n $at ]] && ((at > last)) || return 1
        last=$at
    done
}
admin_log() { tr '\n' ' ' <"$T/state/admin.log" | sed 's/ $//'; }
offers() { "$bin" info "$T/live/download/server-game-data.db" 2>/dev/null | grep -q "resources.db.$1 "; }
nothing_staged() { ! ls "$T/live/download/".*.new "$T"/live/release-rev*/*.part "$T"/live/release-rev*/image.tar.zst >/dev/null 2>&1 && ! grep -qxE 'staging|swapping' "$T"/live/release-rev*/state; }
first_line() { grep -n -- "$1" "$T/args" | tail -n +"${2:-1}" | head -n 1 | cut -d: -f1; }

# The players' launcher is built from the original one in SKHID_GAME: none
# there, or another file, stops the preflight.
expect_refused "release: no launcher in SKHID_GAME is a preflight problem" \
    "MISSING  SKHID_GAME: no binaries/x86/survarium_launcher.exe in $T/no-launcher or its game folder" \
    env SKHID_RELEASE_ENV="$(changed_env "s|^SKHID_GAME=.*|SKHID_GAME=$T/no-launcher|")" "$here/release.sh"
expect_refused "release: ... nor is another launcher" \
    "MISSING  SKHID_GAME: $T/game/binaries/x86/survarium_launcher.exe has sha256 $SKHID_TEST_LAUNCHER_SHA256, not the original 0.26g launcher's (0123)" \
    env SKHID_TEST_LAUNCHER_SHA256=0123 "$here/release.sh"
check "release: ... neither planned nor took anything" bash -c "test ! -s $T/state/admin.log && test ! -e $T/lock"
# Every torrent is signed: no key, or one others may read, stops the preflight.
chmod 644 "$T/torrent-signing.pem"
expect_refused "release: a signing key others may read is a preflight problem" \
    "MISSING  the signing key $T/torrent-signing.pem: missing or not mode 600" "$here/release.sh"
chmod 600 "$T/torrent-signing.pem"
# The committed public key must be the signing key's (the updater built with
# it takes only what that key signed).
cp "$T/repo/release/signing.pub" "$T/signing.pub.kept"
cp "$T/repo/release/signing-test.pub" "$T/repo/release/signing.pub"
commit "another public key"
expect_refused "release: a committed public key that is not the signing key's is a preflight problem" \
    "MISSING  release/signing.pub of the commit to build is not the public key of $T/torrent-signing.pem" "$here/release.sh"
cp "$T/signing.pub.kept" "$T/repo/release/signing.pub"
commit "the public key back"

# A whole release, no new content (patch_3 and patch_12 listed), the server
# code as live; a feature PR merged since the last release (11, no tag yet).
merge_pr 7 "A feature | with a bar"
released=$(git -C "$T/repo" rev-parse HEAD)
: >"$T/args"
: >"$T/selftest.args"
run --minutes 2 --label a || fail "release.sh: $out"
check "release: its revision is the live exe's + 1" has "$out" "the live exe is revision 11: this release is revision 12"
check "release: ... built so, main's patch_026g.py not edited (REVISION 11 there)" bash -c \
    "tail -n 1 $T/build-zip.args | grep -q -- '--ref $released --revision 12 ' && git -C $T/repo show $released:srp-026g/client-patches/patch_026g.py | grep -qx 'REVISION = 11'"
check "release: build-zip is given the offered-patch list, whose patches the exe requires (patch 49)" bash -c \
    "tail -n 1 $T/build-zip.args | grep -q -- ' --patches $T/patches.tsv '"
check "release: ... the released exe requires patch_3 and patch_12" test "$(required_of "$T/live/download/Survarium-0.26g-srp-files.zip")" = "3 12"
check "release: plans the maintenance from the jump host" test "$(admin_log)" = "plan 2"
check "release: sees the countdown on the launcher page" has "$out" 'the launcher says "Maintenance in [12] min"'
check "release: finds the server code as live" has "$out" "the live tree is main's"
check "release: ... and builds no image" bash -c "! grep -q ' build ' $T/log"
check "release: no site pages on main: nothing to build, none built" bash -c \
    "grep -q 'no srp-026g/servers/web-server/maps/built-from.tsv on main: nothing to build' <<<\"\$1\" && test ! -s $T/build-site.args" _ "$out"
check "release: checks the listed patches on the patches server" has "$out" "the offered-patch list: 2 patch(es), each on the patches server"
check "release: the new ZIP is in place" cmp -s "$T/work/r12.zip" "$T/live/download/Survarium-0.26g-srp-files.zip"
check "release: the new server data is in place (patch_3)" offers patch_3
check "release: ... and patch_12" offers patch_12
check "release: the old ZIP is kept in its folder" bash -c "cmp -s $T/work/r11.zip $(folder 12 a)/old-Survarium-0.26g-srp-files.zip"
check "release: srp.db as it was before the release, in the folder" bash -c "F=$(folder 12 a); test -s \$F/\$(cat \$F/srp-db.name)"
check "release: ... and on the jump host" bash -c "F=$(folder 12 a); cmp -s \$F/\$(cat \$F/srp-db.name) $T/backups/\$(cat \$F/srp-db.name)"
check "release: the folder's changed.txt" grep -q "the players' ZIP" "$(folder 12 a)/changed.txt"
check "release: the folder's release.log" grep -q "released revision 12" "$(folder 12 a)/release.log"
check "release: no old data to keep (there was none)" test ! -e "$(folder 12 a)/old-server-game-data.db"
check "release: the rollback removes the data (there was none)" grep -qx "HAVE_DATA=0" "$(folder 12 a)/rollback.env"
check "release: SRP_MIN_PATCH_REVISION=12" grep -qx "SRP_MIN_PATCH_REVISION=12" "$T/live/.env"
check "release: SRP_RELEASED_EXE_SHA256 is the sha256 of the new ZIP's game exe" grep -qx "$(exe_line "$T/live/download/Survarium-0.26g-srp-files.zip")" "$T/live/.env"
check "release: ... shown before the swap, and what srp's log tells of it after" bash -c "grep -q \"^  .env: SRP_RELEASED_EXE_SHA256 -> \$2 \" <<<\"\$1\" && grep -q \"^log: INFO Executables: the release's own is sha256 \$2\" <<<\"\$1\"" _ "$out" "$(exe_sha "$T/live/download/Survarium-0.26g-srp-files.zip")"
check "release: the rest of .env as it was" test "$(grep -Evc '^SRP_(MIN_PATCH_REVISION|RELEASED_EXE_SHA256)=' "$T/live/.env")" = 5
check "release: restarts srp26" grep -q "docker compose up -d --no-deps --force-recreate srp26" "$T/log"
check "release: stops srp26 before it moves anything" bash -c "s=\$(grep -n 'compose stop srp26' $T/args | head -n1 | cut -d: -f1); b=\$(grep -n 'mv -f download/.server-game-data.db.new' $T/args | head -n1 | cut -d: -f1); test -n \"\$s\" -a -n \"\$b\" && ((s < b))"
check "release: the ZIP goes in while srp26 is stopped, before its start" bash -c "s=\$(grep -n 'compose stop srp26' $T/args | head -n1 | cut -d: -f1); a=\$(grep -n 'up -d --no-deps' $T/args | head -n1 | cut -d: -f1); z=\$(grep -n 'mv -f download/.Survarium-0.26g-srp-files.zip.new' $T/args | head -n1 | cut -d: -f1); test -n \"\$s\" -a -n \"\$a\" -a -n \"\$z\" && ((s < z && z < a))"
check "release: srp26 started with the new ZIP in place" test "$(tail -n 1 "$T/zip-at-start")" = "$(sha256sum <"$(folder 12 a)/Survarium-0.26g-srp-files.zip" | cut -c1-64)"
check "release: waits for no match" has "$out" "5. no match is running"
check "release: checks /patches and /api/client-files" has "$out" "/api/client-files: the new ZIP"
check "release: builds the signed torrent of the ZIP and the list" bash -c "tail -n 1 $T/build-torrent.args | grep -q -- '--patches $T/patches.tsv --zip .*/Survarium-0.26g-srp-files.zip --out .*/skhid-rev12.torrent --zip-out .* --revision 12 --public-key .*/signing.pub'"
check "release: puts the torrent's item on the DHT once it went out" bash -c "tail -n 1 $T/publish-dht.args | grep -q -- '--public-key .*/signing.pub .*/skhid-rev12.torrent'"
check "release: ... after the record" bash -c "r=\$(grep -n '7. the record' <<<\"\$1\" | head -n1 | cut -d: -f1); d=\$(grep -n '8. the newest release' <<<\"\$1\" | head -n1 | cut -d: -f1); test -n \"\$r\" -a -n \"\$d\" && ((r < d))" _ "$out"
check "release: the preflight sees the signing key" has "$out" "the signing key: there, mode 600"
check "release: ... and the commit's public key is its own" has "$out" "release/signing.pub: in the commit to build, the signing key's public key"
check "release: srp came up on the new files: the folder says served" test -e "$(folder 12 a)/served"
check "release: the folder's changed.txt names the torrent" grep -q "skhid.torrent, btmh 1220[0-9a-f]\{64\}" "$(folder 12 a)/changed.txt"
check "release: checks the log's game data line" has "$out" "log: INFO game data: .* 2 patch(es) offered"
check "release: prints the rollback" has "$out" "release/rollback release-rev12-[0-9-]*-a"
check "release: the rollback puts the running image back, by its ID" grep -qx "OLD_IMAGE=sha256:[0-9a-f]*" "$(folder 12 a)/rollback.env"
check "release: leaves nothing staged" nothing_staged
# The bots' data: the volume had none; both files put in at the swap, the
# second under its path, kept as created in the folder.
check "release: the bots' data is checked in the preflight" has "$out" "the bots' data: 2 file(s) in $T/bot-data, each with the sha256 and size of release/bot-data.tsv"
check "release: ... compared with the volume's: both to put in" has "$out" "2 to put in .* at the swap"
check "release: ... the plan says so" has "$out" "the bots' data (release/bot-data.tsv): 2 file(s) put in the volume at the swap, with srp26 stopped"
check "release: the map is in the volume" cmp -s "$T/bot-data/mapdata/level_t_day_2.mapdata" "$T/volume/mapdata/level_t_day_2.mapdata"
check "release: the routes table is in the volume as mapdata/bot-routes.json" cmp -s "$T/bot-data/bot-routes/routes-t.json" "$T/volume/mapdata/bot-routes.json"
check "release: ... mode 644" test "$(stat -c %a "$T/volume/mapdata/bot-routes.json")" = 644
check "release: the folder says what it did: created, none replaced" bash -c "F=$(folder 12 a); test \"\$(sort \$F/bot-data.log)\" = \"\$(printf 'created mapdata/bot-routes.json\ncreated mapdata/level_t_day_2.mapdata')\" && test -z \"\$(ls -A \$F/old-bot-data)\""
check "release: ... the rollback is told (BOT_DATA=1)" grep -qx "BOT_DATA=1" "$(folder 12 a)/rollback.env"
check "release: ... the staged files' sha256 are in new.sha" grep -q "bot-data/mapdata/bot-routes.json" "$(folder 12 a)/new.sha"
expect_refused "release: bot-data.sh run again on a folder with its log refuses, the log and the volume as they were" "bot-data.log is there already"     sh "$(folder 12 a)/bot-data.sh" "$(folder 12 a)" "$T/volume"
check "release: ... the log still says what the first run did" test "$(wc -l <"$(folder 12 a)/bot-data.log")" = 2
check "release: checks the offered maps' built files (srp-build-maps --files)" has "$out" "the built maps: every offered map's grid, sight tree and tactics are listed"
check "release: ... for the list's map" grep -q -- "--files $T/bot-data/mapdata level_t/day_2" "$T/build-maps.args"
check "release: ... with the server data step 2 built (SRP_GAME_DATA: its fastest bot's band check; no key reads it)" \
    grep -q -- "--files $T/bot-data/mapdata level_t/day_2 SRP_GAME_DATA=.*/server-game-data.db\$" "$T/build-maps.args"
check "release: ... its walk cap in the log" has "$out" "the built maps: every offered map's .*; srp-build-maps --files: game data: .*server-game-data.db; walk cap the grids fly"
check "release: ... the server data's fastest bot outside the grids' band: a WARNING in step 2" has "$out" \
    "WARNING  the server data's fastest bot movement level 0.9000 .*OUTSIDE the band: the grids' fastest-kit flight"
rm "$T/fastest-outside"
# release/build-bot-maps starts from the previous build's files
# (SRP_BUILD_MAPS_REUSE, "What is reused" in its header). A stand-in
# srp-build-maps names each map's three files by its map file's bytes (a
# key), takes the grids SRP_BUILD_MAPS_REUSE holds as srp-build-maps does
# (its own test: bots::maps a_prebuild_reuses_present_files_builds_missing_
# ones_and_refuses_a_stale_one) and "builds" the rest; its environment a line
# of $TEST_DIR/reuse.args. A folder, a list and a release.env of their own.
cat >"$T/bin/srp-build-maps-reuse" <<'EOF'
#!/usr/bin/env bash
printf 'SRP_BUILD_MAPS_REUSE=%s\n' "${SRP_BUILD_MAPS_REUSE-unset}" >>"$TEST_DIR/reuse.args"
maps=$1 built=$2
shift 2
taken=0 made=0
for project in "$@"; do
    key=$(sha256sum <"$maps/${project/\//_}.mapdata" | cut -c1-16)
    for name in "grid-$key.bin" "sight-$key.bin" "tactics-$key.bin"; do
        if [[ $name == grid-* && -n ${SRP_BUILD_MAPS_REUSE:-} && -f $SRP_BUILD_MAPS_REUSE/$name ]]; then
            ln "$SRP_BUILD_MAPS_REUSE/$name" "$built/$name"
            taken=$((taken + 1))
        else
            printf '%s built\n' "$name" >"$built/$name"
            made=$((made + 1))
        fi
    done
done
echo "reuse: $taken grid file(s) taken and read back, $made built (grids missing from ${SRP_BUILD_MAPS_REUSE:-none}, every sight tree and tactics), 0 refused and built again"
EOF
chmod +x "$T/bin/srp-build-maps-reuse"
mkdir -p "$T/rb-data/mapdata"
echo 'map a' >"$T/rb-data/mapdata/level_08_day_2.mapdata"
echo 'map b' >"$T/rb-data/mapdata/level_08_day_4.mapdata"
# Artifact Hunt's, whose mode is no number.
echo 'map c' >"$T/rb-data/mapdata/level_08_day_ah.mapdata"
grep '^#' "$here/bot-data.tsv" >"$T/rb-list.tsv"
rb_env=$T/rb-release.env
sed "s|^SKHID_BOT_DATA_LIST=.*|SKHID_BOT_DATA_LIST=$T/rb-list.tsv|" "$T/release.env" >"$rb_env"
rb_list() { SKHID_RELEASE_ENV=$rb_env SKHID_BOT_DATA_LIST=$T/rb-list.tsv "$here/bot-data" "$@" 2>&1; }
rb_out=$(rb_list add "$T/rb-data" mapdata/level_08_day_2.mapdata mapdata/level_08_day_4.mapdata mapdata/level_08_day_ah.mapdata) || fail "bot-data add: $rb_out"
echo 'server data' >"$T/rb-game.db"
rb_build() {
    SKHID_RELEASE_ENV=$rb_env SKHID_BOT_DATA_LIST=$T/rb-list.tsv SRP_GAME_DATA=$T/rb-game.db SRP_BUILD_MAPS_BIN=$T/bin/srp-build-maps-reuse \
        "$here/build-bot-maps" "$T/rb-data" 2>&1
}
rb_built_rows() { awk -F '\t' '$1 ~ /^mapdata\/built\// {print $1}' "$T/rb-list.tsv" | sort; }
rb_out=$(rb_build) || fail "build-bot-maps (no previous build): $rb_out"
check "build-bot-maps: no mapdata/built: nothing to reuse" test "$(tail -n 1 "$T/reuse.args")" = "SRP_BUILD_MAPS_REUSE=unset"
check "build-bot-maps: ... says so" has "$rb_out" "no previous build to reuse"
check "build-bot-maps: ... every file built" has "$rb_out" "reuse: 0 grid file(s) taken and read back, 9 built"
check "build-bot-maps: ... the 9 listed" test "$(rb_built_rows | wc -l)" = 9
first=$(rb_built_rows)
# An old key's file beside them (not asked for), and map b's file changed.
echo 'an old key' >"$T/rb-data/mapdata/built/grid-0000000000000000.bin"
echo 'map b, rev 2' >"$T/rb-data/mapdata/level_08_day_4.mapdata"
rb_out=$(rb_list add --replace "$T/rb-data" mapdata/level_08_day_4.mapdata) || fail "bot-data add --replace: $rb_out"
sleep 1 # the second moves the first's mapdata/built aside, by the second
rb_out=$(rb_build) || fail "build-bot-maps (reuse): $rb_out"
check "build-bot-maps: reuses the previous mapdata/built" test "$(tail -n 1 "$T/reuse.args")" = "SRP_BUILD_MAPS_REUSE=$T/rb-data/mapdata/built"
check "build-bot-maps: ... says so" has "$rb_out" "reusing the files of $T/rb-data/mapdata/built whose names this build asks for"
check "build-bot-maps: ... map a's and map c's grids taken, map b's and the sight trees and tactics built" has "$rb_out" "reuse: 2 grid file(s) taken and read back, 7 built"
check "build-bot-maps: ... the new folder holds the 9 asked names, not the old key's file" \
    test "$(find "$T/rb-data/mapdata/built" -mindepth 1 -printf 'mapdata/built/%f\n' | sort)" = "$(rb_built_rows)"
check "build-bot-maps: ... the list keeps map a's and map c's rows, drops map b's old ones" \
    test "$(comm -12 <(printf '%s\n' "$first") <(rb_built_rows) | wc -l)" = 6
aside=$(find "$T/rb-data/mapdata" -maxdepth 1 -name 'built.2*' | head -n 1)
check "build-bot-maps: ... the previous folder moved aside whole (nothing deleted)" test "$(find "$aside" -mindepth 1 | wc -l)" = 10
sleep 1
rb_out=$(SRP_BUILD_MAPS_REUSE='' rb_build) || fail "build-bot-maps SRP_BUILD_MAPS_REUSE='': $rb_out"
check "build-bot-maps: SRP_BUILD_MAPS_REUSE empty: every file built" has "$rb_out" "reuse: 0 grid file(s) taken and read back, 9 built"
check "build-bot-maps: ... passed on empty" test "$(tail -n 1 "$T/reuse.args")" = "SRP_BUILD_MAPS_REUSE="
# A map file whose name does not say which map it is stops the build and both
# checks, by the row's name; the list's other rows are no maps and are passed over.
echo 'map d' >"$T/rb-data/mapdata/level_08_day.mapdata"
rb_out=$(rb_list add "$T/rb-data" mapdata/level_08_day.mapdata) || fail "bot-data add: $rb_out"
rb_rows=$(rb_built_rows)
if rb_out=$(rb_build); then fail "build-bot-maps: a map file with an unreadable name: built ($rb_out)"; else
    check "build-bot-maps: a map file with an unreadable name is refused" has "$rb_out" "mapdata/level_08_day.mapdata: its name is no <level>_<weather>_<mode>.mapdata"
fi
check "build-bot-maps: ... nothing built, the list as it was" test "$(rb_built_rows)" = "$rb_rows"
offered_maps() { # <lib.sh's check> <row>...
    bash -c '. "$1/lib.sh"; maps_check=$2 data=$3; shift 3; BD_PATH=("$@")
        case $maps_check in read_offered_maps) read_offered_maps && echo "${OFFERED_PROJECTS[*]}" ;; *) "$maps_check" true maps "$data" "$data.log" ;; esac' _ "$here" "$1" "$T/rb-game.db" "${@:2}" 2>&1
}
check "the offered maps: a mode of letters is read, rows that are no maps are passed over" \
    test "$(offered_maps read_offered_maps mapdata/bot-routes.json mapdata/level_08_day_ah.mapdata mapdata/built/grid-0.bin mapdata/level_08_day_2.mapdata)" = "level_08/day_ah level_08/day_2"
for maps_check in read_offered_maps bot_maps_built_check pvb_volume_check; do
    if rb_out=$(offered_maps "$maps_check" mapdata/level_08_day_2.mapdata mapdata/level_08_day.mapdata); then fail "$maps_check: a map file with an unreadable name: passed ($rb_out)"; else
        check "$maps_check: a map file with an unreadable name is refused" has "$rb_out" "mapdata/level_08_day.mapdata: its name is no <level>_<weather>_<mode>.mapdata"
    fi
done
check "release: the maintenance ended with the restart" test ! -e "$T/state/maint"
check "release: took the lock on the jump host" grep -q "^ssh jump mkdir $T/lock" "$T/args"
check "release: ... and freed it" test ! -e "$T/lock"
# The record: the tag on the commit built, the commit "Release revision 12"
# merged into main as a merge commit.
zip_sha=$(sha256sum <"$T/work/r12.zip" | cut -d' ' -f1)
data_sha=$(sha256sum <"$T/live/download/server-game-data.db" | cut -d' ' -f1)
exe_with=$(printf 'with 12' | sha256sum | cut -c1-64) exe_without=$(printf 'without 12' | sha256sum | cut -c1-64)
exe_arena=$(printf arena | sha256sum | cut -c1-64)
check "release: the record: an annotated tag 026g-rev12 on origin" test "$(git -C "$T/origin.git" cat-file -t 026g-rev12 2>/dev/null)" = tag
check "release: ... on the commit that was built" test "$(git -C "$T/origin.git" rev-parse '026g-rev12^{commit}' 2>/dev/null)" = "$released"
tag_text=$(git -C "$T/origin.git" cat-file tag 026g-rev12 2>/dev/null || true)
check "release: ... its message: the UTC time, the ZIP's and the server data's sha256" bash -c \
    "grep -qE '^Revision 12, released 20[0-9]{2}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2} UTC$' <<<\"\$1\" && grep -q 'sha256 $zip_sha$' <<<\"\$1\" && grep -q 'server-game-data.db: sha256 $data_sha$' <<<\"\$1\" && grep -q 'sha256 $exe_with (--server=127.0.0.1:1234), $exe_without without a server' <<<\"\$1\"" _ "$tag_text"
check "release: ... its tagger is the owner (no one else)" grep -q '^tagger the owner <owner@example.org>' <<<"$tag_text"
check "release: ... with the self-test: the plan says so, the tag does not say it went without" bash -c \
    "grep -qE \"the exe patches' self-test: (running since the preflight, beside the rest|passed \\(above\\))\" <<<\"\$1\" && ! grep -q 'WITHOUT the exe patches' <<<\"\$2\"" _ "$out" "$tag_text"
check "release: main is a merge commit: the released commit, then the record" \
    test "$(git -C "$T/origin.git" log -1 --format='%P' main)" = "$released $(git -C "$T/origin.git" rev-parse 'main^2')"
check "release: ... the record PR's merge, as GitHub's" has "$(git -C "$T/origin.git" log -1 --format=%B main)" "^Merge pull request #[0-9]* from srp/release/record-rev12"
record=$(git -C "$T/origin.git" log -1 --format=%B 'main^2')
check "release: ... the record's commit: \"Release revision 12\", by the owner" bash -c \
    "test \"\$(git -C $T/origin.git log -1 --format='%s|%an' 'main^2')\" = 'Release revision 12|the owner'"
check "release: ... it says what shipped, no AI line" bash -c "grep -qx -- '- #7 A feature | with a bar' <<<\"\$1\" && ! grep -qi 'co-authored\|claude' <<<\"\$1\"" _ "$record"
check "release: ... it changes the record's files and nothing else" test \
    "$(git -C "$T/origin.git" diff --name-only "$released" 'main^2' | tr '\n' ' ')" = "CHANGELOG-SKHID-026G.md release/patches.tsv srp-026g/client-patches/README.md srp-026g/client-patches/patch_026g.py "
check "release: ... REVISION = 12 on main" test "$(main_revision)" = 12
row=$(on_main srp-026g/client-patches/README.md | grep '^| Revision 12 |' || true)
check "release: ... the revision table's row, after 11's" bash -c "on_main() { git -C $T/origin.git show main:\$1; }; on_main srp-026g/client-patches/README.md | grep -A1 '^| Revision 11 |' | tail -n 1 | grep -q '^| Revision 12 |'"
check "release: ... the row: the UTC time, the tag, the commit, what shipped" has "$row" \
    "^| Revision 12 | Released 20[0-9-]* [0-9:]* UTC (tag \`026g-rev12\`, \`main\` ${released:0:7}). Shipped: #7 A feature \\\\| with a bar. "
check "release: ... the row: the exe with and without the server, the ZIP, the server data" has "$row" \
    "Without a server sha256 \`$exe_without\`, with \`--server=127.0.0.1:1234\` \`$exe_with\`, the arena (\`.srpx\`) \`$exe_arena\`. The ZIP: [0-9]* bytes, sha256 \`$zip_sha\`; the server data: sha256 \`$data_sha\`. No content patch of its own |$"
changelog=$(on_main CHANGELOG-SKHID-026G.md)
check "release: ... the changelog's entry to word, first under the rule" bash -c \
    "sed -n '/^---\$/,\$p' <<<\"\$1\" | grep -m1 '^## ' | grep -qE '^## [0-9]+ [A-Z][a-z]{2}, [0-9]{2}:[0-9]{2} — TODO: the owner.s words \\(update required\\)\$' && grep -qx -- '- TODO: #7 A feature | with a bar' <<<\"\$1\" && grep -q '^## 15 Oct, 20:02 — an older entry' <<<\"\$1\"" _ "$changelog"
check "release: ... release/patches.tsv as the server offers it" cmp -s <(on_main release/patches.tsv) "$T/patches.tsv"
check "release: ... the record's branch pushed, its PR opened and merged" bash -c \
    "grep -q '^gh pr create --base main --head release/record-rev12 --title Release revision 12 ' $T/gh.log && grep -q '^gh pr merge https://github.com/srp/skhid-srp/pull/[0-9]* --merge$' $T/gh.log && test -n \"\$(git -C $T/origin.git rev-parse -q --verify refs/heads/release/record-rev12)\""
check "release: ... no worktree of the record left" bash -c "! git -C $T/repo worktree list | grep -q /record"
check "release: ... the item tables of the server data it ships, into the record (unchanged: no table in it)" \
    grep -qE 'server-game-data\.db --dir .*/record/srp-026g/docs/data$' "$T/item-tables.args"
check "release: ... made once in step 2 too, in its work folder" \
    grep -qE 'server-game-data\.db --dir .*/skhid-release\.[^/]*/item-tables$' "$T/item-tables.args"
check "release: ... before anything is staged" bash -c \
    "t=\$(grep -n 'the item tables of it: made' <<<\"\$1\" | head -n 1 | cut -d: -f1); s=\$(grep -n '2. staging in the release folder' <<<\"\$1\" | head -n 1 | cut -d: -f1); test -n \"\$t\" -a -n \"\$s\" && ((t < s))" _ "$out"
check "release: runs the exe patches' self-test once, of the commit built (a worktree of its own), on SKHID_GAME's survarium.exe" bash -c \
    "test \$(wc -l <$T/selftest.args) = 1 && grep -qE '/selftest-src $T/game/(game/)?binaries/x86/survarium\\.exe\$' $T/selftest.args"
check "release: ... no worktree of it left" bash -c "! git -C $T/repo worktree list | grep -q /selftest-src"
check "release: ... started in the preflight once the commit is known, before the lock; its result after the staging, before maintenance" bash -c \
    "c=\$(grep -n 'ok       origin/main: ' <<<\"\$1\" | head -n 1 | cut -d: -f1); b=\$(grep -n 'the exe patches. self-test of .* started in the background' <<<\"\$1\" | head -n 1 | cut -d: -f1); p=\$(grep -n '^the release: revision' <<<\"\$1\" | head -n 1 | cut -d: -f1); s=\$(grep -n '2. staging in the release folder' <<<\"\$1\" | head -n 1 | cut -d: -f1); t=\$(grep -n '^the exe patches. self-test: all checks passed' <<<\"\$1\" | head -n 1 | cut -d: -f1); g=\$(grep -n '3. staging complete' <<<\"\$1\" | head -n 1 | cut -d: -f1); test -n \"\$c\" -a -n \"\$b\" -a -n \"\$p\" -a -n \"\$s\" -a -n \"\$t\" -a -n \"\$g\" && ((b < c && b < p && p < s && s < t && t < g))" _ "$out"
check "release: ... build-server-db asks no URL again that the preflight checked (its log in the work folder)" bash -c \
    "w=\$(sed -n 's/^working in //p' <<<\"\$1\" | head -n 1); grep -q ': checked by this release.s preflight' \"\$w/server_data.log\" && ! grep -qE '^  ok       resources\\.db\\.patch_(3|12) at .*: (as checked before|downloaded whole)' \"\$w/server_data.log\"" _ "$out"
check "release: ... the server data built beside the ZIP: its start before the ZIP's, its result one line after" bash -c \
    "a=\$(grep -n 'the server data (release/build-server-db) started in the background, beside the ZIP' <<<\"\$1\" | head -n 1 | cut -d: -f1); z=\$(grep -n '2. building the ZIP' <<<\"\$1\" | head -n 1 | cut -d: -f1); r=\$(grep -n '^  ok       the server data ([0-9:]*): .*server-game-data.db: sha256 ' <<<\"\$1\" | head -n 1 | cut -d: -f1); test -n \"\$a\" -a -n \"\$z\" -a -n \"\$r\" && ((a < z && z < r))" _ "$out"
check "release: ... the uploads to the host at once, each one line when it ends" bash -c \
    "grep -q '^  ok       the upload of server-game-data.db ([0-9:]*): release-rev12-.*/server-game-data.db: sha256 ' <<<\"\$1\" && grep -q '^  ok       the upload of Survarium-0.26g-srp-files.zip ([0-9:]*): ' <<<\"\$1\"" _ "$out"
check "release: ... says it all, and ends 0" bash -c "grep -q 'done     the PR merged (a merge commit): main has REVISION 12' <<<\"\$1\" && ! grep -q 'NOT COMPLETE' <<<\"\$1\"" _ "$out"
check "release: no change of what a match computes: said, the replays' list as it was" bash -c \
    "grep -q 'replays: no change of what a match computes is marked (.*): recordings from revision 11 on stay watchable' <<<\"\$1\" && git -C $T/origin.git show main:srp-026g/crates/session/src/v026g/simulation_changes.tsv | grep -qx \$'11\tthe TDM end'" _ "$out"

# New content and new server code.
echo "crates 2" >"$src/crates/a/src/lib.rs"
printf 'services:\n  srp26:\n    environment:\n      - SRP_DAILY_BONUS\n' >"$src/docker-compose.yml"
commit "server code"
merge_pr 8 "Another feature"
# A PR squash-merged: one commit "<title> (#<n>)" on main.
echo "feature 9" >"$src/docs/feature-9.md"
commit "A squashed feature (#9)"
# A PR changed what a match computes: it marks it `next`.
printf 'next\ta new kit before the start (#8)\n' >>"$sim"
commit "a change of what a match computes"
expect_refused "release: a change of what a match computes needs the server built" \
    "simulation_changes.tsv has a \`next\` row, but the server code is not built (--server-code no)" "$here/release.sh" --server-code no
# Revision 13 went out with the deploy above (its folders say served): a
# release of 13 says so in the preflight, and stops after its build, its
# ZIP being another; then the tests below release 13 anew, as if that
# deploy had never reached players.
touch "$T/build-zip-other"
run --minutes 2 --label other || true
rm "$T/build-zip-other"
check "release: a revision that went out is said in the preflight" has "$out" "note     revision 13 went out before (srp came up on its files: release-rev13-"
check "release: ... and stops after its build, its ZIP being another" has "$out" "revision 13 went out before with another ZIP (sha256 [0-9a-f]\{64\}, release-rev13-.*--revision 14"
check "release: ... nothing staged" nothing_staged
rm -f "$T"/live/release-rev13-*/served
mkdir -p "$T/p13/gameplay/items" "$T/r13"
echo "item 13" >"$T/p13/gameplay/items/d.txt"
"$bin" pack --dir "$T/p13" --out "$T/r13/resources.db.patch_13" >/dev/null
# The site's pages on main, built from the list (patch_3, patch_12): the
# release of new content rebuilds them (build-site's stand-in).
for dir in maps damage skills; do
    mkdir -p "$src/servers/web-server/$dir"
    grep -v '^#' "$T/patches.tsv" | cut -f1,2 >"$src/servers/web-server/$dir/built-from.tsv"
    echo "built by hand" >"$src/servers/web-server/$dir/page.js"
done
mkdir -p "$src/servers/web-server/wiki"
echo "built by hand" >"$src/servers/web-server/wiki/page.js"
commit "the site's pages, built"
pages_commit=$(git -C "$T/repo" rev-parse HEAD)
: >"$T/state/admin.log"
running_before=$(cat "$T/docker/running")
# --resources relative (of the folder it is run in): build-site, in a
# worktree, has it absolute.
mkdir -p "$T/item-tables"
printf 'item\tweight_kg\nitem_a\t2.5\n' >"$T/item-tables/equipment.tsv"
: >"$T/build-zip.args"
touch "$T/build-site-wait-zip" "$T/build-zip-wait-image"
cd "$T"
SKHID_TEST_ITEM_TABLES_SHOWN=2 run --resources r13/resources.db.patch_13 --minutes 2 --label b || fail "release.sh --resources: $out"
cd - >/dev/null
rm "$T/build-site-wait-zip" "$T/build-zip-wait-image"
check "release: the rebuilt pages start the server image during the ZIP build" has "$out" "ZIP saw the image build start"
check "release --resources (a relative path): rebuilds the site's pages with the new patch, in a worktree of the commit" bash -c \
    "test \"\$(grep -c . $T/build-site.args)\" = 1 && grep -q -- '^--tree $T/tmp/skhid-release\.[^ ]*/site --patches $T/tmp/skhid-release\.[^ ]*/site-patches.tsv --with $T/r13/resources.db.patch_13\$' $T/build-site.args"
check "release --resources: ... in the preflight, before the maintenance" bash -c \
    "r=\$(grep -n 'the Maps tab and the calculator: rebuilt from the patches this release offers' <<<\"\$1\" | head -n 1 | cut -d: -f1); p=\$(grep -n '4. planning the maintenance' <<<\"\$1\" | head -n 1 | cut -d: -f1); test -n \"\$r\" -a -n \"\$p\" && ((r < p))" _ "$out"
check "release --resources: ... the server's source carries them" bash -c \
    "grep -qx \$'resources.db.patch_13\t'\$(sha256sum <$T/r13/resources.db.patch_13 | cut -c1-64) $T/live/servers/web-server/maps/built-from.tsv && grep -qx 'built from resources.db.patch_3 resources.db.patch_12 resources.db.patch_13 ' $T/live/servers/web-server/damage/page.js"
check "release --resources: ... the record commits them: main's pages built from main's list" bash -c \
    "for d in maps damage skills; do cmp -s <(git -C $T/origin.git show main:srp-026g/servers/web-server/\$d/built-from.tsv | grep -v '^#') <(git -C $T/origin.git show main:release/patches.tsv | grep -v '^#' | cut -f1,2) || exit 1; done"
check "release --resources: ... the record's commit: the pages, the list and its own files, and says so" bash -c \
    "test \"\$(git -C $T/origin.git diff --name-only $pages_commit 'main^2' | tr '\n' ' ')\" = 'CHANGELOG-SKHID-026G.md release/patches.tsv srp-026g/client-patches/README.md srp-026g/client-patches/patch_026g.py srp-026g/crates/session/src/v026g/simulation_changes.tsv srp-026g/docs/data/equipment.tsv srp-026g/servers/web-server/damage/built-from.tsv srp-026g/servers/web-server/damage/page.js srp-026g/servers/web-server/maps/built-from.tsv srp-026g/servers/web-server/maps/page.js srp-026g/servers/web-server/skills/built-from.tsv srp-026g/servers/web-server/skills/page.js srp-026g/servers/web-server/wiki/page.js ' && git -C $T/origin.git log -1 --format=%B 'main^2' | grep -q '^The Maps tab and the calculator (srp-026g/servers/web-server/maps/ and'"
check "release --resources: ... the changed item table in the record, its change said" bash -c \
    "git -C $T/origin.git show 'main:srp-026g/docs/data/equipment.tsv' | grep -qx \$'item_a\t2.5' && git -C $T/origin.git log -1 --format=%B 'main^2' | grep -q '^The item tables (srp-026g/docs/data/) of the server data it ships:' && git -C $T/origin.git log -1 --format=%B 'main^2' | grep -q 'item_a: weight_kg 3 -> 2.5'"
check "release --resources: ... the message (the PR's body) shows the first lines of the changes, the rest counted" bash -c \
    "git -C $T/origin.git log -1 --format=%B 'main^2' | grep -qx '  ... and 1 more lines: git diff shows them all' && ! git -C $T/origin.git log -1 --format=%B 'main^2' | grep -q 'weapons.tsv: unchanged'"
rm -rf "$T/item-tables"
check "release --resources: ... no worktree of the rebuild left" bash -c "! git -C $T/repo worktree list | grep -q '/site\$'"
check "release --resources: publishes the patch" cmp -s "$T/r13/resources.db.patch_13" "$T/patches/resources.db.patch_13"
check "release --resources: adds its row to the list" test "$(rows "$T/patches.tsv")" = "resources.db.patch_3 resources.db.patch_12 resources.db.patch_13"
check "release --resources: ... before the ZIP's build, whose exe requires the new patch too (patch 49)" test \
    "$(required_of "$T/live/download/Survarium-0.26g-srp-files.zip")" = "3 12 13"
check "release --resources: the server data offers it" offers patch_13
check "release --resources: /patches offers it" grep -q patch_13 "$T/site/patches"
check "release --resources: its record: the tag 026g-rev13, REVISION 13 on main" bash -c "test -n \"\$(git -C $T/origin.git rev-parse -q --verify refs/tags/026g-rev13)\" && test \"\$1\" = 13" _ "$(main_revision)"
check "release --resources: ... main's release/patches.tsv has the new row" cmp -s <(on_main release/patches.tsv) "$T/patches.tsv"
row=$(on_main srp-026g/client-patches/README.md | grep '^| Revision 13 |' || true)
check "release --resources: ... the row names the content patch" has "$row" \
    "Its content: \`resources.db.patch_13\` ($(stat -c %s "$T/r13/resources.db.patch_13") bytes, sha256 \`$(sha256sum <"$T/r13/resources.db.patch_13" | cut -d' ' -f1)\`) |$"
check "release --resources: ... it shipped what was merged since the tag of 12 (not 12's own, nor 12's record), the squash-merged PR too" \
    bash -c "grep -q 'Shipped: #8 Another feature; #9 A squashed feature\. ' <<<\"\$1\" && ! grep -q '#7\|record' <<<\"\$1\"" _ "$row"
check "release --resources: ... the rows in revision order" test "$(on_main srp-026g/client-patches/README.md | sed -n 's/^| Revision \([0-9]*\) .*/\1/p' | tr '\n' ' ')" = "10 11 12 13 4 "
check "release: finds the changed server code" has "$out" "CHANGED   crates/a/src/lib.rs"
check "release: tags the running image by its ID" grep -q "docker tag $running_before srp-026g:before-rev13-[0-9-]*-b" "$T/log"
check "release: builds main's source here" grep -q "^build-image .*/src .*/image.tar.zst$" "$T/log"
check "release: loads that image on the host, its upload removed" bash -c "grep -qx 'docker load -q' $T/log && test ! -e $(folder 13 b)/image.tar.zst"
check "release: runs the new image" test "$(cat "$T/docker/running")" != "$running_before"
check "release: the source is in place after" grep -qx "crates 2" "$T/live/crates/a/src/lib.rs"
check "release: the old source is kept in the folder" bash -c "tar -xzOf $(folder 13 b)/old-src.tgz crates/a/src/lib.rs | grep -qx 'crates/a/src/lib.rs 1'"
check "release: the rollback puts the image back" grep -qx "OLD_IMAGE=$running_before" "$(folder 13 b)/rollback.env"
check "release: the rollback has srp.db of before the release" test -s "$(folder 13 b)/$(cat "$(folder 13 b)/srp-db.name")"
check "release: leaves nothing staged (the source either)" nothing_staged
check "release: SRP_MIN_PATCH_REVISION=13" grep -qx "SRP_MIN_PATCH_REVISION=13" "$T/live/.env"
check "release: says it changes what a match computes" has "$out" \
    "replays: this release changes what a match computes (a new kit before the start (#8)): recordings of games before revision 13 are refused from it on"
check "release: ... the server built with \`next\` (it takes SRP_MIN_PATCH_REVISION, 13)" bash -c \
    "git -C $T/origin.git show 026g-rev13:srp-026g/crates/session/src/v026g/simulation_changes.tsv | grep -q \$'^next\t' && grep -q \$'^next\t' $T/live/crates/session/src/v026g/simulation_changes.tsv"
check "release: ... the record writes 13 for it" test "$(on_main srp-026g/crates/session/src/v026g/simulation_changes.tsv | grep -v '^#')" = \
    "$(printf '11\tthe TDM end\n13\ta new kit before the start (#8)')"
check "release: ... and says so in its commit" has "$(git -C "$T/origin.git" log -1 --format=%B 'main^2')" \
    "^It changes what a match computes (a new kit before the start (#8)): 13 in place of"
expect_refused "release: the live server built with \`next\`, not built again, would take the new revision for it" \
    "the live server was built with a \`next\` row of srp-026g/crates/session/src/v026g/simulation_changes.tsv, and the server code is not built (--server-code no)" \
    "$here/release.sh" --server-code no

# Refused in the preflight, before anything.
: >"$T/state/admin.log"
expect_refused "release: a patch already listed" "is in $T/patches.tsv already: run without --resources" \
    "$here/release.sh" --resources "$T/r13/resources.db.patch_13"
expect_refused "release: --revision not above the live exe's" "--revision 13 is not above the live exe's 13" "$here/release.sh" --revision 13
expect_refused "release: --revision below it too" "--revision 12 is not above the live exe's 13" "$here/release.sh" --revision 12
expect_refused "release: --revision is a revision" "--revision 256: a revision is" "$here/release.sh" --revision 256
touch "$T/gh-no-auth"
expect_refused "release: needs gh signed in (the record's PR)" "gh is not signed in" "$here/release.sh"
rm "$T/gh-no-auth"
git -C "$T/repo" config user.useConfigOnly true
git -C "$T/repo" config --unset user.email
expect_refused "release: needs a git user (the record's tag and commit)" "has no user.name and user.email" \
    env GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null "$here/release.sh"
# The bots' data: the folder not set, a file missing, of another size, of
# the same size and other bytes: each a problem of the preflight (the release
# stops before maintenance); --no-bot-data leaves it all out, loudly.
expect_refused "release: the bots' data folder not set" "SKHID_BOT_DATA is not set in $T/changed-" \
    env SKHID_RELEASE_ENV="$(changed_env "/^SKHID_BOT_DATA=/d")" "$here/release.sh"
expect_refused "release: the bots' data folder is not a folder" "SKHID_BOT_DATA: $T/nowhere is not a folder" \
    env SKHID_RELEASE_ENV="$(changed_env "s|^SKHID_BOT_DATA=.*|SKHID_BOT_DATA=$T/nowhere|")" "$here/release.sh"
mv "$T/bot-data/bot-routes/routes-t.json" "$T/routes-t.json.away"
expect_refused "release: a bots' data file missing" "the bots' data: bot-routes/routes-t.json: not in $T/bot-data" "$here/release.sh"
mv "$T/routes-t.json.away" "$T/bot-data/bot-routes/routes-t.json"
printf 'x' >>"$T/bot-data/mapdata/level_t_day_2.mapdata"
expect_refused "release: a bots' data file of another size" "the bots' data: mapdata/level_t_day_2.mapdata: 9 bytes, the list says 8" "$here/release.sh"
printf 'map two\n' >"$T/bot-data/mapdata/level_t_day_2.mapdata"
expect_refused "release: a bots' data file of the same size and other bytes" "the bots' data: mapdata/level_t_day_2.mapdata: sha256 [0-9a-f]*…, the list says" "$here/release.sh"
printf 'map one\n' >"$T/bot-data/mapdata/level_t_day_2.mapdata"
out=$("$here/bot-data" check 2>&1) || fail "bot-data check: $out"
check "bot-data check: the folder of release.env, each file as listed" has "$out" "$T/bot-data: 2 file(s), each as listed"
printf 'x' >>"$T/bot-data/mapdata/level_t_day_2.mapdata"
expect_refused "bot-data check: says which file is not as listed" "mapdata/level_t_day_2.mapdata: 9 bytes, the list says 8" "$here/bot-data" check
printf 'map one\n' >"$T/bot-data/mapdata/level_t_day_2.mapdata"
expect_refused "bot-data add: a listed path with other bytes needs --replace" "--replace says it is a new benched file" \
    bash -c "printf 'map two\n' >$T/bot-data/other.mapdata && $here/bot-data add $T/bot-data mapdata/level_t_day_2.mapdata=other.mapdata"
rm -f "$T/bot-data/other.mapdata"
expect_refused "bot-data: a path that leaves the volume" "is not a path under the volume" "$here/bot-data" add "$T/bot-data" ../etc/passwd
# The bushes and the grass name every map the bots play on (lib.sh's
# bot_data_names_every_map). A folder and a list of their own: the two files
# above and these. The list above has neither row: its runs are "as before".
cp -r "$T/bot-data" "$T/names-data"
names_env=$(changed_env "s|^SKHID_BOT_DATA=.*|SKHID_BOT_DATA=$T/names-data|; s|^SKHID_BOT_DATA_LIST=.*|SKHID_BOT_DATA_LIST=$T/names-list.tsv|")
# names_files <JSON of the leaves' projects left out> <of the grass's levels>: both files so, and the list of the four.
names_files() {
    python3 -I - "$root" "$T/names-data/mapdata" "$@" <<'PY'
import json, struct, sys
from pathlib import Path
root, out = Path(sys.argv[1]), Path(sys.argv[2])
sys.path.insert(0, str(root / 'srp-026g/scripts/foliage-volumes'))
import foliage_volumes
rows = (root / 'srp-026g/crates/session/src/v026g/bot-projects.tsv').read_text(encoding='utf-8').splitlines()
projects = [row.split('\t')[0] for row in rows if row and not row.startswith('#')]
left_out, no_grass = json.loads(sys.argv[3]), json.loads(sys.argv[4])
assert set(left_out) <= set(projects), left_out
levels = {p.split('/')[0] for p in projects}
foliage_volumes.write_leaves(out / 'bot-leaves.bin', {n: struct.pack('<II', 0, 0) for n in sorted(projects) if n not in left_out}, None)
foliage_volumes.write_grass(out / 'bot-grass.json', {n: {'cells': []} for n in sorted(levels) if n not in no_grass}, None)
PY
    names_list
}
# The list of the four, its two rows written by hand: `add` refuses files that leave a map out.
names_list() {
    local file
    cp "$T/bot-data.tsv" "$T/names-list.tsv"
    for file in mapdata/bot-leaves.bin mapdata/bot-grass.json; do
        printf '%s\t%s\t%s\n' "$file" "$(sha256sum <"$T/names-data/$file" | cut -d' ' -f1)" "$(wc -c <"$T/names-data/$file")" >>"$T/names-list.tsv"
    done
}
# `add` of the two files to the list without them: names-added.tsv, in a release.env of its own.
sed "s|^SKHID_BOT_DATA_LIST=.*|SKHID_BOT_DATA_LIST=$T/names-added.tsv|" "$names_env" >"$T/names-add.env"
names_add() {
    cp "$T/bot-data.tsv" "$T/names-added.tsv"
    SKHID_RELEASE_ENV=$T/names-add.env "$here/bot-data" add "$T/names-data" mapdata/bot-leaves.bin mapdata/bot-grass.json
}
names_files '[]' '[]'
out=$(names_add 2>&1) || fail "bot-data add: $out"
check "bot-data add: leaves and grass that name every map are listed" cmp -s "$T/names-list.tsv" "$T/names-added.tsv"
out=$(SKHID_RELEASE_ENV=$names_env "$here/bot-data" check 2>&1) || fail "bot-data check, the leaves and the grass whole: $out"
check "bot-data check: the leaves and the grass name every map" has "$out" "$T/names-data: 4 file(s), each as listed"
out=$(SKHID_RELEASE_ENV=$names_env setsid -w "$here/release.sh" </dev/null 2>&1) && fail "release: ran without a git user"
check "release: the leaves and the grass name every map: the bots' data is fine" has "$out" "the bots' data: 4 file(s) in $T/names-data, each with the sha256 and size"
names_files '["level_01/day_5", "level_08/day_5"]' '[]'
missing="mapdata/bot-leaves.bin lacks 2 of the [0-9]* projects of bot-projects.tsv (level_01/day_5, level_08/day_5): these maps are not offered against bots. Add them: python3 -I srp-026g/scripts/foliage-volumes/foliage_volumes.py --into $T/names-data/mapdata/bot-leaves.bin [^ <]*srp-game-data <game folder> $T/names-data/mapdata/bot-leaves.bin level_01/day_5 level_08/day_5; then its row: release/bot-data add --replace $T/names-data mapdata/bot-leaves.bin "
expect_refused "bot-data check: leaves without two maps: their names, what it means, the command" "$missing" \
    env SKHID_RELEASE_ENV="$names_env" "$here/bot-data" check
expect_refused "release: ... a problem of the preflight" "the bots' data: .*$missing" env SKHID_RELEASE_ENV="$names_env" "$here/release.sh"
out=$(names_add 2>&1) && fail "bot-data add: listed leaves without two maps"
check "bot-data add: ... refused, in the same words" has "$out" "$missing"
check "bot-data add: ... the list as it was" cmp -s "$T/bot-data.tsv" "$T/names-added.tsv"
names_files '[]' '["level_05"]'
expect_refused "bot-data check: grass without a level: the command names a project of it" \
    "mapdata/bot-grass.json lacks 1 of the .* (level_05): the bots there see through the grass. Add them: .* --grass --into .* level_05/day_[0-9]; then its row" \
    env SKHID_RELEASE_ENV="$names_env" "$here/bot-data" check
names_files '[]' '[]'
printf 'SRPLEAF' >"$T/names-data/mapdata/bot-leaves.bin"
names_list
out=$(SKHID_RELEASE_ENV=$names_env "$here/bot-data" check 2>&1) && fail "bot-data check: passed a broken file"
check "bot-data check: a broken file: could not be checked, and why" has "$out" "mapdata/bot-leaves.bin: could not be checked for the maps it names (.*status 1): not a bot-leaves.bin of version 1"
check "bot-data check: ... not said to lack maps" test -z "$(grep lacks <<<"$out")"
expect_refused "release: ... a problem of the preflight" "the bots' data: mapdata/bot-leaves.bin: could not be checked" env SKHID_RELEASE_ENV="$names_env" "$here/release.sh"
cp "$T/bot-data.tsv" "$T/names-list.tsv"
out=$(SKHID_RELEASE_ENV=$names_env "$here/bot-data" check 2>&1) || fail "bot-data check, no row of the leaves: $out"
check "bot-data check: a list without the leaves' row does not look at them, a broken file there or not" has "$out" "$T/names-data: 2 file(s), each as listed"
check "bot-data check: ... and says that there is no row" has "$out" "note: $T/names-list.tsv has no row of mapdata/bot-leaves.bin: it is not checked"
out=$(bash -c ". '$here/lib.sh'; ROOT=$T/nowhere; bot_data_names_every_map mapdata/bot-leaves.bin '$T/names-data' mapdata/bot-leaves.bin" 2>&1) && fail "bot_data_names_every_map: passed without its script"
check "lib.sh: no script to check with: could not be checked, and why" has "$out" "could not be checked for the maps it names (.*status 2): .*No such file or directory"
git -C "$T/repo" config user.email owner@example.org
git -C "$T/repo" config --unset user.useConfigOnly
git -C "$T/repo" tag -a 026g-rev14 -m "left by a run" HEAD
expect_refused "release: a tag of its revision left here" "a tag 026g-rev14 is in $T/repo, not on origin" "$here/release.sh"
git -C "$T/repo" tag -d 026g-rev14 >/dev/null
# The built maps: refused in step 2 (the keys need the server data it
# builds), before maintenance: here, where the preflight passes (the git user
# is back).
touch "$T/built-missing"
: >"$T/state/admin.log"
expect_refused "release: an offered map's built files not in the list (owner-14 row 1)" \
    "the built maps: level_t/day_2: mapdata/built/grid-00000000000000aa.bin is not in the list" "$here/release.sh"
check "release: ... in step 2, nothing planned, the lock freed" bash -c "test ! -s $T/state/admin.log && test ! -e $T/lock"
rm "$T/built-missing"
# --no-bot-data (revision 84, 2026-12-04: a content patch moved the fastest
# bot and so every key, the release left the bots' data out, 0 of 16 maps
# offered after the swap): the volume's built files by this release's keys,
# checked in step 2; a map without them stops the release, naming it, unless
# --pvb-off-ok; a map it cannot check counts as off.
expect_refused "release: --pvb-off-ok goes with --no-bot-data only" "--pvb-off-ok goes with --no-bot-data only" "$here/release.sh" --pvb-off-ok
touch "$T/built-missing"
: >"$T/state/admin.log"
expect_refused "release --no-bot-data: a map whose files the volume lacks by this release's keys stops it, Player vs Bots off there named" \
    "PLAYER VS BOTS: level_t/day_2: OFF after the swap: the volume lacks mapdata/built/grid-00000000000000aa.bin mapdata/built/sight-00000000000000bb.bin mapdata/built/tactics-00000000000000cc.bin" \
    "$here/release.sh" --no-bot-data
check "release --no-bot-data: ... in step 2, nothing planned, the lock freed" bash -c "test ! -s $T/state/admin.log && test ! -e $T/lock"
check "release --no-bot-data: ... nothing staged, no background part left (the self-test's worktree gone, no stand-in running)" bash -c \
    "! git -C $T/repo worktree list | grep -qE '/(selftest-src|site)\$' && ! pgrep -f '$T/bin/[s]elftest|$T/bin/[b]uild-image' >/dev/null"
check "release --no-bot-data: ... nothing staged" nothing_staged
mv "$T/volume/mapdata/level_t_day_2.mapdata" "$T/level_t_day_2.mapdata.away"
expect_refused "release --no-bot-data: a map the volume has no map file of counts as off" \
    "PLAYER VS BOTS: level_t/day_2: OFF after the swap: the volume has no mapdata/level_t_day_2.mapdata" "$here/release.sh" --no-bot-data
printf 'map two\n' >"$T/volume/mapdata/level_t_day_2.mapdata"
expect_refused "release --no-bot-data: a map whose map file differs from the volume's is not checked and counts as off" \
    "PLAYER VS BOTS: level_t/day_2: NOT CHECKED, count it OFF: $T/bot-data/mapdata/level_t_day_2.mapdata is not the volume's" "$here/release.sh" --no-bot-data
mv "$T/level_t_day_2.mapdata.away" "$T/volume/mapdata/level_t_day_2.mapdata"
rm "$T/built-missing"
expect_refused "release --no-bot-data: without the bots' data folder Player vs Bots cannot be checked: a problem" \
    "Player vs Bots after the swap cannot be checked: SKHID_BOT_DATA is not set" \
    env SKHID_RELEASE_ENV="$(changed_env "/^SKHID_BOT_DATA=/d")" "$here/release.sh" --no-bot-data
echo "crates 3" >"$src/crates/a/src/lib.rs"
commit "server code again"
mkdir -p "$T/p14/gameplay/items" "$T/r14"
echo "item 14" >"$T/p14/gameplay/items/e.txt"
"$bin" pack --dir "$T/p14" --out "$T/r14/resources.db.patch_14" >/dev/null
mkdir -p "$T/r16" && cp "$T/r14/resources.db.patch_14" "$T/r16/resources.db.patch_16"
expect_refused "release: a patch of another revision" "must be called resources.db.patch_14" \
    "$here/release.sh" --resources "$T/r16/resources.db.patch_16"
mkdir -p "$T/r14q" && cp "$T/r14/resources.db.patch_14" "$T/r14q/" && echo "a quick build" >"$T/r14q/QUICK-BUILD"
expect_refused "release: a quick build's patch (build-content without --full, QUICK-BUILD beside it): rebuild with --full" \
    "is a quick build (release/build-content without --full: QUICK-BUILD beside it).*build it again with release/build-content 14 --full" \
    "$here/release.sh" --resources "$T/r14q/resources.db.patch_14"
expect_refused "upload-patch: a quick build's patch too: rebuild with --full" \
    "is a quick build.*build it again with release/build-content 14 --full" "$here/upload-patch" "$T/r14q/resources.db.patch_14"
# A stop before maintenance (the ZIP's build fails) after the patch was
# published: its row goes from the list (no server offered it); the file
# stays, unlisted, and a run with the same --resources takes it as it is.
list_before=$(cat "$T/patches.tsv")
touch "$T/build-zip-fails"
run --resources "$T/r14/resources.db.patch_14" --minutes 2 --label pub || true
check "release --resources: a stop before maintenance, the patch published" bash -c \
    "grep -q '2. publishing resources.db.patch_14' <<<\"\$1\" && grep -q 'STOPPED before the swap' <<<\"\$1\"" _ "$out"
check "release --resources: ... its row out of the list again" test "$(cat "$T/patches.tsv")" = "$list_before"
check "release --resources: ... says so" has "$out" "resources.db.patch_14: its row is out of .* again (stopped during staging, never offered)"
check "release --resources: ... the file it uploaded stays" cmp -s "$T/r14/resources.db.patch_14" "$T/patches/resources.db.patch_14"
check "release --resources: ... says so too" has "$out" "resources.db.patch_14: the file stays on .*, unlisted (never offered)"
check "release --resources: ... nothing planned" test -z "$(admin_log)"
run --resources "$T/r14/resources.db.patch_14" --minutes 2 --label pub2 || true
check "release --resources: a run with the same bytes takes the kept file as it is" has "$out" "on .* already, these same bytes, not in .*: taken as it is"
check "release --resources: ... its row out of the list again at its stop" \
    test "$(cat "$T/patches.tsv")" = "$list_before"
check "release --resources: ... the file kept" cmp -s "$T/r14/resources.db.patch_14" "$T/patches/resources.db.patch_14"
printf 'other bytes' >"$T/patches/resources.db.patch_14"
run --resources "$T/r14/resources.db.patch_14" --minutes 2 --label pub3 || true
rm "$T/build-zip-fails"
check "release --resources: a kept file of other bytes, never listed or offered, is replaced" bash -c \
    "grep -q 'never listed or offered (a stopped run.s): replaced at the publish' <<<\"\$1\"" _ "$out"
check "release --resources: ... by these bytes" cmp -s "$T/r14/resources.db.patch_14" "$T/patches/resources.db.patch_14"
run --dry-run --resources "$T/r14/resources.db.patch_14" --minutes 2 || true
check "release --resources: the same --resources again: taken as it is" has "$out" \
    "--resources: on .* already, these same bytes, not in .*: taken as it is"
check "release --resources: ... no problem about it" bash -c "! grep -q 'problem.*resources.db.patch_14\|MISSING.*patch_14' <<<\"\$1\"" _ "$out"
cp "$T/r14/resources.db.patch_14" "$T/r16/other" && printf x >>"$T/r16/other" && cp "$T/r16/other" "$T/patches/resources.db.patch_14"
# Listed, its bytes are published for good: never replaced.
list_saved=$(cat "$T/patches.tsv")
printf 'resources.db.patch_14\t%s\t%s\t%s/resources.db.patch_14\n' \
    "$(sha256sum <"$T/r16/other" | cut -d' ' -f1)" "$(stat -c %s "$T/r16/other")" "$P" >>"$T/patches.tsv"
expect_refused "release: a patch published with other bytes" "already published with OTHER bytes" \
    "$here/release.sh" --resources "$T/r14/resources.db.patch_14"
printf '%s\n' "$list_saved" >"$T/patches.tsv"
rm "$T/patches/resources.db.patch_14" "$T/r16/other"
# The exe patches' self-test runs from the moment the preflight knows the
# commit: a failed check stops the run when it comes (here, in the
# preflight), before the lock, so the new patch is never uploaded.
list_before=$(cat "$T/patches.tsv")
: >"$T/state/admin.log"
args_before=$(wc -l <"$T/args")
touch "$T/selftest-fails"
run --resources "$T/r14/resources.db.patch_14" --minutes 2 --label stp && fail "release.sh, a failed self-test: ran ($out)"
check "release --resources: a failed check of the exe patches' self-test stops the run" has "$out" \
    "the exe patches' self-test failed: 1 check(s), the first: the default build: nothing of the original aims inside"
check "release --resources: ... in the preflight: no lock taken, nothing published or planned" bash -c \
    "! grep -qE '2\\. (publishing|building)|^the release: revision' <<<\"\$1\" && ! tail -n +$((args_before + 1)) $T/args | grep -q 'mkdir .*/lock' && test ! -e $T/lock && test ! -s $T/state/admin.log" _ "$out"
check "release --resources: ... the patch never uploaded, the list as it was" bash -c \
    "test ! -e $T/patches/resources.db.patch_14 && test \"\$(cat $T/patches.tsv)\" = \"\$1\"" _ "$list_before"
check "release --resources: ... no worktree of the self-test left" bash -c "! git -C $T/repo worktree list | grep -q /selftest-src"
# A map version without its baked shade stops the run in the preflight, named.
rm "$T/selftest-fails"
touch "$T/check-bakes-fails"
: >"$T/check-bakes.args"
run --resources "$T/r14/resources.db.patch_14" --minutes 2 --label stp && fail "release.sh, a map without a bake: ran ($out)"
rm "$T/check-bakes-fails"
touch "$T/selftest-fails"
check "release --resources: a map without its baked shade stops the run, named" bash -c \
    "grep -q 'level_01/day_4: never baked' <<<\"\$1\" && grep -q \"MISSING  the maps' baked shade .*: 1 of 2 map versions\" <<<\"\$1\" && grep -q 'nothing was done' <<<\"\$1\"" _ "$out"
check "release --resources: ... checked with the new patch, which is never uploaded" bash -c \
    "grep -qx -- '--with $T/r14/resources.db.patch_14' $T/check-bakes.args && test ! -e $T/patches/resources.db.patch_14"
# The dry run runs it too (local, it writes nothing) and reports a failure.
run --dry-run --resources "$T/r14/resources.db.patch_14" --minutes 2 && fail "release.sh --dry-run, a failed self-test: no problem ($out)"
rm "$T/selftest-fails"
check "release --dry-run: runs the exe patches' self-test and reports its failure as a problem" bash -c \
    "grep -q \"MISSING  the exe patches' self-test failed: 1 check(s), the first: the default build\" <<<\"\$1\" && grep -q '\\[dry run\\]    the exe patches. self-test: failed' <<<\"\$1\" && grep -q 'dry run: preflight found [0-9]* problem(s) (above): a real run would stop before the lock' <<<\"\$1\"" _ "$out"
check "release --dry-run: ... and goes on to show the rest" has "$out" "dry run: nothing was planned, uploaded or changed"
check "release --dry-run: ... no worktree of it left" bash -c "! git -C $T/repo worktree list | grep -q /selftest-src"
run --dry-run --resources "$T/r14/resources.db.patch_14" --minutes 2 || fail "release.sh --dry-run: $out"
check "release --dry-run: a passing self-test is said" has "$out" \
    "^\[dry run\]    the exe patches' self-test: passed (all checks passed); a real run checks here, before maintenance, that its arena is the one build-zip shipped"

# No world check (the owner, 2026-11-27): not in the preflight, not in step
# 2, not even with build-content's server game data beside --resources (of
# the stock db, the list's patches and the new one: what the preflight
# checked worlds with before) and --worlds given, which is taken, said and
# ignored.
early=()
while IFS=$'\t' read -r name _ _ urls; do
    [[ -z $name || $name == \#* ]] || early+=(--patch "$T/patches/$name=$urls")
done <"$T/patches.tsv"
"$bin" build --db "$T/resources.db" "${early[@]}" --patch "$T/r14/resources.db.patch_14=$P/resources.db.patch_14" \
    --out "$T/r14/server-game-data.db" >/dev/null || fail "srp-game-data build of build-content's server data"
mkdir -p "$T/worlds-given"
cp "$T/volume/recordings/rec026g_20261107-000001_00000001.srprec" "$T/worlds-given/"
args_before=$(wc -l <"$T/args")
run --dry-run --resources "$T/r14/resources.db.patch_14" --minutes 2 --worlds "$T/worlds-given" ||
    fail "release.sh --dry-run --worlds, build-content's server data: $out"
check "release: runs no world check (preflight, step 2), build-content's server data beside --resources and --worlds given: srp-world-check not called, no recording read off the host" bash -c \
    "! grep -v '^  WARNING  --worlds ' <<<\"\$1\" | grep -qi 'world check' && test ! -s $T/world-check.args && ! tail -n +$((args_before + 1)) $T/args | grep -q recordings" _ "$out"
check "release --worlds: deprecated: taken, said as a warning in the preflight, and ignored" has "$out" \
    "^  WARNING  --worlds $T/worlds-given: ignored, the release runs no world check any more (the owner, 2026-11-27); worlds are checked at the PR (tools/check world-check and world-drift"
rm "$T/r14/server-game-data.db"
expect_refused "release: obsolete confirmation flag is refused" "unknown argument --yes" "$here/release.sh" --yes
touch "$T/ssh-fails-live"
expect_refused "release: says the live host cannot be reached" "ssh to the live host (live through jump) fails" "$here/release.sh"
rm "$T/ssh-fails-live"
python3 -c 'import time; print(time.time() + 600)' >"$T/state/maint"
expect_refused "release: refuses when a maintenance is planned already" "a maintenance is planned already" "$here/release.sh"
rm "$T/state/maint"
mkdir "$T/lock" && echo "someone@else, since then" >"$T/lock/owner"
expect_refused "release: refuses while another release runs (the lock)" "holds the lock on the jump host: someone@else" "$here/release.sh"
check "release: ... and leaves the other's lock" test -f "$T/lock/owner"
rm -r "$T/lock"
cp "$T/docker/latest" "$T/latest.kept"
echo "sha256:$(echo hand | sha256sum | cut -c1-64)" >"$T/docker/latest"
expect_refused "release: refuses when srp-026g:latest is not the running image" "a restart would run an image no release made" "$here/release.sh"
cp "$T/latest.kept" "$T/docker/latest"
grep -v patch_12 "$T/patches.tsv" >"$T/no12.tsv"
expect_refused "release: revision 14 needs patch_12 (the menus) listed" "needs resources.db.patch_12 (the menus)" \
    env SKHID_RELEASE_ENV="$(changed_env "s|^SKHID_PATCH_LIST=.*|SKHID_PATCH_LIST=$T/no12.tsv|")" "$here/release.sh"
sed "s/^\(resources.db.patch_3\t\)[0-9a-f]*/\1$sha12/" "$T/patches.tsv" >"$T/wrong.tsv"
expect_refused "release: a listed patch that is not so on the patches server" "patch_3 .* is not so on the patches server" \
    env SKHID_RELEASE_ENV="$(changed_env "s|^SKHID_PATCH_LIST=.*|SKHID_PATCH_LIST=$T/wrong.tsv|")" "$here/release.sh"
cat >>"$T/release.env" <<ENV
SKHID_TEST=test-host
SKHID_TEST_DIR=$T/live
SKHID_TEST_SITE=http://127.0.0.1:$site_port
SKHID_TEST_GAME_SERVER=127.0.0.1:2234
ENV
expect_refused "release --test refuses the production patches" "is the production patches URL" \
    env SKHID_RELEASE_ENV="$(changed_env "s|^SKHID_TEST_PATCHES_URL=.*|SKHID_TEST_PATCHES_URL=$P|")" "$here/release.sh" --test --resources "$T/r14/resources.db.patch_14"
expect_refused "release --test needs its own patches server" "SKHID_TEST_PATCHES_DIR is not set" \
    env SKHID_RELEASE_ENV="$(changed_env "/^SKHID_TEST_PATCHES_DIR=/d")" "$here/release.sh" --test
check "release: the refusals planned nothing" test ! -s "$T/state/admin.log"
check "release: ... and published nothing" test ! -e "$T/patches/resources.db.patch_14" -a ! -e "$T/patches-test/resources.db.patch_14"

# The site's pages: built on main from the list since the record of 13. A
# release without new content does not rebuild them; one with it does, in
# its preflight, and a rebuild that fails, or names other patches, stops
# the run there, before anything players see.
: >"$T/build-site.args"
run --dry-run --minutes 2 || fail "release.sh --dry-run, the pages as offered: $out"
check "release: the site's pages built from the list: not rebuilt" bash -c \
    "grep -q 'the Maps tab: built from the patches this release offers' <<<\"\$1\" && grep -q 'the calculator: built from the patches this release offers' <<<\"\$1\" && test ! -s $T/build-site.args" _ "$out"
# Skhid-get.bat committed: the preflight makes it again from the commit's
# pins and body, and refuses one that is not that.
G=$T/get-files
mkdir -p "$G" "$T/repo/release" "$T/repo/srp-026g/servers/web-server/bootstrap"
: >"$G/rows"
for name in 7zr.exe skhid_torrent.dll updater_skhid.exe; do
    printf 'MZ %s' "$name" >"$G/$name"
    printf '%s\t%s\t%s\thttps://mirror.example/%s\n' "$name" "$(sha256sum <"$G/$name" | cut -c1-64)" "$(stat -c %s "$G/$name")" "$name" >>"$G/rows"
done
cp "$G/rows" "$T/repo/release/bootstrap.tsv"
cp "$here/bootstrap.ps1" "$T/repo/release/bootstrap.ps1"
python3 -I "$here/build_torrent.py" bootstrap --torrent "$T/repo/release/bootstrap.torrent" \
    --file game/binaries/x86/7zr.exe "$G/7zr.exe" --file game/binaries/x86/skhid_torrent.dll "$G/skhid_torrent.dll" \
    --file game/binaries/x86/updater_skhid.exe "$G/updater_skhid.exe" --list "$G/rows" --body "$here/bootstrap.ps1" \
    --out "$T/repo/srp-026g/servers/web-server/bootstrap/Skhid-get.bat" >/dev/null
commit "Skhid-get.bat"
run --dry-run --minutes 2 || true
check "release: the committed Skhid-get.bat is what its pins and body make" has "$out" "Skhid-get.bat: what release/bootstrap.torrent"
echo 'rem changed by hand' >>"$T/repo/srp-026g/servers/web-server/bootstrap/Skhid-get.bat"
commit "Skhid-get.bat by hand"
run --dry-run --minutes 2 || true
check "release: ... one that is not stops the preflight" has "$out" "Skhid-get.bat of the commit to build is not what its pins"
git_t -C "$T/repo" rm -q release/bootstrap.tsv release/bootstrap.ps1 release/bootstrap.torrent srp-026g/servers/web-server/bootstrap/Skhid-get.bat
commit "no Skhid-get.bat"
: >"$T/state/admin.log"
touch "$T/build-site-fails"
expect_refused "release --resources: a failed rebuild of the site's pages stops the preflight" \
    "the Maps tab and the calculator: the rebuild failed (release/build-site; its log: .*): build.py: the Maps tab's build failed" \
    "$here/release.sh" --resources "$T/r14/resources.db.patch_14"
rm "$T/build-site-fails"
check "release: ... before anything players see: no maintenance, nothing published, no lock" bash -c \
    "test ! -s $T/state/admin.log && test ! -e $T/patches/resources.db.patch_14 && ! grep -q patch_14 $T/patches.tsv && test ! -e $T/lock"
check "release: ... no worktree of the rebuild left" bash -c "! git -C $T/repo worktree list | grep -q '/site\$'"
touch "$T/build-site-wrong"
expect_refused "release --resources: rebuilt pages that name other patches stop it too" \
    "the Maps tab, rebuilt: its built-from.tsv does not name the patches this release offers" \
    "$here/release.sh" --resources "$T/r14/resources.db.patch_14"
rm "$T/build-site-wrong"
: >"$T/build-site.args"
expect_refused "release --resources: pages to rebuild need the server code built: --server-code no refused" \
    "the Maps tab and the calculator are rebuilt by this release, and --server-code no builds no server code" \
    "$here/release.sh" --resources "$T/r14/resources.db.patch_14" --server-code no
check "release: ... without the 2-min rebuild" test ! -s "$T/build-site.args"
out=$(setsid -w env SKHID_RELEASE_ENV="$(changed_env 's/^SKHID_LIVE_MIN_FREE_MB=.*/SKHID_LIVE_MIN_FREE_MB=999999999/')" \
    "$here/release.sh" --resources "$T/r14/resources.db.patch_14" </dev/null 2>&1) && fail "release.sh, too little disk: ran ($out)"
check "release --resources: another preflight problem stops it, the rebuild started at once and stopped with it" bash -c \
    "grep -q 'MISSING  free on the live host: .* (SKHID_LIVE_MIN_FREE_MB)' <<<\"\$1\" && grep -q 'the rebuild of the Maps tab and the calculator (release/build-site) started in the background' <<<\"\$1\"" _ "$out"
check "release: ... none of them planned or published anything" bash -c \
    "test ! -s $T/state/admin.log && test ! -e $T/patches/resources.db.patch_14 && test ! -e $T/lock"
check "release: ... no worktree of the rebuild left" bash -c "! git -C $T/repo worktree list | grep -q '/site\$'"
# A rebuild still running when the preflight ends: step 2 goes on beside it
# (the patch published, the server data, the ZIP), and its failure, seen
# there, stops the run before maintenance with everything put back: the new
# patch's row out of the list, nothing staged, the lock freed.
: >"$T/state/admin.log"
list_before=$(cat "$T/patches.tsv")
: >"$T/build-zip.args"
touch "$T/build-site-wait-zip" "$T/build-site-fails"
run --resources "$T/r14/resources.db.patch_14" --minutes 2 --label sbg && fail "release.sh, a rebuild failing in step 2: ran ($out)"
rm "$T/build-site-fails" "$T/build-site-wait-zip"
check "release --resources: a rebuild failing after the preflight stops the run in step 2, before maintenance" bash -c \
    "grep -q '2. publishing resources.db.patch_14' <<<\"\$1\" && grep -q 'the Maps tab and the calculator: the rebuild failed (release/build-site; its log: .*): build.py: the Maps tab.s build failed' <<<\"\$1\" && grep -q 'STOPPED before the swap' <<<\"\$1\" && ! grep -q '4. planning the maintenance' <<<\"\$1\"" _ "$out"
check "release: ... the new patch's row out of the list again" test "$(cat "$T/patches.tsv")" = "$list_before"
check "release: ... nothing planned, nothing staged, no image loaded, the lock freed" bash -c \
    "test ! -s $T/state/admin.log && test ! -e $T/lock && ! grep -qE '^docker (tag|load)' $T/log"
check "release: ... nothing staged" nothing_staged
check "release: ... no worktree of the rebuild left, no background part still running" bash -c \
    "! git -C $T/repo worktree list | grep -q '/site\$' && ! pgrep -f '$T/[b]uild-site' >/dev/null"
rm -f "$T/patches/resources.db.patch_14"

# The dry run. The live tree's GRID_ALGO other than main's (as main's change
# of it would be): the built maps' keys change, warned.
grep -qx 'pub const GRID_ALGO: u32 = 3;' "$T/live/crates/mapdata/src/lib.rs" || fail "the live tree has no GRID_ALGO 3"
sed -i 's/^pub const GRID_ALGO: u32 = 3;$/pub const GRID_ALGO: u32 = 2;/' "$T/live/crates/mapdata/src/lib.rs"
before=$(tree)
: >"$T/build-site.args"
published_before=$(ls "$T/patches")
run --dry-run --resources "$T/r14/resources.db.patch_14" --minutes 2 || fail "release.sh --dry-run: $out"
check "release --dry-run: no file changes on the live host" test "$(tree)" = "$before"
check "release --dry-run: no patch is published" test "$(ls "$T/patches")" = "$published_before"
check "release --dry-run: no row is added" test "$(rows "$T/patches.tsv")" = "resources.db.patch_3 resources.db.patch_12 resources.db.patch_13"
check "release --dry-run: plans no maintenance" test ! -s "$T/state/admin.log"
check "release --dry-run: runs no docker but reads" bash -c "! grep -qE '^docker (compose .* (up|stop|start|build) |tag |run |rmi )' $T/log"
check "release --dry-run: takes no lock" test ! -e "$T/lock"
check "release --dry-run: shows the POST, not its secrets" has "$out" "POST http://127.0.0.1:$site_port/<SRP_ADMIN_PATH> token=<SRP_ADMIN_TOKEN> tab=maint minutes=2"
check "release --dry-run: shows what /patches will offer" has "$out" "  patch_14 [0-9a-f]* $P/resources.db.patch_14"
check "release --dry-run: shows the swap and the restart" has "$out" "docker compose up -d --no-deps --force-recreate srp26"
check "release --dry-run: shows the image built here and loaded" bash -c "grep -q \"server's image of main's source\" <<<\"\$1\" && grep -q 'docker load' <<<\"\$1\"" _ "$out"
check "release --dry-run: ... builds none" bash -c "! grep -q '^build-image' $T/log"
check "release --dry-run: says so" has "$out" "dry run: nothing was planned, uploaded or changed"
check "release --dry-run: shows no world check in step 2" bash -c "! grep -qi 'world check' <<<\"\$1\"" _ "$out"
check "release --dry-run: rebuilds the site's pages with the new patch, as a real run (here, nothing players see; the real run takes them from build-site's cache)" bash -c \
    "test \"\$(grep -c . $T/build-site.args)\" = 1 && grep -q -- '^--tree $T/tmp/skhid-release\.[^ ]*/site --patches $T/tmp/skhid-release\.[^ ]*/site-patches.tsv --with $T/r14/resources.db.patch_14\$' $T/build-site.args && grep -q 'the Maps tab and the calculator: rebuilt from the patches this release offers' <<<\"\$1\"" _ "$out"
check "release --dry-run: ... and the record it would make commits them" has "$out" "release/patches.tsv as offered, the item tables of the server data where an item changed, the rebuilt Maps tab and calculator"
check "release --dry-run: ... and step 4 makes the item tables, before staging" has "$out" \
    '^\[dry run\]    then the checks of release/deploy on both, the item tables of the server data (srp-item-tables: a failure stops here), and the release folder, its uploads at the same time:'
check "release --dry-run: ... its server-code report has them changed, as the real run's" bash -c \
    "grep -q '^             REBUILT   servers/web-server/maps/ servers/web-server/damage/ servers/web-server/skills/ servers/web-server/wiki/ (release/build-site' <<<\"\$1\" && ! grep -q '^             CHANGED   servers/web-server/maps/' <<<\"\$1\" && grep -q '^  server code: its image built here and loaded on the host before the swap' <<<\"\$1\"" _ "$out"
check "release --dry-run: builds srp-build-maps for the built maps' check (no warning about GRID_ALGO: the keys are checked)" has "$out" \
    "^  ok       srp-build-maps built; the built maps: checked in step 2 against the server data it builds"
check "release --dry-run: ... and shows step 2 checking them with the new data" has "$out" \
    "^\[dry run\]    then the built maps with the server data: SRP_GAME_DATA=.*server-game-data.db srp-build-maps --files $T/bot-data/mapdata <the offered maps>"
sed -i 's/^pub const GRID_ALGO: u32 = 2;$/pub const GRID_ALGO: u32 = 3;/' "$T/live/crates/mapdata/src/lib.rs"
before=$(tree)
: >"$T/build-site.args"
run --dry-run --resources "$T/r14/resources.db.patch_14" --server-code no --minutes 2 && fail "release.sh --dry-run --server-code no: no problem ($out)"
check "release --dry-run --server-code no: refused as a real run is, the pages to rebuild" bash -c \
    "grep -q 'MISSING  the Maps tab and the calculator are rebuilt by this release, and --server-code no builds no server code' <<<\"\$1\" && grep -q 'a real run would stop before the lock' <<<\"\$1\" && test ! -s $T/build-site.args" _ "$out"
git_t -C "$T/repo" rm -q -r "$src/servers/web-server"
commit "no site pages again (the rest of the runs)"

# build-site itself, with stand-ins for nix (a python, java, the dbgrab
# build) and for the two builds (they write built-from.tsv in revision
# order, not the list's + --with's), run from a checkout of its own (the
# main checkout it builds dbgrab in) on a tree of another commit.
mkdir -p "$T/sb/bin" "$T/sb/py/bin" "$T/sb/root/release" "$T/sb/root/tools/vostok-resources-db" "$T/sb/cache/skhid-release/ffdec-26.0.0" "$T/r5"
ln -s "$(command -v python3)" "$T/sb/py/bin/python3"
cp "$here/build-site" "$here/lib.sh" "$T/sb/root/release/"
touch "$T/sb/root/tools/vostok-resources-db/Cargo.toml" "$T/sb/cache/skhid-release/ffdec-26.0.0/ffdec-cli.jar"
cat >"$T/sb/bin/nix" <<'STANDIN'
#!/usr/bin/env bash
# nix build ...: the python; nix shell <pkg> -c <command>: the command;
# nix develop <flake> -c cargo build ... --manifest-path <m> --target-dir <t>:
# a dbgrab in <t>/release that prints the main.rs it was built from (the
# files of its source folder in $TEST_DIR/sb/dbgrab-src).
case $1 in
build) echo "$TEST_DIR/sb/py" ;;
shell) while [[ $1 != -c ]]; do shift; done; shift; exec "$@" ;;
develop)
    manifest='' target=''
    while (($#)); do
        case $1 in
        --manifest-path) manifest=$2; shift 2 ;;
        --target-dir) target=$2; shift 2 ;;
        *) shift ;;
        esac
    done
    dir=$(dirname "$manifest")
    (cd "$dir" && find . -type f | sort | tr '\n' ' ') >"$TEST_DIR/sb/dbgrab-src"
    mkdir -p "${target:-$dir/target}/release"
    printf '#!/bin/sh\necho %q\n' "$(cat "$dir/src/main.rs")" >"${target:-$dir/target}/release/dbgrab"
    chmod +x "${target:-$dir/target}/release/dbgrab" ;;
*) echo "nix $*: not in the stand-in" >&2; exit 1 ;;
esac
STANDIN
chmod +x "$T/sb/bin/nix"
printf '%s\n' '#!/usr/bin/env bash' 'exec nix develop ./srp-026g -c "$@"' >"$T/sb/root/tools/dev"
chmod +x "$T/sb/root/tools/dev"
sb_repo() { # <dir> <main.rs>: a checkout whose commit has dbgrab's sources and the three builds
    mkdir -p "$1/tools/re-kit/common/dbgrab/src" "$1/srp-026g/scripts/maps-tab" "$1/srp-026g/scripts/damage-calc" "$1/srp-026g/scripts/skills-tab"
    echo '[package]' >"$1/tools/re-kit/common/dbgrab/Cargo.toml"
    echo "$2" >"$1/tools/re-kit/common/dbgrab/src/main.rs"
    cat >"$1/srp-026g/scripts/maps-tab/build.py" <<'PY'
import hashlib, os, pathlib, subprocess, sys
opts = dict(zip(sys.argv[1::2], sys.argv[2::2]))
for key in ("--stock", "--patches", "--list", "--dbgrab", "--ffdec", "--with"):
    if key in opts and not pathlib.Path(opts[key]).exists():
        sys.exit(f"{key} {opts[key]}: no such file here ({os.getcwd()})")
rows = [line.split("\t")[:2] for line in pathlib.Path(opts["--list"]).read_text().splitlines() if line.strip() and not line.startswith("#")]
if "--with" in opts and not os.path.exists(os.environ["TEST_DIR"] + "/sb/drop-with"):
    rows.append([pathlib.Path(opts["--with"]).name, hashlib.sha256(pathlib.Path(opts["--with"]).read_bytes()).hexdigest()])
rows.sort(key=lambda row: int(row[0].rsplit("_", 1)[1]))
out = pathlib.Path("srp-026g/servers/web-server", {"maps-tab": "maps", "damage-calc": "damage", "skills-tab": "skills"}[pathlib.Path(sys.argv[0]).parent.name])
out.mkdir(parents=True, exist_ok=True)
(out / "built-from.tsv").write_text("# The patches it was built from: name, sha256.\n" + "".join(f"{n}\t{s}\n" for n, s in rows))
(out / "dbgrab.txt").write_text(subprocess.run([opts["--dbgrab"]], capture_output=True, text=True, check=True).stdout)
PY
    cp "$1/srp-026g/scripts/maps-tab/build.py" "$1/srp-026g/scripts/damage-calc/build_site.py"
    cp "$1/srp-026g/scripts/maps-tab/build.py" "$1/srp-026g/scripts/skills-tab/build.py"
    git_t -C "$1" init -q && git_t -C "$1" add -A && git_t -C "$1" commit -q -m "$2"
}
sb_repo "$T/sb/root" "the operator's dbgrab"
sb_repo "$T/sb/tree" "the tree's dbgrab"
# A source folder and a target of an earlier build in the cache.
mkdir -p "$T/sb/cache/skhid-release/dbgrab/tools/re-kit/common/dbgrab/src" "$T/sb/cache/skhid-release/dbgrab-target"
echo stale >"$T/sb/cache/skhid-release/dbgrab/tools/re-kit/common/dbgrab/src/old.rs"
echo kept >"$T/sb/cache/skhid-release/dbgrab-target/kept"
# Relative paths, of the folder it is run in ($T): the stock db, the list,
# --with (patch_5, below the list's top).
sb_env=$(changed_env 's|^SKHID_STOCK_DB=.*|SKHID_STOCK_DB=resources.db|; s|^SKHID_PATCH_LIST=.*|SKHID_PATCH_LIST=patches.tsv|')
echo "patch 5" >"$T/r5/resources.db.patch_5"
sb_run() { # <args...>: build-site in $T, its output into $out
    out=$(cd "$T" && setsid -w env -u SKHID_DBGRAB PATH="$T/sb/bin:$PATH" XDG_CACHE_HOME="$T/sb/cache" SKHID_RELEASE_ENV="$sb_env" \
        "$T/sb/root/release/build-site" --tree sb/tree "$@" </dev/null 2>&1)
}
sb_run --with r5/resources.db.patch_5 || fail "build-site: $out"
sb_rows=$( { grep -v '^#' "$T/patches.tsv" | cut -f1,2; printf 'resources.db.patch_5\t%s\n' "$(sha256sum <"$T/r5/resources.db.patch_5" | cut -c1-64)"; } | sort -V)
check "build-site: relative --with, SKHID_STOCK_DB and SKHID_PATCH_LIST: the builds (in the tree) find them" bash -c \
    "for d in maps damage skills; do test \"\$(grep -v '^#' $T/sb/tree/srp-026g/servers/web-server/\$d/built-from.tsv | sort -V)\" = \"\$1\" || exit 1; done" _ "$sb_rows"
check "build-site: a --with patch below the list's top, the pages naming it in another order: passes" has "$out" \
    "^the Maps tab, the calculator and the skills: built in $T/sb/tree/srp-026g/servers/web-server/ from the stock resources.db and $(grep -c . <<<"$sb_rows") patch(es):"
check "build-site: dbgrab built from the tree's commit, not the checkout running it" grep -qx "the tree's dbgrab" "$T/sb/tree/srp-026g/servers/web-server/maps/dbgrab.txt"
check "build-site: ... from a source folder made anew (an earlier one's file gone)" test "$(cat "$T/sb/dbgrab-src")" = "./Cargo.toml ./src/main.rs "
check "build-site: ... its target kept" test -f "$T/sb/cache/skhid-release/dbgrab-target/kept"
touch "$T/sb/drop-with"
sb_run --with r5/resources.db.patch_5 && fail "build-site, the pages without --with's patch: passed ($out)"
check "build-site: pages that leave --with's patch out: fails" has "$out" \
    "built-from.tsv does not name exactly the patches of $T/patches.tsv and resources.db.patch_5"
rm "$T/sb/drop-with"
# Publication can append a row after the site job starts. Its snapshot
# remains the source of the earlier patches even if the configured list grows.
awk -F '\t' '$1 == "resources.db.patch_3"' "$T/patches.tsv" >"$T/sb/preflight.tsv"
sb_run --patches sb/preflight.tsv --with r5/resources.db.patch_5 || fail "build-site, preflight list: $out"
check "build-site: --patches fixes the input list before the new patch is published" \
    test "$(grep -v '^#' "$T/sb/tree/srp-026g/servers/web-server/maps/built-from.tsv" | cut -f1 | sort -V)" = \
    $'resources.db.patch_3\nresources.db.patch_5'
# dbgrab's copy in the cache is kept by its source's tree hash: another
# commit with the same tools/re-kit/common/dbgrab (a re-kit row) leaves it
# (cargo then finds nothing to build); a changed source is copied anew.
touch "$T/sb/cache/skhid-release/dbgrab/tools/re-kit/common/dbgrab/copy-kept"
mkdir -p "$T/sb/tree/tools/re-kit/v026g" && echo "a row" >"$T/sb/tree/tools/re-kit/v026g/functions.tsv"
git_t -C "$T/sb/tree" add tools && git_t -C "$T/sb/tree" commit -q -m "a re-kit row"
sb_run --with r5/resources.db.patch_5 || fail "build-site, another commit: $out"
check "build-site: another commit, dbgrab's source the same: its copy kept" \
    test -e "$T/sb/cache/skhid-release/dbgrab/tools/re-kit/common/dbgrab/copy-kept"
echo "the tree's new dbgrab" >"$T/sb/tree/tools/re-kit/common/dbgrab/src/main.rs"
git_t -C "$T/sb/tree" add tools && git_t -C "$T/sb/tree" commit -q -m "dbgrab changed"
sb_run --with r5/resources.db.patch_5 || fail "build-site, dbgrab changed: $out"
check "build-site: ... its source changed: copied anew, and built from it" bash -c \
    "test ! -e $T/sb/cache/skhid-release/dbgrab/tools/re-kit/common/dbgrab/copy-kept && grep -qx \"the tree's new dbgrab\" $T/sb/tree/srp-026g/servers/web-server/maps/dbgrab.txt"
# The pages kept by their inputs (a clean tree's commit, the list, --with, the tools): the same
# inputs again take them from the cache, each file's sha256 checked; a changed file is built again.
git_t -C "$T/sb/tree" add -A && git_t -C "$T/sb/tree" commit -q -m "the pages as built"
kept_before=$(find "$T/sb/cache/skhid-release/site" -mindepth 1 -maxdepth 1 2>/dev/null | grep -c . || true)
sb_run --with r5/resources.db.patch_5 || fail "build-site, a clean tree: $out"
check "build-site: a clean tree's pages: built, then kept" bash -c \
    "! grep -q '^the pages: as an earlier build' <<<\"\$1\" && test \"\$(find $T/sb/cache/skhid-release/site -mindepth 1 -maxdepth 1 | grep -c .)\" = $((kept_before + 1))" _ "$out"
sb_run --with r5/resources.db.patch_5 || fail "build-site, the same inputs: $out"
check "build-site: ... the same inputs again: from the cache, then checked as built ones" bash -c \
    "grep -q '^the pages: as an earlier build of these same inputs made them' <<<\"\$1\" && grep -q '^the Maps tab, the calculator and the skills: built in' <<<\"\$1\" && test -z \"\$(git -C $T/sb/tree status --porcelain)\"" _ "$out"
# (the entry these inputs use: the cache keeps others, in no order find knows)
kept_used=$(sed -n 's/^the pages: as an earlier build of these same inputs made them (\(.*\))$/\1/p' <<<"$out")
echo changed >>"$(find "${kept_used:-$T/sb/cache/skhid-release/site}" -name built-from.tsv | head -n 1)"
sb_run --with r5/resources.db.patch_5 || fail "build-site, a kept file changed: $out"
check "build-site: ... a kept file changed: built again" bash -c "! grep -q '^the pages: as an earlier build' <<<\"\$1\"" _ "$out"

# The preflight checks every URL of every row, mirrors too: once whole,
# then (the cache, across runs) by their first bytes.
rm -f "$T/cache/skhid-release/patch-urls.checked"
: >"$T/mirror.log"
export SKHID_RELEASE_ENV
SKHID_RELEASE_ENV=$(changed_env "s|^SKHID_PATCH_LIST=.*|SKHID_PATCH_LIST=$T/mirrored.tsv|")
run --dry-run --minutes 2 || fail "release.sh --dry-run, mirrors: $out"
check "release: checks every URL of the list" has "$out" \
    "the offered-patch list: 2 patch(es), each on the patches server (patches) with its sha256, and its 4 URL(s) giving it"
check "release: ... each mirror downloaded whole the first time" \
    bash -c "grep -qx '/files/resources.db.patch_3 -' $T/mirror.log && grep -qx '/hop/5/resources.db.patch_3 -' $T/mirror.log"
check "release: ... and kept in the cache" test "$(grep -c " $M/" "$T/cache/skhid-release/patch-urls.checked")" = 2
check "release: shows the mirrors /patches will offer" has "$out" \
    "  patch_3 $sha3 $P/resources.db.patch_3 $M/hop/5/resources.db.patch_3 $M/files/resources.db.patch_3"
: >"$T/mirror.log"
run --dry-run --minutes 2 || fail "release.sh --dry-run, mirrors again: $out"
check "release: the next run asks the mirrors for their first bytes only" \
    bash -c "test -s $T/mirror.log && ! grep -v ' bytes=0-12\$' $T/mirror.log"
mv "$T/mirror/resources.db.patch_3" "$T/mirror/kept_3"
run --dry-run --minutes 2 || true
check "release: a mirror that no longer gives the patch is a warning" has "$out" \
    "  WARNING  resources.db.patch_3: $M/files/resources.db.patch_3 answers 404 now (it gave the file before)"
# Replaced since by a file of another size that starts as a patch does:
# seen by the size the answer gives, a 200's Content-Length or a 206's
# Content-Range.
head -c $((size3 - 1)) "$T/mirror/kept_3" >"$T/mirror/resources.db.patch_3"
run --dry-run --minutes 2 || true
check "release: a mirror whose file is now of another size is a warning (200)" has "$out" \
    "  WARNING  resources.db.patch_3: $M/files/resources.db.patch_3 says the file is $((size3 - 1)) bytes now, not $size3 (it gave the file before)"
touch "$T/mirror.ranges"
run --dry-run --minutes 2 || true
check "release: a mirror whose file is now of another size is a warning (206)" has "$out" \
    "  WARNING  resources.db.patch_3: $M/files/resources.db.patch_3 says the file is $((size3 - 1)) bytes now, not $size3 (it gave the file before)"
mv "$T/mirror/kept_3" "$T/mirror/resources.db.patch_3"
: >"$T/mirror.log"
run --dry-run --minutes 2 || fail "release.sh --dry-run, mirrors with ranges: $out"
check "release: a mirror that answers its first bytes with a 206 of the row's size is good" has "$out" \
    "the offered-patch list: 2 patch(es), each on the patches server (patches) with its sha256, and its 4 URL(s) giving it"
check "release: ... asked for its first bytes only" \
    bash -c "test -s $T/mirror.log && ! grep -v ' bytes=0-12\$' $T/mirror.log"
rm -f "$T/mirror.ranges"
printf 'resources.db.patch_3\t%s\t%s\t%s %s\nresources.db.patch_12\t%s\t%s\t%s\n' "$sha3" "$size3" "$P/resources.db.patch_3" \
    "$M/page/resources.db.patch_3" "$sha12" "$(stat -c %s "$T/r12/resources.db.patch_12")" "$P/resources.db.patch_12" >"$T/page.tsv"
SKHID_RELEASE_ENV=$(changed_env "s|^SKHID_PATCH_LIST=.*|SKHID_PATCH_LIST=$T/page.tsv|")
run --dry-run --minutes 2 || true
check "release: a mirror that is a web page is a problem" has "$out" \
    "resources.db.patch_3: $M/page/resources.db.patch_3 answers with a web page"
SKHID_RELEASE_ENV=$T/release.env

# A failure before the swap: the build of the image here stops before
# anything is written on the host; its load there, after the tag moved.
touch "$T/build-fails"
run --minutes 2 --label c || true
rm "$T/build-fails"
check "release: a failed build here stops before the swap" has "$out" "STOPPED before the swap"
check "release: ... with no image tagged or loaded on the host" bash -c "! grep -qE '^docker (tag|load)' $T/log"
touch "$T/load-fails"
run --minutes 2 --label c || true
rm "$T/load-fails"
check "release: a failed load stops before the swap" has "$out" "STOPPED before the swap"
check "release: ... before maintenance: plans no maintenance" test -z "$(admin_log)" -a ! -e "$T/state/maint"
check "release: ... removes the staged files" nothing_staged
check "release: ... puts the image tag back" grep -q "docker tag $(cat "$T/docker/running") srp-026g:latest" "$T/log"
check "release: ... srp-026g:latest is the running image" test "$(cat "$T/docker/latest")" = "$(cat "$T/docker/running")"
check "release: ... leaves the live files as they were" test "$(tree)" = "$before"
check "release: ... restarts nothing" bash -c "! grep -q ' up ' $T/log"
check "release: ... and makes no record: no tag, no branch, main's REVISION as it was" no_record 14
check "release: ... no PR" bash -c "! grep -q record-rev14 $T/gh.log"

# The item tables' tool failing on the server data: stopped in step 2, not
# after the swap (where the record would go without them).
: >"$T/state/admin.log"
touch "$T/item-tables-panics"
run --minutes 2 --label it || true
rm "$T/item-tables-panics"
check "release: the item tables' tool failing on the server data stops before the swap" bash -c \
    "grep -q 'the item tables (srp-item-tables) of .*server-game-data.db: thread .main. panicked' <<<\"\$1\" && grep -q 'STOPPED before the swap' <<<\"\$1\"" _ "$out"
check "release: ... before maintenance: plans no maintenance" test -z "$(admin_log)"
check "release: ... stages nothing" nothing_staged
check "release: ... leaves the live files as they were" test "$(tree)" = "$before"
check "release: ... and makes no record" no_record 14

# A check of the exe patches' self-test failing: it runs from the
# preflight on, so the run stops when it fails, before the lock.
: >"$T/state/admin.log"
args_before=$(wc -l <"$T/args")
touch "$T/selftest-fails"
run --minutes 2 --label st || true
rm "$T/selftest-fails"
check "release: a failed check of the exe patches' self-test stops the run" has "$out" \
    "the exe patches' self-test failed: 1 check(s), the first: the default build: nothing of the original aims inside"
check "release: ... in the preflight, before the lock" bash -c \
    "! grep -qE '^the release: revision|2\\. (building|staging)' <<<\"\$1\" && ! tail -n +$((args_before + 1)) $T/args | grep -q 'mkdir .*/lock'" _ "$out"
check "release: ... plans no maintenance" test -z "$(admin_log)"
check "release: ... stages nothing" nothing_staged
check "release: ... leaves the live files as they were" test "$(tree)" = "$before"
check "release: ... and makes no record" no_record 14

# A stop while the self-test runs (in the background, from the preflight to
# maintenance): the item tables' tool failing in step 2; the self-test killed,
# its whole process group.
: >"$T/state/admin.log"
rm -f "$T/selftest.pids"
touch "$T/selftest-hangs" "$T/item-tables-panics"
run --minutes 2 --label sh || true
rm "$T/selftest-hangs" "$T/item-tables-panics"
check "release: a stop while the self-test runs stops before the swap" bash -c \
    "grep -q 'the item tables (srp-item-tables)' <<<\"\$1\" && grep -q 'STOPPED before the swap' <<<\"\$1\"" _ "$out"
check "release: ... kills the self-test and what it started" bash -c \
    "read -r a b <$T/selftest.pids && ! kill -0 \$a 2>/dev/null && ! kill -0 \$b 2>/dev/null"
check "release: ... before maintenance: plans no maintenance" test -z "$(admin_log)"
check "release: ... stages nothing" nothing_staged

# While it waits for the planned time it looks at /api/stats every quarter
# of a minute: once "matches":0 has held 30 s (the plan's margin), the swap
# comes at once, before the planned time; a match running to the planned
# time is waited for as before. A minute is 4 s here (the 30 s 2 s).
# Nothing is asked: the swap follows; srp makes no backup at its start, so
# each run is rolled back (as below) and the next one starts as this one.
: >"$T/state/admin.log"
touch "$T/no-backup"
printf '1\n1\n0\n' >"$T/state/matches"
SKHID_TEST_SECONDS_PER_MINUTE=4 run --minutes 10 --label early || true
rm -f "$T/state/matches"
check "release: no match for 30 s before the planned time: the swap at once" bash -c \
    "grep -qE '\\] 5. no match has run for 30 s: swapping now, [0-9]+ min before the planned time\$' <<<\"\$1\"" _ "$out"
check "release: ... the swap before the planned time, nothing asked" bash -c \
    "grep -E '5. the swap\$' <<<\"\$1\" | grep -q ' to the planned time\\]' && ! grep -q 'Go ahead' <<<\"\$1\"" _ "$out"
check "release: ... without waiting for the launcher page to say down" bash -c \
    "! grep -q 'still says' <<<\"\$1\"" _ "$out"
check "release: ... shows the staged changes before maintenance" in_order "$out" \
    '^On the live host now:$' '4. planning the maintenance'
check "release: ... (then rolled back: srp made no backup)" has "$out" "rolled back: srp26"
: >"$T/state/admin.log"
{ for _ in $(seq 25); do echo 1; done; echo 0; } >"$T/state/matches"
SKHID_TEST_SECONDS_PER_MINUTE=4 run --minutes 5 --label latem || true
rm -f "$T/state/matches" "$T/no-backup"
check "release: a match running to the planned time: no early swap" bash -c \
    "! grep -q 'swapping now' <<<\"\$1\" && grep -q '5. waiting for the planned time (.*): 1 match(es) running' <<<\"\$1\"" _ "$out"
check "release: ... waited for after the planned time, then the swap" bash -c \
    "grep -q 'past the planned time\\] 5. 1 match(es) still running; waiting' <<<\"\$1\" && grep -E '5. the swap\$' <<<\"\$1\" | grep -q ' past the planned time\\]'" _ "$out"
check "release: ... (then rolled back: srp made no backup)" has "$out" "rolled back: srp26"

# srp makes no backup at its start (it never opened srp.db): the release does
# not go on without it, and the rollback keeps srp.db as it is.
: >"$T/state/admin.log"
touch "$T/no-backup"
lines_before=$(grep -c . "$T/volume/srp.db")
run --minutes 1 --label k || true
rm "$T/no-backup"
check "release: no new backup of srp.db, no release" has "$out" "srp made no backup of srp.db at its start"
check "release: ... rolled back" has "$out" "rolled back: srp26"
check "release: ... srp.db kept as it is" bash -c "grep -q 'srp.db: kept as it is (the new srp made no backup' <<<\"\$1\" && test \$(grep -c . $T/volume/srp.db) -eq $((lines_before + 2))" _ "$out"
check "release: ... srp26 running" test "$(cat "$T/docker/state")" = running
check "release: ... the old ZIP back in place" cmp -s "$T/work/r13.zip" "$T/live/download/Survarium-0.26g-srp-files.zip"
check "release: ... nothing staged" nothing_staged
check "release: ... the setting as it was" grep -qx "SRP_MIN_PATCH_REVISION=13" "$T/live/.env"
check "release: ... and served (srp came up on its files)" test -e "$(folder 14 k)/served"
# Revision 14 went out for those seconds, before each rollback: the tests
# below release 14 anew (other ZIPs), as if no player had got it.
rm -f "$T"/live/release-rev14-*/served

# A match that does not end.
: >"$T/state/admin.log"
echo 1000 >"$T/state/busy"
before=$(tree)
SKHID_MATCH_WAIT_MINUTES=2 run --minutes 1 --label e || true
check "release: a match still running stops it" has "$out" "match(es) still running 2 min after the planned time"
check "release: ... cancels the maintenance" test "$(admin_log)" = "plan 1 cancel"
check "release: ... removes the staged files" nothing_staged
check "release: ... its folder says stopped" grep -qx stopped "$(folder 14 e)/state"
check "release: ... leaves the live files as they were" test "$(tree)" = "$before"
rm -f "$T/state/busy"

# srp refuses to start on the new data, before it opens srp.db: its log, then
# the rollback of it all (srp.db, untouched, kept).
: >"$T/state/admin.log"
echo "ERROR srp: SRP_MIN_PATCH_REVISION is 13, below resources.db.patch_14 of /srv/srp/download/server-game-data.db. Set SRP_MIN_PATCH_REVISION=14 or more" >"$T/refuse-start"
running_before=$(cat "$T/docker/running")
data_before=$(sha256sum <"$T/live/download/server-game-data.db")
starts=$(cat "$T/docker/starts")
run --resources "$T/r14/resources.db.patch_14" --minutes 1 --label f || true
rm -f "$T/refuse-start"
check "release: srp refusing to start fails the release" has "$out" "srp26 is not up: restarting"
check "release: ... shows why, from srp's log" has "$out" "srp refused to start:"
check "release: ... the line that says why" has "$out" "  > ERROR srp: SRP_MIN_PATCH_REVISION is 13"
check "release: ... rolls back" has "$out" "rolled back: srp26 .*/patches .* as before"
check "release: ... the old ZIP back in place" cmp -s "$T/work/r13.zip" "$T/live/download/Survarium-0.26g-srp-files.zip"
check "release: ... the server data back" test "$(sha256sum <"$T/live/download/server-game-data.db")" = "$data_before"
check "release: ... the setting back" grep -qx "SRP_MIN_PATCH_REVISION=13" "$T/live/.env"
check "release: ... the image back, by its ID" test "$(cat "$T/docker/running")|$(cat "$T/docker/latest")" = "$running_before|$running_before"
check "release: ... the source back" grep -qx "crates 2" "$T/live/crates/a/src/lib.rs"
check "release: ... srp.db as it was (the refused start never opened it)" bash -c "grep -q '^start $((starts + 1)) $running_before' $T/volume/srp.db && test \$(grep -c '^start ' $T/volume/srp.db) -le $((starts + 1))"
check "release: ... nothing staged" nothing_staged
check "release: ... the folder says rolled-back" grep -qx rolled-back "$(folder 14 f)/state"
check "release: ... and served (marked before the restart, which might have served it)" test -e "$(folder 14 f)/served"
rm -f "$T"/live/release-rev14-*/served
check "release: ... the patch stays published and listed" bash -c "test -f $T/patches/resources.db.patch_14 && grep -q '^resources.db.patch_14' $T/patches.tsv"
check "release: ... the lock freed" test ! -e "$T/lock"
check "release: ... and no record (a rolled-back release leaves none)" no_record 14

# srp refuses after it opened srp.db (and backed it up): the rollback puts
# that backup back.
: >"$T/state/admin.log"
echo "ERROR srp: cannot load the 0.26g accounts: the kept accounts name what the server's game data (x) lacks; item 99" >"$T/refuse-start"
starts=$(cat "$T/docker/starts")
run --minutes 1 --label m || true
rm -f "$T/refuse-start"
check "release: a refusal after srp.db was opened rolls back too" has "$out" "rolled back: srp26"
check "release: ... with srp's backup of that start" has "$out" "srp.db: as it was before the release (srp-[0-9]*.db)"
check "release: ... srp.db: the rollback's start, after the one before" bash -c "grep -q '^start $((starts + 1)) ' $T/volume/srp.db"

# The bots' data changed (a newly benched routes table): the plan says one file
# differs; srp refusing to start rolls the volume's file back as it was.
: >"$T/state/admin.log"
routes_before=$(sha256sum <"$T/volume/mapdata/bot-routes.json")
map_before=$(sha256sum <"$T/volume/mapdata/level_t_day_2.mapdata")
echo '{"routes": 2}' >"$T/bot-data/bot-routes/routes-t.json"
out=$("$here/bot-data" add --replace "$T/bot-data" mapdata/bot-routes.json=bot-routes/routes-t.json 2>&1) || fail "bot-data add --replace: $out"
check "bot-data add --replace: the row is changed" has "$out" "replaced mapdata/bot-routes.json (was sha256 "
echo "ERROR srp: cannot load the 0.26g accounts: the kept accounts name what the server's game data (x) lacks; item 99" >"$T/refuse-start"
run --minutes 1 --label n || true
rm -f "$T/refuse-start"
check "release: a changed bots' data file is the one to put in" has "$out" "1 to put in .* at the swap"
check "release: ... named, with the volume's sha256 and the list's" has "$out" "mapdata/bot-routes.json: in the volume sha256 [0-9a-f]*…, the list says"
check "release: ... srp refusing to start rolls it back" has "$out" "rolled back: srp26"
check "release: ... the volume's routes table as it was" test "$(sha256sum <"$T/volume/mapdata/bot-routes.json")" = "$routes_before"
check "release: ... the map untouched" test "$(sha256sum <"$T/volume/mapdata/level_t_day_2.mapdata")" = "$map_before"
check "release: ... said by the rollback" has "$out" "bot data: the files of the release put back or removed"

# A match that ends a little after the planned time (patch_14 listed now):
# /api/stats is asked every quarter of a minute while it waits for it.
: >"$T/state/admin.log"
echo 12 >"$T/state/busy"
run --minutes 1 --label d || fail "release.sh with a match: $out"
rm -f "$T/state/busy"
check "release: waits while a match runs" has "$out" "1 match(es) still running; waiting"
check "release: ... then releases" cmp -s "$T/work/r14.zip" "$T/live/download/Survarium-0.26g-srp-files.zip"
check "release: ... with the new patch" offers patch_14
check "release: ... without cancelling" test "$(admin_log)" = "plan 1"
check "release: the changed routes table is in the volume" cmp -s "$T/bot-data/bot-routes/routes-t.json" "$T/volume/mapdata/bot-routes.json"
check "release: ... the old one kept in the folder, noted as replaced, the map not touched" bash -c "F=$(folder 14 d); test \"\$(cat \$F/bot-data.log)\" = 'replaced mapdata/bot-routes.json' && grep -q 'routes.: 1' \$F/old-bot-data/mapdata/bot-routes.json && test ! -e \$F/old-bot-data/mapdata/level_t_day_2.mapdata"

# release/rollback: the folders, then one rolled back keeping srp.db.
out=$("$here/rollback" 2>&1) || fail "rollback (the list): $out"
check "rollback lists the release folders with their state" has "$out" "release-rev14-[0-9-]*-d  released"
D_FOLDER=$(basename "$(folder 14 d)")
starts=$(cat "$T/docker/starts")
out=$(yes_to "$here/rollback" --keep-db "$D_FOLDER") || fail "rollback --keep-db: $out"
check "rollback --keep-db: the ZIP back" cmp -s "$T/work/r13.zip" "$T/live/download/Survarium-0.26g-srp-files.zip"
check "rollback --keep-db: srp.db as it was" grep -q "^start $starts " "$T/volume/srp.db"
check "rollback --keep-db: the setting back" grep -qx "SRP_MIN_PATCH_REVISION=13" "$T/live/.env"
check "rollback --keep-db: the game exe's line back, once" test "$(grep '^SRP_RELEASED_EXE_SHA256=' "$T/live/.env")" = "$(exe_line "$T/work/r13.zip")"
check "rollback --keep-db: the bots' data as it was (the old routes table back)" test "$(sha256sum <"$T/volume/mapdata/bot-routes.json")" = "$routes_before"
check "rollback --keep-db: the folder says rolled-back" grep -qx rolled-back "$(folder 14 d)/state"
# Revision 14 went out and came back: the next release is not 14 again.
expect_refused "release after a rollback: main's REVISION says 14 went out" "main's REVISION 14 says revision 14 went out already, and the live exe says 13 .*--revision 15" "$here/release.sh"
expect_refused "release after a rollback: ... and it went out (its folder says served)" "revision 14 went out before (srp came up on its files: release-rev14-[0-9-]*-[a-z]* .*--revision 15)" "$here/release.sh"
expect_refused "release after a rollback: ... and its record is on origin" "the record of revision 14 is on origin already: refs/heads/release/record-rev14 refs/tags/026g-rev14" "$here/release.sh"
run --dry-run --revision 15 --minutes 1 || fail "release.sh --revision 15 --dry-run: $out"
check "release --revision 15 after the rollback: accepted (the dry run)" has "$out" "the release: revision 13 -> 15 to the live server"
check "release --dry-run: prints the record it would make" has "$out" '^\[dry run\] 7. once it went out, the record: git tag -a 026g-rev15'
run --dry-run --revision 15 --minutes 1 --no-selftest || fail "release.sh --no-selftest --dry-run: $out"
check "release --no-selftest --dry-run: says it, in the preflight, the plan and step 2" bash -c \
    "grep -q \"WARNING  --no-selftest: the exe patches' self-test is NOT run\" <<<\"\$1\" && grep -q \"the exe patches' self-test: NOT RUN (--no-selftest)\" <<<\"\$1\" && grep -q \"\\[dry run\\]    WARNING no exe patches' self-test\" <<<\"\$1\" && ! grep -q 'self-test.s result' <<<\"\$1\"" _ "$out"
check "release --dry-run: ... no change of what a match computes, and no exe patch changed: no note" bash -c \
    "! grep -q 'note     the exe.s patches changed' <<<\"\$1\"" _ "$out"
# An exe patch changed since the last release's tag, and nothing marked:
# a note; marked, the record it would make writes the revision for it.
echo "the rule" >"$src/client-patches/a_rule_026g.asm"
commit "an exe patch"
run --dry-run --revision 15 --minutes 1 || fail "release.sh --revision 15 --dry-run: $out"
check "release --dry-run: an exe patch changed, nothing marked: the note names it" has "$out" \
    "note     the exe's patches changed since 026g-rev14 (a_rule_026g.asm), and no change of what a match computes is marked"
printf 'next\tthe rule\n' >>"$sim"
commit "the rule changes what a match computes"
run --dry-run --revision 15 --minutes 1 || fail "release.sh --revision 15 --dry-run: $out"
check "release --dry-run: marked: no note, the release says so" bash -c \
    "! grep -q 'note     the exe.s patches changed' <<<\"\$1\" && grep -q '^  replays: what a match computes changes (the rule): recordings of games before revision 15 are refused from the swap on' <<<\"\$1\"" _ "$out"
check "release --dry-run: ... and the record it would make writes 15 for \`next\`" has "$out" \
    "15 for \`next\` in srp-026g/crates/session/src/v026g/simulation_changes.tsv), pushed as release/record-rev15"
sed -i '/^next\t/d' "$sim"
commit "the rule, not yet"
expect_refused "rollback refuses what is not a release folder" "not the name of a release folder" "$here/rollback" "../etc"
# Rolled back again with today's srp.db, whose tables are at a newer step: it
# says which script takes the step back, and the same rollback then works.
echo "ERROR srp: cannot load the 0.26g accounts: the database is version 40, newer than this srp knows (39); run a newer srp or restore a backup" >"$T/refuse-start"
out=$(yes_to "$here/rollback" --keep-db "$D_FOLDER" || true)
rm -f "$T/refuse-start"
check "rollback --keep-db: a newer step of srp.db: names both steps" has "$out" "its tables are at step 40, and the srp from before knows 39"
check "rollback --keep-db: ... the script that takes it back, on the volume's srp.db" has "$out" "python3 db-back-to-39.py $T/volume/srp.db "
check "rollback --keep-db: ... which the repository has" test -f "$here/db-back-to-39.py"
check "rollback --keep-db: ... not to roll forward" bash -c "! grep -q 'roll forward' <<<\"\$1\"" _ "$out"
check "rollback --keep-db: ... srp26 stopped, not looping" test "$(cat "$T/docker/state")" = stopped
out=$(yes_to "$here/rollback" --keep-db "$D_FOLDER") || fail "rollback --keep-db after the step back: $out"
check "rollback --keep-db: ... and the same rollback again, after it, is up" grep -qx rolled-back "$(folder 14 d)/state"
# Rolled back again while players own items the old data lacks: no loop, the
# advice to roll forward, and the way back to the release.
echo "ERROR srp: cannot load the 0.26g accounts: the kept accounts name what the server's game data (x) lacks; item 14" >"$T/refuse-start"
out=$(yes_to "$here/rollback" --keep-db "$D_FOLDER" || true)
rm -f "$T/refuse-start"
check "rollback: srp refusing the old files: roll forward" has "$out" "roll forward with a fixed patch"
check "rollback: ... srp26 stopped, not looping" test "$(cat "$T/docker/state")" = stopped
check "rollback: ... the folder says rollback-refused" grep -qx rollback-refused "$(folder 14 d)/state"
back=$(grep -A1 'To put the release back as it was:' <<<"$out" | tail -n 1)
(bash -c "$back") >/dev/null 2>&1 || fail "the way back to the release: $back"
check "rollback: ... its way back puts the release in place again" bash -c "cmp -s $T/work/r14.zip $T/live/download/Survarium-0.26g-srp-files.zip && grep -qx SRP_MIN_PATCH_REVISION=14 $T/live/.env && test \"\$(grep '^SRP_RELEASED_EXE_SHA256=' $T/live/.env)\" = $(exe_line "$T/work/r14.zip") && test \$(cat $T/docker/state) = running"

# --test: the test environment's compose project and patches server, no copy
# of srp.db to the jump host (it is there).
# Its revision is the test exe's + 1 (here the same site: 15).
mkdir -p "$T/p15/gameplay/items" "$T/r15"
echo "item 15" >"$T/p15/gameplay/items/f.txt"
"$bin" pack --dir "$T/p15" --out "$T/r15/resources.db.patch_15" >/dev/null
run --test --dry-run --resources "$T/r15/resources.db.patch_15" || true
check "release --test: its revision is the test exe's + 1" has "$out" "the test exe is revision 14: this release is revision 15"
check "release --test: no record (the dry run says so)" has "$out" '^\[dry run\] 7. no record (--test: no commit, no tag)'
check "release --test: compose project srptest" has "$out" "docker compose -p srptest up -d --no-deps --force-recreate srp26"
check "release --test: the TEST patches server" has "$out" "On the TEST patches server"
check "release --test: no copy of srp.db to the jump host" bash -c "! grep -q 'copied to the jump host' <<<\"\$1\"" _ "$out"

# --no-maintenance: no countdown, the admin page never asked; prepared at
# once, swapped as soon as "matches":0 (and once more right before the stop).
commit "for 15"
: >"$T/state/admin.log"
: >"$T/state/admin-seen.log"
before=$(tree)
run --no-maintenance --dry-run || fail "release.sh --no-maintenance --dry-run: $out"
check "release --no-maintenance --dry-run: the preflight needs no admin page" has "$out" "the admin page: not needed (--no-maintenance)"
check "release --no-maintenance --dry-run: plans no maintenance" has "$out" "no maintenance planned (--no-maintenance: the admin page is never asked)"
check "release --no-maintenance --dry-run: ... shows no POST" bash -c "! grep -q 'POST ' <<<\"\$1\"" _ "$out"
check "release --no-maintenance --dry-run: the swap once \"matches\":0, up to 120 min" has "$out" 'wait for "matches":0 on .*/api/stats (up to 120 min), then:'
check "release --no-maintenance --dry-run: \"matches\":0 once more, right before the stop" bash -c \
    "grep -A3 'matches\":0 once more right before the stop' <<<\"\$1\" | grep -q 'compose stop srp26'" _ "$out"
check "release --no-maintenance --dry-run: says the lobby reconnects" has "$out" '~30 s "server sync" and reconnect'
check "release --no-maintenance --dry-run: changes nothing" test "$(tree)" = "$before"
check "release --no-maintenance --dry-run: asks no admin page" test ! -s "$T/state/admin-seen.log"
expect_refused "release: --minutes and --no-maintenance refused together" "and --no-maintenance has none" \
    "$here/release.sh" --no-maintenance --minutes 5
expect_refused "release: --match-wait is a number" "match-wait: a whole number" "$here/release.sh" --no-maintenance --match-wait soon

# The limit passes with a match still running: a clean stop.
echo 1000 >"$T/state/busy"
run --no-maintenance --match-wait 2 --label nme || true
rm -f "$T/state/busy"
check "release --no-maintenance: a match past --match-wait stops it" has "$out" "match(es) still running after 2 min of waiting (--match-wait): nothing was swapped"
check "release --no-maintenance: ... removes the staged files" nothing_staged
check "release --no-maintenance: ... its folder says stopped" grep -qx stopped "$(folder 15 nme)/state"
check "release --no-maintenance: ... leaves the live files as they were" test "$(tree)" = "$before"
check "release --no-maintenance: ... restarts nothing" bash -c "! grep -qE ' (up|stop) ' $T/log"
check "release --no-maintenance: ... cancels no maintenance (none was planned)" bash -c "! grep -qE '^maintenance: ' <<<\"\$1\"" _ "$out"
check "release --no-maintenance: ... the clock counts from staging" bash -c "grep -q 'since staging\]' <<<\"\$1\" && ! grep -q 'planned time\]' <<<\"\$1\"" _ "$out"
check "release --no-maintenance: ... frees the lock" test ! -e "$T/lock"
check "release --no-maintenance: ... asked no admin page" test ! -s "$T/state/admin-seen.log"

# A match, then none, then one begun between the two match checks: the check before the
# stop waits for it, and the stop comes right after a "matches":0.
printf '1\n1\n0\n2\n0\n' >"$T/state/matches"
args_before=$(grep -c '' "$T/args")
run --no-maintenance --label nm || fail "release.sh --no-maintenance: $out"
rm -f "$T/state/matches"
check "release --no-maintenance: waits while a match runs" has "$out" "1 match(es) still running; waiting"
check "release --no-maintenance: ... the check before the stop waits for the new one" bash -c \
    "grep -q '2 match(es) still running; waiting' <<<\"\$1\" && grep -q 'matches\":0 once more: stopping srp26 now' <<<\"\$1\"" _ "$out"
# The ssh to the jump host that stops srp26 (its command quoted: \ before a
# space), and what came just before it.
stop_at=$(tail -n +"$((args_before + 1))" "$T/args" | grep -n 'compose.\{1,2\}stop.\{1,2\}srp26' | head -n 1 | cut -d: -f1)
check "release --no-maintenance: ... the stop right after /api/stats said 0" \
    bash -c "tail -n +$((args_before + 1)) $T/args | sed -n '$((${stop_at:-1} - 1))p' | grep -q '^curl .*/api/stats$'"
check "release --no-maintenance: ... then releases" cmp -s "$T/work/r15.zip" "$T/live/download/Survarium-0.26g-srp-files.zip"
check "release --no-maintenance: ... SRP_MIN_PATCH_REVISION=15" grep -qx "SRP_MIN_PATCH_REVISION=15" "$T/live/.env"
check "release --no-maintenance: ... its folder says released" grep -qx released "$(folder 15 nm)/state"
check "release --no-maintenance: ... asked no admin page" test ! -s "$T/state/admin-seen.log"
check "release --no-maintenance: ... planned nothing" test ! -s "$T/state/admin.log"
check "release --no-maintenance: ... frees the lock" test ! -e "$T/lock"

# The default: staging, then maintenance, planned to start 30 s
# after the last running match ends, as /api/stats says
# (last_match_ends_in), in whole minutes; from an srp without it, the
# launcher page's "Time left", else a whole match. Then, during the
# countdown, everything prepared and staged; the swap at the later of the
# two. The dry run shows that order, and the minutes it would plan now.
commit "for 16"
: >"$T/state/admin.log"
: >"$T/state/admin-seen.log"
: >"$T/state/admin-staged.log"
plan_line() { grep -m1 'plan the maintenance in' <<<"$out" || true; }

echo 300 >"$T/state/ends-in"
run --dry-run || fail "release.sh --dry-run, a match ending in 5 min: $out"
check "release: a match ending in 5 min: the maintenance in 6 min" bash -c "grep -q 'in 6 min (now: /api/stats: the last match ends in 5:00 at the latest (last_match_ends_in 300), then 30 s' <<<\"\$1\"" _ "$(plan_line)"
check "release --dry-run: prints the order: the lock and the staging, the plan, the swap" in_order "$out" \
    '^\[dry run\] 2. take the release lock' '^\[dry run\] 2. build here' '^\[dry run\] 3. report the staged changes' \
    '^\[dry run\] 4. after staging: plan the maintenance' '^\[dry run\] 5. at the planned time' \
    'docker compose up -d --no-deps --force-recreate srp26'
echo 299 >"$T/state/ends-in"
run --dry-run || true
check "release: ... 4:59 to the last match's end: 6 too (rounded up)" bash -c "grep -q 'in 6 min' <<<\"\$1\"" _ "$(plan_line)"
echo 0 >"$T/state/ends-in"
run --dry-run || true
check "release: no match running: 1 min" bash -c "grep -q 'in 1 min (now: /api/stats: no match runs (last_match_ends_in 0), then 30 s' <<<\"\$1\"" _ "$(plan_line)"
check "release --dry-run: ... shows the POST" has "$out" "tab=maint minutes=1 "
check "release --dry-run: ... asks the admin page nothing but the preflight's GET" test "$(sort -u "$T/state/admin-seen.log")" = GET
rm "$T/state/ends-in"
run --dry-run || true
check "release: an srp without last_match_ends_in, \"matches\":0: 1 min, and it says why" bash -c "grep -q 'in 1 min (now: /api/stats has no last_match_ends_in (an srp from before it); \"matches\":0' <<<\"\$1\"" _ "$(plan_line)"
printf '2\n2\n' >"$T/state/matches"
printf '5\n9\n' >"$T/state/page-left"
run --dry-run || true
check "release: ... matches running: the launcher page's most \"Time left\" + 1" bash -c "grep -q 'in 10 min (now: /api/stats has no last_match_ends_in .*: 2 match(es), the last ending in <= 9 min, then 30 s' <<<\"\$1\"" _ "$(plan_line)"
printf '2\n2\n' >"$T/state/matches"
printf '5\n-\n' >"$T/state/page-left"
run --dry-run || true
check "release: ... one still loading (no time left): a whole match and 30 s, 16 min" bash -c "grep -q 'in 16 min (now: .*(a match with no time left yet (still loading)): a whole match, 15 min, then 30 s' <<<\"\$1\"" _ "$(plan_line)"
printf '3\n3\n' >"$T/state/matches"
printf '5\n9\n' >"$T/state/page-left"
run --dry-run || true
check "release: ... the page lists fewer than run: 16 min" bash -c "grep -q 'in 16 min (now: .*(2 time(s) left for 3 match(es))' <<<\"\$1\"" _ "$(plan_line)"
rm -f "$T/state/matches" "$T/state/page-left"
check "release --dry-run: none of these planned anything" test ! -s "$T/state/admin.log"

# --end-bot-and-private-matches: the normal matches alone are waited for.
# An srp that does not tell them apart is a preflight problem, never a
# silent wait for all of them or for none.
expect_refused "release: --end-bot-and-private-matches and --now refused together" "one or the other" \
    "$here/release.sh" --now --end-bot-and-private-matches
echo 840 >"$T/state/ends-in"
run --dry-run --end-bot-and-private-matches && fail "release.sh --end-bot-and-private-matches --dry-run, an older srp: ended 0"
check "release --end-bot-and-private-matches: an srp without the normal matches' fields is a preflight problem" has "$out" \
    "MISSING  --end-bot-and-private-matches: .*/api/stats does not tell the normal matches apart (no normal_matches and last_normal_match_ends_in: its srp is from before them)"
check "release --end-bot-and-private-matches: ... a real run would stop before the lock" has "$out" "a real run would stop before the lock"
# 3 matches, the last ending in 14 min; the 1 normal one in 5: the
# maintenance in 6 min, the swap once "normal_matches":0, the others ended.
echo 300 >"$T/state/normal-ends-in"
printf '3 1\n' >"$T/state/matches"
run --dry-run --end-bot-and-private-matches || fail "release.sh --end-bot-and-private-matches --dry-run: $out"
check "release --end-bot-and-private-matches --dry-run: the preflight counts the normal matches" has "$out" \
    "/api/stats: 1 of them normal (the last ends in 5:00 at the latest), 2 against bots or of private rooms"
check "release --end-bot-and-private-matches --dry-run: the maintenance from the last normal match: 6 min" bash -c \
    "grep -q 'in 6 min (now: /api/stats: the last normal match ends in 5:00 at the latest (last_normal_match_ends_in 300), then 30 s' <<<\"\$1\"" _ "$(plan_line)"
check "release --end-bot-and-private-matches --dry-run: the swap once \"normal_matches\":0, the others ended at the stop" in_order "$out" \
    '^\[dry run\] 5. at the planned time: .*"normal_matches":0 on ' \
    'the stop ends without results (--end-bot-and-private-matches)' 'compose stop srp26'
rm -f "$T/state/ends-in" "$T/state/normal-ends-in" "$T/state/matches"

# A stop before maintenance (build-zip fails): nothing planned.
echo 300 >"$T/state/ends-in"
: >"$T/state/admin-seen.log"
before=$(tree)
touch "$T/build-zip-fails"
run --label stop || true
rm "$T/build-zip-fails"
check "release: a stop before maintenance (build-zip failed)" has "$out" "STOPPED before the swap"
check "release: ... the admin page: the preflight's GET only" test "$(tr '\n' ' ' <"$T/state/admin-seen.log" | sed 's/ $//')" = "GET"
check "release: ... nothing planned, nothing cancelled" test -z "$(admin_log)" -a ! -e "$T/state/maint"
check "release: ... leaves the live files as they were" test "$(tree)" = "$before"
check "release: ... frees the lock" test ! -e "$T/lock"

# A ZIP whose exe does not require every offered patch (patch 49): a stop
# before the swap, the maintenance cancelled.
before=$(tree)
touch "$T/build-zip-stale-required"
run --label stale || true
rm "$T/build-zip-stale-required"
offered=$(rows "$T/patches.tsv" | sed 's/resources\.db\.patch_//g')
check "release: a ZIP whose exe requires fewer patches than offered stops it" has "$out" \
    "its exe requires the patches ${offered% *}, the server data offers $offered: a ZIP is built for its list"
check "release: ... before the swap" has "$out" "STOPPED before the swap"
check "release: ... leaves the live files as they were" test "$(tree)" = "$before"
check "release: ... before maintenance: nothing planned" test -z "$(admin_log)" -a ! -e "$T/state/maint"
: >"$T/state/admin.log"

# The signals below reach release.sh as a terminal's would. A background job
# of a non-interactive shell (test.sh run with `&`, from a script or an
# agent's tool) starts with SIGINT ignored, and bash can neither trap nor
# reset a signal ignored when it started: release.sh would never see the
# Ctrl-C. Each one these tests signal starts with INT, TERM and HUP at their
# defaults (env execs release.sh: $! is its pid).
signalable=(env '--default-signal=INT,TERM,HUP')

# Ctrl-C while it waits for the planned time (to bash only, as a trap during
# a sleep once waited for the sleep): cleaned up in a few seconds. A
# minute is 80 s here, so each wait (a quarter of a minute, between two
# looks at /api/stats) is 20 s; the Ctrl-C comes once it is in that wait
# (its sleep running), so a stop that waited for the sleep would take some
# 20 s, and one that does not well under 10.
: >"$T/state/admin.log"
set -m
SKHID_TEST_SECONDS_PER_MINUTE=80 "${signalable[@]}" "$here/release.sh" --minutes 3 --label int >"$T/int.out" 2>&1 </dev/null &
int_pid=$!
set +m
for _ in $(seq 300); do
    grep -q '5. waiting for the planned time' "$T/int.out" && pgrep -P "$int_pid" -x sleep >/dev/null && break
    sleep 0.1
done
kill -INT "$int_pid"
int_at=$SECONDS
for _ in $(seq 150); do kill -0 "$int_pid" 2>/dev/null || break; sleep 0.1; done
int_took=$((SECONDS - int_at))
if kill -0 "$int_pid" 2>/dev/null; then kill -9 "$int_pid"; fi
wait "$int_pid" 2>/dev/null || true
out=$(cat "$T/int.out")
printf '%s\n' "$out" >>"$T/outputs"
check "release: Ctrl-C in the wait for the planned time ends it in a few seconds (${int_took} s)" test "$int_took" -lt 10
check "release: ... it was waiting, the maintenance planned" bash -c "grep -q 'maintenance planned' <<<\"\$1\" && grep -q 'interrupted' <<<\"\$1\"" _ "$out"
check "release: ... cancels the maintenance" test "$(admin_log)" = "plan 3 cancel" -a ! -e "$T/state/maint"
check "release: ... removes the staged files" nothing_staged
check "release: ... its folder says stopped" grep -qx stopped "$(folder 16 int)/state"
check "release: ... leaves the live files as they were" test "$(tree)" = "$before"
check "release: ... frees the lock" test ! -e "$T/lock"

# Ctrl-C during the staging (the build of the ZIP), to the whole process
# group as a terminal sends it: before maintenance, nothing planned.
: >"$T/state/admin.log"
echo 30 >"$T/build-zip-sleep"
set -m
"${signalable[@]}" "$here/release.sh" --minutes 60 --label stg >"$T/stg.out" 2>&1 </dev/null &
stg_pid=$!
set +m
for _ in $(seq 300); do grep -q '2. building the ZIP' "$T/stg.out" && break; sleep 0.1; done
sleep 1
kill -INT -- "-$stg_pid"
stg_at=$SECONDS
for _ in $(seq 150); do kill -0 "$stg_pid" 2>/dev/null || break; sleep 0.1; done
stg_took=$((SECONDS - stg_at))
if kill -0 "$stg_pid" 2>/dev/null; then kill -9 -- "-$stg_pid"; fi
wait "$stg_pid" 2>/dev/null || true
rm -f "$T/build-zip-sleep"
out=$(cat "$T/stg.out")
printf '%s\n' "$out" >>"$T/outputs"
check "release: Ctrl-C during the staging, before maintenance, ends it in a few seconds (${stg_took} s)" test "$stg_took" -le 5
check "release: ... it was building, nothing planned" bash -c "grep -q '2. building the ZIP' <<<\"\$1\" && grep -q 'interrupted' <<<\"\$1\" && ! grep -q '4. maintenance planned' <<<\"\$1\"" _ "$out"
check "release: ... plans and cancels nothing" test -z "$(admin_log)" -a ! -e "$T/state/maint"
check "release: ... staged nothing (no folder yet)" test -z "$(folder 16 stg)"
check "release: ... leaves the live files as they were" test "$(tree)" = "$before"
check "release: ... frees the lock" test ! -e "$T/lock"

# A closed terminal (HUP to the whole group, the release.log copy too) and
# a second Ctrl-C during the cleanup: the cleanup still finishes (nothing
# staged left, the lock freed).
for how in hup twice; do
    : >"$T/state/admin.log"
    echo 30 >"$T/build-zip-sleep"
    set -m
    "${signalable[@]}" "$here/release.sh" --minutes 60 --label "$how" >"$T/$how.out" 2>&1 </dev/null &
    sig_pid=$!
    set +m
    for _ in $(seq 300); do grep -q '2. building the ZIP' "$T/$how.out" && break; sleep 0.1; done
    sleep 1
    if [[ $how == hup ]]; then
        kill -HUP -- "-$sig_pid"
    else
        kill -INT -- "-$sig_pid"
        sleep 0.2
        kill -INT -- "-$sig_pid" 2>/dev/null || true
    fi
    for _ in $(seq 150); do kill -0 "$sig_pid" 2>/dev/null || break; sleep 0.1; done
    if kill -0 "$sig_pid" 2>/dev/null; then kill -9 -- "-$sig_pid"; fi
    wait "$sig_pid" 2>/dev/null || true
    rm -f "$T/build-zip-sleep"
    printf '%s\n' "$(cat "$T/$how.out")" >>"$T/outputs"
    check "release: $how during the staging: nothing planned" test -z "$(admin_log)" -a ! -e "$T/state/maint"
    check "release: ... nothing staged left" nothing_staged
    check "release: ... and the lock freed" test ! -e "$T/lock"
    check "release: ... the live files as they were" test "$(tree)" = "$before"
done

# The whole default run: a match ending in 5 min. The staging, then the
# plan (6 min), then the swap.
: >"$T/state/admin.log"
: >"$T/state/admin-seen.log"
: >"$T/state/admin-staged.log"
echo 300 >"$T/state/ends-in"
run --label auto || fail "release.sh, the default: $out"
check "release: the default plans the maintenance in 6 min (a match ending in 5)" test "$(admin_log)" = "plan 6"
check "release: ... the staging, then the plan, then the swap" in_order "$out" \
    '2. building the ZIP' '2. staging in the release folder' '^On the live host now:$' '3. staging complete' \
    '4. planning the maintenance in 6 min' '4. maintenance planned' '5. the swap'
check "release: ... planned once everything was staged (the admin page saw the staged folder)" test "$(cat "$T/state/admin-staged.log")" = "plan 6 staged"
check "release: ... the admin page: the preflight's GET, then the plan" test "$(tr '\n' ' ' <"$T/state/admin-seen.log" | sed 's/ POST [^ ]*/ POST/; s/ $//')" = "GET POST"
check "release: ... says Play is locked, and that everything is staged" has "$out" 'the launcher says "Maintenance in 6 min"; Play is locked; everything is staged'
check "release: ... then releases" cmp -s "$T/work/r16.zip" "$T/live/download/Survarium-0.26g-srp-files.zip"
check "release: ... SRP_MIN_PATCH_REVISION=16" grep -qx "SRP_MIN_PATCH_REVISION=16" "$T/live/.env"
check "release: ... the folder's rollback" test -f "$(folder 16 auto)/rollback.sh" -a -f "$(folder 16 auto)/rollback.env"
rm -f "$T/state/ends-in"

# A release of a 1-min countdown. gh may not
# merge the record's PR (a rule of the repository), and origin refuses the
# tag ($T/tag-push-fails): the PR stays open, the tag is made here only, the
# run says so, with what to do, and ends with 1; the next release waits for
# the merge.
commit "for 17"
: >"$T/state/admin.log"
echo 3 >"$T/build-zip-sleep"
cat >"$T/origin.git/hooks/pre-receive" <<HOOK
#!/usr/bin/env bash
while read -r old new ref; do
    if [[ -e $T/tag-push-fails && \$ref == refs/tags/* ]]; then echo "tags are refused here" >&2; exit 1; fi
done
HOOK
chmod +x "$T/origin.git/hooks/pre-receive"
touch "$T/gh-merge-fails" "$T/tag-push-fails" "$T/item-tables-record-fails"
run --minutes 1 --label late && fail "release.sh, staged late, the PR not merged: ended 0"
rm -f "$T/build-zip-sleep" "$T/gh-merge-fails" "$T/tag-push-fails" "$T/item-tables-record-fails"
check "release: the item tables failing in the record: said, with the step by hand; the record goes on without them" bash -c \
    "grep -q '^  - the item tables: .*Permission denied.*the record goes without them; by hand, on a branch of main: .*srp-item-tables .*server-game-data.db --dir srp-026g/docs/data, then a PR' <<<\"\$1\" && git -C $T/origin.git rev-parse -q --verify refs/heads/release/record-rev17 >/dev/null && ! git -C $T/origin.git show --name-only --format= refs/heads/release/record-rev17 | grep -q docs/data" _ "$out"
check "release: gh cannot merge the record's PR: said loudly at the end" bash -c \
    "tail -n 4 <<<\"\$1\" | grep -q 'RELEASED, BUT THE RECORD IS NOT COMPLETE' && tail -n 3 <<<\"\$1\" | grep -q 'record.s PR https://github.com/srp/skhid-srp/pull/[0-9]* is OPEN, NOT MERGED: gh could not merge it (GraphQL: Repository rule violations'" _ "$out"
check "release: origin refuses the tag: said, with the push to do by hand (the tag is made here)" bash -c \
    "grep -q '^  - the push of the tag 026g-rev17: .*tags are refused here.*by hand: git -C [^ ]*repo push origin refs/tags/026g-rev17\$' <<<\"\$1\" && ! grep -q 'tag -a 026g-rev17' <<<\"\$1\" && git -C $T/repo rev-parse -q --verify refs/tags/026g-rev17 >/dev/null" _ "$out"
check "release: ... the tag not on origin; the branch there, main's REVISION still 16" bash -c \
    "test -z \"\$(git -C $T/origin.git rev-parse -q --verify refs/tags/026g-rev17)\" && test -n \"\$(git -C $T/origin.git rev-parse -q --verify refs/heads/release/record-rev17)\" && test \"\$1\" = 16" _ "$(main_revision)"
expect_refused "release: the next one waits for the record's merge" "main's REVISION 16 is below the live exe's 17: the record of revision 17 is not on main (its PR still open? the end of that release.s log says what was not done)" "$here/release.sh"
pr17=$(grep -l '^release/record-rev17$' "$T"/gh/*/head | head -n 1)
quiet gh pr merge "https://github.com/srp/skhid-srp/pull/$(basename "$(dirname "$pr17")")" --merge
check "release: ... merged by hand: main has REVISION 17" test "$(main_revision)" = 17
push_tag=$(sed -n 's/^  - the push of the tag 026g-rev17: .*by hand: //p' <<<"$out")
bash -c "$push_tag" >/dev/null 2>&1
check "release: ... the tag pushed by hand as said: on origin, on the commit built" test "$(git -C "$T/origin.git" rev-parse -q --verify '026g-rev17^{commit}')" = "$(git -C "$T/origin.git" rev-parse 'main^1')"
check "release: ... then releases" cmp -s "$T/work/r17.zip" "$T/live/download/Survarium-0.26g-srp-files.zip"
check "release: ... without cancelling" test "$(admin_log)" = "plan 1"

# --now: no maintenance, no notice, no wait.
commit "for 18"
expect_refused "release: --now and --minutes refused together" "and --now has none" "$here/release.sh" --now --minutes 5
: >"$T/state/admin.log"
: >"$T/state/admin-seen.log"
before=$(tree)
run --dry-run --now --no-maintenance || fail "release.sh --now --dry-run: $out"
check "release --now: --no-maintenance with it is accepted, and said to be the same" has "$out" "note: --now plans no maintenance anyway"
check "release --now --dry-run: says there is no notice" has "$out" "maintenance: NONE, NO NOTICE (--now)"
check "release --now --dry-run: prints the order: the staging, the swap at once" in_order "$out" \
    '^\[dry run\] 2. take the release lock' '^\[dry run\] 2. build here' '^\[dry run\] 3. report the staged changes' \
    '^\[dry run\] 4. no maintenance planned (--now' '^\[dry run\] 5. after staging: the swap at once, NO wait for matches' \
    'the stop ends without results (--now)' 'compose stop srp26'
check "release --now --dry-run: no POST, no admin page" bash -c "! grep -q 'POST ' <<<\"\$1\" && test ! -s $T/state/admin-seen.log" _ "$out"
check "release --now --dry-run: changes nothing" test "$(tree)" = "$before"
# A refused start with --now: rolled back by itself all the same.
echo "ERROR srp: SRP_MIN_PATCH_REVISION is 13, below resources.db.patch_14. Set SRP_MIN_PATCH_REVISION=14 or more" >"$T/refuse-start"
run --now --label nowf || true
rm -f "$T/refuse-start"
check "release --now: srp refusing to start: rolled back" has "$out" "rolled back: srp26 .*/patches .* as before"
check "release --now: ... the old ZIP back in place" cmp -s "$T/work/r17.zip" "$T/live/download/Survarium-0.26g-srp-files.zip"
check "release --now: ... no record of 18" no_record 18
# A match running: swapped anyway, and it says how many it ended.
echo 1000 >"$T/state/busy"
: >"$T/selftest.args"
run --now --no-selftest --label now || fail "release.sh --now --no-selftest: $out"
rm -f "$T/state/busy"
check "release --no-selftest: runs no self-test" test ! -s "$T/selftest.args"
check "release --no-selftest: ... says so in the preflight, the plan, step 2 and the summary" bash -c \
    "grep -q \"WARNING  --no-selftest\" <<<\"\$1\" && grep -q \"the exe patches' self-test: NOT RUN (--no-selftest)\" <<<\"\$1\" && grep -q \"^WARNING the exe patches' self-test: NOT RUN\" <<<\"\$1\" && grep -q \"^WARNING: shipped WITHOUT the exe patches' self-test (--no-selftest)\" <<<\"\$1\"" _ "$out"
check "release --no-selftest: ... the tag and the record's commit say it" bash -c \
    "git -C $T/origin.git cat-file tag 026g-rev18 | grep -qx \"Shipped WITHOUT the exe patches' self-test (release.sh --no-selftest).\" && git -C $T/origin.git log -1 --format=%B 'main^2' | grep -qx \"Shipped WITHOUT the exe patches' self-test (release.sh --no-selftest).\""
check "release --no-selftest: ... no worktree of the ZIP left" bash -c "! git -C $T/repo worktree list | grep -q /zip/src"
check "release --now: with a match running, swaps anyway" cmp -s "$T/work/r18.zip" "$T/live/download/Survarium-0.26g-srp-files.zip"
check "release --now: ... says, right before the stop, the match it ends" in_order "$out" \
    '5. the swap' '--now: 1 match(es) running: the stop ends them now, WITHOUT RESULTS' 'the server is up on the new data'
check "release --now: ... and at the end how many it ended" has "$out" "--now: the stop ended 1 match(es) without results"
check "release --now: ... kept in the folder's release.log" grep -q -- "--now: the stop ended 1 match(es) without results" "$(folder 18 now)/release.log"
check "release --now: ... never waited for a match" bash -c "! grep -q 'still running; waiting' <<<\"\$1\"" _ "$out"
check "release --now: ... planned nothing, asked no admin page" test ! -s "$T/state/admin.log" -a ! -s "$T/state/admin-seen.log"
check "release --now: ... SRP_MIN_PATCH_REVISION=18" grep -qx "SRP_MIN_PATCH_REVISION=18" "$T/live/.env"
check "release --now: ... frees the lock" test ! -e "$T/lock"
check "release --now: ... its record: REVISION 18 on main, the tag" bash -c "test \"\$1\" = 18 && git -C $T/origin.git rev-parse -q --verify refs/tags/026g-rev18 >/dev/null" _ "$(main_revision)"

# A real --test release: its revision is the test exe's + 1, and it makes
# no record (no tag, no branch, no PR, main as it was).
main_before=$(git -C "$T/origin.git" rev-parse main)
: >"$T/gh.log"
: >"$T/publish-dht.args"
: >"$T/item-tables.args"
SRP_ITEM_TABLES_BIN=$T/no-such-tool run --test --now --label t || fail "release.sh --test: $out"
check "release --test: the item tables' tool neither needed nor run (no record)" test ! -s "$T/item-tables.args"
check "release --test: released revision 19 (the test exe's + 1)" bash -c "grep -qx SRP_MIN_PATCH_REVISION=19 $T/live/.env && cmp -s $T/work/r19.zip $T/live/download/Survarium-0.26g-srp-files.zip"
check "release --test: no record" has "$out" "No record (--test): no commit, no tag."
check "release --test: ... no tag, no branch" no_record 19
check "release --test: ... main as it was, gh never asked" test "$(git -C "$T/origin.git" rev-parse main)|$(cat "$T/gh.log")" = "$main_before|"
check "release --test: nothing put on the public DHT" test ! -s "$T/publish-dht.args"

# --end-bot-and-private-matches (on the test environment: revision 20): the
# maintenance from the last normal match, the swap once no normal match
# runs, the two others ended at the stop and said by kind.
: >"$T/state/admin.log"
echo 0 >"$T/state/normal-ends-in"
printf '3 1\n3 1\n3 1\n3 1\n2 0\n' >"$T/state/matches"
run --test --end-bot-and-private-matches --label nb || fail "release.sh --test --end-bot-and-private-matches: $out"
rm -f "$T/state/normal-ends-in" "$T/state/matches"
check "release --end-bot-and-private-matches: plans the maintenance from the normal match" bash -c \
    "test \"\$1\" = 'plan 1' && grep -q 'planning the maintenance in 1 min (/api/stats: no normal match runs (last_normal_match_ends_in 0)' <<<\"\$2\"" _ "$(admin_log)" "$out"
check "release --end-bot-and-private-matches: ... waits while a normal match runs" has "$out" "1 normal match(es) "
check "release --end-bot-and-private-matches: ... swaps with the others running" cmp -s "$T/work/r20.zip" "$T/live/download/Survarium-0.26g-srp-files.zip"
check "release --end-bot-and-private-matches: ... says, right before the stop, the matches it ends by kind" in_order "$out" \
    '5. no normal match is running; 2 match(es) against bots or of private rooms' '5. the swap' \
    '--end-bot-and-private-matches: 2 match(es) running (2 against bots or of private rooms, 0 normal): the stop ends them now, WITHOUT RESULTS' \
    'the server is up on the new data'
check "release --end-bot-and-private-matches: ... kept in the folder's release.log" grep -q -- \
    "--end-bot-and-private-matches: the stop ended 2 match(es) without results (2 against bots or of private rooms, 0 normal)" "$(folder 20 nb)/release.log"

# No world check (the owner, 2026-11-27) in any run above, real or dry, live
# or --test: srp-world-check never called, no match recording read off the
# host.
check "release: runs no world check in any run: srp-world-check never called" test ! -s "$T/world-check.args"
check "release: ... and reads no match recording off the host" bash -c "! grep -q recordings $T/args"

# No secret in any output or command line.
check "release: the admin token is in no output" bash -c "! grep -qF -- '$token' $T/outputs"
check "release: the admin path is in no output" bash -c "! grep -qF -- '$admin_path' $T/outputs"
check "release: ... nor in a folder's release.log" bash -c "! grep -qF -e '$token' -e '$admin_path' $T/live/release-rev*/release.log"
check "release: no setting's value is printed" bash -c "! grep -qF 'SRP_DAILY_BONUS=5' $T/outputs"
check "release: neither is in a command line of ssh, curl or docker" bash -c "! grep -qF -e '$token' -e '$admin_path' $T/args $T/log"
check "release: the admin page was asked through curl's stdin, on the jump host" grep -q "^ssh jump curl .* -K -$" "$T/args"
check "release: no other container was ever run" bash -c "! grep -q '^docker run' $T/log"

# build-content <revision> [--out] [--tree] [--manifest]: the next content
# patch from a manifest, against the stock db and the listed patches. A tree
# of its own ($T/ctree): a Flash tree `m` whose original is in base patch
# 40, edit lists and a content_edit.py that swaps a file's one line
# ({"set": [{"file", "from", "to"}]}, refusing another `from`), a pack
# folder; the movies are built by a stand-in (SKHID_TEST_BUILD_MOVIE: its
# bytes name the tree's src/version and the original's sha256), the packs
# by one of vostok-port (each pack's files/ into --out-dir).
C=$T/ctree
mkdir -p "$C/srp-026g/flash/m/src" "$C/srp-026g/scripts/content-edit" "$T/b40/flash_movies" "$T/b40/gameplay/items" "$T/packs/hat-1/files/gameplay/items"
echo "movie original" >"$T/b40/flash_movies/m.swf"
echo "ported item" >"$T/b40/gameplay/items/c.txt"
# A real binary config: `position`, a float3 (or, with "table", an indexed
# table of three floats, as Research's first pack wrote vectors).
cat >"$T/mkcfg.py" <<'EOF'
import struct, sys, zlib
REC = struct.Struct('<QQIHH')
crc = zlib.crc32(b'position') & 0xffffffff
buf = bytearray(REC.pack(24, 0, 0, 3, 1) + REC.pack(0, 48, crc, 4 if sys.argv[2] == 'table' else 7, 3) + b'position\0')
while len(buf) % 8:
    buf.append(0)
struct.pack_into('<Q', buf, 24, len(buf))
if sys.argv[2] == 'table':
    buf += b''.join(REC.pack(struct.unpack('<I', struct.pack('<f', v))[0], 0, 0, 2, 4) for v in (1, 2, 3))
else:
    buf += struct.pack('<fff', 1, 2, 3)
open(sys.argv[1], 'wb').write(buf)
EOF
python3 "$T/mkcfg.py" "$T/b40/gameplay/items/vec.options" vector
# mkgun <file> <damage> <card damage>: a weapon config; mkgun <weapon-stats.tsv> [damage]: its table.
cat >"$T/mkgun.py" <<'EOF'
import os, sys
sys.path.insert(0, sys.argv[1])
from test_content_edit import weapon, table, cells_of
os.makedirs(os.path.dirname(sys.argv[2]), exist_ok=True)
if sys.argv[2].endswith('.tsv'):
    open(sys.argv[2], 'w').write(table({'wpn_t': cells_of(sys.argv[3])} if sys.argv[3:] else {}))
else:
    open(sys.argv[2], 'wb').write(weapon(float(sys.argv[3]), sys.argv[4]))
EOF
mkgun() { python3 "$T/mkgun.py" "$here/../srp-026g/scripts/content-edit" "$@"; }
mkgun "$T/b40/gameplay/items/weapons/wpn_t.options" 0.5 50
# Include the three grass worlds that the memory budget expects in the base.
# One instance in each of 2,048 cells puts each above 32 MiB and below its
# known maximum, with only a small positions and normals file in the fixture.
python3 -I - "$here" "$T/b40" <<'PY'
import sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
from test_memory_budget import layer
grass = layer([(x * 16, z * 16) for x in range(64) for z in range(32)])
for name in ("v010b_cs_mp_firestation", "v010b_cs_mp_military_1", "v010b_cs_mp_bath"):
    folder = Path(sys.argv[2]) / "projects" / name / "vegetation"
    folder.mkdir(parents=True)
    (folder / "test.veg").write_bytes(grass)
PY
quiet "$bin" pack --dir "$T/b40" --out "$T/patches/resources.db.patch_40"
printf '{"schema": 2, "movie": "flash_movies/m.swf", "archive": "resources.db.patch_40", "movie_sha256": "%s"}\n' \
    "$(sha256sum <"$T/b40/flash_movies/m.swf" | cut -c1-64)" >"$C/srp-026g/flash/m/movie.json"
echo 1 >"$C/srp-026g/flash/m/src/version"
cat >"$C/srp-026g/scripts/content-edit/content_edit.py" <<'EOF'
import json, os, sys
edits, live, out = sys.argv[1:4]
if edits.endswith(".tsv"):
    sys.exit(print("a stats table: nothing written"))
for e in json.load(open(edits)).get("add_value", []):
    for f in e["files"]:
        os.makedirs(os.path.dirname(os.path.join(out, f)), exist_ok=True)
        open(os.path.join(out, f), "w").write(open(os.path.join(live, f)).read() + e["key"] + "\n")
for e in json.load(open(edits)).get("set", []):
    was = open(os.path.join(live, e["file"])).read()
    if was != e["from"] + "\n":
        sys.exit("%s: %r is not %r" % (e["file"], was, e["from"]))
    os.makedirs(os.path.dirname(os.path.join(out, e["file"])), exist_ok=True)
    open(os.path.join(out, e["file"]), "w").write(e["to"] + "\n")
print("1 files edited, 0 unexpected differences")
EOF
edit_list() { printf '{"set": [{"file": "gameplay/items/%s", "from": "%s", "to": "%s"}]}\n' "$2" "$3" "$4" >"$C/srp-026g/scripts/content-edit/$1"; }
edit_list e1.json a.txt "old item" "new item"
# As flash_tree.py: `graphics` the movie with CODE where the version goes (and the tree's
# placements.tsv, its graphics, after it), `code` the built movie's version put there (a pack's
# lines after it kept).
cat >"$T/build-movie" <<'EOF'
#!/usr/bin/env bash
case $1 in
graphics) { printf 'built %s CODE over %s\n' "${2##*/}" "$(sha256sum <"$3" | cut -c1-64)"; cat "$2/placements.tsv" 2>/dev/null; } >"$4" ;;
code) sed "1s/ CODE / $(head -n 1 "$3" | cut -d' ' -f3) /" "$2" >"$4" ;;
*) printf 'built %s %s over %s\n' "$1" "$(cat "$2/src/version")" "$(sha256sum <"$3" | cut -c1-64)" >"$4" ;;
esac
echo "$1: built"
EOF
cat >"$T/vostok-port" <<'EOF'
#!/usr/bin/env bash
set -e
printf '%s\n' "$*" >"$TEST_DIR/vostok-args"
out='' packs=() replaced=()
while (($#)); do case $1 in --out-dir) out=$2; shift 2 ;; --pack) packs+=("$2"); shift 2 ;; --replace) replaced+=("$2"); shift 2 ;; *) shift ;; esac; done
mkdir -p "$out"
# As vostok-port: each --replace file in the output as given, unless a pack edits it (its edits:
# a path a line, the stand-in's own, appended to).
for r in "${replaced[@]}"; do mkdir -p "$(dirname "$out/${r%%=*}")" && cp "${r#*=}" "$out/${r%%=*}"; done
for p in "${packs[@]}"; do cp -r "$p/files/." "$out/"; done
for p in "${packs[@]}"; do
    # An undeclared movie edit has no --replace to create its folder.
    # Still write it so the check can see and reject the stray file.
    [[ ! -f $p/edits ]] || while read -r path; do
        mkdir -p "$(dirname "$out/$path")"
        echo "edited by ${p##*/}" >>"$out/$path"
    done <"$p/edits"
done
echo "pack patch: done"
EOF
chmod +x "$T/build-movie" "$T/vostok-port"
echo "pack item" >"$T/packs/hat-1/files/gameplay/items/hat.txt"
printf '{"id": "hat", "version": "1"}\n' >"$T/packs/hat-1/pack.json"
hat_sha=$(sha256sum <"$T/packs/hat-1/pack.json" | cut -c1-64)
sha40=$(sha256sum <"$T/patches/resources.db.patch_40" | cut -c1-64)
list_row_of() { printf '%s\t%s\t%s\t%s\n' "${1##*/}" "$(sha256sum <"$1" | cut -c1-64)" "$(stat -c %s "$1")" "$P/${1##*/}"; }
{ grep '^#' "$here/patches.tsv"; list_row_of "$T/patches/resources.db.patch_40"; } >"$T/content-list.tsv"
manifest() { # the rows, `kind name source` a line ('|' for a tab), into $T/content.tsv
    { echo "# a manifest"; printf '%s\n' "$@" | tr '|' '\t' | sed 's/$/\twhat it is/'; } >"$T/content.tsv"
}
manifest "base|resources.db.patch_40|$sha40" "movie|m|-" "edit|e1.json|-"
bc_env=$(changed_env "s|^SKHID_PATCH_LIST=.*|SKHID_PATCH_LIST=$T/content-list.tsv|")
# $bc: the release's build (--full); $bcq: a quick build (--slow); $bc0: the plain command.
cat >"$T/bc0" <<EOF
#!/usr/bin/env bash
SKHID_RELEASE_ENV=$bc_env SKHID_TEST_BUILD_MOVIE=$T/build-movie SKHID_TEST_BUILD_SITE=$T/build-site SKHID_TEST_COMPACTED=\${SKHID_TEST_COMPACTED-} TEST_DIR=$T exec "$here/build-content" "\$@" --tree "$C" --manifest "$T/content.tsv"
EOF
printf '#!/usr/bin/env bash\nexec %q "$@" --slow\n' "$T/bc0" >"$T/bcq"
printf '#!/usr/bin/env bash\nexec %q "$@" --full\n' "$T/bc0" >"$T/bc"
chmod +x "$T/bc" "$T/bcq" "$T/bc0"
expect_refused "build-content: a local build without --slow points to tools/test-patch" \
    "tools/test-patch <setup> <inputs> (a minute); to build the whole content anyway" "$T/bc0" 41 --out "$T/work/c41-plain"
bcq=$T/bcq
bc=$T/bc
site_runs=$(grep -c . "$T/build-site.args" || true)
out=$(cd "$T/work" && "$bc" 41 2>&1) || fail "build-content: $out"
check "build-content: the patch of what differs" test -f "$T/work/content-rev41/resources.db.patch_41"
check "build-content: ... the edit's file, and why" has "$out" "CHANGED   gameplay/items/a.txt: edit e1.json; live in resources.db\$"
check "build-content: ... the movie built from its tree, and why" has "$out" "CHANGED   flash_movies/m.swf: movie m (srp-026g/flash/m); live in resources.db.patch_40"
check "build-content: ... only those two files" test "$(grep -c . "$T/work/content-rev41/files.tsv")" = 2
quiet "$bin" get --db "$T/work/content-rev41/resources.db.patch_41" --out "$T/bc-get" flash_movies/m.swf
check "build-content: ... the movie over the base's original" grep -qx "built m 1 over $(sha256sum <"$T/b40/flash_movies/m.swf" | cut -c1-64)" "$T/bc-get/flash_movies/m.swf"
check "build-content: ... the server data offers the list's patches and the new one at the patches server" \
    has "$("$bin" info "$T/work/content-rev41/server-game-data.db")" "resources.db.patch_41 .* urls $P/resources.db.patch_41"
check "build-content: ... players' files with it are the manifest's" has "$out" "all 2 files the manifest makes are as it makes them"
check "build-content: ... no site pages without --site: said, the tree as it was" bash -c \
    "grep -q 'the site.s pages: not built (--site builds them in --tree, for a preview)' <<<\"\$1\" && test \"\$(grep -c . $T/build-site.args)\" = $site_runs && test ! -e $C/srp-026g/servers/web-server/maps/built-from.tsv" _ "$out"
check "build-content: ... the item tables of its server data, in --out; unchanged: said, the tree's untouched" bash -c \
    "tail -n 1 $T/item-tables.args | grep -qx -- '$T/work/content-rev41/server-game-data.db --dir $T/work/content-rev41/item-tables' && grep -q '  equipment.tsv: unchanged' <<<\"\$1\" && test ! -e $C/srp-026g/docs/data" _ "$out"
check "build-content: ... says what is next" has "$out" "next: release/release.sh --resources $T/work/content-rev41/resources.db.patch_41"
check "build-content: ... how long each step took" has "$out" "^time: the manifest (build_content.py) [0-9.]* s$"
# The cache ($XDG_CACHE_HOME/skhid-release/build-content): the same tree again takes each step's
# result from it, and makes the same files as a build without it (--no-cache).
from_cache='made it: the cache\|composed them: the cache'
out=$("$bc" 41 --out "$T/work/c41c" 2>&1) || fail "build-content, again: $out"
check "build-content: again: the movie and the edit list from the cache" bash -c \
    "grep -q '  movie m: .*made it: the cache' <<<\"\$1\" && grep -q '  edit e1.json: .*made it: the cache' <<<\"\$1\"" _ "$out"
out=$("$bc" 41 --out "$T/work/c41n" --no-cache 2>&1) || fail "build-content --no-cache: $out"
check "build-content --no-cache: every step runs" bash -c "! grep -q '$from_cache' <<<\"\$1\"" _ "$out"
for file in resources.db.patch_41 server-game-data.db files.tsv; do
    check "build-content: the first build, again from the cache and with --no-cache: the same $file" bash -c \
        "cmp -s $T/work/content-rev41/$file $T/work/c41c/$file && cmp -s $T/work/c41c/$file $T/work/c41n/$file"
done
rm -rf "$T/cache/skhid-release/build-content"
out=$("$bc" 41 --out "$T/work/c41d" 2>&1) || fail "build-content, the cache deleted: $out"
check "build-content: the cache deleted: every step runs, the same patch" bash -c \
    "! grep -q '$from_cache' <<<\"\$1\" && cmp -s $T/work/content-rev41/resources.db.patch_41 $T/work/c41d/resources.db.patch_41" _ "$out"
# Without --full, a quick build: the same files, without the check of players' files with the patch
# and the item tables; its folder says so (release.sh refuses it: above). --full leaves no mark.
check "build-content --full: no QUICK-BUILD" test ! -e "$T/work/content-rev41/QUICK-BUILD"
tables_runs=$(grep -c . "$T/item-tables.args")
out=$("$bcq" 41 --out "$T/work/c41q" 2>&1) || fail "build-content (quick): $out"
for file in resources.db.patch_41 server-game-data.db files.tsv; do
    check "build-content (quick): the same $file as --full" cmp -s "$T/work/content-rev41/$file" "$T/work/c41q/$file"
done
check "build-content (quick): ... players' files with it not checked, no item tables, said" bash -c \
    "grep -q 'over players. files: not checked (a quick build; --full checks it)' <<<\"\$1\" && grep -q 'the item tables: not made (a quick build; --full makes them)' <<<\"\$1\" && ! grep -q 'files the manifest makes are as it makes them' <<<\"\$1\" && test ! -e $T/work/c41q/item-tables && test \"\$(grep -c . $T/item-tables.args)\" = $tables_runs" _ "$out"
check "build-content (quick): ... marked QUICK-BUILD, no release.sh next" bash -c \
    "test -s $T/work/c41q/QUICK-BUILD && ! grep -q 'next: release/release.sh' <<<\"\$1\" && grep -q 'release.sh refuses it (QUICK-BUILD): a release builds with --full' <<<\"\$1\"" _ "$out"
expect_refused "build-content: --quick is no option (the plain command is the quick build)" "unknown option --quick" \
    "$bcq" 41 --out "$T/work/c41qq" --quick
expect_refused "build-content never overwrites" "already there" "$bc" 41 --out "$T/work/content-rev41"
# The compacted configs (build_content.py's COMPACTED): the stand-in tree makes none of the real
# list's files, so its builds name none (SKHID_TEST_COMPACTED empty); one no edit list makes stops it.
expect_refused "build-content: a compacted config no edit list makes stops the build" \
    "COMPACTED names 1 file(s) no edit list makes: gameplay/items/none.txt" \
    env SKHID_TEST_COMPACTED=gameplay/items/none.txt "$T/bc" 41 --out "$T/work/c41-compacted"
out=$("$bc" 41 --out "$T/work/c41site" --site 2>&1) || fail "build-content --site: $out"
check "build-content --site: the site's pages in its tree, of the list and the new patch" bash -c \
    "grep -q 'the site.s pages: built from the list.s patches and resources.db.patch_41' <<<\"\$1\" && tail -n 1 $T/build-site.args | grep -qx -- '--tree $C --with $T/work/c41site/resources.db.patch_41' && grep -q 'resources.db.patch_41' $C/srp-026g/servers/web-server/maps/built-from.tsv" _ "$out"
check "build-content --site: ... says how to preview it" has "$out" "a preview of it all: SRP_GAME_DATA=$T/work/c41site/server-game-data.db in $C"
touch "$T/build-site-fails"
expect_refused "build-content --site: the site's build failing: said, with how to run it again" \
    "the site's build failed (its log: .*): build.py: the Maps tab's build failed — the patch and the server data in .*/c41f are made; to run it all again: rm -rf .*/c41f" \
    "$bc" 41 --out "$T/work/c41f" --site
rm "$T/build-site-fails"

# Published: the manifest's world is live, nothing to ship.
cp "$T/work/content-rev41/resources.db.patch_41" "$T/patches/"
list_row_of "$T/patches/resources.db.patch_41" >>"$T/content-list.tsv"
out=$("$bc" 42 --out "$T/work/c42" 2>&1) || fail "build-content after the release: $out"
check "build-content: nothing to ship once it is live" has "$out" "nothing to ship: players have every file as the manifest makes it"
check "build-content: ... no site pages (no --site), no item tables (no new server data)" bash -c \
    "grep -q 'the site.s pages: not built' <<<\"\$1\" && grep -q 'the item tables: as they are (no new server data)' <<<\"\$1\"" _ "$out"
out=$("$bc" 42 --out "$T/work/c42s" --site 2>&1) || fail "build-content --site after the release: $out"
check "build-content --site: nothing to ship: the site's pages of the list alone" bash -c \
    "tail -n 1 $T/build-site.args | grep -qx -- '--tree $C' && grep -q 'the site.s pages: built from the list.s patches (built-from.tsv)' <<<\"\$1\"" _ "$out"
check "build-content: ... every file unchanged, live in the patch that shipped it" \
    bash -c "grep -q 'unchanged gameplay/items/a.txt: edit e1.json; live in resources.db.patch_41' <<<\"\$1\" && test ! -e $T/work/c42/resources.db.patch_42" _ "$out"
expect_refused "build-content: a revision not above the list's" "players have patches up to 41" "$bc" 41 --out "$T/work/c41b"

# A retune of an edit list: its file only; a movie's source: the movie only.
edit_list e1.json a.txt "old item" "newer item"
echo 2 >"$C/srp-026g/flash/m/src/version"
mkdir -p "$T/item-tables" "$C/srp-026g/docs/data"
printf 'item\tdamage\nitem_a\t55\n' >"$T/item-tables/weapons.tsv"
printf 'item\tweight_kg\nitem_b\t1\n' >"$C/srp-026g/docs/data/equipment.tsv"
out=$("$bc" 42 --out "$T/work/c42b" 2>&1) || fail "build-content after a retune: $out"
rm -rf "$T/item-tables"
check "build-content: a changed item table: written in --out, its change said" bash -c \
    "grep -q '  weapons.tsv: 1 change(s)' <<<\"\$1\" && grep -q '    item_a: weight_kg 3 -> 2.5' <<<\"\$1\" && grep -qx \$'item_a\t55' $T/work/c42b/item-tables/weapons.tsv" _ "$out"
check "build-content: ... against the tree's tables (an unchanged one as the tree has it), the tree untouched" bash -c \
    "cmp -s $C/srp-026g/docs/data/equipment.tsv $T/work/c42b/item-tables/equipment.tsv && test ! -e $C/srp-026g/docs/data/weapons.tsv"
rm -rf "$C/srp-026g/docs/data"
check "build-content: a retune and a movie change: both files, nothing else" \
    bash -c "grep -q 'CHANGED   gameplay/items/a.txt: edit e1.json; live in resources.db.patch_41' <<<\"\$1\" && grep -q 'CHANGED   flash_movies/m.swf' <<<\"\$1\" && grep -q 'the next patch: 2 file(s)' <<<\"\$1\"" _ "$out"
edit_list e1.json a.txt "old item" "new item"
echo 1 >"$C/srp-026g/flash/m/src/version"

# A pack composed over the base and the movies.
manifest "base|resources.db.patch_40|$sha40" "movie|m|-" "pack|hat@1|$hat_sha" "edit|e1.json|-"
expect_refused "build-content: a pack needs vostok-port" "SKHID_VOSTOK_PORT must name" "$bc" 42 --out "$T/work/c42c"
out=$(SKHID_VOSTOK_PORT=$T/vostok-port SKHID_PACKS_DIR=$T/packs "$bc" 42 --out "$T/work/c42d" 2>&1) || fail "build-content with a pack: $out"
check "build-content: a pack's new file, and why" has "$out" "NEW       gameplay/items/hat.txt: pack hat@1; not in players' files"
check "build-content: ... over the base patches, a movie no operation edits not given" \
    bash -c "grep -q -- '--base-patch $T/cache/skhid-release/patches/resources.db.patch_40' $T/vostok-args && ! grep -q -- '--replace' $T/vostok-args"
printf '{"id": "hat", "version": "2"}\n' >"$T/packs/hat-1/pack.json"
expect_refused "build-content: a pack whose pack.json is not the row's" "not $hat_sha" \
    env SKHID_VOSTOK_PORT="$T/vostok-port" SKHID_PACKS_DIR="$T/packs" "$bc" 42 --out "$T/work/c42e"
printf '{"id": "hat", "version": "1"}\n' >"$T/packs/hat-1/pack.json"
# The packs' cache: a movie no operation of theirs names is not in its key (vostok-port gives it
# back as it was); one an operation edits is. (The pack.json just written again is new to the cache.)
out=$(SKHID_VOSTOK_PORT=$T/vostok-port SKHID_PACKS_DIR=$T/packs "$bc" 42 --out "$T/work/c42m0" 2>&1) || fail "build-content with a pack: $out"
echo 2 >"$C/srp-026g/flash/m/src/version"
out=$(SKHID_VOSTOK_PORT=$T/vostok-port SKHID_PACKS_DIR=$T/packs "$bc" 42 --out "$T/work/c42m" 2>&1) || fail "build-content, a movie changed: $out"
check "build-content: a movie no pack names changed: the packs from the cache, the new movie" bash -c \
    "grep -q 'composed them: the cache' <<<\"\$1\" && grep -q 'CHANGED   flash_movies/m.swf: movie m (srp-026g/flash/m); live' <<<\"\$1\"" _ "$out"
out=$(SKHID_VOSTOK_PORT=$T/vostok-port SKHID_PACKS_DIR=$T/packs "$bc" 42 --out "$T/work/c42mn" --no-cache 2>&1) || fail "build-content --no-cache, a movie changed: $out"
check "build-content: ... the same patch as without the cache" \
    cmp -s "$T/work/c42m/resources.db.patch_42" "$T/work/c42mn/resources.db.patch_42"
mkdir -p "$T/packs/icons-1/files"
printf '{"id": "icons", "version": "1", "operations": [{"op": "atlas_icons_add", "swf": "flash_movies/m.swf", "symbol": "S", "icons": []}]}\n' \
    >"$T/packs/icons-1/pack.json"
echo flash_movies/m.swf >"$T/packs/icons-1/edits"
icons_row="pack|icons@1|$(sha256sum <"$T/packs/icons-1/pack.json" | cut -c1-64)"
manifest "base|resources.db.patch_40|$sha40" "movie|m|-" "pack|hat@1|$hat_sha" "$icons_row" "edit|e1.json|-"
out=$(SKHID_VOSTOK_PORT=$T/vostok-port SKHID_PACKS_DIR=$T/packs "$bc" 42 --out "$T/work/c42i1" 2>&1) || fail "build-content, a pack editing the movie: $out"
check "build-content: a pack that edits a movie: over the built one, and why" bash -c \
    "grep -q 'flash_movies/m.swf: movie m (srp-026g/flash/m), then pack hat@1, icons@1' <<<\"\$1\"" _ "$out"
check "build-content: ... its graphics given to the pack that edits it" grep -q -- '--replace flash_movies/m.swf=' "$T/vostok-args"
m_sha=$(sha256sum <"$T/b40/flash_movies/m.swf" | cut -c1-64)
quiet "$bin" get --db "$T/work/c42i1/resources.db.patch_42" --out "$T/bc-get-i1" flash_movies/m.swf
check "build-content: ... the movie built from its tree with what the pack drew" \
    test "$(cat "$T/bc-get-i1/flash_movies/m.swf")" = "built m 2 over $m_sha"$'\n'"edited by icons-1"
echo 1 >"$C/srp-026g/flash/m/src/version"
out=$(SKHID_VOSTOK_PORT=$T/vostok-port SKHID_PACKS_DIR=$T/packs "$bc" 42 --out "$T/work/c42i2" 2>&1) || fail "build-content, the edited movie's code changed: $out"
check "build-content: ... its code changed: the packs from the cache (they draw into its graphics)" bash -c \
    "grep -q 'composed them: the cache' <<<\"\$1\"" _ "$out"
quiet "$bin" get --db "$T/work/c42i2/resources.db.patch_42" --out "$T/bc-get-i2" flash_movies/m.swf
check "build-content: ... the new code with what the pack drew" \
    test "$(cat "$T/bc-get-i2/flash_movies/m.swf")" = "built m 1 over $m_sha"$'\n'"edited by icons-1"
echo "# none" >"$C/srp-026g/flash/m/placements.tsv"
out=$(SKHID_VOSTOK_PORT=$T/vostok-port SKHID_PACKS_DIR=$T/packs "$bc" 42 --out "$T/work/c42i4" 2>&1) || fail "build-content, the edited movie's graphics changed: $out"
rm "$C/srp-026g/flash/m/placements.tsv"
check "build-content: ... its graphics changed: the packs composed again" bash -c "! grep -q 'composed them: the cache' <<<\"\$1\"" _ "$out"
printf '{"id": "icons", "version": "1", "operations": [{"op": "add_file", "path": "gameplay/items/icon.txt"}]}\n' >"$T/packs/icons-1/pack.json"
manifest "base|resources.db.patch_40|$sha40" "movie|m|-" "pack|hat@1|$hat_sha" \
    "pack|icons@1|$(sha256sum <"$T/packs/icons-1/pack.json" | cut -c1-64)" "edit|e1.json|-"
expect_refused "build-content: a movie vostok-port changed that no operation names" \
    "vostok-port changed flash_movies/m.swf, which no operation of the packs names" \
    env SKHID_VOSTOK_PORT="$T/vostok-port" SKHID_PACKS_DIR="$T/packs" "$bc" 42 --out "$T/work/c42i3"
rm -r "$T/packs/icons-1"
manifest "base|resources.db.patch_40|$sha40" "movie|m|-" "pack|hat@1|$hat_sha" "edit|e1.json|-"
# --delta-from: over an earlier build, only what the game would see otherwise; the earlier patch's
# files known by its digests.tsv (the patch's sha256, then each file's), or, without one, read.
out=$(SKHID_VOSTOK_PORT=$T/vostok-port SKHID_PACKS_DIR=$T/packs "$bcq" 42 --out "$T/work/d42" 2>&1) || fail "build-content (quick) before a delta: $out"
check "build-content: digests.tsv: the patch's sha256, then each file's" test \
    "$(head -n 1 "$T/work/d42/digests.tsv") $(grep -vc '^#' "$T/work/d42/digests.tsv")" = \
    "# resources.db.patch_42 $(sha256sum <"$T/work/d42/resources.db.patch_42" | cut -c1-64) $(grep -vc '^same' "$T/work/d42/files.tsv")"
echo 3 >"$C/srp-026g/flash/m/src/version"
out=$(SKHID_VOSTOK_PORT=$T/vostok-port SKHID_PACKS_DIR=$T/packs "$bcq" 43 --out "$T/work/d43" --delta-from "$T/work/d42" 2>&1) || fail "build-content --delta-from: $out"
check "build-content --delta-from: the changed movie only" test "$(cut -f1 "$T/work/d43/delta.tsv")" = flash_movies/m.swf
rm "$T/work/d42/digests.tsv"
out=$(SKHID_VOSTOK_PORT=$T/vostok-port SKHID_PACKS_DIR=$T/packs "$bcq" 43 --out "$T/work/d43b" --delta-from "$T/work/d42" --no-cache 2>&1) || fail "build-content --delta-from, no digests.tsv: $out"
check "build-content --delta-from: ... over a folder without digests.tsv, the same patch" \
    cmp -s "$T/work/d43/resources.db.patch_43" "$T/work/d43b/resources.db.patch_43"
echo 1 >"$C/srp-026g/flash/m/src/version"

# A pack that rewrites a base config's vector as an indexed table: the value-
# type check refuses it, naming the file, the path and both types.
mkdir -p "$T/packs/vec-1/files/gameplay/items"
python3 "$T/mkcfg.py" "$T/packs/vec-1/files/gameplay/items/vec.options" table
printf '{"id": "vec", "version": "1"}\n' >"$T/packs/vec-1/pack.json"
manifest "base|resources.db.patch_40|$sha40" "movie|m|-" "pack|vec@1|$(sha256sum <"$T/packs/vec-1/pack.json" | cut -c1-64)" "edit|e1.json|-"
expect_refused "build-content: a pack writing a vector as an indexed table" \
    "gameplay/items/vec.options: /position was float3, now indexed table" \
    env SKHID_VOSTOK_PORT="$T/vostok-port" SKHID_PACKS_DIR="$T/packs" "$bc" 42 --out "$T/work/c42t"
check "build-content: ... and no patch" test ! -e "$T/work/c42t"

gun_pack() { # <version> <damage> <card> [edit rows]: the pack gun@<version> rewriting wpn_t; its manifest
    mkgun "$T/packs/gun-$1/files/gameplay/items/weapons/wpn_t.options" "$2" "$3"
    printf '{"id": "gun", "version": "%s"}\n' "$1" >"$T/packs/gun-$1/pack.json"
    manifest "base|resources.db.patch_40|$sha40" "movie|m|-" "pack|gun@$1|$(sha256sum <"$T/packs/gun-$1/pack.json" | cut -c1-64)" "edit|e1.json|-" "${@:4}"
}
gun_pack 1 0.5 40
expect_refused "build-content: a weapon card that says another number than its config" \
    "gameplay/items/weapons/wpn_t.options: card line 1 says '40', its config '50'" \
    env SKHID_VOSTOK_PORT="$T/vostok-port" SKHID_PACKS_DIR="$T/packs" "$bc" 42 --out "$T/work/c42w"
gun_pack 2 0.4 40
expect_refused "build-content: a weapon's damage players have otherwise, without the next row" \
    "simulation_changes.tsv has no \`next\` row" \
    env SKHID_VOSTOK_PORT="$T/vostok-port" SKHID_PACKS_DIR="$T/packs" "$bc" 42 --out "$T/work/c42x"
mkdir -p "$C/srp-026g/crates/session/src/v026g"
printf '# revision\twhat\nnext\tthe test gun\n' >"$C/srp-026g/crates/session/src/v026g/simulation_changes.tsv"
out=$(SKHID_VOSTOK_PORT=$T/vostok-port SKHID_PACKS_DIR=$T/packs "$bc" 42 --out "$T/work/c42y" 2>&1) ||
    fail "build-content with a retuned gun and the next row: $out"
check "build-content: ... with it, the value said" has "$out" "match value: gameplay/items/weapons/wpn_t.options parameters/bullet_damage"
# The stand-in content_edit.py writes no stats table, so the pack's damage 0.4 stays.
stats=$C/srp-026g/scripts/content-edit/weapon-stats.tsv
mkgun "$stats" 0.5
gun_pack 2 0.4 40 "edit|weapon-stats.tsv|-"
expect_refused "build-content: a weapon config that is not its stats row" \
    "wpn_t.options: damage (parameters/bullet_damage) is 0.4, its row says 0.5" \
    env SKHID_VOSTOK_PORT="$T/vostok-port" SKHID_PACKS_DIR="$T/packs" "$bc" 42 --out "$T/work/c42z"
mkgun "$stats"
expect_refused "build-content: a weapon config without a row" "wpn_t.options: no row in weapon-stats.tsv" \
    env SKHID_VOSTOK_PORT="$T/vostok-port" SKHID_PACKS_DIR="$T/packs" "$bc" 42 --out "$T/work/c42z"
mkgun "$stats" 0.4
out=$(SKHID_VOSTOK_PORT=$T/vostok-port SKHID_PACKS_DIR=$T/packs "$bc" 42 --out "$T/work/c42s2" 2>&1) ||
    fail "build-content with a weapon stats table: $out"
check "build-content: ... each its row, said" has "$out" "weapon-stats: 1 row(s), each its row of weapon-stats.tsv"
rm -r "$C/srp-026g/crates" "$stats"
manifest "base|resources.db.patch_40|$sha40" "movie|m|-" "pack|hat@1|$hat_sha" "edit|e1.json|-"

# An edit list whose `files` is a list of paths (content_edit.py's add_value), not a glob.
printf '{"add_value": [{"files": ["gameplay/items/c.txt"], "table": "", "key": "k", "value": 1}]}\n' \
    >"$C/srp-026g/scripts/content-edit/e2.json"
manifest "base|resources.db.patch_40|$sha40" "movie|m|-" "edit|e1.json|-" "edit|e2.json|-"
out=$("$bc" 42 --out "$T/work/c42v" 2>&1) || fail "build-content with an add_value list: $out"
check "build-content: an add_value list's file, read from the base" \
    has "$out" "CHANGED   gameplay/items/c.txt: edit e2.json; live in resources.db.patch_40"
rm "$C/srp-026g/scripts/content-edit/e2.json"

# Loud: what the manifest cannot account for.
manifest "base|resources.db.patch_40|$sha40" "movie|m|-"
expect_refused "build-content: an edit list without a row" "content-edit/e1.json has no edit row" "$bc" 42 --out "$T/work/c42f"
mv "$C/srp-026g/scripts/content-edit/e1.json" "$T/e1.json"
expect_refused "build-content: a live file no row makes (a row taken out)" \
    "gameplay/items/a.txt: live from resources.db.patch_41, which is no base row, and made by no row" "$bc" 42 --out "$T/work/c42g"
check "build-content: ... and no patch" test ! -e "$T/work/c42g"
mv "$T/e1.json" "$C/srp-026g/scripts/content-edit/e1.json"
edit_list e2.json c.txt "other item" "x"
manifest "base|resources.db.patch_40|$sha40" "movie|m|-" "edit|e1.json|-" "edit|e2.json|-"
expect_refused "build-content: an edit list made for other values" "edit e2.json (content_edit.py) failed" "$bc" 42 --out "$T/work/c42h"
rm "$C/srp-026g/scripts/content-edit/e2.json"
manifest "base|resources.db.patch_40|$(printf '0%.0s' {1..64})" "movie|m|-" "edit|e1.json|-"
expect_refused "build-content: a base row that is not the published patch" "is not on the offered-patch list" "$bc" 42 --out "$T/work/c42i"
manifest "base|resources.db.patch_40|$sha40" "edit|e1.json|-" "movie|m|-"
expect_refused "build-content: the kinds in their order" "a movie row after the edit rows" "$bc" 42 --out "$T/work/c42j"
manifest "movie|m|-" "edit|e1.json|-"
expect_refused "build-content: a movie's original in no base archive" "neither the stock resources.db nor a base row" "$bc" 42 --out "$T/work/c42k"
manifest "base|resources.db.patch_40|$sha40" "edit|e1.json|-"
expect_refused "build-content: a Flash tree without a row" "srp-026g/flash/m has no movie row" "$bc" 42 --out "$T/work/c42l"

# A pack's new version that no longer makes a file its live, earlier version
# added: left as players have it, listed, not packed; unless that version's
# folder does not add it so (what made it?) or has no pack.json.
printf '{"id": "hat", "version": "1", "operations": [{"op": "add_file", "path": "gameplay/items/hat.txt"}]}\n' >"$T/packs/hat-1/pack.json"
mkdir -p "$T/packs/hat-2/files/gameplay/items"
echo "pack scarf" >"$T/packs/hat-2/files/gameplay/items/scarf.txt"
printf '{"id": "hat", "version": "2", "operations": [{"op": "add_file", "path": "gameplay/items/scarf.txt"}]}\n' >"$T/packs/hat-2/pack.json"
pbc=(env SKHID_VOSTOK_PORT="$T/vostok-port" SKHID_PACKS_DIR="$T/packs" "$bc")
manifest "base|resources.db.patch_40|$sha40" "movie|m|-" "pack|hat@1|$(sha256sum <"$T/packs/hat-1/pack.json" | cut -c1-64)" "edit|e1.json|-"
out=$("${pbc[@]}" 42 --out "$T/work/c42p" 2>&1) || fail "build-content with hat@1: $out"
cp "$T/work/c42p/resources.db.patch_42" "$T/patches/"
list_row_of "$T/patches/resources.db.patch_42" >>"$T/content-list.tsv"
manifest "base|resources.db.patch_40|$sha40" "movie|m|-" "pack|hat@2|$(sha256sum <"$T/packs/hat-2/pack.json" | cut -c1-64)" "edit|e1.json|-"
out=$("${pbc[@]}" 43 --out "$T/work/c43" 2>&1) || fail "build-content with hat@2: $out"
check "build-content: a file of a pack's live, earlier version: left, said, not packed" bash -c \
    "grep -q 'left      gameplay/items/hat.txt: pack hat@1; live in resources.db.patch_42' <<<\"\$1\" && grep -q 'NEW       gameplay/items/scarf.txt: pack hat@2' <<<\"\$1\" && grep -q 'the next patch: 1 file(s)' <<<\"\$1\"" _ "$out"
echo "another hat" >"$T/packs/hat-1/files/gameplay/items/hat.txt"
expect_refused "build-content: ... not when the earlier version's folder adds other bytes" \
    "gameplay/items/hat.txt: live from resources.db.patch_42, which is no base row" "${pbc[@]}" 43 --out "$T/work/c43b"
echo "pack item" >"$T/packs/hat-1/files/gameplay/items/hat.txt"
mv "$T/packs/hat-1/pack.json" "$T/hat-1.json"
expect_refused "build-content: ... nor without the earlier version's pack.json" "hat-1, an earlier version, has no pack.json" \
    "${pbc[@]}" 43 --out "$T/work/c43c"
mv "$T/hat-1.json" "$T/packs/hat-1/pack.json"
check "--help is build-content's usage" has "$("$here/build-content" --help)" "usage: release/build-content"

# The value-type check (content_type_check.py), on real binary configs, value
# by value: a vector rewritten as an indexed table is refused in a changed
# file and in a new file (also when only one entry of a list is wrong, and
# where the previous version already mixed types at that path), a colour
# ramp's new key of another type than its keys, an allowlist row lets a new
# key through but never a changed one, and a config walk refuses is reported.
# A list an edit list keys (append_entry's unique_key) is weighed entry by
# key: entries taken out and the rest moved up pass, a real change of a
# same-key entry is refused, and so are an entry without its key or two with one.
python3 - "$here/content_type_check.py" "$here/../srp-026g/scripts/content-edit" "$T/tc.log" <<'EOF'
import importlib.util, struct, sys, zlib
from pathlib import Path
ctc_path, ce_dir, logp = sys.argv[1:4]
sys.path.insert(0, str(Path(ctc_path).parent))
from build_content import TYPE_ALLOWLIST
spec = importlib.util.spec_from_file_location('ctc', ctc_path)
ctc = importlib.util.module_from_spec(spec); spec.loader.exec_module(ctc)
walk = ctc.load_walk(ce_dir)
REC = struct.Struct('<QQIHH')
def build(root, sort=True):  # ('named', [(name, node)]) | ('indexed', [node]) | ('f3', xyz) | ('f', x)
    buf = bytearray(24)
    def children(kids):
        if sort:
            kids = sorted(kids, key=lambda k: zlib.crc32(k[0].encode()) if k[0] else 0)
        while len(buf) % 8: buf.append(0)
        at = len(buf); buf.extend(bytes(24 * len(kids)))
        for i, (name, node) in enumerate(kids): write(at + 24 * i, name, node)
        return at
    def write(at, name, node):
        off = crc = 0
        if name:
            off = len(buf); buf.extend(name.encode() + b'\0'); crc = zlib.crc32(name.encode()) & 0xffffffff
        kind, v = node
        if kind == 'named': REC.pack_into(buf, at, children(v), off, crc, 3, len(v))
        elif kind == 'indexed': REC.pack_into(buf, at, children([(None, n) for n in v]), off, crc, 4, len(v))
        elif kind == 'f3':
            while len(buf) % 8: buf.append(0)
            d = len(buf); buf.extend(struct.pack('<fff', *v)); REC.pack_into(buf, at, d, off, crc, 7, 3)
        elif kind == 'i': REC.pack_into(buf, at, v & 0xffffffff, off, crc, 1, 4)
        elif kind == 's':
            d = len(buf); buf.extend(v.encode() + b'\0'); REC.pack_into(buf, at, d, off, crc, 5, len(v) + 1)
        else: REC.pack_into(buf, at, struct.unpack('<I', struct.pack('<f', v))[0], off, crc, 2, 4)
    write(0, None, root)
    return bytes(buf)
vec, tab = ('f3', (1, 2, 3)), ('indexed', [('f', 1), ('f', 2), ('f', 3)])
lvl = lambda *ps: build(('named', [('objects', ('indexed', [('named', [('position', p)]) for p in ps]))]))
ramp = lambda n, last: build(('named', [('ramp', ('named', [(f'key{i}', vec if i < n - 1 else last) for i in range(n)]))]))
corp = ctc.corpus_with(walk, {'other': lvl(vec, vec)})
cases = [('identity', ctc.violations(walk, lvl(vec), lvl(vec), 'a', corp, {})),
         ('changed_vector_to_table', ctc.violations(walk, lvl(vec), lvl(tab), 'a', corp, {})),
         ('new_file_vector_as_table', ctc.violations(walk, None, lvl(tab), 'b', corp, {})),
         ('new_file_one_of_two', ctc.violations(walk, None, lvl(vec, tab), 'b', corp, {})),
         ('changed_old_mixed', ctc.violations(walk, lvl(vec, tab, vec), lvl(tab, tab, vec), 'c', corp, {})),
         ('ramp_new_key_table', ctc.violations(walk, ramp(3, vec), ramp(4, tab), 'r', {}, {})),
         ('new_file_allowlisted', ctc.violations(walk, None, lvl(tab), 'b', corp, {('b', '/objects[]/position'): 'ok'})),
         ('changed_allowlisted', ctc.violations(walk, lvl(vec), lvl(tab), 'a', corp, {('a', '/objects[]/position'): 'ok'}))]
num = lambda x: build(('named', [('k', ('f', x) if isinstance(x, float) else ('i', x))]))
both = ctc.corpus_with(walk, {'n1': num(1.5), 'n2': num(2)})
reads = []
def counted(data):
    reads.append(data)
    return walk(data)
check_config = ctc.checked_file(counted, lvl(vec), lvl(tab), 'x.options', corp, {})
assert reads == [lvl(tab), lvl(vec)] and len(check_config['types']) == 1
bad = ctc.checked_file(walk, b'old', b'new', 'x.options', corp, {})
assert '(made)' in bad['made'] and '(previous)' in bad['previous'] and not bad['types']
reads.clear()
known, problems = ctc.checked_corpus(counted, {'a.options': lvl(vec), 'b.options': b'bad'})
assert reads == [lvl(vec), b'bad'] and known == corp and len(problems) == 1 and '(base)' in problems[0]
only_first = {('b', '/objects[0]/position', 'float'): 'Only the first object uses a float'}
integer, scalar = ('i', 1), ('f', 1.5)
room = 'projects/lobby_scene/camp_069/client_project'
def room_light(name, value):
    light = ('named', [('game_object_type', ('s', 'light')), ('full_name', ('s', name)),
                       ('shadow_transparency', value)])
    return build(('named', [('client_objects', ('indexed', [light]))]))
def shadow_problems(name, value, project=room):
    stock = ctc.corpus_with(walk, {'stock': room_light('lamp', integer)})
    return ctc.violations(walk, None, room_light(name, value), project, stock, TYPE_ALLOWLIST)
character = 'environment_and_lights/character_lights/point_light(3)'
workbench = 'weapon_workshop/lights/point_light(5)'
assert not shadow_problems(character, ('f', 0.38))
assert not shadow_problems(workbench, ('f', 0.26))
assert shadow_problems('weapon_workshop/lights/point_light(3)', scalar)
assert shadow_problems(character, scalar, 'projects/lobby_scene/chapel/client_project')
assert shadow_problems(workbench, ('s', '0.26'))
integers = ctc.corpus_with(walk, {'other': lvl(integer)})
cases += [('exact_new', ctc.violations(walk, None, lvl(scalar), 'b', integers, only_first)),
          ('exact_sibling', ctc.violations(walk, None, lvl(scalar, scalar), 'b', integers, only_first)),
          ('exact_other_type', ctc.violations(walk, None, lvl(tab), 'b', integers, only_first)),
          ('exact_existing', ctc.violations(walk, lvl(integer), lvl(scalar), 'b', integers, only_first))]
cases += [('number_where_both', ctc.violations(walk, num(2), num(1.5), 'n', both, {})),
          ('number_where_float_only', ctc.violations(walk, num(2), num(1.5), 'n', ctc.corpus_with(walk, {'n1': num(1.5)}), {})),
          ('vector_to_float_where_both', ctc.violations(walk, lvl(vec), lvl(('f', 1.0)), 'a', ctc.corpus_with(walk, {'x': lvl(vec), 'y': lvl(('f', 2.0))}), {}))]
# skills_tree as main's physical-skills (206, 210 taken out) and the medical skills (302 appended,
# an int in a row where 211 has a text) leave it: the entry now at 211's old index is another skill.
skill = lambda i, d: ('named', [('id', ('i', i)), ('ui', ('named', [('descriptions', ('indexed', [d]))]))])
tree = lambda *es: build(('named', [('skills_tree', ('indexed', [skill(i, d) for i, d in es]))]))
txt, zero = ('s', ' +5'), ('i', 0)
keys = ctc.list_keys([{'append_entry': [{'file': 'skills', 'list': 'skills_tree', 'unique_key': 'id'}]}])['skills']
skills_corp = ctc.corpus_with(walk, {'other': tree((1, txt), (2, zero))})
was = tree((206, txt), (210, txt), (211, txt))
cases += [('keyed_reordered_removed', ctc.violations(walk, was, tree((211, txt), (302, zero)), 'skills', skills_corp, {}, keys)),
          ('unkeyed_reordered_removed', ctc.violations(walk, was, tree((211, txt), (302, zero)), 'skills', skills_corp, {})),
          ('keyed_same_key_changed', ctc.violations(walk, was, tree((302, txt), (211, zero)), 'skills', skills_corp, {}, keys)),
          ('keyed_shared_key', ctc.violations(walk, was, tree((211, txt), (211, txt)), 'skills', skills_corp, {}, keys)),
          ('keyed_entry_without_key', ctc.violations(walk, was, build(('named', [('skills_tree', ('indexed', [skill(211, txt), ('named', [('ui', ('named', []))])]))])), 'skills', skills_corp, {}, keys))]
try:
    ctc.list_keys([{'append_entry': [{'file': 'f', 'list': 'l', 'unique_key': 'id'}]},
                   {'append_entry': [{'file': 'f', 'list': 'l', 'unique_key': 'name'}]}])
    two_keys = 'accepted'
except ValueError as error:
    two_keys = 'refused: ' + str(error)
try:
    ctc.parse(walk, build(('named', [('a', vec), ('b', vec)]), sort=False))  # crc32 a > b
    unsorted = 'parsed'
except ctc.NotAConfig as error:
    unsorted = 'refused: ' + str(error)
with open(logp, 'w') as f:
    for name, v in cases:
        f.write('%s\t%d\t%s\n' % (name, len(v), ' | '.join(v)))
    f.write('unsorted\t%s\n' % unsorted)
    f.write('two_keys\t%s\n' % two_keys)
EOF
tc() { grep -P "^$1\t" "$T/tc.log" | cut -f2-; }
check "type check: a file unchanged has no violation" test "$(tc identity | cut -f1)" = 0
check "type check: a vector rewritten as an indexed table in a changed file is refused (the Research bug)" \
    bash -c "grep -P '^changed_vector_to_table\t1\t' '$T/tc.log' | grep -q 'float3, now indexed table'"
check "type check: a new file's vector written as a table, where 0.26g has a vector, is refused" \
    test "$(tc new_file_vector_as_table | cut -f1)" = 1
check "type check: ... also when only one of two entries is a table (no pooling across entries)" \
    bash -c "grep -P '^new_file_one_of_two\t1\t' '$T/tc.log' | grep -q 'objects\[1\]/position'"
check "type check: ... and in a changed file whose previous version already mixed types there" \
    bash -c "grep -P '^changed_old_mixed\t1\t' '$T/tc.log' | grep -q 'objects\[0\]/position was float3'"
check "type check: a colour ramp's new key of another type than the ramp's keys is refused (key#)" \
    test "$(tc ramp_new_key_table | cut -f1)" = 1
check "type check: an allowlisted new key passes" test "$(tc new_file_allowlisted | cut -f1)" = 0
check "type check: an exact new field of the specified type passes" test "$(tc exact_new | cut -f1)" = 0
check "type check: a sibling still has to match the corpus" \
    bash -c "grep -P '^exact_sibling\t1\t' '$T/tc.log' | grep -q 'objects\[1\]/position'"
check "type check: a different type on that field is refused" test "$(tc exact_other_type | cut -f1)" = 1
check "type check: an exact row cannot change an existing field" test "$(tc exact_existing | cut -f1)" = 1
check "type check: ... but an allowlist row never lets a key that exists change its type" \
    test "$(tc changed_allowlisted | cut -f1)" = 1
check "type check: a number may turn float where the base configs have it int and float" test "$(tc number_where_both | cut -f1)" = 0
check "type check: ... but not where they have it only one way" test "$(tc number_where_float_only | cut -f1)" = 1
check "type check: ... and never a vector, even where the base mixes vectors and numbers" test "$(tc vector_to_float_where_both | cut -f1)" = 1
check "type check: a config whose table is not sorted by CRC is refused, not skipped" \
    bash -c "grep -P '^unsorted\trefused: ' '$T/tc.log' | grep -q 'not sorted'"
check "type check: a keyed list's entries taken out and moved up keep their types (known by id, not index)" \
    test "$(tc keyed_reordered_removed | cut -f1)" = 0
check "type check: ... where by index the entry now at 211's old place would be taken for it" \
    bash -c "grep -P '^unkeyed_reordered_removed\t1\t' '$T/tc.log' | grep -q 'skills_tree\[1\]/ui/descriptions\[0\] was string, now int'"
check "type check: ... but a same-id entry whose value changes type is refused, wherever it moved" \
    bash -c "grep -P '^keyed_same_key_changed\t1\t' '$T/tc.log' | grep -q 'skills_tree\[id=211\]/ui/descriptions\[0\] was string, now int'"
check "type check: two entries of a keyed list with one key are refused" \
    bash -c "grep -P '^keyed_shared_key\t1\t' '$T/tc.log' | grep -q 'share id=211'"
check "type check: an entry of a keyed list without its key is refused" \
    bash -c "grep -P '^keyed_entry_without_key\t1\t' '$T/tc.log' | grep -q 'skills_tree\[1\] has no id'"
check "type check: two edit lists keying one list by two keys are refused" \
    bash -c "grep -P '^two_keys\trefused: ' '$T/tc.log' | grep -q 'keyed by id and by name'"

echo
if ((failures)); then
    echo "$failures FAILED"
    exit 1
fi
echo "all passed"
