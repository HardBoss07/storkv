#!/bin/sh
# Install the StorKV binaries from a GitHub release.
set -eu

REPO="HardBoss07/storkv"
BINARIES="storkvd storkvctl storkv-top"
INSTALL_DIR="${STORKV_INSTALL_DIR:-$HOME/.local/bin}"

fail() {
    printf 'error: %s\n' "$1" >&2
    exit 1
}

fetch() {
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL "$1" -o "$2"
    elif command -v wget >/dev/null 2>&1; then
        wget -qO "$2" "$1"
    else
        fail "curl or wget is required"
    fi
}

fetch_stdout() {
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL "$1"
    elif command -v wget >/dev/null 2>&1; then
        wget -qO- "$1"
    else
        fail "curl or wget is required"
    fi
}

resolve_version() {
    if [ -n "${STORKV_VERSION:-}" ]; then
        printf '%s' "${STORKV_VERSION#v}"
        return
    fi
    api="https://api.github.com/repos/${REPO}/releases/latest"
    tag=$(fetch_stdout "$api" | sed -n 's/.*"tag_name": *"v\{0,1\}\([^"]*\)".*/\1/p' | head -n 1)
    if [ -z "$tag" ]; then
        fail "no published release found; set STORKV_VERSION to install a specific version"
    fi
    printf '%s' "$tag"
}

detect_target() {
    os=$(uname -s)
    arch=$(uname -m)
    case "$os" in
        Linux)
            case "$arch" in
                x86_64 | amd64)
                    if [ -f /etc/alpine-release ] || ldd --version 2>&1 | grep -qi musl; then
                        printf 'x86_64-unknown-linux-musl'
                    else
                        printf 'x86_64-unknown-linux-gnu'
                    fi
                    ;;
                aarch64 | arm64) printf 'aarch64-unknown-linux-gnu' ;;
                *) fail "unsupported Linux architecture: $arch" ;;
            esac
            ;;
        Darwin)
            case "$arch" in
                x86_64) printf 'x86_64-apple-darwin' ;;
                arm64 | aarch64) printf 'aarch64-apple-darwin' ;;
                *) fail "unsupported macOS architecture: $arch" ;;
            esac
            ;;
        *) fail "unsupported operating system: $os" ;;
    esac
}

VERSION=$(resolve_version)
TARGET=$(detect_target)
ARCHIVE="storkv-${VERSION}-${TARGET}.tar.gz"
BASE_URL="https://github.com/${REPO}/releases/download/v${VERSION}"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT INT TERM

printf 'Downloading StorKV %s for %s\n' "$VERSION" "$TARGET"
fetch "${BASE_URL}/${ARCHIVE}" "$tmp/$ARCHIVE"
fetch "${BASE_URL}/SHA256SUMS.txt" "$tmp/SHA256SUMS.txt"

expected=$(grep " ${ARCHIVE}\$" "$tmp/SHA256SUMS.txt" | awk '{print $1}' | head -n 1)
if [ -z "$expected" ]; then
    fail "checksum for ${ARCHIVE} is missing"
fi
(
    cd "$tmp"
    if command -v sha256sum >/dev/null 2>&1; then
        printf '%s  %s\n' "$expected" "$ARCHIVE" | sha256sum -c -
    elif command -v shasum >/dev/null 2>&1; then
        printf '%s  %s\n' "$expected" "$ARCHIVE" | shasum -a 256 -c -
    else
        fail "sha256sum or shasum is required"
    fi
)

tar -xzf "$tmp/$ARCHIVE" -C "$tmp"
stage="$tmp/storkv-${VERSION}-${TARGET}"
mkdir -p "$INSTALL_DIR"
for binary in $BINARIES; do
    cp "$stage/$binary" "$INSTALL_DIR/$binary"
    chmod 0755 "$INSTALL_DIR/$binary"
done

printf 'Installed StorKV %s into %s\n' "$VERSION" "$INSTALL_DIR"
case ":${PATH:-}:" in
    *":${INSTALL_DIR}:"*) ;;
    *)
        printf 'Add it to your PATH:\n  export PATH="%s:$PATH"\n' "$INSTALL_DIR"
        ;;
esac
