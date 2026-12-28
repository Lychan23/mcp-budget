#!/usr/bin/env sh
set -eu

REPO="${MCP_BUDGET_REPO:-Lychan23/mcp-budget}"
INSTALL_DIR="${MCP_BUDGET_INSTALL_DIR:-$HOME/.local/bin}"

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS" in
  Linux)  OS_PART="unknown-linux-gnu" ;;
  Darwin) OS_PART="apple-darwin" ;;
  *)
    echo "error: unsupported OS: $OS" >&2
    exit 1
    ;;
esac

case "$ARCH" in
  x86_64|amd64) ARCH_PART="x86_64" ;;
  arm64|aarch64) ARCH_PART="aarch64" ;;
  *)
    echo "error: unsupported architecture: $ARCH" >&2
    exit 1
    ;;
esac

TARGET="${ARCH_PART}-${OS_PART}"
ARCHIVE="mcp-budget-${TARGET}.tar.gz"

if [ -n "${MCP_BUDGET_VERSION:-}" ]; then
  URL="https://github.com/${REPO}/releases/download/${MCP_BUDGET_VERSION}/${ARCHIVE}"
else
  URL="https://github.com/${REPO}/releases/latest/download/${ARCHIVE}"
fi

TMPDIR="$(mktemp -d)"
trap 'rm -rf "$TMPDIR"' EXIT

echo "Downloading mcp-budget (${TARGET})..."
curl -fsSL "$URL" -o "${TMPDIR}/${ARCHIVE}"
tar -xzf "${TMPDIR}/${ARCHIVE}" -C "$TMPDIR"

mkdir -p "$INSTALL_DIR"
mv "${TMPDIR}/mcp-budget" "${INSTALL_DIR}/mcp-budget"
chmod +x "${INSTALL_DIR}/mcp-budget"

echo "Installed mcp-budget to ${INSTALL_DIR}/mcp-budget"
case ":$PATH:" in
  *":${INSTALL_DIR}:"*) ;;
  *)
    echo "Add ${INSTALL_DIR} to your PATH if needed:"
    echo "  export PATH=\"${INSTALL_DIR}:\$PATH\""
    ;;
esac
