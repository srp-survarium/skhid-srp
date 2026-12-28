# shellcheck shell=bash
# What the release scripts share. Sourced, never run. How they are used:
# .claude/skills/skhid-release/SKILL.md; their tests: release/test.sh.
set -euo pipefail
shopt -s inherit_errexit

PROG=${0##*/}
# The checkout these scripts are in.
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
DRY_RUN=${DRY_RUN:-0}

# The two files of a release in <target dir>/download.
ZIP_NAME=Survarium-0.26g-srp-files.zip
DATA_NAME=server-game-data.db
# Where a checkout keeps its item tables (srp-item-tables).
# shellcheck disable=SC2034 # used by the scripts that source this
ITEM_TABLES_DIR=srp-026g/docs/data
# The file in the folder of a quick build (build-content --slow: build_content.py --quick), which
# release.sh refuses a patch beside.
# shellcheck disable=SC2034 # used by the scripts that source this
QUICK_MARK=QUICK-BUILD
# The stock 0.26g resources.db (build 2777).
# shellcheck disable=SC2034 # used by the scripts that source this
STOCK_DB_SHA256=c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c
# The players' exe in the ZIP.
ZIP_EXE=game/binaries/x86/survarium_skhid.exe
# The release's Ed25519 key, which signs every revision's torrent
# (release/make-signing-key, srp-026g/docs/notes/torrent-downloads.md): its
# file beside release.env (private/release/, mode 600, never committed, never
# printed), its public key committed as SIGNING_PUB (64 hex digits), which the
# updater is built with. The test environment has its own pair
# (torrent-signing-test.pem, release/signing-test.pub; make-signing-key
# --test): its updater is built with that public key (SKHID_TEST_PUBLIC_KEY),
# so a test torrent is never trusted by a player's updater.
# signing_pub [live|test]: the committed public key's path in a checkout.
signing_pub() {
    case ${1:-live} in
    live) printf '%s\n' release/signing.pub ;;
    test) printf '%s\n' release/signing-test.pub ;;
    *) die "signing_pub: $1" ;;
    esac
}
# shellcheck disable=SC2034 # used by the scripts that source this
SIGNING_PUB=release/signing.pub
# signing_key [live|test]: the private key's file.
signing_key() {
    load_env
    case ${1:-live} in
    live) printf '%s\n' "$(dirname "$RELEASE_ENV")/torrent-signing.pem" ;;
    test) printf '%s\n' "$(dirname "$RELEASE_ENV")/torrent-signing-test.pem" ;;
    *) die "signing_key: $1" ;;
    esac
}
# public_hex <openssl> <private key file>: its public key, 64 hex digits
# (the DER of an Ed25519 public key ends with its 32 bytes, RFC 8410).
public_hex() {
    "$1" pkey -in "$2" -pubout -outform DER | tail -c 32 | od -An -v -tx1 | tr -d ' \n'
}
# The bootstrap (srp-026g/docs/notes/torrent-downloads.md, "Bootstrap"): the
# list of its three files in the form of the offered-patch list (their URLs in
# the order the script tries them after the peers), its torrent and the
# script made of them, all three committed (release/build-bootstrap; more
# URLs: release/add-mirror <name> <url>).
BOOTSTRAP_LIST=release/bootstrap.tsv
BOOTSTRAP_TORRENT=release/bootstrap.torrent
BOOTSTRAP_SCRIPT=srp-026g/servers/web-server/bootstrap/Skhid-get.bat
# shellcheck disable=SC2034 # used by the scripts that source this
BOOTSTRAP_FILES=(game/binaries/x86/7zr.exe game/binaries/x86/skhid_torrent.dll game/binaries/x86/updater_skhid.exe)
# The script again from the torrent and the list (and with <path> <source>
# pairs, the torrent again from those files first).
render_bootstrap() {
    local files=()
    while (($#)); do files+=(--file "$1" "$2"); shift 2; done
    mkdir -p "$ROOT/${BOOTSTRAP_SCRIPT%/*}"
    python -I "$ROOT/release/build_torrent.py" bootstrap --torrent "$ROOT/$BOOTSTRAP_TORRENT" "${files[@]}" \
        --list "$ROOT/$BOOTSTRAP_LIST" --body "$ROOT/release/bootstrap.ps1" --out "$ROOT/$BOOTSTRAP_SCRIPT"
}
# The openssl program: this system's, or nixpkgs'.
openssl_program() {
    if command -v openssl; then return 0; fi
    printf '%s/bin/openssl\n' "$(nix_build nixpkgs#openssl.bin openssl)"
}
# <installable> <name>: its store path, built with an out-link in the scripts'
# cache, so that the garbage collector keeps it.
nix_build() {
    local link=${XDG_CACHE_HOME:-$HOME/.cache}/skhid-release/gc-roots/$2
    mkdir -p "${link%/*}"
    nix build --out-link "$link" --print-out-paths "$1" | head -n 1
}
# The original game's archive (build 2777): its row of release/game.tsv
# (GAME_ROW), offered at /game; client/updater/logic/src/game.rs pins it.
GAME_NAME=survarium-026g.7z
# More URLs of the offered files, in srp's data volume: `<file> <url>` a
# line, offered after the release's (release/add-mirror).
# shellcheck disable=SC2034 # used by the scripts that source this
MIRRORS_FILE=mirrors.tsv
# The image the compose file runs srp26 from.
IMAGE=srp-026g:latest
# From this revision on the exe expects the menus of resources.db.patch_12: a
# release of revision 12 or later that does not offer patch_12 gives players
# stock menus.
MENUS_PATCH=12

die() {
    printf '%s: %s\n' "$PROG" "$*" >&2
    exit 1
}

say() { printf '%s\n' "$*"; }

# `--help`: the comment block at the top of the script, without the `# `.
usage() {
    sed -n '2,/^[^#]/{/^#/{s/^# \{0,1\}//;p}}' "$0"
    exit "${1:-0}"
}

need_cmds() {
    local cmd
    for cmd in "$@"; do
        command -v "$cmd" >/dev/null || die "$cmd is needed and not found"
    done
}

# Loads private/release/release.env of the main checkout (or the file
# SKHID_RELEASE_ENV names), once, and checks the settings given are set. The
# file is the owner's; nothing of it is printed.
RELEASE_ENV=
load_env() {
    if [[ -z $RELEASE_ENV ]]; then
        local env=${SKHID_RELEASE_ENV:-}
        if [[ -z $env ]]; then
            local common
            common=$(git -C "$ROOT" rev-parse --path-format=absolute --git-common-dir) ||
                die "$ROOT is not in a git checkout"
            env=$(dirname "$common")/private/release/release.env
        fi
        [[ -f $env ]] || die "$env is missing: copy .claude/skills/skhid-release/release.env.example there and fill it in"
        # shellcheck disable=SC1090
        . "$env"
        RELEASE_ENV=$env
    fi
    local name
    for name in "$@"; do
        [[ -n ${!name:-} ]] || die "$name is not set in $RELEASE_ENV"
    done
}

# load_env when there is a release.env, else nothing (for the tools that
# may run without one: release/bot-data).
load_env_if_any() {
    local env=${SKHID_RELEASE_ENV:-} common
    if [[ -z $env ]]; then
        common=$(git -C "$ROOT" rev-parse --path-format=absolute --git-common-dir 2>/dev/null) || return 0
        env=$(dirname "$common")/private/release/release.env
    fi
    [[ -f $env ]] || return 0
    load_env
}

# A word quoted for a remote shell.
q() { printf '%q' "$1"; }

sha256_of() { sha256sum <"$1" | cut -d' ' -f1; }

size_of() { stat -L -c %s "$1"; }

# `resources.db.patch_<n>`, n from 1 to 255 as the game writes it (no
# leading zero): the number, or nothing.
patch_number() {
    local name=$1
    [[ $name =~ ^resources\.db\.patch_([1-9][0-9]{0,2})$ ]] || return 1
    ((BASH_REMATCH[1] <= 255)) || return 1
    printf '%s\n' "${BASH_REMATCH[1]}"
}

is_revision() { [[ $1 =~ ^[1-9][0-9]{0,2}$ ]] && (($1 <= 255)); }

# GET <url> into <file>: the HTTP status (000 when there was no answer).
http_get() {
    curl -sS --max-time "${HTTP_TIMEOUT:-600}" -o "$2" -w '%{http_code}' "$1" || true
}

# Whether a new patch also goes to Dropbox (release/dropbox-upload), by
# release.env (load_env first): `on` with the account there (or an access
# token given), `off` with SKHID_DROPBOX=off, said on purpose. Neither: it
# was forgotten, nothing is printed, and upload-patch and release.sh stop
# with DROPBOX_FORGOTTEN: a patch without its Dropbox address leaves the
# players whose providers cut the patches server without the content.
dropbox_setting() {
    if [[ ${SKHID_DROPBOX:-} == off ]]; then
        echo off
    elif [[ -n ${SKHID_DROPBOX_TOKEN:-} ]] ||
        [[ -n ${SKHID_DROPBOX_APP_KEY:-} && -n ${SKHID_DROPBOX_APP_SECRET:-} && -n ${SKHID_DROPBOX_REFRESH_TOKEN:-} ]]; then
        echo on
    fi
}
# shellcheck disable=SC2034 # used by the scripts that source this
DROPBOX_FORGOTTEN="no Dropbox account in release.env: a new patch must go to Dropbox too. Set SKHID_DROPBOX_APP_KEY and SKHID_DROPBOX_APP_SECRET there and run release/dropbox-upload --login (once); or say SKHID_DROPBOX=off there to release without, on purpose"

# The most URLs a patch may have (the players' updater takes up to 8).
MAX_PATCH_URLS=8

# Whether <url> has the form of a patch's URL: http:// or https://, a host
# name or a bare IPv4 address, an optional port, a path; no credentials, no
# #, no space, quote or backslash; at most 1024 bytes. srp-game-data checks
# each with the updater's own rules when the server data is built
# (client/updater/logic/tests/data/patch_urls.txt); this refuses the plain
# mistakes early.
is_patch_url() {
    # Bytes, whatever the locale: printable ASCII only.
    local LC_ALL=C url=$1 form='^https?://[A-Za-z0-9.-]+(:[0-9]{1,5})?/[!-~]+$'
    ((${#url} <= 1024)) && [[ $url =~ $form && $url != *[\\\"#]* ]]
}

# The players' updater follows a patch's redirects, up to 5, to http:// and
# https:// only; so do the checks here.
CURL_AS_UPDATER=(-L --max-redirs 5 --proto "=http,https" --proto-redir "=http,https")

# What release/release.sh, build-server-db and add-mirror found good: one
# `<sha256> <size> <url>` line each URL that gave that patch whole (200,
# not a web page, its size and sha256), kept across runs so that a big
# patch is not downloaded again at every release.
URL_CACHE=${XDG_CACHE_HOME:-$HOME/.cache}/skhid-release/patch-urls.checked

# check_patch_url <url> <sha256> <size> <scratch folder> [full | quick]:
# whether <url> gives the players that file (a patch, or the game's archive
# when <sha256> is GAME_ROW's), as their updater fetches it. Its first
# check is a whole download: 200, not a web page (Content-Type text/html:
# Google Drive's virus-scan or quota page, a sign-in page), the size and
# the sha256; then the line in URL_CACHE. A URL in the cache for that
# sha256 is asked for its first 13 bytes only: 200 or 206, not a web page,
# the whole file's size the row's when the answer says it (a 206's
# Content-Range, a 200's Content-Length: a file replaced since by one of
# another size), the start of a patch (`little-endian`) or of a 7z archive.
# A file replaced by one of the same size and header is seen only by a
# whole download: the players' updater checks the sha256 all the same and
# moves on to the next URL. `full`: the whole download all the same
# (add-mirror); `quick`: its first bytes alone, cached or not (the game's
# 2.9 GB at every release's preflight: release/add-mirror downloads it
# whole once). False, with URL_PROBLEM saying why, otherwise; CHECKED says
# how it was checked (`downloaded`, `as checked before`, `by its first
# bytes`).
URL_PROBLEM='' CHECKED=''
# The start of a patch and of a 7z archive, as od -tx1 writes it; URL_START:
# another (a program's, MZ: the bootstrap's files).
PATCH_START=6c6974746c652d656e6469616e SEVENZIP_START=377abcaf271c URL_START=''
# shellcheck disable=SC2034 # used by the scripts that source this
PROGRAM_START=4d5a
# shellcheck disable=SC2034 # CHECKED: the callers read it
check_patch_url() {
    local url=$1 sha=$2 size=$3 dir=$4 full=${5:-} out head status type total got start=${URL_START:-$PATCH_START}
    # (several at once: release.sh's preflight)
    out=$dir/url-check.$BASHPID head=$dir/url-check.$BASHPID.head
    URL_PROBLEM='' CHECKED=''
    if [[ -n $GAME_ROW && $sha == "$(cut -d' ' -f2 <<<"$GAME_ROW")" ]]; then start=$SEVENZIP_START; fi
    if [[ $full == quick ]] || { [[ -z $full ]] && grep -qxF -- "$sha $size $url" "$URL_CACHE" 2>/dev/null; }; then
        { curl -sS "${CURL_AS_UPDATER[@]}" --max-time 60 -r 0-12 -D "$head" "$url" 2>/dev/null || true; } |
            head -c 13 >"$out"
        # The last answer's (a redirect's head comes first, with its own).
        status=$(awk 'toupper($1) ~ /^HTTP\// { s = $2 } END { print s }' "$head" 2>/dev/null || true)
        type=$(tr -d '\r' <"$head" 2>/dev/null |
            awk 'toupper($1) ~ /^HTTP\// { t = "" } tolower($1) == "content-type:" { t = tolower($2) } END { print t }' || true)
        # The whole file's size, as the last answer says it: a 206's
        # Content-Range (`bytes 0-12/<size>`), a 200's Content-Length;
        # nothing when it does not say.
        total=$(tr -d '\r' <"$head" 2>/dev/null |
            awk -v status="$status" 'toupper($1) ~ /^HTTP\// { r = ""; l = "" }
                tolower($1) == "content-range:" { n = split($0, part, "/"); r = part[n] }
                tolower($1) == "content-length:" { l = $2 }
                END { print (status == 206 ? r : l) }' || true)
        got=$(od -An -v -tx1 <"$out" | tr -d ' \n')
        rm -f "$out" "$head"
        local before=' (it gave the file before)'
        if [[ $full == quick ]]; then before=''; fi
        if [[ $status != 200 && $status != 206 ]]; then
            URL_PROBLEM="$url answers ${status:-nothing} now$before"
        elif [[ $type == text/html* ]]; then
            URL_PROBLEM="$url answers with a web page now$before"
        elif [[ $total =~ ^[0-9]+$ && $total != "$size" ]]; then
            URL_PROBLEM="$url says the file is $total bytes now, not $size$before"
        elif [[ $got != "$start"* ]]; then
            URL_PROBLEM="$url does not start as the file now$before"
        else
            CHECKED='as checked before: its first bytes now'
            if [[ $full == quick ]]; then CHECKED='by its first bytes (status, type, size, start)'; fi
            return 0
        fi
        return 1
    fi
    # Streamed into its sha256, nothing kept (2.9 GB for the game's
    # archive); no limit on the whole, one on a stall (under 10 KB/s for 2
    # minutes). curl says the status, the type and the size on stderr, last.
    local got_sha
    got_sha=$({ curl -sS "${CURL_AS_UPDATER[@]}" --connect-timeout 30 --speed-limit 10240 --speed-time 120 \
        -w '%{stderr}\n%{http_code} %{size_download} %{content_type}\n' "$url" 2>"$out" || true; } | sha256sum | cut -d' ' -f1)
    got=$(tail -n 1 "$out")
    rm -f "$out"
    status=${got%% *} got=${got#* }
    total=${got%% *} type=${got#* }
    type=${type,,}
    if [[ $status != 200 ]]; then
        URL_PROBLEM="$url answers ${status:-nothing}, not 200"
    elif [[ $type == text/html* ]]; then
        URL_PROBLEM="$url answers with a web page ($type), not the file (Google Drive: use https://drive.usercontent.google.com/download?id=<id>&export=download&confirm=t)"
    elif [[ $total != "$size" ]]; then
        URL_PROBLEM="$url gave $total bytes, not $size"
    elif [[ $got_sha != "$sha" ]]; then
        URL_PROBLEM="$url gave sha256 $got_sha, not $sha"
    fi
    [[ -z $URL_PROBLEM ]] || return 1
    CHECKED='downloaded whole'
    remember_url "$sha" "$size" "$url"
}
# <sha256> <size> <url>: the URL gave that file whole (200, its size and
# sha256), written into URL_CACHE: later checks ask it for its first bytes.
remember_url() {
    if ! grep -qxF -- "$1 $2 $3" "$URL_CACHE" 2>/dev/null; then
        { mkdir -p "${URL_CACHE%/*}" && printf '%s %s %s\n' "$1" "$2" "$3" >>"$URL_CACHE"; } 2>/dev/null || true
    fi
}

# Compile each helper in its own checkout. tools/dev keeps the Nix shell
# by its inputs, so a new commit need not evaluate the whole repository.
host_tool() { # <package> <bin>
    say "building $2 (srp-026g, tools/dev) ..." >&2
    (cd "$ROOT/srp-026g" && lower_priority && "$ROOT/tools/dev" cargo build --quiet --release -p "$1" --bin "$2") >&2 ||
        die "$2 did not build"
    printf '%s\n' "$ROOT/srp-026g/target/release/$2"
}

# Our srp-game-data: $SRP_GAME_DATA_BIN, else built from this checkout (at
# nice 10).
game_data_bin() {
    if [[ -n ${SRP_GAME_DATA_BIN:-} ]]; then
        printf '%s\n' "$SRP_GAME_DATA_BIN"
        return
    fi
    host_tool resources-db srp-game-data
}

# Our skhid-compact, the players' updater's own compaction built for this
# PC (client/updater/logic/src/bin/skhid-compact.rs): $SKHID_COMPACT_BIN,
# else built from this checkout (at nice 10).
compact_bin() {
    if [[ -n ${SKHID_COMPACT_BIN:-} ]]; then
        printf '%s\n' "$SKHID_COMPACT_BIN"
        return
    fi
    say "building skhid-compact (client/updater/logic, nix develop) ..." >&2
    (cd "$ROOT" && nice -n 10 nix develop ./srp-026g -c bash -c \
        'cd client/updater/logic && cargo build --quiet --locked --release --bin skhid-compact') >&2 ||
        die "skhid-compact did not build"
    printf '%s\n' "$ROOT/client/updater/target/release/skhid-compact"
}

# Our srp-lobby-tables (the lobby's tables of the game data, made of the files a content build
# makes: what each item can roll, the weapons' second sights; movie.json derived):
# $SRP_LOBBY_TABLES_BIN, else built from this checkout (at nice 10).
lobby_tables_bin() {
    if [[ -n ${SRP_LOBBY_TABLES_BIN:-} ]]; then
        printf '%s\n' "$SRP_LOBBY_TABLES_BIN"
        return
    fi
    host_tool survarium srp-lobby-tables
}

# Our ao-bake (its --check-game: the maps' baked shade): $SRP_AO_BAKE_BIN,
# else built from this checkout.
ao_bake_bin() {
    if [[ -n ${SRP_AO_BAKE_BIN:-} ]]; then
        printf '%s\n' "$SRP_AO_BAKE_BIN"
        return
    fi
    host_tool ao-bake ao-bake
}

# Our srp-check-game-data (what srp checks of its game data at start):
# $SRP_CHECK_GAME_DATA_BIN, else built from this checkout (at nice 10).
check_data_bin() {
    if [[ -n ${SRP_CHECK_GAME_DATA_BIN:-} ]]; then
        printf '%s\n' "$SRP_CHECK_GAME_DATA_BIN"
        return
    fi
    host_tool survarium srp-check-game-data
}

# Our srp-item-tables (the per-release item tables of a server game data
# file, srp-026g/docs/data/: equipment.tsv, weapons.tsv):
# $SRP_ITEM_TABLES_BIN, else built from this checkout (at nice 10).
item_tables_bin() {
    if [[ -n ${SRP_ITEM_TABLES_BIN:-} ]]; then
        printf '%s\n' "$SRP_ITEM_TABLES_BIN"
        return
    fi
    host_tool web-server srp-item-tables
}

# The world check (srp-world-check, the match server's own check of an
# upload, run on recorded worlds): $SRP_WORLD_CHECK_BIN, else built here.
world_check_bin() {
    if [[ -n ${SRP_WORLD_CHECK_BIN:-} ]]; then
        printf '%s\n' "$SRP_WORLD_CHECK_BIN"
        return
    fi
    host_tool match-server srp-world-check
}

# srp-build-maps built from this checkout ($SRP_BUILD_MAPS_BIN names one built
# already), as release/build-bot-maps builds it: prints its path.
build_maps_bin() {
    if [[ -n ${SRP_BUILD_MAPS_BIN:-} ]]; then
        printf '%s\n' "$SRP_BUILD_MAPS_BIN"
        return
    fi
    host_tool match-server srp-build-maps
}

# The final two components of a dump's name are <weather>_<mode>: day_2, or day_ah (Artifact Hunt's).
# Everything before them is the project folder, including version and weather prefixes.
bot_map_project() {
    [[ $1 =~ ^mapdata/([a-z0-9_]+)_([a-z]+_[a-z0-9]+)\.mapdata$ ]] || return 1
    printf '%s/%s\n' "${BASH_REMATCH[1]}" "${BASH_REMATCH[2]}"
}

# The offered maps of the bots' data list (read_bot_data_list): its
# mapdata/*.mapdata rows into OFFERED_FILES, the project of each into
# OFFERED_PROJECTS. Fails, one line a row, where a map file's name does not say
# which map it is: passed over, such a map would be missing from every build
# and check that asks here.
read_offered_maps() {
    local path project bad=0
    OFFERED_FILES=() OFFERED_PROJECTS=()
    for path in "${BD_PATH[@]}"; do
        [[ $path == mapdata/*.mapdata ]] || continue
        if project=$(bot_map_project "$path"); then
            OFFERED_FILES+=("$path") OFFERED_PROJECTS+=("$project")
        else
            say "the bots' data list: $path: its name is no <level>_<weather>_<mode>.mapdata, so which map it is is not known"
            bad=1
        fi
    done
    return "$bad"
}

# The built files (mapdata/built/<name>) the server reads each offered map
# of the bots' data list from (its mapdata/<level>_<weather>.mapdata rows),
# by the keys this checkout's srp-build-maps computes (--files: nothing is
# built; no key reads the server data, which SRP_GAME_DATA=<data> gives for
# the fastest bot's band check, fastest_band_warning, and to hold the
# objectives of the matches against their bots' files, which fails it), checked
# against the list: one line a file the list lacks; fails when there is one. Its log
# (stderr: the game data, the band check, the walk cap) goes to <log>, stdout
# is the names alone.
# <bin> <mapdata folder> <server data> <log>.
bot_maps_built_check() {
    local bin=$1 maps=$2 data=$3 log=$4 project rest names name i listed bad=0
    [[ -f $data ]] || { say "the server data $data: no such file"; return 1; }
    read_offered_maps || return 1
    ((${#OFFERED_PROJECTS[@]})) || return 0
    names=$(SRP_GAME_DATA=$data "$bin" --files "$maps" "${OFFERED_PROJECTS[@]}" 2>"$log") || {
        say "srp-build-maps --files failed: $(tail -n 2 "$log" | tr '\n' ' ')"
        return 1
    }
    while IFS=$'\t' read -r project rest; do
        for name in $rest; do
            listed=0
            for i in "${!BD_PATH[@]}"; do
                if [[ ${BD_PATH[i]} == "mapdata/built/$name" ]]; then listed=1; break; fi
            done
            if ((!listed)); then
                say "$project: mapdata/built/$name is not in the list (its key is this checkout's grid, sight or tactics rules and the map file)"
                bad=1
            fi
        done
    done <<<"$names"
    return "$bad"
}

# The server data's fastest bot against the grids' fixed level, from the log
# of srp-build-maps --files (bot_maps_built_check, pvb_volume_check): a
# WARNING line when it is outside the band (bots/tuning/grid.rs
# FASTEST_LEVEL_BAND). No key moves with it: the built files stay right; the
# grids' fastest-kit flight no longer stands for the fastest bot's speed, and
# a new GRID_FASTEST_LEVEL is a full rebuild. <log>.
fastest_band_warning() {
    local line
    line=$(grep -m1 -o 'WARNING: fastest bot movement level.*OUTSIDE the band[^;]*' "$1" 2>/dev/null) || return 0
    say "WARNING  the server data's ${line#WARNING: }"
}

# [--no-bot-data] The offered maps (the bots' data list's .mapdata rows) whose
# built files the target's volume (RUN_VOLUME_DIR, inspect_target) lacks by
# the keys this checkout's srp-build-maps computes with the server data the
# release ships: the maps Player vs Bots is off on after the swap, as the
# server builds nothing at load (SRP_BOT_MAPS_BUILD_AT_LOAD unset: a map
# without its files is not offered). The keys need each map's .mapdata as the
# volume has it: <maps>/<name>.mapdata (the bots' data folder's) is compared
# with the volume's by sha256 first; a map whose copy is not there or differs
# could not be checked and counts as off. One line a map off (or not
# checked); fails when there is one. <bin> <maps folder> <server data> <log>.
pvb_volume_check() {
    local bin=$1 maps=$2 data=$3 log=$4 project rest name names there file sha i
    local projects files bad=0 readable=() missing=()
    [[ -f $data ]] || { say "the server data $data: no such file"; return 1; }
    read_offered_maps || return 1
    projects=("${OFFERED_PROJECTS[@]}") files=("${OFFERED_FILES[@]}")
    ((${#projects[@]})) || { say "no offered map in release/bot-data.tsv"; return 1; }
    # shellcheck disable=SC2016 # the host's shell expands it
    there=$(on_target "cd $(q "$RUN_VOLUME_DIR") || exit 3; for p in $(printf '%q ' "${files[@]}"); do if test -f \"\$p\"; then echo \"sha \$p \$(nice -n 19 sha256sum < \"\$p\" | cut -d' ' -f1)\"; fi; done; ls -1 mapdata/built 2>/dev/null | sed 's/^/built /'" 2>/dev/null) || {
        say "the $TARGET volume ($RUN_VOLUME_DIR) could not be read"
        return 1
    }
    for i in "${!files[@]}"; do
        file=$maps/${files[i]#mapdata/}
        sha=$(grep -m1 -- "^sha ${files[i]} " <<<"$there" || true)
        sha=${sha##* }
        if [[ -z $sha ]]; then
            say "${projects[i]}: OFF after the swap: the volume has no ${files[i]} (or it could not be read)"
            bad=1
        elif [[ ! -f $file || $(sha256_of "$file") != "$sha" ]]; then
            say "${projects[i]}: NOT CHECKED, count it OFF: $file is not the volume's ${files[i]} (its keys need the map file the server reads)"
            bad=1
        else
            readable+=("${projects[i]}")
        fi
    done
    ((${#readable[@]})) || return 1
    names=$(SRP_GAME_DATA=$data "$bin" --files "$maps" "${readable[@]}" 2>"$log") || {
        say "srp-build-maps --files failed: $(tail -n 2 "$log" | tr '\n' ' ')"
        return 1
    }
    while IFS=$'\t' read -r project rest; do
        missing=()
        for name in $rest; do
            grep -qxF -- "built $name" <<<"$there" || missing+=("mapdata/built/$name")
        done
        if ((${#missing[@]})); then
            say "$project: OFF after the swap: the volume lacks ${missing[*]} (this release's keys: its grid, sight and tactics rules and the map file)"
            bad=1
        fi
    done <<<"$names"
    return "$bad"
}

# The server's image (srp-026g/Dockerfile) built here from <src>, main's
# srp-026g source, into <out>: a zstd docker-archive tagged $IMAGE, which
# the host's `docker load` takes, so the live host (one core, the running
# matches) compiles nothing. Rootless podman and skopeo from nixpkgs, at
# nice 10; their settings (Docker Hub for the Dockerfile's short names, any
# image accepted, as Docker does) in a folder of their own beside <out>,
# none of this machine's. The Dockerfile's cache mounts (cargo's registry
# and target) are kept in ~/.cache/skhid-release/podman/buildah-cache-<uid>
# (podman puts them under $TMPDIR, else /var/tmp, where systemd-tmpfiles
# deletes every file unread for 30 days: on 2026-12-03 a crate's module
# that no build had needed was gone, and cargo, which trusts an unpacked
# crate, stopped on it); a cache still in /var/tmp is moved there once.
# $SKHID_BUILD_IMAGE_BIN: run as <it> <src> <out> instead.
build_image() {
    local src=$1 out=$2 conf status=0 keep old
    if [[ -n ${SKHID_BUILD_IMAGE_BIN:-} ]]; then
        "$SKHID_BUILD_IMAGE_BIN" "$src" "$out"
        return
    fi
    keep=${XDG_CACHE_HOME:-$HOME/.cache}/skhid-release/podman
    old=/var/tmp/buildah-cache-$(id -u)
    mkdir -p "$keep"
    if [[ ! -e $keep/${old##*/} && -d $old ]]; then mv "$old" "$keep/" || true; fi
    conf=$(mktemp -d "${out%/*}/image.XXXXXX")
    printf '{"default":[{"type":"insecureAcceptAnything"}]}\n' >"$conf/policy.json"
    printf 'unqualified-search-registries = ["docker.io"]\n' >"$conf/registries.conf"
    # shellcheck disable=SC2016
    nice -n 10 nix shell nixpkgs#podman nixpkgs#skopeo nixpkgs#zstd -c bash -euo pipefail -c '
        conf=$1 src=$2 out=$3 image=$4 keep=$5 name=localhost/srp-026g-release:${conf##*.}
        export CONTAINERS_REGISTRIES_CONF=$conf/registries.conf
        TMPDIR=$keep podman build --signature-policy "$conf/policy.json" -t "$name" "$src"
        skopeo --policy "$conf/policy.json" copy -q "containers-storage:$name" "docker-archive:$conf/image.tar:$image"
        podman rmi "$name" >/dev/null
        zstd -T0 -q -f "$conf/image.tar" -o "$out"
    ' _ "$conf" "$src" "$out" "$IMAGE" "$keep" || status=$?
    rm -rf "$conf"
    return "$status"
}

# The building steps (build-patch, build-server-db, build-zip) run at nice
# 10, with every child. Set it on this shell, including inside host_tool's
# subshell. Adding another 10 there would push the compiler to nice 19.
lower_priority() { renice -n 10 -p "$BASHPID" >/dev/null 2>&1 || true; }

# python3, or nixpkgs' when the system has none.
python() {
    if command -v python3 >/dev/null; then
        python3 "$@"
    else
        nix shell nixpkgs#python3 -c python3 "$@"
    fi
}

# Runs a script of the checkout <src>'s srp-026g/client-patches
# (make_client_026g.py, patch_026g.py, ...) with the arguments after
# <src> <profile>, in that checkout's dev shell: its python3, gcc, ld and NASM
# 2.16 the exe's arena is linked with (link_026g.py). Nothing of this
# machine's PATH is needed but nix.
# A release builds the arena's Rust from source (SRP_ARENA_CACHE=off): what
# local builds keep of it (link_026g.py's cache) is not what players get.
client_patches_python() {
    local src=$1 profile=$2
    shift 2
    (cd "$src/srp-026g/client-patches" && SRP_ARENA_CACHE=off nix develop "$profile" -c python3 "$@")
}

# The exe patches' self-test (srp-026g/client-patches/selftest_026g.py) of
# the checkout <src> on the original exe <exe>, its output into <log> (-:
# this output, as release.sh's background part has it), its
# builds into <scratch>: its Linux part (imagehlp's checksum and the
# certificate's read, test_windows, are Windows' own), in that checkout's
# dev shell with nixpkgs' Python unicorn, at nice 10: nothing of this
# machine's PATH is needed but nix. Fails when a check fails. For
# release/test.sh: $SKHID_SELFTEST_BIN <src> <exe> instead.
run_selftest() {
    local src=$1 exe=$2 log=$3 scratch=$4
    if [[ $log != - ]]; then
        run_selftest "$src" "$exe" - "$scratch" >"$log" 2>&1
        return
    fi
    if [[ -n ${SKHID_SELFTEST_BIN:-} ]]; then
        "$SKHID_SELFTEST_BIN" "$src" "$exe" 2>&1
        return
    fi
    # shellcheck disable=SC2016 # the dev shell's bash expands them
    (cd "$src/srp-026g/client-patches" && SRP_026G_SCRATCH=$scratch nice -n 10 nix develop "$src/srp-026g" -c bash -c '
        py=$(python3 -c "import sys; print(f\"python{sys.version_info.major}.{sys.version_info.minor}\")")
        unicorn=$(nix build --no-link --print-out-paths --inputs-from "$1" nixpkgs#python3Packages.unicorn | head -n 1)
        PYTHONPATH=$unicorn/lib/$py/site-packages exec python3 -u -c \
            "import selftest_026g as st; st.test_windows = lambda *a, **k: None; st.main()" "$2"' - "$src/srp-026g" "$exe") 2>&1
}

# `<sha256> <name>` of every file entry of a ZIP, in name order. (Python's
# zipfile, not unzip: an unzip may be sandboxed to its working folder.)
zip_hashes() {
    python -I -c '
import hashlib, sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as z:
    for info in sorted(z.infolist(), key=lambda i: i.filename):
        if not info.is_dir():
            print(hashlib.sha256(z.read(info)).hexdigest(), info.filename)
' "$1"
}

# One entry of a ZIP into a file; fails when the ZIP has none.
zip_extract() {
    python -I -c '
import sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as z, open(sys.argv[3], "wb") as out:
    out.write(z.read(sys.argv[2]))
' "$1" "$2" "$3" 2>/dev/null
}

# The patch revision of a players' survarium_skhid.exe: the byte of
# `mov byte [esp+27h],<revision>` that patch_026g.py writes at REVISION_VA
# 0x380862 (.text: VA 0x11000 at file 0x400), or `unknown`.
exe_revision() {
    local at=$((0x380862 - 0x11000 + 0x400)) bytes=''
    if [[ -f $1 ]]; then bytes=$(od -An -tx1 -v -j "$at" -N 6 "$1" | tr -d ' \n'); fi
    if [[ $bytes =~ ^c6442427([0-9a-f]{2})90$ ]]; then
        printf '%d\n' "0x${BASH_REMATCH[1]}"
    else
        printf 'unknown\n'
    fi
}

# The revision of the exe in a ZIP (<scratch> holds it), or `unknown`.
zip_revision() {
    if zip_extract "$1" "$ZIP_EXE" "$2"; then exe_revision "$2"; else printf 'unknown\n'; fi
}

# The SHA-256 of an exe's arena: the bytes of its `.srpx` (the arena's code),
# the int3 to the page its `.srpxd` begins on and that section's bytes (the
# arena's data and state; patch_026g.py's add_arena), what link_026g.py and
# the self-test print of the arena they link. An exe whose arena has no data
# has no `.srpxd`. Fails when the exe has no `.srpx`.
exe_arena_sha256() {
    python -I -c '
import hashlib, struct, sys
data = open(sys.argv[1], "rb").read()
pe = struct.unpack_from("<I", data, 0x3C)[0]
count, optional = struct.unpack_from("<H", data, pe + 6)[0], struct.unpack_from("<H", data, pe + 20)[0]
found = {}
for at in range(pe + 24 + optional, pe + 24 + optional + 40 * count, 40):
    name, size, rva, _, raw = struct.unpack_from("<8sIIII", data, at)
    found[name.rstrip(b"\0")] = (rva, data[raw:raw + size])
if b".srpx" not in found:
    sys.exit(f"{sys.argv[1]}: no .srpx")
rva, arena = found[b".srpx"]
if b".srpxd" in found:
    data_rva, body = found[b".srpxd"]
    if data_rva < rva + len(arena):
        sys.exit(f"{sys.argv[1]}: .srpxd is not after .srpx")
    arena += b"\xCC" * (data_rva - rva - len(arena)) + body
print(hashlib.sha256(arena).hexdigest())
' "$1"
}

# The patches a players' survarium_skhid.exe requires at its start (patch 49,
# srp-026g/client-patches/README.md): the n of each bit set in the 32-byte
# bitmap right after the patches' mount's "Cannot open" text, which is in the
# exe once (patch_026g.py's required_patches_of reads it the same way), as
# `<n> <n> ...`, in order; an empty line when it requires none. Fails when the
# text is not there once: an exe from before patch 49, or not one of ours.
exe_required_patches() {
    python -I -c '
import sys
text = b"Cannot open resources.db.patch_%u (error %u). Please run the Skhid launcher again.\0"
data = open(sys.argv[1], "rb").read()
at = data.find(text)
if at < 0 or data.find(text, at + 1) >= 0:
    sys.exit(f"{sys.argv[1]}: no list of required patches (an exe from before patch 49?)")
bitmap = data[at + len(text):at + len(text) + 32]
print(" ".join(str(n) for n in range(8 * len(bitmap)) if bitmap[n >> 3] >> (n & 7) & 1))
' "$1"
}

# The numbers of LIST's patches (read_patch_list first), as patch_026g.py's
# --required-patches= takes them: `12,14,17`; nothing for an empty list.
list_numbers() {
    local name _ out=''
    while read -r name _; do
        if [[ -n $name ]]; then out+=${out:+,}$(patch_number "$name"); fi
    done <<<"$LIST"
    printf '%s\n' "$out"
}

# The ZIP's exe requires exactly the patches OFFERED names (check_release_files
# or the like first): a game of this release stops at its start without one
# of the patches its server offers (patch 49), and requires none the server
# does not offer. <scratch> is a folder for the exe.
check_exe_requires() {
    local zip=$1 scratch=$2 want got
    want=$(sed -n 's/^patch_\([0-9]*\) .*/\1/p' <<<"$OFFERED" | sort -n | paste -sd' ')
    zip_extract "$zip" "$ZIP_EXE" "$scratch/exe" || die "$zip has no $ZIP_EXE"
    got=$(exe_required_patches "$scratch/exe") || die "$zip: its exe holds no list of required patches (built before patch 49?)"
    [[ $got == "$want" ]] ||
        die "$zip: its exe requires the patches ${got:-(none)}, the server data offers ${want:-(none)}: a ZIP is built for its list (release/build-zip --patches)"
}

# GET <site>/download (the players' ZIP) into <file>; dies unless 200.
fetch_site_zip() {
    local url=${1%/}/download status
    status=$(curl -sSL --max-time 600 -o "$2" -w '%{http_code}' "$url" || true)
    [[ $status == 200 ]] || die "GET $url answered $status, not 200"
}

# `REVISION = <n>` of patch_026g.py at <commit> of the checkout <repo>.
revision_at() {
    git -C "$1" show "$2:srp-026g/client-patches/patch_026g.py" 2>/dev/null |
        sed -n 's/^REVISION = \([0-9][0-9]*\)$/\1/p'
}

# What a release ships of the checkout $REPO, as the preflight, the record and release/plan say it.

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
release_tag() { printf '026g-rev%s' "$1"; }
record_branch() { printf 'release/record-rev%s' "$1"; }
# The changes of what a match computes, by revision (a PR adds `next`).
# shellcheck disable=SC2034 # used by the scripts that source this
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
# The merged PRs of main from the last release's tag (before the first tag:
# from the last change of REVISION on main) to <commit>, oldest first: one
# `#<n> <title>` a line, the record PRs left out; with paths, those that touch
# one. SHIPPED_SINCE: that start.
SHIPPED_SINCE=''
# shellcheck disable=SC2154 # rev: the release's revision, the script's own
shipped_prs() { # <commit> [<path>...]
    local commit=$1 sha name n best=0
    shift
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
    git -C "$REPO" log --first-parent --format='%P%x1f%s%x1f%b%x1e' "${SHIPPED_SINCE:+$SHIPPED_SINCE..}$commit" -- "$@" |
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

# What a release needs on this machine, for its preflight and release/plan: each names what is wrong
# with `problem`, what is right with `okay` (the script's own).
free_mb() { df -Pk "$1" | awk 'NR == 2 { print int($4 / 1024) }'; }
# The original game ($SKHID_GAME, $SKHID_STOCK_DB).
check_originals() {
    local launcher launcher_sha launcher_want stock stock_want=${SKHID_TEST_STOCK_SHA256:-$STOCK_DB_SHA256}
    # The original 0.26g launcher, which the players' one is built from.
    launcher_want=${SKHID_TEST_LAUNCHER_SHA256:-$(sed -n 's/^EXE_SHA256 = "\([0-9a-f]*\)"$/\1/p' "$ROOT/srp-026g/client-patches/launcher/patch_launcher_026g.py")}
    launcher=$SKHID_GAME/binaries/x86/survarium_launcher.exe
    [[ -f $launcher ]] || launcher=$SKHID_GAME/game/binaries/x86/survarium_launcher.exe
    if [[ ! -d $SKHID_GAME ]]; then
        problem "SKHID_GAME: $SKHID_GAME is not a folder (the original 0.26g install)"
    elif [[ ! -f $launcher ]]; then
        problem "SKHID_GAME: no binaries/x86/survarium_launcher.exe in $SKHID_GAME or its game folder (make_client_026g.py builds the players' launcher from it)"
    elif launcher_sha=$(sha256_of "$launcher"); [[ $launcher_sha != "$launcher_want" ]]; then
        problem "SKHID_GAME: $launcher has sha256 $launcher_sha, not the original 0.26g launcher's ($launcher_want)"
    else
        okay "SKHID_GAME: $SKHID_GAME, with the original launcher"
    fi
    if [[ -f $SKHID_STOCK_DB ]]; then
        stock=$(cached_sha256 "$SKHID_STOCK_DB")
        if [[ $stock == "$stock_want" ]]; then okay "SKHID_STOCK_DB: the stock resources.db (sha256 ${stock_want:0:12}…)"; else problem "SKHID_STOCK_DB: $SKHID_STOCK_DB has sha256 $stock, not the stock 0.26g one ($stock_want)"; fi
    else
        problem "SKHID_STOCK_DB: $SKHID_STOCK_DB: no such file (the stock 0.26g resources.db)"
    fi
}
# The torrent's signing key (build-torrent signs every torrent with it; its
# public key in the commit to build: below), into signing_hex.
check_signing_key() { # <live | test> <file>
    signing_hex=''
    if [[ -f $2 && $(stat -c %a "$2") == 600 ]]; then
        okay "the signing key: there, mode 600"
        signing_hex=$(public_hex "$(openssl_program)" "$2" 2>/dev/null) || signing_hex=''
        [[ $signing_hex =~ ^[0-9a-f]{64}$ ]] || { problem "the signing key $2: openssl reads no Ed25519 key in it"; signing_hex=''; }
    else
        problem "the signing key $2: missing or not mode 600 (release/make-signing-key$([[ $1 == test ]] && printf ' --test'), once)"
    fi
}
# Who makes the record: a git user, and gh signed in.
check_recorder() {
    if ! git -C "$REPO" var GIT_COMMITTER_IDENT >/dev/null 2>&1; then
        problem "git in $REPO has no user.name and user.email: the record's tag and commit are made as the git user (git config user.name/user.email)"
    fi
    if ! command -v gh >/dev/null; then
        problem "gh is not installed here: the record of a release is a PR it opens and merges"
    elif ! (cd "$REPO" && gh auth status) >/dev/null 2>&1; then
        problem "gh is not signed in (gh auth status): the record of a release is a PR it opens and merges"
    else
        okay "gh is signed in (the record's PR)"
    fi
}

# Asks before a write: shows where and the command; anything but y or yes is
# no. Reads the terminal (else stdin, as `yes | ...` would give).
# SKHID_RELEASE_GO_AHEAD=1 (release/release.sh sets it for the scripts it
# runs, after its own y/N) shows the command and goes ahead.
confirm() {
    local where=$1 command=$2
    if [[ ${SKHID_RELEASE_GO_AHEAD:-} == 1 ]]; then
        printf '\n%s, running (go-ahead given to release.sh):\n  %s\n' "$where" "$command" >&2
        return 0
    fi
    printf '\n%s, about to run:\n  %s\n' "$where" "$command" >&2
    ask_yes ""
}

# y/N from the terminal, else stdin; true only for y or yes. [seconds]: no
# answer in that time is a no.
ask_yes() {
    local answer='' timeout=()
    if [[ -n ${1:-} ]]; then timeout=(-t "$1"); fi
    if { exec 3</dev/tty; } 2>/dev/null; then
        read -r "${timeout[@]}" -p "Go ahead? [y/N] " answer <&3 || answer=''
        exec 3<&-
    else
        printf 'Go ahead? [y/N] ' >&2
        read -r "${timeout[@]}" answer || answer=''
        printf '%s\n' "$answer" >&2
    fi
    [[ $answer == y || $answer == yes ]]
}

# The patches server a release publishes to and offers from, set by
# use_patches:
#   live  $SKHID_PATCHES_SSH, $SKHID_PATCHES_DIR, $SKHID_PATCHES_URL; the
#         list release/patches.tsv ($SKHID_PATCH_LIST names another);
#   test  $SKHID_TEST_PATCHES_SSH, $SKHID_TEST_PATCHES_DIR,
#         $SKHID_TEST_PATCHES_URL, all three set and none of it the
#         production folder or URL; the list release/patches-test.tsv
#         ($SKHID_TEST_PATCH_LIST names another).
PATCHES_SSH='' PATCHES_DIR='' PATCHES_URL='' PATCH_LIST='' PATCHES_LABEL='' GAME_LIST='' BASE_LIST=''
use_patches() {
    # The game's archive, the same for both ($SKHID_GAME_LIST names another).
    GAME_LIST=${SKHID_GAME_LIST:-$ROOT/release/game.tsv}
    case $1 in
    live)
        load_env SKHID_PATCHES_SSH SKHID_PATCHES_DIR SKHID_PATCHES_URL
        PATCHES_SSH=$SKHID_PATCHES_SSH PATCHES_DIR=${SKHID_PATCHES_DIR%/} PATCHES_URL=${SKHID_PATCHES_URL%/}
        PATCH_LIST=${SKHID_PATCH_LIST:-$ROOT/release/patches.tsv}
        BASE_LIST=${SKHID_BASE_LIST:-$ROOT/release/base.tsv}
        PATCHES_LABEL="the patches server ($PATCHES_SSH)"
        ;;
    test)
        load_env SKHID_TEST_PATCHES_SSH SKHID_TEST_PATCHES_DIR SKHID_TEST_PATCHES_URL
        PATCHES_SSH=$SKHID_TEST_PATCHES_SSH PATCHES_DIR=${SKHID_TEST_PATCHES_DIR%/} PATCHES_URL=${SKHID_TEST_PATCHES_URL%/}
        if [[ $PATCHES_URL == "${SKHID_PATCHES_URL%/}" ]]; then
            die "SKHID_TEST_PATCHES_URL is the production patches URL: the test environment's patches go to a folder and URL of their own"
        fi
        if [[ $PATCHES_SSH == "${SKHID_PATCHES_SSH:-}" && $PATCHES_DIR == "${SKHID_PATCHES_DIR%/}" ]]; then
            die "SKHID_TEST_PATCHES_DIR is the production patches folder: the test environment's patches go to a folder and URL of their own"
        fi
        PATCH_LIST=${SKHID_TEST_PATCH_LIST:-$ROOT/release/patches-test.tsv}
        BASE_LIST=${SKHID_TEST_BASE_LIST:-$ROOT/release/base-test.tsv}
        PATCHES_LABEL="the TEST patches server ($PATCHES_SSH, $PATCHES_DIR)"
        ;;
    *) die "use_patches: $1" ;;
    esac
}

# One command on the patches server (use_patches first); its stdin is $2
# (an upload) or nothing.
# shellcheck disable=SC2029 # expanded here on purpose: the command is built quoted
on_patches() { ssh "$PATCHES_SSH" "$1" <"${2:-/dev/null}"; }

# The offered-patch list (use_patches first), a committed file: one patch a
# line, `<name> <sha256> <size> <urls>` with tabs between, in revision order;
# `#` starts a comment. <urls> is the patch's URLs, one space apart, in the
# order the players' updater tries them (Google Drive's, Dropbox's, the
# patches server's, archive.org's: the owner's rule; the patches server's
# among them, always), 1 to 8, none twice. The server data is built of exactly these
# and /patches offers exactly these; a file on the patches server that is
# not in it is offered to no one. And release/game.tsv ($GAME_LIST), the
# row of the game's archive in the same form ($GAME_NAME, any host first):
# offered at /game, built into the updater and Skhid-without-updater.bat; a
# list without a row (or no such file) names none. Checks every row; sets
# LIST (the patches' rows, spaces between), LIST_TOP (the highest revision
# in it, 0 for none) and GAME_ROW (the game's row so, or nothing).
LIST='' LIST_TOP=0 GAME_ROW=''
read_patch_list() {
    local line name sha size url extra n=0 number rows=() list
    [[ -f $PATCH_LIST ]] || die "$PATCH_LIST: no such file (the offered-patch list)"
    LIST_TOP=0 GAME_ROW=''
    for list in "$PATCH_LIST" "$GAME_LIST"; do
        [[ -f $list ]] || continue
        n=0
        while IFS= read -r line || [[ -n $line ]]; do
            n=$((n + 1))
            line=${line%$'\r'}
            [[ -n $line && $line != '#'* ]] || continue
            IFS=$'\t' read -r name sha size url extra <<<"$line"
            [[ -n $url && -z $extra ]] || die "$list:$n: not <name> <sha256> <size> <urls> with tabs between"
            if [[ $list == "$GAME_LIST" ]]; then
                [[ $name == "$GAME_NAME" && -z $GAME_ROW ]] || die "$list:$n: one row, of $GAME_NAME"
            else
                number=$(patch_number "$name") || die "$list:$n: $name is not resources.db.patch_<n>"
                ((number > LIST_TOP)) || die "$list:$n: $name is not above the row before it (revision order, each patch once)"
            fi
            check_row "$list:$n" "$sha" "$size" "$url"
            if [[ $list == "$GAME_LIST" ]]; then
                GAME_ROW="$name $sha $size $url"
            else
                [[ " $url " == *" $PATCHES_URL/$name "* ]] || die "$list:$n: no URL is $PATCHES_URL/$name (the list of another patches server?)"
                LIST_TOP=$number
                rows+=("$name $sha $size $url")
            fi
        done <"$list"
    done
    LIST=''
    if ((${#rows[@]})); then LIST=$(printf '%s\n' "${rows[@]}"); fi
    read_base_list
    if [[ -n $BASE_ROW && -n $LIST ]]; then
        read -r name _ <<<"$LIST"
        (($(patch_number "$name") > BASE_REV)) ||
            die "$PATCH_LIST: $name is not above the base of $BASE_LIST (revision $BASE_REV): the patches offered go over the base"
    fi
}

# The base (use_patches first; read_patch_list reads it): one archive that
# players' games mount as their resources.db, in the place of the game's
# own db and every patch up to a revision (release/build-base makes it of
# them, the players' updater too: client/updater/README.md, "The base").
# $BASE_LIST (release/base.tsv; the test environment's: base-test.tsv) is
# its record, a committed file; no such file: no base, the game's own
# resources.db. Tabs between, `#` starts a comment:
#   resources.db.base_<n>  <sha256>  <size>  <urls>   the base: it holds the
#       patches up to revision n; its URLs as a patch's (the patches
#       server's among them)
#   resources.db           <sha256>  <size>           the db it is made of
#       (the game's own: players have it, it has no URL)
#   resources.db.patch_<m> <sha256>  <size>  <urls>   and each patch over
#       it, in revision order, m up to n: the rows release/patches.tsv had;
#       `-` for <urls>: a retired patch, no longer offered (a folder that
#       lacks it downloads the base whole: client/updater/README.md)
#   leave-out              <rule>                     last, what the base
#       leaves out of them although they have it (content.tsv's drop rows
#       when it was made: a path, or a folder with its `/`), a row each
# The patches of release/patches.tsv go over the base: every one above n.
# Sets BASE_ROW (the base's row, spaces between; nothing: no base),
# BASE_REV (n), BASE_DB (`resources.db <sha256> <size>`), BASE_FROM (the
# patches' rows, as LIST; a retired one without URLs) and BASE_LEAVE (the
# leave-out rules, a line each).
BASE_ROW='' BASE_REV=0 BASE_DB='' BASE_FROM='' BASE_LEAVE=''
read_base_list() {
    local line name sha size url extra n=0 number top=0 rows=() leave=()
    BASE_ROW='' BASE_REV=0 BASE_DB='' BASE_FROM='' BASE_LEAVE=''
    [[ -f $BASE_LIST ]] || return 0
    while IFS= read -r line || [[ -n $line ]]; do
        n=$((n + 1))
        line=${line%$'\r'}
        [[ -n $line && $line != '#'* ]] || continue
        IFS=$'\t' read -r name sha size url extra <<<"$line"
        if [[ $name == leave-out ]]; then
            [[ -n $BASE_DB && ${#rows[@]} -gt 0 && -n $sha && -z $size ]] ||
                die "$BASE_LIST:$n: a leave-out row is \`leave-out <rule>\`, after the patches' rows"
            leave+=("$sha")
            continue
        fi
        ((${#leave[@]} == 0)) || die "$BASE_LIST:$n: the leave-out rows come last"
        if [[ -n $BASE_DB && $url == - && -z $extra ]]; then
            number=$(patch_number "$name") || die "$BASE_LIST:$n: $name is not resources.db.patch_<n>"
            [[ $sha =~ ^[0-9a-f]{64}$ && $size =~ ^[1-9][0-9]*$ ]] || die "$BASE_LIST:$n: not <name> <sha256> <size> -"
            ((number > top && number <= BASE_REV)) ||
                die "$BASE_LIST:$n: $name is not above the row before it, or is above the base's revision $BASE_REV"
            top=$number
            rows+=("$name $sha $size")
            continue
        fi
        if [[ -n $BASE_ROW && -z $BASE_DB ]]; then
            [[ $name == resources.db && $sha =~ ^[0-9a-f]{64}$ && $size =~ ^[1-9][0-9]*$ && -z $url ]] ||
                die "$BASE_LIST:$n: the second row is the db the base is made of: resources.db <sha256> <size>"
            BASE_DB="$name $sha $size"
            continue
        fi
        [[ -n $url && -z $extra ]] || die "$BASE_LIST:$n: not <name> <sha256> <size> <urls> with tabs between"
        check_row "$BASE_LIST:$n" "$sha" "$size" "$url"
        [[ " $url " == *" $PATCHES_URL/$name "* ]] || die "$BASE_LIST:$n: no URL is $PATCHES_URL/$name (the list of another patches server?)"
        if [[ -z $BASE_ROW ]]; then
            number=${name#resources.db.base_}
            if [[ $number == "$name" ]] || ! is_revision "$number"; then
                die "$BASE_LIST:$n: the first row is the base: resources.db.base_<n>, n the last revision it holds"
            fi
            BASE_REV=$number BASE_ROW="$name $sha $size $url"
        else
            number=$(patch_number "$name") || die "$BASE_LIST:$n: $name is not resources.db.patch_<n>"
            ((number > top && number <= BASE_REV)) ||
                die "$BASE_LIST:$n: $name is not above the row before it, or is above the base's revision $BASE_REV"
            top=$number
            rows+=("$name $sha $size $url")
        fi
    done <"$BASE_LIST"
    [[ -n $BASE_ROW ]] || die "$BASE_LIST: no row (no base: no such file)"
    if [[ -z $BASE_DB ]] || ((${#rows[@]} == 0)); then
        die "$BASE_LIST: a base names the db and the patches it is made of"
    fi
    BASE_FROM=$(printf '%s\n' "${rows[@]}")
    if ((${#leave[@]})); then BASE_LEAVE=$(printf '%s\n' "${leave[@]}"); fi
}

# What the players' game mounts as its resources.db, on this PC: the base
# in the patch cache (cache_base first), or without one the stock db
# ($SKHID_STOCK_DB). The server's game data and the release's torrent are
# made of it.
players_db() {
    if [[ -n $BASE_ROW ]]; then printf '%s\n' "$PATCH_CACHE/${BASE_ROW%% *}"; else printf '%s\n' "$SKHID_STOCK_DB"; fi
}

# Every patch players have, whatever holds it: the base's (BASE_FROM) and
# the offered ones (LIST), as LIST. Laid over the stock db they show what
# the base with the offered patches shows (release/build-base checked the
# base against them file by file), so what reads players' files by patch
# (release/build-content, release/build-site) reads these.
all_patches() { printf '%s' "$BASE_FROM${BASE_FROM:+${LIST:+$'\n'}}$LIST"; }

# players_list <file>: all_patches written as a list's file (tabs between),
# for what reads a list (build_content.py, the site's builds); prints the
# file to read: $PATCH_LIST itself without a base.
players_list() {
    if [[ -z $BASE_ROW ]]; then
        printf '%s\n' "$PATCH_LIST"
        return
    fi
    {
        printf '%s\n' "$(all_patches)" | sed 's/ /\t/;s/ /\t/;s/ /\t/'
        # shellcheck disable=SC2001 # a prefix on every line of a many-line value: ${//} has no per-line anchor
        if [[ -n $BASE_LEAVE ]]; then sed 's/^/leave-out\t/' <<<"$BASE_LEAVE"; fi
    } >"$1"
    printf '%s\n' "$1"
}

# updater_skhid.base, the file of the players' ZIP that names the base and
# what it is made of (client/updater/logic/src/base.rs has the form):
# nothing without a base.
base_file_text() {
    [[ -n $BASE_ROW ]] || return 0
    local size
    read -r _ _ size <<<"$BASE_DB"
    printf 'skhid-base 2\nrevision %s\nfrom %s\n' "$BASE_REV" "$size"
    jq -cn --arg row "$BASE_ROW" '$row | split(" ") | {sha256: .[1], size: (.[2] | tonumber), urls: .[3:]}'
    patches_json "$(LIST=$BASE_FROM offered_of_list "")"
    sizes_json "$BASE_FROM"
    # shellcheck disable=SC2001 # a prefix on every line of a many-line value: ${//} has no per-line anchor
    if [[ -n $BASE_LEAVE ]]; then sed 's/^/leave-out /' <<<"$BASE_LEAVE"; fi
}

# /patch-sizes of rows (as LIST's), as JSON: each patch's sha256 and size.
sizes_json() {
    jq -cnS --arg list "$1" '$list | split("\n") | map(select(length > 0) | split(" ")
        | {key: (.[0] | ltrimstr("resources.db.")), value: {sha256: .[1], size: (.[2] | tonumber)}}) | from_entries'
}

# A row's sha256, size and URLs (one space apart, 1 to 8, each one the
# updater takes, none twice); dies saying <where> otherwise.
check_row() {
    local where=$1 sha=$2 size=$3 url=$4 urls=() seen=' ' u
    [[ $sha =~ ^[0-9a-f]{64}$ ]] || die "$where: $sha is not a sha256"
    [[ $size =~ ^[1-9][0-9]*$ ]] || die "$where: $size is not a size in bytes"
    [[ $url != *'  '* && $url != ' '* && $url != *' ' ]] || die "$where: the URLs are one space apart"
    read -r -a urls <<<"$url"
    ((${#urls[@]} <= MAX_PATCH_URLS)) || die "$where: ${#urls[@]} URLs; the players' updater takes at most $MAX_PATCH_URLS"
    for u in "${urls[@]}"; do
        is_patch_url "$u" || die "$where: $u is not a URL the players' updater takes"
        [[ $seen != *" $u "* ]] || die "$where: $u is there twice"
        seen+="$u "
    done
}

# The /patches (of LIST) and /game (of GAME_ROW; nothing without one) the
# release's srp offers before any mirror, as JSON: what release/build-zip
# builds into the updater (SKHID_BUILTIN_PATCHES, SKHID_BUILTIN_GAME).
list_patches_json() { patches_json "$(offered_of_list "")"; }
list_game_json() {
    [[ -n $GAME_ROW ]] || return 0
    jq -cn --arg row "$GAME_ROW" '$row | split(" ") | {sha256: .[1], size: (.[2] | tonumber), urls: .[3:]}'
}

# The levels' surface data (srp-026g/docs/notes/baked-ao.md, 2), which release/check-bakes reads.
# shellcheck disable=SC2034 # used by the scripts that source this
SURFACE_DATA=${SRP_SURFACE_DATA:-${XDG_CACHE_HOME:-$HOME/.cache}/skhid-release/surfaces}
# Every patch of LIST (read_patch_list first) in ~/.cache/skhid-release/patches/
# ($XDG_CACHE_HOME), each checked by its size and sha256 there (cached_sha256), else
# downloaded there from the patches server (200, the row's size and
# sha256), never from a mirror's quota. Sets PATCH_CACHE to that folder.
PATCH_CACHE=${XDG_CACHE_HOME:-$HOME/.cache}/skhid-release/patches
cache_patches() { cache_rows "$LIST" "$PATCH_LIST"; }
# The base in the cache so (players_db names it); nothing without one.
cache_base() { cache_rows "$BASE_ROW" "$BASE_LIST"; }
# The patches the base is made of (all_patches: with cache_patches, every
# patch players have); nothing without one.
cache_base_patches() { cache_rows "$BASE_FROM" "$BASE_LIST"; }
# Whether the cache has that file of a row.
in_cache() { # <name> <sha256> <size>
    local file=$PATCH_CACHE/$1
    [[ -f $file && $(size_of "$file") == "$3" && $(cached_sha256 "$file") == "$2" ]]
}
# cache_rows <rows> <their list's file>: each file of the rows (as LIST's).
cache_rows() {
    local name sha size urls file url status part list=$2
    mkdir -p "$PATCH_CACHE"
    while read -r name sha size urls; do
        [[ -n $name ]] || continue
        file=$PATCH_CACHE/$name
        if in_cache "$name" "$sha" "$size"; then
            say "$name: in the cache"
            continue
        fi
        url=$PATCHES_URL/$name
        # A part of its own: build-server-db and build-torrent run at once
        # (release.sh).
        part=$file.part.$BASHPID
        say "$name: downloading $url ($size bytes)"
        status=$(http_get "$url" "$part")
        [[ $status == 200 ]] || { rm -f "$part"; die "GET $url answered $status, not 200 (in $list)"; }
        [[ $(size_of "$part") == "$size" && $(sha256_of "$part") == "$sha" ]] ||
            { rm -f "$part"; die "GET $url did not give the $size bytes of sha256 $sha that $list names"; }
        mv "$part" "$file"
    done <<<"$1"
}

# check_file_urls <name> <sha256> <size> <urls> <scratch> <how> [<needed URL>]:
# every URL of a file's row, as check_patch_url checks it (<how>: '' or
# quick). One that fails is a WARNING line: the players' updater moves on
# to the next. False, with URL_PROBLEM saying why, when <needed URL> fails
# (a patch's on the patches server: the release builds the server data from
# it) or no URL gives the file. URLS_GOOD: how many gave it.
# URLS_CHECKED_LOG: a file each URL that gave it is added to, as
# `<sha256> <size> <url>` (release.sh's preflight); URLS_CHECKED_BEFORE: such
# a file of this run, whose URLs are not asked again (build-server-db
# --urls-checked: release.sh's step 2, minutes after its preflight).
URLS_GOOD=0 URLS_CHECKED_LOG='' URLS_CHECKED_BEFORE=''
check_file_urls() {
    local name=$1 sha=$2 size=$3 urls=$4 dir=$5 how=$6 needed=${7:-} url last=''
    local -a each
    read -r -a each <<<"$urls"
    URLS_GOOD=0
    for url in "${each[@]}"; do
        if [[ -n $URLS_CHECKED_BEFORE ]] && grep -qxF -- "$sha $size $url" "$URLS_CHECKED_BEFORE" 2>/dev/null; then
            URLS_GOOD=$((URLS_GOOD + 1))
            say "  ok       $name at $url: checked by this release's preflight"
        elif check_patch_url "$url" "$sha" "$size" "$dir" "$how"; then
            URLS_GOOD=$((URLS_GOOD + 1))
            say "  ok       $name at $url: $CHECKED"
            if [[ -n $URLS_CHECKED_LOG ]]; then printf '%s %s %s\n' "$sha" "$size" "$url" >>"$URLS_CHECKED_LOG"; fi
        elif [[ $url == "$needed" ]]; then
            return 1
        else
            say "  WARNING  $name: $URL_PROBLEM (players move on to its next URL; put it right, or take it out of the row)"
            last=$URL_PROBLEM
        fi
    done
    ((URLS_GOOD)) || { URL_PROBLEM="none of its URLs gives it (the last: $last)"; return 1; }
}

# The sha256 of a big file $1 (the stock db, a patch of the cache), hashed once
# and then cached by its size, time (to the nanosecond), inode and path
# (~/.cache/skhid-release/file-sha256s): a write to it is hashed anew.
cached_sha256() {
    local cache key stock
    cache=${XDG_CACHE_HOME:-$HOME/.cache}/skhid-release/file-sha256s
    key="$(stat -L -c '%s %.9Y %i' "$1") $(readlink -f "$1")"
    stock=$(grep -F -- "$key " "$cache" 2>/dev/null | tail -n 1 || true)
    stock=${stock##* }
    if [[ -z $stock ]]; then
        say "  ...      sha256 of $1 ($(size_of "$1") bytes; once, then cached by size and time)" >&2
        stock=$(sha256_of "$1")
        { mkdir -p "${cache%/*}" && printf '%s %s\n' "$key" "$stock" >>"$cache"; } 2>/dev/null || true
    fi
    printf '%s\n' "$stock"
}

# The row of <name> in LIST, or nothing.
list_row() { grep -m1 -- "^$1 " <<<"$LIST" || true; }

# What /patches offers for LIST [+ one more row]: `patch_<n> <sha256>
# <urls>` lines (the URLs one space apart), as check_release_files reads
# them from server data.
offered_of_list() {
    local name sha _ url
    while read -r name sha _ url; do
        if [[ -n $name ]]; then printf '%s %s %s\n' "${name#resources.db.}" "$sha" "$url"; fi
    done <<<"$LIST${1:+$'\n'$1}"
}

# The site's pages made from the game (the Maps tab, the calculator), for
# release.sh and build-site alike: what a page's built-from.tsv names
# (built_from <file>), and what it must name (site_wants [<patch file>]:
# all_patches and that file, not listed yet, and what the base leaves out
# of them: a base that retires a map is other game data of the same
# patches), as `<name> <sha256>` and `leave-out <rule>` lines in one order
# (sorted), so the two compare equal whatever order each is in.
built_from() { grep -v '^#' "$1" | tr '\t' ' ' | grep . | LC_ALL=C sort -V || true; }
site_wants() {
    { cut -d' ' -f1,2 <<<"$(all_patches)"; if [[ -n ${1:-} ]]; then printf '%s %s\n' "${1##*/}" "$(sha256_of "$1")"; fi
        if [[ -n $BASE_LEAVE ]]; then printf 'leave-out %s\n' "${BASE_LEAVE//$'\n'/$'\nleave-out '}"; fi; } |
        grep . | LC_ALL=C sort -V || true
}

# Where a release goes, set by use_target:
#   live  $SKHID_LIVE through $SKHID_JUMP (which holds its key), in
#         $SKHID_LIVE_DIR, its site $SKHID_SITE;
#   test  the test environment: $SKHID_TEST (through $SKHID_TEST_VIA when that
#         is set), in $SKHID_TEST_DIR, its site $SKHID_TEST_SITE, its compose
#         command $SKHID_TEST_COMPOSE (default: project srptest).
TARGET='' TARGET_SSH='' TARGET_VIA='' TARGET_DIR='' TARGET_SITE='' TARGET_COMPOSE='' TARGET_LABEL='' D=''
use_target() {
    case $1 in
    live)
        load_env SKHID_JUMP SKHID_LIVE SKHID_LIVE_DIR SKHID_SITE
        TARGET=live TARGET_SSH=$SKHID_LIVE TARGET_VIA=$SKHID_JUMP TARGET_DIR=$SKHID_LIVE_DIR
        TARGET_SITE=${SKHID_SITE%/} TARGET_COMPOSE='docker compose'
        TARGET_LABEL="On the live host ($SKHID_LIVE through $SKHID_JUMP)"
        ;;
    test)
        load_env SKHID_JUMP SKHID_TEST SKHID_TEST_DIR SKHID_TEST_SITE
        TARGET=test TARGET_SSH=$SKHID_TEST TARGET_VIA=${SKHID_TEST_VIA:-} TARGET_DIR=$SKHID_TEST_DIR
        TARGET_SITE=${SKHID_TEST_SITE%/}
        TARGET_COMPOSE=${SKHID_TEST_COMPOSE:-docker compose -p srptest}
        TARGET_LABEL="On the test environment ($SKHID_TEST${TARGET_VIA:+ through $TARGET_VIA})"
        ;;
    *) die "use_target: $1" ;;
    esac
    D=$(q "$TARGET_DIR")
}

# The command the first ssh runs: through the jump host, one more ssh.
target_command() {
    if [[ -n $TARGET_VIA ]]; then printf 'ssh %s %s' "$(q "$TARGET_SSH")" "$(q "$1")"; else printf '%s' "$1"; fi
}
# One command on the target; its stdin is $2 (an upload) or nothing.
# shellcheck disable=SC2029
on_target() { ssh "${TARGET_VIA:-$TARGET_SSH}" "$(target_command "$1")" <"${2:-/dev/null}"; }

# A write: printed only with DRY_RUN=1; else asked for, then run; a no
# stops the script. <where> is `live` (the target) or `patches`; [file] is
# sent as the command's stdin (an upload).
write_on() {
    local where=$1 command=$2 file=${3:-} label shown
    case $where in
    live) label=$TARGET_LABEL ;;
    patches) label="On $PATCHES_LABEL" ;;
    *) die "write_on: $where" ;;
    esac
    shown=$command${file:+ < $file}
    if ((DRY_RUN)); then
        printf '[dry run] %s:\n  %s\n' "$label" "$shown"
        return 0
    fi
    confirm "$label" "$shown" || die "stopped: not confirmed (nothing more was done)"
    case $where in
    live) on_target "$command" "$file" || die "failed on the $TARGET host: $command" ;;
    patches) on_patches "$command" "$file" || die "failed on $PATCHES_LABEL: $command" ;;
    esac
}

# A read on the target: printed with DRY_RUN=1 (then it prints nothing
# else), else run.
read_live() {
    if ((DRY_RUN)); then
        printf '[dry run] read on the %s host:\n  %s\n' "$TARGET" "$1" >&2
        return 0
    fi
    on_target "$1"
}

# One release at a time to a target, whoever runs it: a lock folder on the
# jump host ($SKHID_RELEASE_LOCK, default skhid-release-<target>.lock in its
# home), made with mkdir (atomic), holding who took it. lock_owner prints who
# holds it (nothing: free); lock_take dies when it is held; lock_drop frees
# the one this run took.
LOCK_HELD=0
lock_path() { printf '%s' "${SKHID_RELEASE_LOCK:-skhid-release-$TARGET.lock}"; }
# shellcheck disable=SC2029
lock_owner() {
    local L
    L=$(q "$(lock_path)")
    ssh "$SKHID_JUMP" "if test -e $L; then cat $L/owner 2>/dev/null || echo 'someone (no owner file)'; fi" </dev/null
}
# shellcheck disable=SC2029
lock_take() {
    local L owner
    L=$(q "$(lock_path)")
    owner="$(id -un)@${HOSTNAME:-$(uname -n)}, pid $$, since $(date -u '+%Y-%m-%d %H:%M UTC'): $PROG to the $TARGET server"
    if ssh "$SKHID_JUMP" "mkdir $L 2>/dev/null && printf '%s\n' $(q "$owner") > $L/owner" </dev/null; then
        LOCK_HELD=1
        return 0
    fi
    die "another release to the $TARGET server holds the lock on the jump host: $(lock_owner || echo unknown). If that run is gone (its terminal closed, its PC off), free it: ssh $SKHID_JUMP rm -r $(lock_path)"
}
# shellcheck disable=SC2029
lock_drop() {
    if ((LOCK_HELD)); then
        if ssh "$SKHID_JUMP" "rm -rf $(q "$(lock_path)")" </dev/null; then
            LOCK_HELD=0
        else
            say "the release lock was NOT freed: ssh $SKHID_JUMP rm -r $(lock_path)"
        fi
    fi
}

# Checks a release's two files here, before anything goes anywhere: the
# ZIP's exe says patch revision <n>, the server data reads (srp-game-data
# info), offers no patch above <n>, and offers patch_12 (the menus) from
# revision 12 on. Sets ZIP_SHA ZIP_SIZE DATA_SHA, EXE_SHA (the sha256 of
# the ZIP's game exe, the file its players run), OFFERED (`patch_<n>
# <sha256> <urls>` lines), OFFERED_GAME (the game's archive the data names,
# as GAME_ROW is, or nothing), EXPECTED (/patches as JSON) and
# EXPECTED_GAME (/game as JSON, or nothing). <scratch> is a folder for the
# exe.
check_release_files() {
    local zip=$1 data=$2 revision=$3 scratch=$4 got bin info key
    got=$(zip_revision "$zip" "$scratch/exe")
    [[ $got == "$revision" ]] || die "$zip: its exe says patch revision $got, not $revision"
    bin=$(game_data_bin)
    info=$("$bin" info "$data") || die "$data: srp-game-data info refused it"
    OFFERED=$(offered_in "$info")
    OFFERED_GAME=$(offered_game_in "$info")
    while read -r key _; do
        [[ -n $key ]] || continue
        ((${key#patch_} <= revision)) || die "$data offers $key, above revision $revision"
    done <<<"$OFFERED"
    # The base: the db the data was made of (`resources.db.base_<n> ...`,
    # the first archive srp-game-data info names), and the one the ZIP's
    # updater makes resources.db (updater_skhid.base): the same, or none in
    # either. A ZIP for another db than its server's is refused here.
    local data_base zip_base=''
    data_base=$(sed -n 's/^  resources\.db\.base_\([0-9]*\) [0-9]* bytes sha256 \([0-9a-f]*\).*/\1 \2/p' <<<"$info" | head -n 1)
    if zip_extract "$zip" game/binaries/x86/updater_skhid.base "$scratch/base" 2>/dev/null; then
        zip_base="$(sed -n 's/^revision //p' "$scratch/base") $(sed -n '4p' "$scratch/base" | jq -r '.sha256')"
    fi
    [[ $zip_base == "$data_base" ]] ||
        die "$zip names the base ${zip_base:-(none)}, $data is made of ${data_base:-the stock db}: a ZIP is built for its server data's db (release/base.tsv)"
    if ((revision >= MENUS_PATCH && ${data_base%% *} + 0 < MENUS_PATCH)) && ! grep -q "^patch_$MENUS_PATCH " <<<"$OFFERED"; then
        die "$data does not offer patch_$MENUS_PATCH (the menus): a game of revision $revision would show the stock menus"
    fi
    # shellcheck disable=SC2034 # the callers use them
    ZIP_SHA=$(sha256_of "$zip") ZIP_SIZE=$(size_of "$zip") DATA_SHA=$(sha256_of "$data")
    EXE_SHA=$(sha256_of "$scratch/exe")
    EXPECTED=$(patches_json "$OFFERED")
    EXPECTED_GAME=''
    if [[ -n $OFFERED_GAME ]]; then EXPECTED_GAME=$(GAME_ROW=$OFFERED_GAME list_game_json | jq -cS .); fi
}

# The game's archive `srp-game-data info` says data names, as GAME_ROW is
# (`<name> <sha256> <size> <urls>`), or nothing.
offered_game_in() {
    sed -n 's/^  game \([^ ]*\) \([0-9]*\) bytes sha256 \([0-9a-f]*\) urls \(.*\)$/\1 \3 \2 \4/p' <<<"$1"
}

# The patches `srp-game-data info` (or build, or check) says data offers:
# `patch_<n> <sha256> <urls>` lines.
offered_in() {
    sed -n 's/^  resources\.db\.\(patch_[0-9]*\) [0-9]* bytes sha256 \([0-9a-f]*\) urls \(.*\)$/\1 \2 \3/p' <<<"$1"
}

# /patches as JSON (keys sorted; each patch's URLs in their order) of
# `patch_<n> <sha256> <urls>` lines, as srp writes it.
patches_json() {
    jq -cnS --arg list "$1" '$list | split("\n") | map(select(length > 0) | split(" ")
        | {key: .[0], value: {sha256: .[1], urls: (.[2:] | map(select(length > 0)))}}) | from_entries'
}

# What /patches will offer, one line each (or `nothing ({})`).
say_offered() {
    local line
    while read -r line; do
        if [[ -n $line ]]; then say "  $line"; fi
    done <<<"$OFFERED"
    if [[ -z $OFFERED ]]; then say "  nothing ({})"; fi
}

# /patches of the target now, as JSON with sorted keys, or nothing.
served_patches() {
    local file status
    file=$(mktemp)
    status=$(HTTP_TIMEOUT=20 http_get "$TARGET_SITE/patches${BASE_ROW:+?base=$BASE_REV}" "$file")
    if [[ $status == 200 ]]; then jq -cS . "$file" 2>/dev/null || true; fi
    rm -f "$file"
}

# Every release keeps a folder of its own on the target:
# $TARGET_DIR/release-rev<n>-<UTC YYYYMMDD-HHMM>[-<label>] (REL; REL_DIR, the
# path quoted for the remote shell). In it:
#   state            staging, swapping, released, stopped (before the swap),
#                    rolled-back or rollback-refused
#   release.log      what the run printed (no secret is ever printed)
#   Survarium-0.26g-srp-files.zip, server-game-data.db
#                    the new files, staged here (sha256 checked, mode 644);
#                    the swap hard-links each into download/ and renames it
#                    over the old one (same file system: atomic)
#   new.sha old.sha  sha256sum of the new files; of download/'s before
#   old-Survarium-0.26g-srp-files.zip, old-server-game-data.db
#                    download/'s files before the swap (hard links)
#   srp-<unix>.db    srp.db as it was before the release: the copy the new
#                    srp made at its start (srp-db.name names it)
#   image.old image.new  the image ID that ran before the swap, and after
#   min.old          SRP_MIN_PATCH_REVISION before (`none`: no line)
#   released-exe.old the SRP_RELEASED_EXE_SHA256 line of .env before (empty:
#                    no line)
#   changed.txt      the server source files that changed, the ZIP's changed
#                    entries (release.sh)
#   src.tar image.tar.zst old-src.tgz  with server code: main's source and
#                    its image (built here, loaded on the host, then
#                    removed), the tree's files before
#   rollback.sh rollback.env  release/host-rollback.sh and what it puts back
REL='' REL_DIR='' BEFORE_TAG='' STAGED=0
release_folder() { # <revision> <stamp> [label]
    REL=release-rev$1-$2${3:+-$3}
    REL_DIR=$D/$REL
    BEFORE_TAG=srp-026g:before-rev$1-$2${3:+-$3}
}

# The folder made (never one that is there), state staging.
stage_begin() {
    write_on live "cd $D && mkdir $REL && echo staging > $REL/state"
    ((DRY_RUN)) || STAGED=1
}

# Uploads <file> as <name> into the release folder: <name>.part, its sha256
# checked there, chmod 644, renamed; its line added to new.sha.
stage_upload() {
    local file=$1 name=$2 sha=$3 there
    write_on live "cat > $REL_DIR/$name.part" "$file"
    if ((!DRY_RUN)); then
        there=$(on_target "sha256sum < $REL_DIR/$name.part")
        [[ ${there%% *} == "$sha" ]] || die "$REL/$name.part has sha256 ${there%% *} on the host, not $sha"
    else
        say "[dry run] then: sha256sum < $REL_DIR/$name.part must be $sha"
    fi
    write_on live "cd $REL_DIR && chmod 644 $name.part && mv $name.part $name && sha256sum $name >> new.sha"
    ((DRY_RUN)) || say "$REL/$name: sha256 $sha, as here"
}

# Uploads <file> into the release folder as it is (the server's source and
# image: the swap reads them there), its sha256 checked there.
stage_file() {
    local file=$1 there
    write_on live "cat > $REL_DIR/${file##*/}" "$file"
    ((!DRY_RUN)) || return 0
    there=$(on_target "sha256sum < $REL_DIR/${file##*/}")
    [[ ${there%% *} == "$(sha256_of "$file")" ]] || die "$REL/${file##*/} has sha256 ${there%% *} on the host, not the one here"
    say "$REL/${file##*/}: sha256 ${there%% *}, as here"
}

# A stop before the swap: the staged files go (the folder stays, with its
# log), state stopped.
stage_abandon() {
    ((STAGED)) || return 0
    if on_target "cd $REL_DIR && rm -rf $ZIP_NAME $DATA_NAME ./*.part src src.tar image.tar.zst bot-data bot-data.list bot-data.sh && echo stopped > state && rm -f ../download/.$ZIP_NAME.new ../download/.$DATA_NAME.new"; then
        say "staged files: removed ($TARGET_DIR/$REL stays, state stopped)"
    else
        say "staged files: NOT removed: $TARGET_DIR/$REL"
    fi
}

# The run's output also into <file> (log_to), until log_close, which waits
# for the copy to be complete: what goes in the folder as release.log.
# A Ctrl-C goes to the whole process group: the copy ignores it, for the run
# still says why it stops and what it puts back (-i too: bash 5.3 does not
# hand on an INT ignored here). It ends when the run does.
LOG_PID=''
log_to() {
    exec 8>&1 9>&2
    exec > >(trap '' INT TERM HUP && exec tee -i "$1") 2>&1
    LOG_PID=$!
}
log_close() {
    if [[ -n $LOG_PID ]]; then
        exec 1>&8 2>&9
        wait "$LOG_PID" 2>/dev/null || true
        LOG_PID=''
    fi
}

# The run's output into the folder as release.log, once it is there.
save_release_log() {
    log_close
    if ((STAGED)) && [[ -s $1 ]]; then
        on_target "cat > $REL_DIR/release.log" "$1" || say "release.log: NOT saved in $TARGET_DIR/$REL"
    fi
}

# The running srp26 on the target: RUN_CONTAINER, RUN_IMAGE (the ID of its
# image: what a rollback tags srp-026g:latest again), RUN_VOLUME (its volume
# at /srv/srp/data, which holds srp.db and srp's backups/), RUN_VOLUME_DIR
# (that volume's folder on the host, where a rollback puts srp.db back with
# srp26 stopped) and LATEST_IMAGE (the ID srp-026g:latest names now, what a
# restart runs). Fails when srp26 has no container.
inspect_target() {
    local out
    out=$(on_target "cd $D && id=\$($TARGET_COMPOSE ps -aq srp26 | head -n 1) && test -n \"\$id\" && echo \"container \$id\" && docker inspect -f 'image {{.Image}}' \"\$id\" && vol=\$(docker inspect -f '{{range .Mounts}}{{if eq .Destination \"/srv/srp/data\"}}{{.Name}}{{end}}{{end}}' \"\$id\") && echo \"volume \$vol\" && docker volume inspect -f 'mount {{.Mountpoint}}' \"\$vol\" && docker image inspect -f 'latest {{.Id}}' $IMAGE") ||
        return 1
    RUN_CONTAINER=$(sed -n 's/^container //p' <<<"$out")
    RUN_IMAGE=$(sed -n 's/^image //p' <<<"$out")
    RUN_VOLUME=$(sed -n 's/^volume //p' <<<"$out")
    RUN_VOLUME_DIR=$(sed -n 's/^mount //p' <<<"$out")
    LATEST_IMAGE=$(sed -n 's/^latest //p' <<<"$out")
    [[ -n $RUN_CONTAINER && $RUN_IMAGE =~ ^sha256:[0-9a-f]+$ && -n $RUN_VOLUME && $RUN_VOLUME_DIR == /* && -n $LATEST_IMAGE ]]
}

# Settings srp reads that the compose file did not pass on before #105
# (deploy/env-026g.example documents them). Once a compose file passes one,
# the recreate takes its value from the target's .env, where it may have sat
# unused. env_settings_set <compose file text> prints the names of those the
# compose file passes and the .env sets (never a value).
NEW_SETTINGS=(SRP_DAILY_BONUS SRP_DAILY_BONUS_RESET_HOUR SRP_LOBBY_MATCH_LINK_TIMEOUT_SECONDS
    SRP_LOBBY_SESSION_GRACE_SECONDS)
env_settings_set() {
    local name passed=()
    for name in "${NEW_SETTINGS[@]}"; do
        if grep -qE "^[[:space:]]*- ${name}([=[:space:]]|\$)" <<<"$1"; then passed+=("$name"); fi
    done
    ((${#passed[@]})) || return 0
    on_target "cd $D && { grep -oE '^($(IFS='|' && printf '%s' "${passed[*]}"))=' .env || true; } | tr -d = | LC_ALL=C sort -u | tr '\n' ' '" | sed 's/ $//'
}

# The value of SRP_MIN_PATCH_REVISION in the target's .env, `none` when the
# line is missing; dies when it is there more than once.
current_min_revision() {
    local lines
    lines=$(on_target "cd $D && grep -E '^SRP_MIN_PATCH_REVISION=' .env || true")
    [[ $(grep -c . <<<"$lines" || true) -le 1 ]] || die ".env has SRP_MIN_PATCH_REVISION more than once; fix it by hand first"
    if [[ -z $lines ]]; then say none; else say "${lines#*=}"; fi
}

# The command that sets <NAME>=<value> in .env: that line only (added on a
# line of its own when missing); prints the line.
setting_command() {
    printf '%s' "cd $D && if grep -q '^$1=' .env; then sed -i 's/^$1=.*/$1=$2/' .env; else { test -z \"\$(tail -c 1 .env)\" || echo; echo $1=$2; } >> .env; fi && grep -E '^$1=' .env"
}

# The restart: srp26 made anew on what is in place now (--force-recreate:
# even when neither its image nor its settings changed, it reads the new
# server data).
restart_command() {
    printf '%s' "cd $D && $TARGET_COMPOSE up -d --no-deps --force-recreate srp26"
}

# The swap, shared by release/deploy and release/release.sh. Before it:
# use_target, inspect_target (RUN_*), check_release_files (ZIP_SHA ...,
# EXPECTED), release_folder and the files staged in it, and these:
#   OLD_MIN            SRP_MIN_PATCH_REVISION before (`none`: no line)
#   HAVE_ZIP HAVE_DATA 1 when download/ has that file now
#   OLD_PATCHES        /patches now (JSON, or empty): checked after a rollback
#   SWAP_SRC           1: src.tar of the folder (main's source) goes into the
#                      tree too, SWAP_SRC_INPUTS (quoted paths) kept first
#   SWAP_BEFORE_STOP   a function run right before srp26 is stopped (it
#                      dies to stop the release there), or empty
# In order:
#   swap_prepare <revision>  srp26 stopped; srp.db, the old files, the image
#                            ID, the setting kept in the folder; the image
#                            tagged; the rollback written
#   swap_server <revision>   the server data, the ZIP and the settings
#                            (the revision; the ZIP's exe, EXE_SHA) (and
#                            source) in place while srp26 is stopped, srp26
#                            made anew on them, checked: running, its game
#                            data line, /patches, /api/client-files
#   swap_finish              the folder says released
# The ZIP goes in with the server data, never after the start: the site
# (srp26) answers nothing while it is stopped, and from its start on it
# offers the new ZIP, the new /patches and takes the new revision at once.
# A ZIP put in after the start left a time in which an updater found the
# old ZIP current, fetched the new patches and enabled PLAY for a game the
# login server refuses ("outdated version").
# SWAP_STATE says how far it got, for swap_failed: `` (nothing), stopped
# (only srp26 stopped and copies made: it is started again), moved (the
# rollback runs), finished.
SWAP_STATE='' SWAP_SRC=0 SWAP_SRC_INPUTS='' SWAP_BEFORE_STOP=''
OLD_MIN=none HAVE_ZIP=0 HAVE_DATA=0 OLD_PATCHES=''
# Until check_release_files reads a ZIP (release.sh's dry run builds none).
EXE_SHA='<the sha256 of the game exe in the ZIP>'
RUN_CONTAINER='' RUN_IMAGE='' RUN_VOLUME='' RUN_VOLUME_DIR='' LATEST_IMAGE=''

# The bots' data files (the switch ledger's F2, F3 and F7): private files the
# bots read from the data volume's folder (mapdata/<project>.mapdata, the
# routes humans took as mapdata/bot-routes.json, the leaves and the grass), which the
# owner copied by hand, so what live had was nobody's record (on 2026-10-26
# live had no routes table at all, and every bench had one). The committed list
# release/bot-data.tsv names each file by its path under the volume, its
# sha256 and size (what was benched), and, when it is another file in the
# owner's folder, its name there; `release/bot-data` keeps it. The release
# takes the files from $SKHID_BOT_DATA (a folder laid out as the volume, kept
# out of git), checks each against the list (a missing or different file
# stops the release), compares them with the volume's, stages the ones that
# differ in the release folder, and puts them in place at the swap, with
# srp26 stopped, keeping the old ones in the folder for the rollback.
# `#` starts a comment; one file a line, tabs between:
#   <path under the volume>  <sha256>  <size>  [<name in $SKHID_BOT_DATA>]
# Sets BD_PATH BD_SHA BD_SIZE BD_SOURCE (arrays, one entry a file).
BOT_DATA_LIST=$ROOT/release/bot-data.tsv   # $SKHID_BOT_DATA_LIST (release.env) names another
BD_PATH=() BD_SHA=() BD_SIZE=() BD_SOURCE=()
# The files to put in the volume (indexes of BD_*): those it lacks or has
# otherwise. BOT_DATA is 1 when there are any (the rollback undoes them).
BD_TODO=() BOT_DATA=0
bot_data_name_ok() { [[ $1 =~ ^[A-Za-z0-9][A-Za-z0-9._-]*(/[A-Za-z0-9][A-Za-z0-9._-]*)*$ ]]; }
read_bot_data_list() {
    local line path sha size source extra n=0 i
    BOT_DATA_LIST=${SKHID_BOT_DATA_LIST:-$BOT_DATA_LIST}
    [[ -f $BOT_DATA_LIST ]] || die "$BOT_DATA_LIST: no such file (the bots' data list)"
    BD_PATH=() BD_SHA=() BD_SIZE=() BD_SOURCE=()
    while IFS= read -r line || [[ -n $line ]]; do
        n=$((n + 1))
        line=${line%$'\r'}
        [[ -n $line && $line != '#'* ]] || continue
        IFS=$'\t' read -r path sha size source extra <<<"$line"
        [[ -z $extra ]] || die "$BOT_DATA_LIST:$n: more than four columns"
        bot_data_name_ok "$path" || die "$BOT_DATA_LIST:$n: $path is not a path under the volume (letters, digits, . _ -, and / between)"
        [[ $sha =~ ^[0-9a-f]{64}$ ]] || die "$BOT_DATA_LIST:$n: $path: the sha256 is 64 lower-case hex digits"
        [[ $size =~ ^[0-9]+$ ]] || die "$BOT_DATA_LIST:$n: $path: the size is a whole number of bytes"
        source=${source:-$path}
        bot_data_name_ok "$source" || die "$BOT_DATA_LIST:$n: $source is not a name in the owner's folder"
        for i in "${!BD_PATH[@]}"; do
            [[ ${BD_PATH[i]} != "$path" ]] || die "$BOT_DATA_LIST:$n: $path is listed twice"
        done
        BD_PATH+=("$path") BD_SHA+=("$sha") BD_SIZE+=("$size") BD_SOURCE+=("$source")
    done <"$BOT_DATA_LIST"
}

# bot_data_names_every_map <listed path> <folder> <name in it>
# Whether the leaves (mapdata/bot-leaves.bin) or the grass (mapdata/bot-grass.json)
# name every map the bots play on: a map without its leaves is not played against
# bots, and without its grass they see through it there. Silent for any other path; else one line when
# there is a problem, and it fails: what is missing with the command that adds it,
# or why the file could not be checked.
bot_data_names_every_map() {
    local path=$1 dir=$2 name=$3 script=srp-026g/scripts/foliage-volumes/foliage_volumes.py options=() out status=0
    case $path in
    mapdata/bot-leaves.bin) ;;
    mapdata/bot-grass.json) options=(--grass) ;;
    *) return 0 ;;
    esac
    out=$(python -I "$ROOT/$script" "${options[@]}" --check "$dir/$name" 2>&1) || status=$?
    ((status)) || return 0
    out=${out##*$'\n'}
    if ((status == 3)); then # the script's MISSING
        out=${out/<srp-game-data>/${SRP_GAME_DATA_BIN:-srp-026g/target/release/srp-game-data}}
        [[ $name == "$path" ]] || path+=$(printf '=%s' "$name")
        say "$out; then its row: release/bot-data add --replace $dir $path (<game folder>: one with this release's resources.db and patches)"
    else
        say "$name: could not be checked for the maps it names ($script --check, status $status): $out"
    fi
    return 1
}

# Those of the two files above that the list has no row of, a line each: nothing
# checks or ships such a file, and the volume keeps the one it has, if any.
bot_data_unlisted() {
    local file path
    for file in mapdata/bot-leaves.bin mapdata/bot-grass.json; do
        for path in "${BD_PATH[@]}"; do
            if [[ $path == "$file" ]]; then continue 2; fi
        done
        say "$file"
    done
}

# Every file of the list in <folder> (by its name there), its size and
# sha256 as listed, and the maps it must name (bot_data_names_every_map).
# Prints one line a problem; fails when there is one.
bot_data_check_folder() {
    local dir=$1 i f bad=0 size sha
    for i in "${!BD_PATH[@]}"; do
        f=$dir/${BD_SOURCE[i]}
        if [[ ! -f $f ]]; then
            say "${BD_SOURCE[i]}: not in $dir"
            bad=1
            continue
        fi
        size=$(size_of "$f")
        if [[ $size != "${BD_SIZE[i]}" ]]; then
            say "${BD_SOURCE[i]}: $size bytes, the list says ${BD_SIZE[i]}"
            bad=1
        elif sha=$(sha256_of "$f") && [[ $sha != "${BD_SHA[i]}" ]]; then
            say "${BD_SOURCE[i]}: sha256 ${sha:0:12}…, the list says ${BD_SHA[i]:0:12}…"
            bad=1
        fi
        bot_data_names_every_map "${BD_PATH[i]}" "$dir" "${BD_SOURCE[i]}" || bad=1
    done
    return "$bad"
}

# The volume's own files against the list (a read: the target's volume
# folder, RUN_VOLUME_DIR, set by inspect_target): fills BD_TODO and
# BD_REPORT, one line a file to put in the volume (`missing` or `differs`).
# A file that cannot be read counts as one to put.
BD_REPORT=() BD_SAME=0
bot_data_volume_state() {
    local out i path there
    BD_TODO=() BD_REPORT=() BD_SAME=0
    # shellcheck disable=SC2016 # the host's shell expands it
    out=$(on_target "cd $(q "$RUN_VOLUME_DIR") && for p in $(printf '%q ' "${BD_PATH[@]}"); do if test -f \"\$p\"; then echo \"\$p \$(nice -n 19 sha256sum < \"\$p\" | cut -d' ' -f1)\"; else echo \"\$p missing\"; fi; done" 2>/dev/null) || out=''
    for i in "${!BD_PATH[@]}"; do
        path=${BD_PATH[i]}
        there=$(grep -m1 -- "^$path " <<<"$out" || true)
        there=${there#"$path "}
        if [[ $there == "${BD_SHA[i]}" ]]; then
            BD_SAME=$((BD_SAME + 1))
        else
            BD_TODO+=("$i")
            case $there in
            missing) BD_REPORT+=("$path: not in the volume") ;;
            '') BD_REPORT+=("$path: could not be read in the volume") ;;
            *) BD_REPORT+=("$path: in the volume sha256 ${there:0:12}…, the list says ${BD_SHA[i]:0:12}…") ;;
            esac
        fi
    done
    BOT_DATA=$((${#BD_TODO[@]} > 0))
}

# The files to put, staged in the release folder as bot-data/<path> (sha256
# checked there) with bot-data.list (their paths) and the script that puts
# them in place (host-bot-data.sh, as bot-data.sh): as stage_upload does for
# the ZIP. <folder> is $SKHID_BOT_DATA.
stage_bot_data() {
    local dir=$1 i path sha file list there
    ((${#BD_TODO[@]})) || return 0
    list=$(mktemp)
    for i in "${BD_TODO[@]}"; do
        path=${BD_PATH[i]} sha=${BD_SHA[i]} file=$dir/${BD_SOURCE[i]}
        printf '%s\n' "$path" >>"$list"
        write_on live "mkdir -p $REL_DIR/bot-data/$(q "$(dirname "$path")") && cat > $REL_DIR/bot-data/$(q "$path").part" "$file"
        if ((!DRY_RUN)); then
            there=$(on_target "sha256sum < $REL_DIR/bot-data/$(q "$path").part")
            [[ ${there%% *} == "$sha" ]] || die "$REL/bot-data/$path.part has sha256 ${there%% *} on the host, not $sha"
        fi
        write_on live "cd $REL_DIR/bot-data && chmod 644 $(q "$path").part && mv $(q "$path").part $(q "$path") && echo '$sha  bot-data/$path' >> $REL_DIR/new.sha"
    done
    write_on live "cat > $REL_DIR/bot-data.list" "$list"
    rm -f "$list"
    write_on live "cat > $REL_DIR/bot-data.sh" "$(dirname "${BASH_SOURCE[0]}")/host-bot-data.sh"
    ((DRY_RUN)) || say "$REL/bot-data: ${#BD_TODO[@]} file(s), sha256 as listed"
}

# The command that keeps the old files in the folder: their sha256sum,
# hard links (same file system as download/), the image ID, the settings (and
# the source the release replaces).
archive_command() {
    local c
    c="cd $D && echo $(q "$RUN_IMAGE") > $REL/image.old && echo $OLD_MIN > $REL/min.old && { grep '^SRP_RELEASED_EXE_SHA256=' .env > $REL/released-exe.old || true; } && : > $REL/old.sha"
    ((HAVE_ZIP)) && c+=" && sha256sum download/$ZIP_NAME >> $REL/old.sha && ln download/$ZIP_NAME $REL/old-$ZIP_NAME"
    ((HAVE_DATA)) && c+=" && sha256sum download/$DATA_NAME >> $REL/old.sha && ln download/$DATA_NAME $REL/old-$DATA_NAME"
    if ((SWAP_SRC)); then
        c+=" && tar -czf $REL/old-src.tgz \$(for p in $SWAP_SRC_INPUTS; do if test -e \$p; then echo \$p; fi; done)"
    fi
    printf '%s' "$c && ls -l $REL"
}

# What the folder's rollback.sh puts back (sourced by it; no secret).
rollback_env() {
    printf '%s=%q\n' TARGET_DIR "$TARGET_DIR" COMPOSE "$TARGET_COMPOSE" IMAGE "$IMAGE" \
        OLD_IMAGE "$RUN_IMAGE" VOLUME_DIR "$RUN_VOLUME_DIR" BACKUP_BEFORE "$BACKUP_BEFORE" OLD_MIN "$OLD_MIN" NEW_MIN "$1" \
        NEW_EXE_SHA "$EXE_SHA" \
        HAVE_ZIP "$HAVE_ZIP" HAVE_DATA "$HAVE_DATA" SRC "$SWAP_SRC" BOT_DATA "$BOT_DATA" ZIP_NAME "$ZIP_NAME" DATA_NAME "$DATA_NAME"
}

# The command that puts <name> of the folder into download/: a hard link
# renamed over the old file (atomic).
put_command() {
    printf '%s' "cd $D && if test ! $REL/$1 -ef download/$1; then ln -f $REL/$1 download/.$1.new && mv -f download/.$1.new download/$1; fi"
}

# srp.db: at every start srp copies it with VACUUM INTO to
# /srv/srp/data/backups/srp-<unix>.db before it opens it (and before any
# schema change), so the start of the new srp makes the copy of the state
# just before the release. BACKUP_BEFORE is the newest copy before the swap
# (noted while the old srp runs); keep_db_backup takes the one the new srp
# made, with docker exec ... cat, into the folder (srp-db.name names it) and,
# from the live host, to the jump host too: $SKHID_BACKUP_DIR (default
# /srv/skhid-backups/srp-db; folder 700, files 600, its line added to
# SHA256SUMS there), fetched by the jump host's own ssh to the live host,
# the sha256 compared on both ends. No other container and no sqlite3 is run.
BACKUP_BEFORE=''
# The newest srp-<unix>.db in backups/ (nothing: none), srp26 running.
newest_backup() {
    on_target "cd $D && id=\$($TARGET_COMPOSE ps -q srp26 | head -n 1) && test -n \"\$id\" && docker exec \"\$id\" sh -c 'ls -1 /srv/srp/data/backups 2>/dev/null; true'" |
        { grep -E '^srp-[0-9]+\.db$' || true; } | sort -t- -k2 -n | tail -n 1
}
backup_number() { local n=${1#srp-}; n=${n%.db}; printf '%s' "${n:-0}"; }

keep_db_backup() {
    local new here there dir=${SKHID_BACKUP_DIR:-/srv/skhid-backups/srp-db} cat
    new=$(newest_backup) || new=''
    if [[ -z $new ]] || (($(backup_number "$new") <= $(backup_number "$BACKUP_BEFORE"))); then
        say "srp made no backup of srp.db at its start (backups/: newest ${new:-none}, before the swap ${BACKUP_BEFORE:-none})"
        return 1
    fi
    cat="cd $(q "$TARGET_DIR") && id=\$($TARGET_COMPOSE ps -q srp26 | head -n 1) && docker exec \"\$id\" cat /srv/srp/data/backups/$new"
    here=$(on_target "$cat > $REL/$new.part && chmod 600 $REL/$new.part && mv $REL/$new.part $REL/$new && echo $new > $REL/srp-db.name && sha256sum < $REL/$new") || {
        say "srp.db: the backup $new could not be copied into $REL"
        return 1
    }
    say "srp.db as it was before the release: backups/$new, kept in $TARGET_DIR/$REL/$new (sha256 ${here%% *})"
    [[ $TARGET == live ]] || return 0
    # shellcheck disable=SC2029 # built quoted
    if there=$(ssh "$SKHID_JUMP" "umask 077 && mkdir -p $(q "$dir") && chmod 700 $(q "$dir") && cd $(q "$dir") && test ! -e $new && ssh $(q "$TARGET_SSH") $(q "$cat") > $new.part && chmod 600 $new.part && mv $new.part $new && sha256sum $new >> SHA256SUMS && sha256sum < $new" </dev/null) &&
        [[ ${there%% *} == "${here%% *}" ]]; then
        say "srp.db off the live host: $SKHID_JUMP:$dir/$new, sha256 ${there%% *} on both ends (in SHA256SUMS there)"
    else
        say "WARNING: srp.db was NOT copied off the live host (sha256 there: ${there:-none}, here: ${here%% *}); copy it by hand:"
        say "  ssh $SKHID_JUMP 'cd $dir && ssh $TARGET_SSH \"cd $TARGET_DIR && cat $REL/$new\" > $new && chmod 600 $new && sha256sum $new >> SHA256SUMS'"
        DB_COPY_FAILED=1
    fi
}
# shellcheck disable=SC2034 # release.sh reads it
DB_COPY_FAILED=0

swap_prepare() {
    local file
    if ((DRY_RUN)); then
        say "[dry run] note the newest of srp's backups (docker exec <srp26> ls /srv/srp/data/backups)"
    else
        BACKUP_BEFORE=$(newest_backup) || die "srp's backups/ cannot be listed (docker exec)"
        say "srp's newest backup of srp.db before the swap: ${BACKUP_BEFORE:-none}"
    fi
    if [[ -n $SWAP_BEFORE_STOP ]]; then "$SWAP_BEFORE_STOP"; fi
    write_on live "cd $D && $TARGET_COMPOSE stop srp26"
    ((DRY_RUN)) || SWAP_STATE=stopped
    write_on live "$(archive_command)"
    write_on live "docker tag $(q "$RUN_IMAGE") $BEFORE_TAG"
    file=$(mktemp)
    rollback_env "$1" >"$file"
    write_on live "cat > $REL_DIR/rollback.env" "$file"
    write_on live "cat > $REL_DIR/rollback.sh && echo swapping > $REL_DIR/state" "$(dirname "${BASH_SOURCE[0]}")/host-rollback.sh"
    rm -f "$file"
}

# The container after a restart: `ok <state>` once it is running (healthy,
# when it has a health check) and has not restarted, `failed <state>` as soon
# as it exited or restarted, `failed ...` after ~90 s of neither.
wait_container() {
    local state='' status health restarts _
    for _ in $(seq "${CHECK_TRIES:-45}"); do
        state=$(on_target "cd $D && id=\$($TARGET_COMPOSE ps -aq srp26 | head -n 1) && test -n \"\$id\" && docker inspect -f '{{.State.Status}} {{if .State.Health}}{{.State.Health.Status}}{{else}}none{{end}} {{.RestartCount}} {{.State.StartedAt}}' \"\$id\"" || true)
        read -r status health restarts _ <<<"$state"
        if [[ $status == running && ($health == healthy || $health == none) && $restarts == 0 ]]; then
            say "ok $state"
            return 0
        fi
        if [[ $status == exited || $status == dead || $status == restarting || ${restarts:-0} != 0 ]]; then
            say "failed $state"
            return 0
        fi
        sleep 2
    done
    say "failed ${state:-no container}"
}

# srp's last lines, and the lines where it says why it does not start:
# the game data lacks what its code or srp.db names, or SRP_MIN_PATCH_REVISION
# is below the data's highest patch.
show_srp_log() {
    local log why
    log=$(on_target "cd $D && $TARGET_COMPOSE logs --no-log-prefix --tail=${1:-40} srp26 2>&1" || true)
    say "srp26's last log lines:"
    # shellcheck disable=SC2001 # every line
    sed 's/^/  | /' <<<"$log"
    why=$(grep -E "srp: (the game's files|SRP_MIN_PATCH_REVISION is|cannot load the 0\.26g accounts)" <<<"$log" | sort -u || true)
    if [[ -n $why ]]; then
        say "srp refused to start:"
        # shellcheck disable=SC2001
        sed 's/^/  > /' <<<"$why"
    fi
}

# After a restart: the container up, its log's game data line of the new
# server data, $TARGET_SITE/patches exactly EXPECTED (retried while srp
# starts); and what its log says of the release's exe (EXE_SHA). Prints what
# failed and returns 1.
check_server() {
    local state line count patches='' status=000 _
    state=$(wait_container)
    if [[ $state != ok* ]]; then
        say "srp26 is not up: ${state#failed }"
        return 1
    fi
    say "srp26: ${state#ok }"
    # The whole log of the container just made: a first start can log hundreds of
    # lines after the game data line (rev54: the silver pay-back, a line an account).
    line=$(on_target "cd $D && $TARGET_COMPOSE logs --no-log-prefix srp26 2>&1 | grep 'game data:' | tail -n 1" || true)
    count=$(grep -c . <<<"$OFFERED" || true)
    if [[ $line != *"; $count patch(es) offered at /patches"* ]]; then
        say "srp26's log has no game data line of the new server data ($count patch(es)): ${line:-none}"
        return 1
    fi
    say "log: $line"
    # Over a base srp lists the patches at /patches?base=<its revision> alone
    # (none there when the base is the release's own: {}).
    local asked=$TARGET_SITE/patches${BASE_ROW:+?base=$BASE_REV}
    for _ in $(seq "${CHECK_TRIES:-30}"); do
        status=$(HTTP_TIMEOUT=20 http_get "$asked" "$SWAP_WORK/patches")
        if [[ $status == 200 ]]; then
            patches=$(jq -cS . "$SWAP_WORK/patches" 2>/dev/null || true)
            [[ -n $patches ]] && break
        fi
        sleep 2
    done
    if [[ -z $patches ]]; then
        say "GET $asked gave no list (status $status)"
        return 1
    fi
    if ! served_as "$patches" "$EXPECTED"; then
        say "/patches is $patches, not $EXPECTED (and mirrors after each file's URLs)"
        return 1
    fi
    say "/patches: $patches, as the server data says"
    # Said only: an srp from before the setting says nothing of it.
    line=$(on_target "cd $D && $TARGET_COMPOSE logs --no-log-prefix srp26 2>&1 | grep -F \"Executables: the release's own is sha256 $EXE_SHA\" | tail -n 1" || true)
    say "log: ${line:-nothing of SRP_RELEASED_EXE_SHA256=$EXE_SHA (an srp from before it: the first games of this exe are asked for their file)}"
    if [[ -n ${EXPECTED_GAME:-} ]]; then
        status=$(HTTP_TIMEOUT=20 http_get "$TARGET_SITE/game" "$SWAP_WORK/game")
        patches=$(jq -cS . "$SWAP_WORK/game" 2>/dev/null || true)
        if [[ $status != 200 ]] || ! served_as "{\"game\": $patches}" "{\"game\": $EXPECTED_GAME}"; then
            say "GET $TARGET_SITE/game: status $status, $patches, not $EXPECTED_GAME (and mirrors after its URLs)"
            return 1
        fi
        say "/game: $patches, as the server data says"
    fi
}

# Whether <served> (JSON of files, /patches as srp writes it) is <expected>
# with any mirrors of mirrors.tsv among each file's URLs: the same files,
# each with the same members, every expected URL there in its order.
served_as() {
    jq -en --argjson got "$1" --argjson want "$2" '($got | keys) == ($want | keys) and
        all($want | to_entries[]; .key as $k | .value as $w | $got[$k] as $g |
            ($g | del(.urls)) == ($w | del(.urls)) and
            [$g.urls[] | select(. as $u | $w.urls | index($u))] == $w.urls)' >/dev/null 2>&1
}

# <revision>: /api/client-files names the new ZIP (sha256, size) and, when
# the server says one (srp since min-revision), <revision> as the least
# revision it lets in; a few tries (it may be reading the file). Prints what
# failed and returns 1.
check_client_files() {
    local status _ min
    for _ in 1 2 3 4 5; do
        status=$(HTTP_TIMEOUT=60 http_get "$TARGET_SITE/api/client-files" "$SWAP_WORK/client-files")
        if [[ $status == 200 ]] && grep -qx "sha256 $ZIP_SHA" "$SWAP_WORK/client-files" &&
            grep -qx "size $ZIP_SIZE" "$SWAP_WORK/client-files"; then
            min=$(sed -n 's/^min-revision //p' "$SWAP_WORK/client-files")
            if [[ -n $min && $min != "$1" ]]; then
                say "/api/client-files says min-revision $min, not $1: srp26 did not take the new setting"
                return 1
            fi
            say "/api/client-files: the new ZIP (sha256 $ZIP_SHA, $ZIP_SIZE bytes), min-revision ${min:-(not said: an srp from before it)}"
            return 0
        fi
        sleep 2
    done
    say "/api/client-files is not the new ZIP (status $status): $(tr '\n' ' ' <"$SWAP_WORK/client-files" 2>/dev/null)"
    return 1
}

# <revision>: the server's files and the ZIP in place, srp26 made anew,
# check_server, check_client_files. A failure shows srp's log and runs the
# rollback (swap_failed), which puts the old ZIP back too.
swap_server() {
    ((DRY_RUN)) || SWAP_STATE=moved
    if ((${#BD_TODO[@]})); then
        write_on live "sh $REL_DIR/bot-data.sh $REL_DIR $(q "$RUN_VOLUME_DIR")"
        SWAP_DONE+=("bot data: ${#BD_TODO[@]} file(s) in the volume's folder (the old ones in $TARGET_DIR/$REL/old-bot-data)")
    fi
    write_on live "$(put_command "$DATA_NAME")"
    SWAP_DONE+=("in place: download/$DATA_NAME")
    write_on live "$(put_command "$ZIP_NAME")"
    SWAP_DONE+=("in place: download/$ZIP_NAME")
    write_on live "$(setting_command SRP_MIN_PATCH_REVISION "$1")"
    SWAP_DONE+=("SRP_MIN_PATCH_REVISION=$1 in .env (was $OLD_MIN)")
    # The exe this release ships: the match server reads it at its start and
    # asks no game that reports it for its file (docs/notes/module-report.md).
    write_on live "$(setting_command SRP_RELEASED_EXE_SHA256 "$EXE_SHA")"
    SWAP_DONE+=("SRP_RELEASED_EXE_SHA256=$EXE_SHA in .env (the line before: $REL/released-exe.old)")
    if ((SWAP_SRC)); then
        write_on live "cd $D && tar -xf $REL/src.tar && rm -rf $REL/src"
        SWAP_DONE+=("main's source unpacked into $TARGET_DIR")
    fi
    # From the restart on, srp may hand out the ZIP and its signed torrent, if
    # only for a moment: this revision's number never names other files
    # again, rolled back or not (release.sh's preflight reads this).
    ((DRY_RUN)) || on_target "touch $REL_DIR/served" || die "$REL_DIR/served (the mark that this revision may go out) could not be written"
    write_on live "$(restart_command)"
    SWAP_DONE+=("srp26 made anew")
    write_on live "cd $D && id=\$($TARGET_COMPOSE ps -aq srp26 | head -n 1) && docker inspect -f '{{.Image}}' \"\$id\" > $REL/image.new"
    ((DRY_RUN)) && return 0
    check_server || die "the new server did not come up as it must"
    check_client_files "$1" || die "the site does not hand out the new ZIP"
    keep_db_backup || die "the pre-release copy of srp.db is not kept: rolling back rather than going on without it"
}

swap_finish() {
    ((DRY_RUN)) && return 0
    on_target "echo released > $REL_DIR/state"
    SWAP_STATE=finished
}

# For an exit trap, when the swap did not finish: srp26 started again as it
# was (only stopped), or the folder's rollback run and checked (things were
# moved).
SWAP_DONE=() SWAP_WORK=${TMPDIR:-/tmp}
swap_failed() {
    local state now
    case $SWAP_STATE in
    stopped)
        say
        say "STOPPED in the swap, before anything was moved: starting srp26 again as it was"
        if on_target "cd $D && $TARGET_COMPOSE start srp26"; then
            say "srp26: started again, on the files from before"
        else
            say "srp26 did NOT start: on the $TARGET host, cd $TARGET_DIR && $TARGET_COMPOSE start srp26"
        fi
        stage_abandon
        ;;
    moved)
        say
        say "THE SWAP FAILED. Done:"
        if ((${#SWAP_DONE[@]})); then printf '  %s\n' "${SWAP_DONE[@]}"; fi
        show_srp_log 40
        say
        say "ROLLING BACK, on the $TARGET host: sh $TARGET_DIR/$REL/rollback.sh $TARGET_DIR/$REL (srp.db too: as it was before the release)"
        if on_target "sh $REL_DIR/rollback.sh $REL_DIR" 2>&1 | sed 's/^/  /'; then
            state=$(wait_container)
            now=$(served_patches)
            if [[ $state == ok* && (-z $OLD_PATCHES || $now == "$OLD_PATCHES") ]]; then
                say "rolled back: srp26 ${state#ok }, /patches ${now:-(none)} as before. Nothing of this release is in place."
            else
                say "the rollback ran, but srp26 is ${state#* } and /patches is ${now:-(none)} (before: ${OLD_PATCHES:-none})"
                show_srp_log 20
                say "Look at it by hand on the $TARGET host ($TARGET_DIR/$REL, docker compose logs srp26)"
            fi
        else
            say "THE ROLLBACK DID NOT BRING srp26 UP (above). On the $TARGET host: read its advice above; do not run it in a loop"
        fi
        ;;
    esac
}
