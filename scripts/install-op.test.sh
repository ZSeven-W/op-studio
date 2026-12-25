#!/usr/bin/env bash
# Exercise the Unix installer without network access or system-wide writes.
set -euo pipefail

installer="$(cd "$(dirname "$0")" && pwd)/install-op.sh"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
mkdir -p "$root/bin" "$root/archive" "$root/standalone bin"
printf '#!/usr/bin/env bash\necho "OP Studio fixture"\n' > "$root/archive/op"
tar -czf "$root/cli.tar.gz" -C "$root/archive" op
export OP_TEST_ARCHIVE="$root/cli.tar.gz"
cat > "$root/bin/curl" <<'CURL'
#!/usr/bin/env bash
set -eu
while [[ $# -gt 0 ]]; do
  if [[ $1 == -o ]]; then cp "$OP_TEST_ARCHIVE" "$2"; exit; fi
  shift
done
exit 1
CURL
chmod +x "$root/bin/curl"
export PATH="$root/bin:$PATH" OP_VERSION=1.2.3
unset OP_CLI_NAME
export INSTALL_DIR="$root/default"
bash "$installer" > "$root/default.log"
[[ "$("$INSTALL_DIR/op")" == "OP Studio fixture" ]]

export INSTALL_DIR="$root/standalone bin"
printf '#!/usr/bin/env bash\necho "existing CLI"\n' > "$INSTALL_DIR/op"
chmod +x "$INSTALL_DIR/op"
OP_CLI_NAME=opstudio bash "$installer" > "$root/coexist.log"
[[ "$("$INSTALL_DIR/op")" == "existing CLI" ]]
[[ "$("$INSTALL_DIR/opstudio")" == "OP Studio fixture" ]]
grep -Fq "'opstudio --version'" "$root/coexist.log"

if OP_CLI_NAME="../unexpected" bash "$installer" > "$root/invalid.log" 2>&1; then
  echo "installer accepted an unsupported CLI name" >&2
  exit 1
fi
[[ ! -e "$root/unexpected" ]]
grep -Fq "OP_CLI_NAME" "$root/invalid.log"
