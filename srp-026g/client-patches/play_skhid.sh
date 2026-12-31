#!/usr/bin/env bash
# Put beside survarium_skhid.exe, then run: bash play_skhid.sh
# With the Skhid launcher beside it too: bash play_skhid.sh launcher
# (it looks for newer Skhid files, and its PLAY button starts the game).
# SKHID_CRASH_DUMP=full: a crash writes the game's whole memory (a .dmp of
# 1-3 GB beside the game, for a developer to investigate); this script waits
# for the game and prints the crash files it wrote. Unset: players' dumps.
set -euo pipefail

# The game's language is chosen in its Settings. Server: empty when the
# executable has an embedded default.
server=

die() { echo "Error: $*" >&2; exit 1; }
require_command() { command -v "$1" >/dev/null || die "Install $1 first."; }

detect_resolution() {
    local resolution output status
    # On X11, prefer the primary monitor's preferred (usually native) mode.
    if [[ ${XDG_SESSION_TYPE-} != wayland ]] && command -v xrandr >/dev/null; then
        resolution=$(xrandr --query 2>/dev/null | awk '
            /^[^ ]/ { active = ($2 == "connected" && $0 ~ / [0-9]+x[0-9]+[+-]/); primary = ($3 == "primary") }
            active && $1 ~ /^[1-9][0-9]*x[1-9][0-9]*$/ && /\+/ {
                if (!first) first = $1
                if (primary && !preferred) preferred = $1
            }
            END { print preferred ? preferred : first }
        ') || resolution=
        if [[ $resolution =~ ^[1-9][0-9]*x[1-9][0-9]*$ ]]; then
            echo "$resolution"
            return
        fi
    fi
    # Wayland/no xrandr: the first enabled connector lists its preferred mode first.
    for output in /sys/class/drm/card*-*; do
        [[ -r "$output/status" && -r "$output/enabled" && -r "$output/modes" ]] || continue
        read -r status < "$output/status" || continue
        [[ $status == connected ]] || continue
        read -r status < "$output/enabled" || continue
        [[ $status == enabled ]] || continue
        read -r resolution < "$output/modes" || continue
        if [[ $resolution =~ ^[1-9][0-9]*x[1-9][0-9]*$ ]]; then
            echo "$resolution"
            return
        fi
    done
    echo 1920x1080
}

configure_wine() {
    local version
    require_command wine
    require_command wineserver
    export WINEPREFIX="$PWD/wineprefix" WINEDEBUG=-all
    WINE=$(command -v wine)
    WINESERVER=$(command -v wineserver)
    export WINE WINESERVER
    # Keep HTML enabled; install Gecko explicitly instead of Wine's addon dialogs.
    # qwave remains disabled for the lobby-entry crash workaround.
    export WINEDLLOVERRIDES='mscoree,qwave=;mshtml=b;appwiz.cpl=d;winemenubuilder.exe=d'
    # Wine 11 supports forcing the new WoW64 loader even in a mixed installation.
    # win64 alone selects a prefix architecture, not the loader used for 32-bit EXEs.
    export WINEARCH=wow64
    unset WINELOADER
    # game/logs, with the updater's and the game's; an earlier script's log beside this one goes
    log="${PWD%/*/*}/logs/skhid-wine.log"
    mkdir -p "${log%/*}"
    rm -f skhid-wine.log

    version=$(LC_ALL=C "$WINE" --version 2>&1) || die "Cannot query Wine: $version
Install Wine 11.0 or newer with modern WoW64 support (tested: 11.8 Staging WoW64).
See LINUX.txt."
    [[ $version =~ ^wine-([0-9]+)\.([0-9]+)([^0-9].*)?$ ]] || die "Unrecognized Wine version: $version
Use Wine 11.0 or newer with modern WoW64 support; see LINUX.txt."
    (( 10#${BASH_REMATCH[1]} >= 11 )) || die "Unsupported Wine: $version
Wine 11.0 or newer with modern WoW64 is required (tested: 11.8 Staging WoW64).
Select its wine and wineserver in PATH; see LINUX.txt."

    if [[ ! -e /dev/ntsync ]] && command -v modinfo >/dev/null && modinfo ntsync >/dev/null 2>&1; then
        die "Load ntsync before starting Wine: sudo modprobe ntsync
Then run this script again. See LINUX.txt to enable it at boot."
    fi

    printf 'Wine runtime: %s; required mode: WINEARCH=wow64\n' "$version" >>"$log"
}

verify_prefix_arch() {
    local prefix_arch
    prefix_arch=$(awk '/^#arch=/ { sub(/^#arch=/, ""); sub(/\r$/, ""); print; exit }' "$WINEPREFIX/system.reg")
    [[ $prefix_arch == win64 ]] || die "This Wine prefix is not a supported 64-bit prefix for modern WoW64.
Close the game and launcher, rename wineprefix to an unused backup name, and run again.
Your existing prefix has been kept. See LINUX.txt for preserving game settings."
}

prepare_prefix() {
    if [[ -f "$WINEPREFIX/system.reg" ]]; then
        verify_prefix_arch
    fi
    if [[ ! -f "$WINEPREFIX/.skhid-ready" || ! -f "$WINEPREFIX/system.reg" ]]; then
        echo 'Initializing Wine prefix...'
        timeout 180 "$WINE" wineboot.exe --init >>"$log" 2>&1 || die "Wine setup failed in modern WoW64 mode. See LINUX.txt and $log"
        timeout 180 "$WINESERVER" -w >>"$log" 2>&1 || die "Wine setup timed out. See $log"
        [[ -f "$WINEPREFIX/system.reg" ]] || die "Wine registry missing. See $log"
        verify_prefix_arch
        touch "$WINEPREFIX/.skhid-ready"
    fi
    select_graphics
    # Exercise a 32-bit PE under the forced modern loader. A 64-bit cmd.exe would
    # not prove the mode needed by the game. Refuse failures without an old-mode retry.
    timeout 60 "$WINE" 'C:\windows\syswow64\cmd.exe' /d /c 'exit 0' >>"$log" 2>&1 || die "Modern WoW64 could not run a 32-bit Windows program.
Use Wine 11.0 or newer with modern WoW64 support and matching wineserver.
For an old prefix, keep it as a backup and create a fresh one; see LINUX.txt and $log."
}

select_graphics() {
    local chosen=0
    # Under niri (xwayland-satellite) Wine's X11 driver leaves the game's
    # mouselook stuck; its Wayland driver locks the pointer itself, with X11
    # as the fallback. Elsewhere Wine chooses its own driver.
    grep -qsF '"Graphics"="wayland,x11"' "$WINEPREFIX/user.reg" && chosen=1
    if [[ -n ${NIRI_SOCKET-} && -n ${WAYLAND_DISPLAY-} ]]; then
        (( chosen )) || "$WINE" reg add 'HKCU\Software\Wine\Drivers' /v Graphics /d wayland,x11 /f >>"$log" 2>&1 \
            || echo "Warning: could not select Wine's Wayland driver. See $log" >&2
    elif (( chosen )); then
        "$WINE" reg delete 'HKCU\Software\Wine\Drivers' /v Graphics /f >>"$log" 2>&1 \
            || echo "Warning: could not reset Wine's graphics driver. See $log" >&2
    fi
}

prepare_settings() {
    local config_home=${XDG_CONFIG_HOME:-$HOME/.config} config documents user=../../user resolution file
    # XDG paths must be absolute; ignore invalid overrides.
    [[ $config_home == /* ]] || config_home="$HOME/.config"
    config="$config_home/skhid/user.cfg"
    documents="$WINEPREFIX/drive_c/users/$(id -un)/Documents"
    [[ ! -L "$documents" ]] || rm -- "$documents"
    # The game's user folder: made here, before the launcher and the game, so
    # this is where the launcher's files are copied from the prefix's Documents,
    # once. Copied, never moved: what Documents holds stays as it is. user.cfg
    # is the player's own file below, linked into the folder at every start.
    if [[ ! -e $user ]]; then
        mkdir -- "$user"
        for file in launcher_skhid.route launcher_skhid.route_played launcher_skhid.torrent_reset; do
            [[ ! -e $documents/Survarium/$file ]] || cp -- "$documents/Survarium/$file" "$user/"
        done
    fi
    mkdir -p -- "$config_home/skhid"
    if [[ ! -e "$config" && ! -L "$config" ]]; then
        resolution=$(detect_resolution)
        printf 'r_fullscreen on\r\nr_resolution %s\r\n' "$resolution" > "$config"
        echo "Fullscreen resolution: $resolution"
    fi
    [[ -f "$config" && -w "$config" ]] || die "Settings file is not writable: $config"
    ln -sfnT -- "$config" "$user/user.cfg"
}

# The launcher and the game are both x86. Use only Wine's 32-bit system
# directory. The five pins are checked against make_client_026g.DXVK_DLLS
# in test_linux_launcher.py, including this script used on its own.
dxvk_matches() {
    local digest
    [[ -f $1 && ! -L $1 ]] && digest=$(sha256sum < "$1") && [[ ${digest%% *} == "$2" ]]
}

install_dxvk() (
    local target="$WINEPREFIX/drive_c/windows/syswow64" dir file temporary
    local -a changed=()
    local -A pins=(
        [d3d8.dll]=9152ba43386e756790a66f61cdcee01b3287d156d4161c7456d816faa82fc364
        [d3d9.dll]=265888c31ca78dffa290c39cb7e50bfb02762590e41927906e46fb32f01497fa
        [d3d10core.dll]=110c41a5f67a0ab6d4eea586708883ce05aede204a0df6665e6362669079c2ba
        [d3d11.dll]=f44543cbe5c40202915a02ed6e9ac8140c3524e846ae67b01f6faa79485d1fd3
        [dxgi.dll]=abd1449dc28d536a4289c256ae7f4b6bbd15fa552792b7170c2ddece473c8bda
    )
    require_command sha256sum
    for dir in "$WINEPREFIX/drive_c" "$WINEPREFIX/drive_c/windows" "$target"; do
        [[ -d $dir && ! -L $dir ]] || die "Expected a Wine directory at $dir. See LINUX.txt."
    done
    for file in "${!pins[@]}"; do
        # The application directory comes first. Never overwrite an
        # installation's own copy, or silently run a mixture of versions.
        if [[ -e $file || -L $file ]] && ! dxvk_matches "$file" "${pins[$file]}"; then
            die "A different $file beside the game would override DXVK. Move it out of $PWD and try again. See LINUX.txt."
        fi
        if ! dxvk_matches "$target/$file" "${pins[$file]}"; then
            [[ ! -d $target/$file ]] || die "Expected a file at $target/$file."
            changed+=("$file")
        fi
    done
    if ((${#changed[@]})); then
        echo 'Installing the bundled 32-bit DXVK files...'
        temporary=$(mktemp -d "$target/.skhid-dxvk.XXXXXX")
        trap 'rm -rf -- "$temporary"' EXIT
        # Stage and verify every replacement before touching the prefix.
        # Rename over old links rather than writing through them.
        for file in "${changed[@]}"; do
            [[ -f dxvk/$file && ! -L dxvk/$file ]] &&
                cp -- "dxvk/$file" "$temporary/$file" &&
                dxvk_matches "$temporary/$file" "${pins[$file]}" ||
                die "DXVK installation failed for dxvk/$file. Unpack the complete Skhid archive again."
        done
        for file in "${changed[@]}"; do
            mv -fT -- "$temporary/$file" "$target/$file" || die "Could not install DXVK in $target."
        done
    fi
    # A previous script marked a successful Winetricks run. A marker
    # cannot tell us which DLLs an updated Wine prefix actually holds.
    rm -f -- "$WINEPREFIX/.skhid-dxvk"
)

# The game's UI asks Windows for the font Calibri for some text (item
# levels); without it Wine draws boxes. It comes, once, from Microsoft's
# PowerPoint Viewer 2007 on the mscorefonts2 mirror: winetricks' calibri verb
# downloads it from archive.org, which now breaks off or crawls.
# The game is playable without it, so a failure warns and the game starts.
install_calibri() {
    [[ -f "$WINEPREFIX/drive_c/windows/Fonts/calibri.ttf" ]] && return
    calibri_from_viewer || echo "Warning: the font Calibri could not be installed (see $log)." \
        'Some UI text, such as the item levels on item cards, may show as boxes.' \
        'The next start tries again.' >&2
}

calibri_from_viewer() (
    # The same file as VIEWER_URL and VIEWER_SHA256 in play_skhid_mac.sh: a bump changes both.
    local url=https://downloads.sourceforge.net/project/mscorefonts2/cabs/PowerPointViewer.exe
    local checksum=c4e753548d3092ffd7dd3849105e0a26d9b5a1afe46e6e667fe7c6887893701f
    local temporary name lower tool fonts="$WINEPREFIX/drive_c/windows/Fonts"
    # A tool that is missing is a failure like any other: the font is optional.
    for tool in curl sha256sum cabextract; do
        command -v "$tool" >/dev/null || { echo "Calibri needs $tool, which is not installed." >>"$log"; exit 1; }
    done
    echo 'Installing the font Calibri (27 MB download, first launch only)...'
    temporary=$(mktemp -d "$WINEPREFIX/drive_c/skhid-calibri.XXXXXX")
    trap 'rm -rf -- "$temporary"' EXIT
    # Called in an || list, where set -e does not apply: each step exits itself.
    curl --fail --location --proto '=https' --proto-redir '=https' \
        --connect-timeout 15 --max-time 300 --retry 2 --output "$temporary/viewer.exe" "$url" >>"$log" 2>&1 \
        || exit 1
    printf '%s  %s\n' "$checksum" "$temporary/viewer.exe" | sha256sum -c - >>"$log" 2>&1 || exit 1
    cabextract -q -d "$temporary" -F ppviewer.cab "$temporary/viewer.exe" >>"$log" 2>&1 || exit 1
    cabextract -q -d "$temporary" -F 'CALIBRI*.TTF' "$temporary/ppviewer.cab" >>"$log" 2>&1 || exit 1
    printf 'REGEDIT4\r\n\r\n[HKEY_LOCAL_MACHINE\\Software\\Microsoft\\Windows NT\\CurrentVersion\\Fonts]\r\n' \
        > "$temporary/calibri.reg"
    for name in CALIBRI:Calibri CALIBRIB:'Calibri Bold' CALIBRII:'Calibri Italic' CALIBRIZ:'Calibri Bold Italic'; do
        lower=$(echo "${name%%:*}" | tr '[:upper:]' '[:lower:]').ttf
        cp "$temporary/${name%%:*}.TTF" "$fonts/$lower.part" || exit 1
        printf '"%s (TrueType)"="%s"\r\n' "${name#*:}" "$lower" >> "$temporary/calibri.reg"
    done
    "$WINE" regedit /S "C:\\${temporary##*/}\\calibri.reg" >>"$log" 2>&1 || exit 1
    # calibri.ttf last: it is what says the font is in place.
    for lower in calibrib calibrii calibriz calibri; do
        mv "$fonts/$lower.ttf.part" "$fonts/$lower.ttf" || exit 1
    done
)

install_gecko() (
    local version=2.47.4 checksum=26cecc47706b091908f7f814bddb074c61beb8063318e9efc5a7f789857793d6
    local gecko="$WINEPREFIX/drive_c/windows/syswow64/gecko/$version/wine_gecko" temporary
    # The launcher is 32-bit; Wine's own MSHTML declares the Gecko version it needs.
    LC_ALL=C grep -aqF "Wine Gecko $version" "$WINEPREFIX/drive_c/windows/syswow64/mshtml.dll" \
        || die "This Wine needs another Gecko version; update the Skhid setup script. See $log"
    if [[ -f "$gecko/xul.dll" && -f "$gecko/VERSION" && $(<"$gecko/VERSION") == "Wine Gecko $version" ]]; then
        return
    fi
    require_command curl
    require_command sha256sum
    temporary=$(mktemp -d "$WINEPREFIX/drive_c/skhid-gecko.XXXXXX")
    trap 'rm -rf -- "$temporary"' EXIT
    echo 'Installing Wine Gecko for the launcher...'
    curl --fail --location --proto '=https' --proto-redir '=https' \
        --connect-timeout 15 --max-time 300 --retry 2 --output "$temporary/gecko.msi" \
        "https://dl.winehq.org/wine/wine-gecko/$version/wine-gecko-$version-x86.msi" >>"$log" 2>&1 \
        || die "Gecko download failed. Run again to retry; see $log"
    printf '%s  %s\n' "$checksum" "$temporary/gecko.msi" | sha256sum -c - >>"$log" 2>&1 \
        || die "Gecko download checksum failed. Run again to retry; see $log"
    WINEDLLOVERRIDES="$WINEDLLOVERRIDES;winedbg.exe=d" \
        timeout 180 "$WINE" msiexec /i "C:\\${temporary##*/}\\gecko.msi" /qn /norestart >>"$log" 2>&1 \
        || die "Gecko installation failed. Run again to retry; see $log"
    [[ -f "$gecko/xul.dll" && -f "$gecko/VERSION" && $(<"$gecko/VERSION") == "Wine Gecko $version" ]] \
        || die "Gecko installation is incomplete. Run again to retry; see $log"
)

start_game() {
    local -a args
    # resources.db's patches, the ones the server lists, must be in place first:
    # the exe of a release needs the content of its patches. The updater checks
    # them (it reads only); no updater beside this script, as without the
    # launcher: no check.
    if [[ -f updater_skhid.exe && ! -L updater_skhid.exe ]] \
        && ! "$WINE" updater_skhid.exe ready quiet >>"$log" 2>&1; then
        die "Skhid has not finished updating the game's files (game/resources.db.patch_*), so the game is not started.
Start the launcher (bash Skhid.sh launcher, or bash play_skhid.sh launcher): it finishes the update.
Details: the newest game/logs/updater_skhid.<date>.log"
    fi
    echo "Starting Survarium. Log: $log"
    args=(-minimum_resources_memory_size=768)
    [[ -z "$server" ]] || args+=("-server=$server")
    if [[ -f updater_skhid.relay ]]; then
        # `wait`: the updater stays until the game ends, with its exit status.
        "$WINE" updater_skhid.exe play wait quiet "${args[@]}" >>"$log" 2>&1 \
            || die "Cannot reach the game server, or the game exited with an error.
See $log and the newest game/logs/updater_skhid.<date>.log"
        return
    fi
    "$WINE" "$exe" "${args[@]}" >>"$log" 2>&1 \
        || die "Game exited with an error. See $log"
}

# The crash files a game started since $1 (seconds since the epoch) wrote
# beside the exe. The launcher has closed by now; the game may still run, so
# wait for it.
print_crashes() {
    local started=$1 file
    local -a found
    "$WINESERVER" -w || true
    mapfile -t found < <(find "$PWD" -maxdepth 1 -type f -name 'SRP-crash-*' \
        ! -name '*.part' -newermt "@$started" 2>/dev/null | sort)
    if ((${#found[@]})); then
        echo 'Crash reports and full-memory dumps of this run:'
        for file in "${found[@]}"; do
            case $file in
                *.zip) echo "    $file  (a crash ZIP: send this to a new post in #bugreports)" ;;
                *.dmp) echo "    $file  (the whole memory: keep it, do not post it; give its path when asked)" ;;
                *.txt) echo "    $file  (the crash report: send this to a new post in #bugreports)" ;;
                *) echo "    $file" ;;
            esac
        done
    else
        echo 'No crash in this run.'
    fi
}

main() {
    local exe=survarium_skhid.exe mode=${1-} log file
    cd -- "$(dirname -- "${BASH_SOURCE[0]}")"
    [[ -f "$exe" && ! -L "$exe" ]] || die "Put this script beside $exe."
    [[ $# -le 1 && ( -z $mode || $mode == launcher ) ]] || die 'Usage: bash play_skhid.sh [launcher]'
    case ${SKHID_CRASH_DUMP-} in
        '') unset SKHID_CRASH_DUMP ;;
        full) export SKHID_CRASH_DUMP ;;
        *) die "SKHID_CRASH_DUMP=$SKHID_CRASH_DUMP: the one value is full (whole-memory crash dumps); leave it unset for players' dumps." ;;
    esac
    if [[ $mode == launcher ]]; then
        for file in launcher_skhid.exe updater_skhid.exe; do
            [[ -f "$file" && ! -L "$file" ]] || die "Put $file beside this script to use the launcher."
        done
    fi
    exec 9>.skhid-launcher.lock
    flock -n 9 || die 'This launcher is already running.'

    configure_wine
    if [[ ${SKHID_CRASH_DUMP-} == full ]]; then
        echo 'SKHID_CRASH_DUMP=full: a crash writes a full-memory dump beside the game.'
        # shellcheck disable=SC2064 # the start time, now
        trap "print_crashes $(date +%s)" EXIT
    fi
    prepare_prefix
    install_dxvk
    export WINEDLLOVERRIDES="$WINEDLLOVERRIDES;d3d8,d3d9,d3d10core,d3d11,dxgi=n,b"
    prepare_settings
    install_calibri
    if [[ $mode == launcher ]]; then
        install_gecko
        echo "Starting the Skhid launcher. Log: $log"
        "$WINE" launcher_skhid.exe >>"$log" 2>&1 \
            || die "Launcher exited with an error. See $log"
    else
        start_game
    fi
}

if [[ ${BASH_SOURCE[0]} == "$0" ]]; then
    main "$@"
fi
