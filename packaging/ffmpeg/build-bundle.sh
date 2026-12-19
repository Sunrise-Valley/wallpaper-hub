#!/usr/bin/env bash
# 用 Docker 构建私有 FFmpeg 运行时并导出到 scratch/ffmpeg-bundle（include/ + lib/ + licenses/）。
# 构建完立即删除本次镜像与容器（本机内存/磁盘有限）；Docker 构建缓存可用 CLEAN_CACHE=1 清理。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT="${1:-$ROOT/scratch/ffmpeg-bundle}"
IMAGE="wallpaper-hub-ffmpeg:build"

echo "[ffmpeg] docker build $IMAGE"
docker build -t "$IMAGE" "$ROOT/packaging/ffmpeg"

echo "[ffmpeg] export -> $OUT"
rm -rf "$OUT"
mkdir -p "$OUT"
cid="$(docker create "$IMAGE")"
trap 'docker rm -f "$cid" >/dev/null 2>&1 || true' EXIT
docker cp "$cid:/opt/ffmpeg/." "$OUT/"
docker rm "$cid" >/dev/null
trap - EXIT
docker rmi "$IMAGE" >/dev/null 2>&1 || true
if [[ "${CLEAN_CACHE:-0}" == "1" ]]; then
  docker builder prune -f >/dev/null 2>&1 || true
fi

echo "[ffmpeg] done: $OUT"
ls -lh "$OUT/lib"/libav*.so.* 2>/dev/null | head
