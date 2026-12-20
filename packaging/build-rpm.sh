#!/usr/bin/env bash
# 用当前 dist/deb-root 的已构建文件树打一个通用 RPM（Fedora 42 Docker 里跑 rpmbuild）。
# 先运行 packaging/build-deb.sh（它会构建二进制、私有 FFmpeg 与文档树）。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="${VERSION:-$(awk -F'"' '/^version = /{print $2; exit}' crates/wallpaper-hub/Cargo.toml)}"
STAGE="$ROOT/dist/deb-root"
[[ -d "$STAGE/usr" && -x "$STAGE/usr/bin/we-native" ]] || {
  echo "missing staged tree at $STAGE; run packaging/build-deb.sh first" >&2
  exit 1
}

RPMTOP="$ROOT/dist/rpmbuild"
rm -rf "$RPMTOP"
mkdir -p "$RPMTOP"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}
tar -C "$STAGE" --exclude=DEBIAN -czf "$RPMTOP/SOURCES/wallpaper-hub-${VERSION}-files.tar.gz" .
cp packaging/rpm/wallpaper-hub.spec "$RPMTOP/SPECS/wallpaper-hub.spec"

IMAGE="wallpaper-hub-rpmbuild:build"
echo "[build-rpm] docker build $IMAGE"
docker build -t "$IMAGE" "$ROOT/packaging/rpm"

echo "[build-rpm] rpmbuild $VERSION"
docker run --rm --user "$(id -u):$(id -g)" --env HOME=/tmp -v "$RPMTOP:/rpmbuild" "$IMAGE" \
  "rpmbuild -bb --define '_version $VERSION' --define '_topdir /rpmbuild' /rpmbuild/SPECS/wallpaper-hub.spec"

OUT="$ROOT/dist/wallpaper-hub-${VERSION}-1.x86_64.rpm"
cp -fv "$RPMTOP/RPMS/x86_64/wallpaper-hub-${VERSION}-1.x86_64.rpm" "$OUT"
docker rmi "$IMAGE" >/dev/null 2>&1 || true
if [[ "${CLEAN_CACHE:-0}" == "1" ]]; then
  docker builder prune -f >/dev/null 2>&1 || true
fi
echo "[build-rpm] done: $OUT"
ls -lh "$OUT"
