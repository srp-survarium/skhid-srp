# syntax=docker/dockerfile:1
# srp for the Survarium 0.26g client (login TCP, lobby UDP, match UDP and the
# web page in one process), as one small non-root image.
#   docker build -t srp-026g .
# Run it through docker-compose.yml (see docs/DEPLOY.md).
# Its own image name, compose project, volume and ports keep it apart from any
# other server on the host.

FROM rust:1-slim-bookworm AS build
RUN apt-get update \
 && apt-get install -y --no-install-recommends pkg-config libssl-dev build-essential \
 && rm -rf /var/lib/apt/lists/*
# The compiler is the pinned nightly of rust-toolchain.toml, the one the exe and the dev shell build with: the crates the
# server shares with the exe (engine-math) may use what only it takes. The file lies in no folder above /src, so that only
# this line reads it and cargo asks for none of its components.
COPY rust-toolchain.toml /opt/toolchain/rust-toolchain.toml
RUN channel=$(sed -n 's/^channel *= *"\(.*\)"/\1/p' /opt/toolchain/rust-toolchain.toml) \
 && test -n "$channel" \
 && rustup toolchain install "$channel" --profile minimal \
 && rustup default "$channel"
WORKDIR /src
COPY Cargo.toml Cargo.lock flake.nix flake.lock ./
COPY crates crates
COPY client-voice client-voice
COPY servers servers
COPY scripts scripts
COPY resources/binary-config-examples resources/binary-config-examples
COPY resources/game-026g resources/game-026g
# The web server's include_str! of the game's English texts (the admin page).
COPY client-patches/localization/english.tsv client-patches/localization/english.tsv
# The web server's include_bytes! of the set bonus mark (history.rs, the Equipment tab's doll).
COPY flash/lobby_menu/bitmaps/SetBonusMark.png flash/lobby_menu/bitmaps/SetBonusMark.png
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p srp -p match-server --bin srp --bin srp-history-backfill \
 && cp target/release/srp /srp \
 && cp target/release/srp-history-backfill /srp-history-backfill

FROM debian:bookworm-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends libssl3 ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 --no-create-home --shell /usr/sbin/nologin srp \
 && mkdir -p /srv/srp/data \
 && chown srp /srv/srp/data
WORKDIR /srv/srp
COPY --from=build /srp /usr/local/bin/srp
# The history's one-offs on the data volume (`srp-history-backfill plays`,
# docs/notes/match_history.md): run with --entrypoint, srp stopped.
COPY --from=build /srp-history-backfill /usr/local/bin/srp-history-backfill
# The admin pages' country of each address (DB-IP's free table, CC BY 4.0),
# too big to commit: release/build-server fetches it beside the source
# (servers/web-server/networks/build countries countries.tsv), so the build
# stays offline; looked up offline too.
COPY countries.tsv /srv/srp/countries.tsv

USER srp
# The ports the client is told are the ports srp binds (the login answer
# carries the lobby's port, the lobby's Play answer the match server's), so a
# published port must be the same number inside and outside: the compose
# file sets SRP_LOGIN_PORT / SRP_LOBBY_PORT / SRP_MATCH_PORT and publishes
# those. The defaults here are the game's own.
ENV SRP_BIND_HOST=0.0.0.0 \
    SRP_LOGIN_PORT=1234 \
    SRP_LOBBY_PORT=1235 \
    SRP_MATCH_PORT=1236 \
    SRP_LOCAL_PEERS=off \
    SRP_WEB_BIND=0.0.0.0 \
    SRP_WEB_PORT=8088 \
    SRP_LOG_DIR=off \
    SRP_SNAPSHOT_DIR=off \
    SRP_DATA_DIR=/srv/srp/data \
    SRP_COUNTRIES=/srv/srp/countries.tsv
VOLUME /srv/srp/data
# Login (TCP), lobby (UDP), match (UDP), voice (UDP, the match port
# + 1, SRP_VOICE), web page (HTTP).
EXPOSE 1234/tcp 1235/udp 1236/udp 1237/udp 8088/tcp
STOPSIGNAL SIGTERM
ENTRYPOINT ["srp"]
