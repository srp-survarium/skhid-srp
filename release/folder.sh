# shellcheck shell=bash
# A release's folder (release/build's header says what is in it), for the commands that fill it,
# play it and publish it: build-site --release, build-game, build-server, play, publish. Sourced after
# lib.sh, never run.

# The checkout whose commits a folder names (release/test.sh: another).
REPO=${SKHID_TEST_REPO:-$ROOT}
# The site's pages made from the game, under srp-026g/servers/web-server/ and in site/.
# shellcheck disable=SC2034 # used by the scripts that source this
SITE_PAGES=(maps damage skills wiki)

# read_folder <folder>: its release.tsv, into F (its path), rev, over, commit, made, patch (the new
# patch's file, or nothing) and data (the server's game data).
F='' rev='' over='' commit='' made='' patch='' data=''
# shellcheck disable=SC2034 # made: publish shows it
read_folder() {
    local key value name=''
    F=$(cd "$1" 2>/dev/null && pwd) || die "$1: no such folder"
    [[ -f $F/release.tsv ]] || die "$F: no release.tsv: not a folder of release/build"
    rev='' over='' commit='' made=''
    while IFS=$'\t' read -r key value; do
        case $key in
        revision) rev=$value ;;
        over) over=$value ;;
        commit) commit=$value ;;
        made) made=$value ;;
        patch) name=$value ;;
        esac
    done <"$F/release.tsv"
    if ! is_revision "${rev:-x}" || ! is_revision "${over:-x}" || ((rev <= over)); then
        die "$F/release.tsv: revision ${rev:-(none)} over ${over:-(none)}: a release is a revision above the one players have"
    fi
    [[ $commit != *-dirty ]] || die "$F was built of a checkout with uncommitted changes: commit them and build again"
    [[ $commit =~ ^[0-9a-f]{40}$ ]] || die "$F/release.tsv: no commit"
    git -C "$REPO" cat-file -e "$commit^{commit}" 2>/dev/null ||
        die "$F was built of commit ${commit:0:10}, which is not in $REPO: git fetch"
    data=$F/content/$DATA_NAME patch=''
    [[ -f $data ]] || die "$F: no content/$DATA_NAME: release/build did not finish"
    if [[ $name != none ]]; then
        [[ $name == "resources.db.patch_$rev" ]] || die "$F/release.tsv: patch ${name:-(none)}: a release of revision $rev has resources.db.patch_$rev, or none"
        patch=$F/content/$name
        [[ -f $patch ]] || die "$F: no content/$name"
    fi
}

at_commit() { git -C "$REPO" show "$commit:$1" 2>/dev/null; }

# folder_lists <scratch>: what players get with this release, as LIST, BASE_ROW and GAME_ROW say it
# (lib.sh read_patch_list): the lists of its commit, and the new patch at the patches server's address.
folder_lists() {
    local dir=$1 list
    use_patches live
    for list in patches base game; do
        if ! at_commit "release/$list.tsv" >"$dir/$list.tsv"; then rm "$dir/$list.tsv"; fi
    done
    # shellcheck disable=SC2034 # read_patch_list reads them
    PATCH_LIST=$dir/patches.tsv BASE_LIST=$dir/base.tsv GAME_LIST=$dir/game.tsv
    if [[ -n $patch ]]; then
        if [[ -s $PATCH_LIST && -n $(tail -c 1 "$PATCH_LIST") ]]; then echo >>"$PATCH_LIST"; fi
        printf '%s\t%s\t%s\t%s\n' "${patch##*/}" "$(cached_sha256 "$patch")" "$(size_of "$patch")" "$PATCHES_URL/${patch##*/}" >>"$PATCH_LIST"
    fi
    read_patch_list
}

# made_of: what a part of the folder was made of, a line each: the commit and the server's game data.
# Each part keeps it as made-of.tsv; publish refuses a folder whose parts do not agree.
made_of() { printf 'commit\t%s\ndata\t%s\n' "$commit" "$(cached_sha256 "$data")"; }

