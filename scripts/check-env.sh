#!/bin/sh
# Environment check run before every build (rule 23).
# On a problem: prints a human line, then a machine-readable ENV_ERROR line, and exits 1.

MIN_RUST="1.74.0"
CARGO_BIN="${CARGO_HOME:-$HOME/.cargo}/bin"
# Windows (Git Bash / MSYS2): turn C:\Users\... into /c/Users/... so PATH lookups compare equal
if command -v cygpath >/dev/null 2>&1; then CARGO_BIN=$(cygpath -u "$CARGO_BIN"); fi

fail() { # code found expected fix human
  echo "Environment problem: $5" >&2
  echo "ENV_ERROR code=$1 found=$2 expected=$3 fix=$4" >&2
  exit 1
}

# 1. Shell and its variables
[ -n "$HOME" ] || fail no_home "unset" "HOME_set" "export_HOME" "HOME is not set, so the rustup folders can't be found."
[ -n "$PATH" ] || fail no_path "unset" "PATH_set" "export_PATH" "PATH is empty."

# 2. Required tools: rustup, and cargo/rustc coming from rustup (never a package manager's Rust)
command -v rustup >/dev/null 2>&1 || fail no_rustup "missing" "rustup" "make_setup" "rustup is not installed."
for tool in cargo rustc; do
  p=$(command -v "$tool" 2>/dev/null) || fail "no_$tool" "missing" "$CARGO_BIN/$tool" "make_setup" "$tool is not on PATH."
  case "$p" in
    "$CARGO_BIN"/*) ;;
    *) fail path_order "$p" "$CARGO_BIN/$tool" "put_${CARGO_BIN}_first_in_PATH_and_remove_distro_rust" \
         "$tool resolves to $p, not rustup's $CARGO_BIN. A package-manager Rust is ahead in PATH." ;;
  esac
done

# 3. Versions
v=$(rustc --version 2>/dev/null | awk '{print $2}')
[ -n "$v" ] || fail rustc_broken "no_version" "$MIN_RUST" "rustup_default_stable" "rustc is installed but did not report a version."
lowest=$(printf '%s\n%s\n' "$MIN_RUST" "${v%%-*}" | sort -t. -k1,1n -k2,2n -k3,3n | head -n1)
[ "$lowest" = "$MIN_RUST" ] || fail rust_too_old "$v" ">=$MIN_RUST" "rustup_update_stable" "rustc $v is older than $MIN_RUST."

echo "Environment OK: rustc $v from $CARGO_BIN"
