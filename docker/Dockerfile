FROM ubuntu:24.04

ARG RUST_VERSION=stable
ARG BUILDROOT_VERSION=2026.02.3

# The base image lags behind Ubuntu's security fixes.
RUN apt-get update && apt-get upgrade -y && apt-get install -y --no-install-recommends \
    bash bc binutils build-essential bzip2 ca-certificates cmake cpio curl diffutils dosfstools file \
    findutils fonts-comfortaa fonts-ibm-plex fonts-inter fonts-lato fonts-quicksand git gzip libncurses-dev mtools patch perl python3 qemu-system-arm qemu-system-x86 rsync sed tar \
    unzip wget which xz-utils \
    clang libclang-dev llvm-dev m4 gperf pkg-config \
    libegl1-mesa-dev libgles2-mesa-dev libgl1-mesa-dri libfontconfig1-dev libfreetype-dev \
    libssl-dev libdbus-1-dev libudev-dev libunwind-dev liblzma-dev fonts-dejavu-core \
    && rm -rf /var/lib/apt/lists/*

ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo PATH=/usr/local/cargo/bin:$PATH
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
    | sh -s -- -y --no-modify-path --profile minimal --default-toolchain ${RUST_VERSION} \
        -c rustfmt -c clippy -t x86_64-unknown-linux-musl -t aarch64-unknown-linux-musl

RUN git clone --depth 1 --branch ${BUILDROOT_VERSION} \
    https://gitlab.com/buildroot.org/buildroot.git /opt/buildroot

# Buildroot refuses to build some host tools as root.
# Uses the image's existing uid 1000 user.
RUN \
    mkdir -p /work/target /work/br-output /work/dl /work/cargo \
    && chown -R ubuntu:ubuntu /work

ENV CARGO_HOME=/work/cargo CARGO_TARGET_DIR=/work/target BR2_DL_DIR=/work/dl
USER ubuntu
WORKDIR /src

# Last, so that changing it rebuilds nothing else. By it scripts/image.sh knows which old
# images are this project's to remove.
LABEL org.rustdroid.image=dev