# What the server's image of revision <n> is called until the swap makes it $IMAGE: its load on the host
# changes nothing that runs, or that a restart would run.
release_image() { printf '%s:rev%s' "${IMAGE%%:*}" "$1"; }

# The programs that build the folder are this checkout's: they must be the commit's.
same_checkout() {
    if [[ -n ${SKHID_TEST_REPO:-} ]]; then return 0; fi
    git -C "$ROOT" diff --quiet "$commit" -- release srp-026g/crates srp-026g/servers ||
        die "$ROOT is not at ${commit:0:10}, which the folder is of (release, srp-026g/crates or srp-026g/servers differ): build in a checkout of that commit"
}

# The commit's files in a worktree of its own, at <path>; taken away with folder_worktree_drop.
folder_worktree() { git -C "$REPO" worktree add --quiet --detach "$1" "$commit" || die "no worktree of ${commit:0:10}"; }
folder_worktree_drop() { if [[ -d $1 ]]; then git -C "$REPO" worktree remove --force "$1" 2>/dev/null || true; fi; }

# A part finished: <new folder> becomes <F>/<name>, whole or not at all. The sums of the folder before are
# gone with it; the part that completes the folder seals it, whichever of them that is.
put_part() { # <new folder> <name>
    local lock part
    made_of >"$1/made-of.tsv"
    exec {lock}<"$F"
    flock "$lock"
    rm -f "$F/SHA256SUMS"
    rm -rf "${F:?}/.$2.new"
    mv "$1" "$F/.$2.new"
    rm -rf "${F:?}/$2"
    mv "$F/.$2.new" "$F/$2"
    for part in game server site; do
        if ! cmp -s "$F/$part/made-of.tsv" "$F/$2/made-of.tsv"; then
            exec {lock}<&-
            return 0
        fi
    done
    seal_folder
    exec {lock}<&-
    say "$F: whole. Play it (release/play), then release/publish"
}

# seal_folder: SHA256SUMS of every file, written last. publish/ is what publish itself keeps there.
seal_folder() {
    local sums
    rm -f "$F/SHA256SUMS" "$F/.sums.writing"
    sums=$(cd "$F" && find . -type f ! -path './publish/*' -printf '%P\0' | LC_ALL=C sort -z | xargs -0 sha256sum)
    printf '%s\n' "$sums" >"$F/.sums.writing"
    mv "$F/.sums.writing" "$F/SHA256SUMS"
}

# The three builders must agree on the source commit and the server data.
check_parts() {
    local part
    for part in game server site; do
        [[ -f $F/$part/made-of.tsv ]] || die "$part/ is empty: release/build-$([[ $part == game ]] && echo game || echo server) $F"
        [[ $(cat "$F/$part/made-of.tsv") == "$(made_of)" ]] ||
            die "$part/ was made of another commit or other server data than the rest: release/build-$([[ $part == game ]] && echo game || echo server) $F again"
    done
}

# check_seal: whether the folder is finished and as it was built; else one line a fault, and it fails.
check_seal() {
    local extra bad
    if [[ ! -f $F/SHA256SUMS ]]; then
        say "not finished: no SHA256SUMS (release/build writes it last)"
        return 1
    fi
    if ! bad=$(cd "$F" && LC_ALL=C sha256sum --strict --quiet -c SHA256SUMS 2>&1); then
        printf '%s\n' "${bad:-could not check SHA256SUMS}" | sed -n '1,20p'
        return 1
    fi
    extra=$(cd "$F" && LC_ALL=C comm -13 <(sed 's/^[0-9a-f]*  //' SHA256SUMS | LC_ALL=C sort) \
        <(find . -type f ! -path './SHA256SUMS' ! -path './publish/*' -printf '%P\n' | LC_ALL=C sort) | sed 's/$/: not in SHA256SUMS/')
    if [[ -z $extra ]]; then return 0; fi
    printf '%s\n' "$extra" | sed -n '1,20p'
    return 1
}
