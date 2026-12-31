#!/usr/bin/env bash
# Install the pinned actionlint on a Linux Actions runner. ci.yml and tests.yml share it.
set -euo pipefail
version=1.7.12
case "$(uname -m)" in
  x86_64) arch=amd64 ;;
  aarch64) arch=arm64 ;;
  *) echo 'Unsupported Linux architecture' >&2; exit 1 ;;
esac
install_dir="$(mktemp -d)"
asset="actionlint_${version}_linux_${arch}.tar.gz"
release_url="https://github.com/rhysd/actionlint/releases/download/v${version}"
curl -fsSL --retry 3 "$release_url/$asset" -o "$install_dir/$asset"
curl -fsSL --retry 3 "$release_url/actionlint_${version}_checksums.txt" -o "$install_dir/checksums.txt"
(cd "$install_dir" && sha256sum --ignore-missing -c checksums.txt)
tar -xzf "$install_dir/$asset" -C "$install_dir" actionlint
echo "$install_dir" >> "$GITHUB_PATH"
