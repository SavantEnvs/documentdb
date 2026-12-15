#!/usr/bin/env bash
#
# mayhem/build.sh — documentdb: build the ADDITIVE cargo-fuzz targets over the Rust gateway
# (pg_documentdb_gw/documentdb_gateway_core) as ASan libFuzzer binaries, and the known-answer
# probe mayhem/test.sh runs.
#
#   /mayhem/gw_parse_request — one Mongo wire frame (header + OP_MSG/OP_QUERY/OP_INSERT body)
#                              -> Header::read_from -> RequestMessage -> parse_request /
#                              parse_request_payload (pre-auth network input).
#   /mayhem/gw_bson_text     — raw BSON scanner + bounded text renderer over a document.
#   /mayhem/kat              — dynamically linked known-answer probe (normal flags).
#   + upstream's documentdb_gateway_core unit tests (built, not run).
#
# Air-gapped (SPEC §6.5): the first (online) build fills $CARGO_HOME=/opt/toolchains/rust/cargo;
# the offline PATCH re-run resolves from it (rlenv exports CARGO_NET_OFFLINE=true), so no
# --offline here. Idempotent: cargo rebuilds incrementally, every copy is cp -f.
set -euo pipefail
[ -n "${SOURCE_DATE_EPOCH:-}" ] || unset SOURCE_DATE_EPOCH

: "${MAYHEM_JOBS:=$(nproc)}"
export CARGO_BUILD_JOBS="$MAYHEM_JOBS"
: "${SRC:=/mayhem}"
cd "$SRC"

# $SANITIZER_FLAGS is the base image's clang contract; rustc ignores it and gets ASan through
# RUSTFLAGS (-Zsanitizer=address) below. Printed for the build log only.
echo "SANITIZER_FLAGS (clang contract; Rust uses RUSTFLAGS)=${SANITIZER_FLAGS:-}"

# Upstream's root rust-toolchain.toml pins stable 1.97, which rustup would apply to every bare
# `cargo` under this tree; -Zsanitizer needs the nightly, so always pass +toolchain.
: "${RUST_FUZZ_TOOLCHAIN:?RUST_FUZZ_TOOLCHAIN must be set by mayhem/Dockerfile}"

# DWARF<=3 (SPEC §6.2 item 10): link through the cc-wrapper that prepends a -gdwarf-3 anchor CU.
: "${RUST_DEBUG_FLAGS:=-Cdebuginfo=2 -Clinker=/opt/toolchains/rust/dwarf3/cc-wrapper.sh}"
BASE_RUSTFLAGS="${RUSTFLAGS:-}"

# LeakSanitizer off at build time: mayhem/lsan_off.c's __lsan_is_turned_off() hook, linked into
# every fuzz binary (the object lives in the gitignored cargo target dir).
mkdir -p mayhem/fuzz/target
LSAN_OFF_OBJ="$SRC/mayhem/fuzz/target/lsan_off.o"
${CC:-clang} ${SANITIZER_FLAGS-} -g -gdwarf-3 -fPIC -c mayhem/lsan_off.c -o "$LSAN_OFF_OBJ"

export RUSTFLAGS="$BASE_RUSTFLAGS --cfg fuzzing -Zsanitizer=address -Cforce-frame-pointers $RUST_DEBUG_FLAGS -Clink-arg=$LSAN_OFF_OBJ"

FUZZ_DIR="mayhem/fuzz"
TRIPLE="x86_64-unknown-linux-gnu"
for t in gw_parse_request gw_bson_text; do
  echo "--- cargo fuzz build $t ---"
  cargo "+$RUST_FUZZ_TOOLCHAIN" fuzz build --fuzz-dir "$FUZZ_DIR" -O --debug-assertions "$t"
  bin="$SRC/$FUZZ_DIR/target/$TRIPLE/release/$t"
  [ -x "$bin" ] || { echo "ERROR: fuzz binary not found at $bin" >&2; exit 1; }
  cp -f "$bin" "/mayhem/$t"
done

# KAT probe: normal flags (no sanitizer, no fuzzing cfg) — it is the functional oracle.
echo "--- building /mayhem/kat ---"
( cd mayhem/kat && RUSTFLAGS="$BASE_RUSTFLAGS" cargo "+$RUST_FUZZ_TOOLCHAIN" build --release )
cp -f mayhem/kat/target/release/kat /mayhem/kat
file /mayhem/kat | grep -q 'dynamically linked' || { echo "FATAL: /mayhem/kat must be dynamically linked (sabotage check)" >&2; exit 1; }

# Upstream's own unit tests for the gateway core crate (normal flags), built only; test.sh runs them.
echo "--- building documentdb_gateway_core unit tests ---"
( cd pg_documentdb_gw && RUSTFLAGS="$BASE_RUSTFLAGS" cargo "+$RUST_FUZZ_TOOLCHAIN" test -p documentdb_gateway_core --lib --no-run )

ls -la /mayhem/gw_parse_request /mayhem/gw_bson_text /mayhem/kat
echo "build.sh complete"
