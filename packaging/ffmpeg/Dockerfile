# SPDX-License-Identifier: LicenseRef-MIT-NC
# 构建随包分发的私有 FFmpeg 运行时（LGPL-2.1+，无 GPL/nonfree 组件）。
# 基线 Ubuntu 24.04（glibc 2.39）⇒ 产物可在 Debian 13 / Ubuntu 24.04–26.x / forky 上运行。
FROM ubuntu:24.04

ARG FFMPEG_VERSION=8.0.1
ARG FFMPEG_SHA256=05ee0b03119b45c0bdb4df654b96802e909e0a752f72e4fe3794f487229e5a41

ENV DEBIAN_FRONTEND=noninteractive

RUN apt-get update -qq && \
    apt-get install -y --no-install-recommends \
      build-essential pkg-config ca-certificates curl xz-utils nasm patchelf \
      libva-dev libdrm-dev && \
    rm -rf /var/lib/apt/lists/*

WORKDIR /src

RUN curl -fsSL "https://ffmpeg.org/releases/ffmpeg-${FFMPEG_VERSION}.tar.xz" -o ffmpeg.tar.xz && \
    echo "${FFMPEG_SHA256}  ffmpeg.tar.xz" | sha256sum -c - && \
    tar -xf ffmpeg.tar.xz --strip-components=1 && \
    rm ffmpeg.tar.xz

# 保留解码/解复用/解析、滤镜（scale/hwdownload 等）、rawvideo/f32le 输出和
# ffmpeg/ffprobe 可执行文件（内核的 shm 视频兜底与场景音频需要它们）；关闭网络、
# GPL/nonfree 组件。所有库与工具都用 patchelf 设 RUNPATH=$ORIGIN，私有目录自洽。
RUN ./configure \
      --prefix=/opt/ffmpeg \
      --enable-shared --disable-static \
      --disable-ffplay --disable-doc --disable-debug --disable-stripping \
      --disable-network --disable-avdevice \
      --disable-gpl --disable-nonfree \
      --enable-vaapi \
    && make -j2 \
    && make install \
    && mkdir -p /opt/ffmpeg/licenses \
    && cp -f COPYING.LGPLv2.1 COPYING.LGPLv3 LICENSE.md /opt/ffmpeg/licenses/ 2>/dev/null || true \
    && for f in /opt/ffmpeg/lib/lib*.so.*.* /opt/ffmpeg/bin/ffmpeg /opt/ffmpeg/bin/ffprobe; do \
         [ -f "$f" ] && patchelf --set-rpath '$ORIGIN' "$f"; \
       done
