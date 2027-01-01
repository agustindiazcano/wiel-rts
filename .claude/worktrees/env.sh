# Use Rust from PATH by default. Set WIEL_RTS_TOOLCHAIN_DIR to opt into a separate toolchain.
if [ -n "${WIEL_RTS_TOOLCHAIN_DIR:-}" ]; then
    export CARGO_HOME="$WIEL_RTS_TOOLCHAIN_DIR/cargo"
    export RUSTUP_HOME="$WIEL_RTS_TOOLCHAIN_DIR/rustup"
    export PATH="$CARGO_HOME/bin:$WIEL_RTS_TOOLCHAIN_DIR/w64devkit/bin:$PATH"
fi
