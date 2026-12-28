# The development image with Linux and the root filesystem already built, so that nothing has to
# compile the kernel again. Built and pushed by hand; see docs/BUILDING.md.
# Build the base first (docker compose build), then from the repository root:
#   docker build -f docker/prebuilt.Dockerfile -t <name> .
FROM rustdroid-dev
COPY --chown=ubuntu:ubuntu . /src
# Downloads and Rust output are not needed to reuse the tree, and are large.
# The browser's build is kept: it is what takes longest after Linux.
RUN scripts/build.sh && rm -rf /work/dl/* /work/ccache /src/dist \
    && find /work/target -mindepth 1 -maxdepth 1 ! -name browser -exec rm -rf {} +
