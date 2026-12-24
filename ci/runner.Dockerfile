# Fabrica builds this from stdin with no build context, so it cannot copy or add repo files.
ARG FABRICA_BASE
FROM ${FABRICA_BASE}

ARG NIGHTLY=nightly-2026-12-22
ARG CARGO_FUZZ_VERSION=0.13.2

USER root
RUN set -eu; \
    apt-get update; \
    apt-get install -y --no-install-recommends g++; \
    rm -rf /var/lib/apt/lists/*

USER runner
# ~/.cargo/registry links into the job's cache volume, which a build doesn't mount.
RUN set -eu; \
    rustup toolchain install "${NIGHTLY}" --profile minimal; \
    cargo_home="$(mktemp -d)"; \
    CARGO_HOME="$cargo_home" cargo install cargo-fuzz --version "${CARGO_FUZZ_VERSION}" --locked --root "$HOME/.cargo"; \
    rm -rf "$cargo_home"; \
    cargo "+${NIGHTLY}" fuzz --version; \
    c++ --version
