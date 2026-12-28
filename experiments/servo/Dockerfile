# The system's build image, with what Servo needs on top.
FROM rustdroid-dev:latest
USER root
RUN apt-get update && apt-get install -y --no-install-recommends \
    clang libclang-dev llvm-dev m4 gperf pkg-config \
    libegl1-mesa-dev libgles2-mesa-dev libgl1-mesa-dri libfontconfig1-dev libfreetype-dev \
    libssl-dev libdbus-1-dev libudev-dev libunwind-dev liblzma-dev fonts-dejavu-core \
    && rm -rf /var/lib/apt/lists/*
RUN mkdir -p /work/servo && chown ubuntu:ubuntu /work/servo
ENV CARGO_TARGET_DIR=/work/servo/target
USER ubuntu
