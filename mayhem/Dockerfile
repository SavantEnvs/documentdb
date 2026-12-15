# syntax=docker/dockerfile:1.7
#
# Commit-image Dockerfile for documentdb (RUST targets: the pg_documentdb_gw gateway's wire
# protocol parser). Builds on the org base, adds a pinned Rust nightly + cargo-fuzz under
# /opt/toolchains/rust (CARGO_HOME/RUSTUP_HOME there, $HOME-independent, so the air-gapped
# PATCH re-run of mayhem/build.sh finds the cargo registry the first build populated), a
# DWARF3 anchor object for the link, then runs mayhem/build.sh and mayhem/test.sh.
#
#   DOCKER_BUILDKIT=1 docker build -f mayhem/Dockerfile --build-arg COMMIT=$(git rev-parse HEAD) -t documentdb-commit:test .

FROM ghcr.io/savantenvs/base:20261023

ARG COMMIT
ARG REPO_URL
# SOURCE_DATE_EPOCH stays an ARG (never an ENV — an empty ENV breaks clang). build.sh unsets it when empty.
ARG SOURCE_DATE_EPOCH
# Undefaulted (no '=') so the base ENV default flows through unless --build-arg overrides it.
ARG SANITIZER_FLAGS

# ── Rust toolchain @ a FIXED, lockable, $HOME-independent prefix ───────────────────────────
# Nightly is required for -Zsanitizer=address (the OSS-Fuzz Rust ASan path). Pinned by DATE
# for a reproducible build; recent enough for the gateway's dependency set (upstream pins 1.97).
ARG RUST_CHANNEL=nightly-2026-11-15
ARG CARGO_FUZZ_VERSION=0.13.2

ENV RUSTUP_HOME=/opt/toolchains/rust/rustup \
    CARGO_HOME=/opt/toolchains/rust/cargo \
    PATH=/opt/toolchains/rust/cargo/bin:${PATH} \
    RUST_FUZZ_TOOLCHAIN=${RUST_CHANNEL}

USER root
RUN install -d /opt/toolchains/rust \
 && curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs -o /tmp/rustup-init.sh \
 && sh /tmp/rustup-init.sh -y --no-modify-path --profile minimal \
        --default-toolchain "${RUST_CHANNEL}" \
 && rustup component add rust-src --toolchain "${RUST_CHANNEL}" \
 && cargo install cargo-fuzz --version "${CARGO_FUZZ_VERSION}" --locked \
 && rm -f /tmp/rustup-init.sh \
 # The commit build AND the air-gapped PATCH re-run run as `mayhem` (2000): it must read the
 # toolchain and read/refresh the cargo registry cache, so hand the whole prefix to 2000.
 && chown -R 2000:2000 /opt/toolchains/rust

# ── DWARF<4 anchor object (SPEC §6.2 item 10) ──────────────────────────────────────────────
# cargo-fuzz's ASan runtime archive and rustc's own code generation both emit CUs at
# DWARF4/5; Mayhem's triage reads DWARF<=3, and the gate reads the FIRST .debug_info CU only.
# Compile a tiny, real (non-empty — a CU DIE is only emitted when the TU defines something)
# translation unit at -gdwarf-3 once here; mayhem/build.sh links it in FIRST via a `-Clinker`
# cc-wrapper that PREPENDS this object ahead of every other link input — empirically, prepend
# (not append) is required for its CU to land at .debug_info offset 0, which is what
# `readelf --debug-dump=info | grep -m1 Version:` (the gate's check) reads.
RUN install -d /opt/toolchains/rust/dwarf3 \
 && printf 'int __mayhem_dwarf3_anchor;\n' > /tmp/anchor.c \
 && clang -g -gdwarf-3 -c /tmp/anchor.c -o /opt/toolchains/rust/dwarf3/anchor.o \
 && rm -f /tmp/anchor.c \
 && printf '#!/bin/sh\nexec clang /opt/toolchains/rust/dwarf3/anchor.o "$@"\n' \
        > /opt/toolchains/rust/dwarf3/cc-wrapper.sh \
 && chmod +x /opt/toolchains/rust/dwarf3/cc-wrapper.sh \
 && chown -R 2000:2000 /opt/toolchains/rust/dwarf3

# Source enters from the build CONTEXT (CI checkout): the FULL repo (incl. .git) → /mayhem.
USER mayhem
WORKDIR /mayhem
COPY --chown=2000:2000 . /mayhem

# Upstream's root rust-toolchain.toml pins stable "1.97"; every cargo call in mayhem/build.sh
# and mayhem/test.sh passes `+$RUST_FUZZ_TOOLCHAIN` explicitly so that pin never applies (it
# would also make rustup go to the network for an uninstalled toolchain on the offline re-run).
# Populates $CARGO_HOME (online, this first build) and builds the sanitized fuzz target(s).
RUN bash mayhem/build.sh

# Run the project's functional suite at build time IF present (a failing suite fails the build).
RUN if [ -f mayhem/test.sh ]; then bash mayhem/test.sh; else echo "no mayhem/test.sh — repo ships no functional tests"; fi

LABEL org.opencontainers.image.source="${REPO_URL}" \
      org.opencontainers.image.revision="${COMMIT}" \
      rlenv.tier="commit" \
      rlenv.source_date_epoch="${SOURCE_DATE_EPOCH}" \
      rlenv.user="mayhem"

USER mayhem
WORKDIR /mayhem
