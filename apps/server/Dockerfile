# syntax=docker/dockerfile:1
#
# The kuducash-server image, published by .github/workflows/docker.yml (docs/release.md).
# It is assembled from a release's server packages, not built from source: the build
# context is a folder holding kuducash-server-<VERSION>-linux-x86_64.tar.gz and
# kuducash-server-<VERSION>-linux-arm64.tar.gz. Nothing runs on the target platform, so a
# multi-platform build needs no emulation.

# Base images are pinned by digest; the comment names the tag.
FROM --platform=$BUILDPLATFORM debian:trixie-slim@sha256:353279db7fe205451ab3aaf24621c31ce51c344b72fc8a1e9e8003dc03833747 AS unpack
ARG VERSION
ARG TARGETARCH
COPY kuducash-server-${VERSION}-linux-*.tar.gz /packages/
RUN set -eu; \
    case "$TARGETARCH" in amd64) arch=x86_64 ;; arm64) arch=arm64 ;; *) exit 1 ;; esac; \
    mkdir -p /out/app /out/books; \
    tar -xzf "/packages/kuducash-server-${VERSION}-linux-${arch}.tar.gz" -C /out/app --strip-components=1

# distroless/cc: glibc and libgcc, no shell; runs as the user nonroot (65532).
FROM gcr.io/distroless/cc-debian13:nonroot@sha256:147226966a55b5d45e282d5c504872f2b0abcc2ef2a3a7eba44f8e175f872bdd
ARG VERSION
LABEL org.opencontainers.image.title="kuducash-server" \
      org.opencontainers.image.description="KuduCash web mode: a single-user server for encrypted books" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.licenses="AGPL-3.0-or-later" \
      org.opencontainers.image.source="https://github.com/newcat/kuducash"
# The program stays root's, so the server can't change it; the books folder is its own.
COPY --from=unpack /out/app /app
COPY --from=unpack --chown=65532:65532 /out/books /books
ENV KUDUCASH_BOOKS_FOLDER=/books \
    KUDUCASH_UI_FOLDER=/app/ui
VOLUME /books
EXPOSE 7342
WORKDIR /app
ENTRYPOINT ["/app/kuducash-server"]
