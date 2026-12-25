# SPDX-License-Identifier: LicenseRef-MIT-NC
# Fedora 42 只用于 rpmbuild 打包（二进制在 Ubuntu 24.04 构建以保持 glibc 2.39 基线）。
FROM fedora:42
RUN dnf install -y --setopt=install_weak_deps=False rpm-build tar gzip coreutils python3 && \
    dnf clean all
WORKDIR /rpmbuild
ENTRYPOINT ["/bin/bash", "-c"]
