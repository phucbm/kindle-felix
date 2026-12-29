#!/bin/sh
# Builds both programs for the Kindle into build/. Needs rustup, zig and cargo-zigbuild; on a Mac:
# brew install rustup zig && cargo install cargo-zigbuild && rustup target add armv7-unknown-linux-musleabihf
set -e
cd "$(dirname "$0")"; mkdir -p build target
# No font library of the system: the fonts are inside. And no folder names of this computer in the program.
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME/.cargo=cargo$(printf '\037')--remap-path-prefix=$HOME/.rustup=rustup$(printf '\037')--remap-path-prefix=$PWD=felix"
RUST_FONTCONFIG_DLOPEN=1 CARGO_TARGET_DIR=target/kindle cargo zigbuild --release --target armv7-unknown-linux-musleabihf
cp target/kindle/armv7-unknown-linux-musleabihf/release/felix-app build/
[ -f build/felix-ssh ] && exit
V=2026.95; SUM=931b8ed5e8f5493951af656bf0e52164e7cc49a073f8942fabb580472680ad36
cd target; curl -sfL -o dropbear.tar.bz2 https://matt.ucc.asn.au/dropbear/releases/dropbear-$V.tar.bz2
[ "$(shasum -a 256 dropbear.tar.bz2 | cut -d' ' -f1)" = $SUM ] || { echo "Not the Dropbear we know." >&2; exit 1; }
tar xjf dropbear.tar.bz2; cd dropbear-$V; cp ../../ssh-options.h localoptions.h
# The Paperwhite 4 has a Cortex-A9: one built for an A7 stops with "Illegal instruction".
./configure --host=arm-linux-musleabihf --disable-zlib --disable-syslog --disable-pam --disable-lastlog --disable-utmp --disable-utmpx --disable-wtmp --disable-wtmpx --disable-shadow --enable-static \
  CC="zig cc -target arm-linux-musleabihf -mcpu=cortex_a9" AR="zig ar" RANLIB="zig ranlib" CFLAGS=-Os LDFLAGS="-static -s" >/dev/null
make -j4 PROGRAMS=dropbear >/dev/null; cp dropbear ../../build/felix-ssh
