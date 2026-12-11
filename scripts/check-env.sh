#!/bin/sh
# Environment check run before every build (rule 23).
# On a problem: prints a human line, then a machine-readable ENV_ERROR line, and exits 1.

MIN_RUST="1.74.0"

fail() { # code found expected fix human
  echo "Environment problem: $5" >&2
  echo "ENV_ERROR code=$1 found=$2 expected=$3 fix=$4" >&2
  exit 1
}

# 1. Shell and its variables
[ -n "$HOME" ] || fail no_home "unset" "HOME_set" "export_HOME" "HOME is not set, so the rustup folders can't be found."
[ -n "$PATH" ] || fail no_path "unset" "PATH_set" "export_PATH" "PATH is empty."

# 2. Required tools: rustup, and cargo/rustc coming from rustup (never a package manager's Rust)
RUSTUP=$(command -v rustup 2>/dev/null) || fail no_rustup "missing" "rustup" "make_setup" "rustup is not installed."
PROXY_DIR=$(dirname "$RUSTUP")   # rustup's proxies (cargo, rustc) live next to rustup itself
for tool in cargo rustc; do
  p=$(command -v "$tool" 2>/dev/null) || fail "no_$tool" "missing" "$PROXY_DIR/$tool" "make_setup" "$tool is not on PATH."
  [ "$(dirname "$p")" = "$PROXY_DIR" ] || fail path_order "$p" "$PROXY_DIR/$tool" "put_${PROXY_DIR}_first_in_PATH_and_remove_distro_rust" \
    "$tool resolves to $p, not rustup's proxy in $PROXY_DIR. A package-manager Rust is ahead in PATH."
done
# The compiler itself must come from a rustup toolchain, not /usr or a Homebrew rust formula
sysroot=$(rustc --print sysroot 2>/dev/null)
case "$sysroot" in
  *toolchains*) ;;   # backslashes on Windows, slashes elsewhere
  *) fail not_rustup_toolchain "$sysroot" "a_rustup_toolchain" "rustup_default_stable" "rustc runs from $sysroot, which is not a rustup toolchain." ;;
esac

# 3. Versions
v=$(rustc --version 2>/dev/null | awk '{print $2}')
[ -n "$v" ] || fail rustc_broken "no_version" "$MIN_RUST" "rustup_default_stable" "rustc is installed but did not report a version."
lowest=$(printf '%s\n%s\n' "$MIN_RUST" "${v%%-*}" | sort -t. -k1,1n -k2,2n -k3,3n | head -n1)
[ "$lowest" = "$MIN_RUST" ] || fail rust_too_old "$v" ">=$MIN_RUST" "rustup_update_stable" "rustc $v is older than $MIN_RUST."

echo "Environment OK: rustc $v via rustup in $PROXY_DIR"
