ARG C2RUST_LLVM_DEB_VERSION=1:18.1.3-1ubuntu1
FROM ubuntu:24.04@sha256:168a88cc61bdd95c8f871e3903d4e0a525e340c2b28a70dadd6d1503ecc7c391 AS base

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        ca-certificates \
        cmake \
        curl \
        git \
        ninja-build \
        pkg-config \
        python3 \
        xz-utils \
        build-essential \
    && rm -rf /var/lib/apt/lists/*

FROM base AS rust-toolchains

ENV RUSTUP_HOME=/usr/local/rustup
ENV CARGO_HOME=/usr/local/cargo
ENV PATH="/usr/local/cargo/bin:${PATH}"

RUN curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs \
        | sh -s -- -y --default-toolchain 1.100.1 --profile minimal \
            --component rustfmt,clippy,rust-src,rust-analyzer \
    && rustup toolchain install nightly-2023-04-15 --profile minimal --component rustfmt \
    && rustup default 1.100.1

FROM rust-toolchains AS c2rust-build

ARG C2RUST_LLVM_DEB_VERSION
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        "clang-18=${C2RUST_LLVM_DEB_VERSION}" \
        "libclang-18-dev=${C2RUST_LLVM_DEB_VERSION}" \
        "libclang-cpp18-dev=${C2RUST_LLVM_DEB_VERSION}" \
        "llvm-18-dev=${C2RUST_LLVM_DEB_VERSION}" \
        zlib1g-dev=1:1.3.dfsg-3.1ubuntu2.3 \
        libzstd-dev=1.5.5+dfsg2-2ubuntu0.1 \
        libxml2-dev=2.9.14+dfsg-1.3ubuntu3.10 \
    && rm -rf /var/lib/apt/lists/*

ENV PATH="/usr/lib/llvm-18/bin:${PATH}"
ENV LLVM_PREFIX=/usr/lib/llvm-18
ENV LLVM_DIR=/usr/lib/llvm-18/lib/cmake/llvm
ENV Clang_DIR=/usr/lib/llvm-18/lib/cmake/clang
ENV LLVM_CONFIG_PATH=/usr/bin/llvm-config-18
ENV LIBCLANG_PATH=/usr/lib/llvm-18/lib
ENV CMAKE_CXX_STANDARD=20

RUN git init /tmp/c2rust \
    && git -C /tmp/c2rust remote add origin https://github.com/immunant/c2rust.git \
    && git -C /tmp/c2rust fetch --depth 1 origin e9ccd715597f7d63e8635629f4450e040a230118 \
    && git -C /tmp/c2rust checkout FETCH_HEAD \
    && test "$(git -C /tmp/c2rust rev-parse HEAD)" = "e9ccd715597f7d63e8635629f4450e040a230118" \
    && RUSTUP_TOOLCHAIN=1.100.1 cargo install --path /tmp/c2rust/c2rust --locked --root /usr/local \
    && rm -rf /tmp/c2rust

FROM base AS clang-shim

ARG LLVM_VERSION=23.1.7
ARG LLVM_SHA256_AMD64=18d3b71c62d87d2593e10fb8043b2c7484f3467fd2628c0055ff4629bfe48d78
ARG LLVM_SHA256_ARM64=66cef051e42dd9b131130495079886549a51c6c03766636a7ec3d505c04ff153
ARG TARGETARCH

RUN set -eu; \
    if [ "$TARGETARCH" = "arm64" ]; then \
        archive="LLVM-${LLVM_VERSION}-Linux-ARM64.tar.xz"; \
        checksum="$LLVM_SHA256_ARM64"; \
    else \
        archive="LLVM-${LLVM_VERSION}-Linux-X64.tar.xz"; \
        checksum="$LLVM_SHA256_AMD64"; \
    fi; \
    curl -fsSL -o /tmp/llvm.tar.xz \
        "https://github.com/llvm/llvm-project/releases/download/llvmorg-${LLVM_VERSION}/${archive}"; \
    echo "${checksum}  /tmp/llvm.tar.xz" | sha256sum -c -; \
    mkdir -p /opt/llvm; \
    tar -xJf /tmp/llvm.tar.xz -C /opt/llvm --strip-components=1; \
    rm /tmp/llvm.tar.xz

ENV LLVM_PREFIX=/opt/llvm
ENV LLVM_DIR=/opt/llvm/lib/cmake/llvm
ENV Clang_DIR=/opt/llvm/lib/cmake/clang
ENV CMAKE_CXX_STANDARD=20

FROM clang-shim AS reference

ARG C2RUST_LLVM_DEB_VERSION
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        "clang-18=${C2RUST_LLVM_DEB_VERSION}" \
        "libclang-common-18-dev=${C2RUST_LLVM_DEB_VERSION}" \
        "libclang-cpp18=${C2RUST_LLVM_DEB_VERSION}" \
        "libllvm18=${C2RUST_LLVM_DEB_VERSION}" \
    && rm -rf /var/lib/apt/lists/*

COPY --from=rust-toolchains /usr/local/rustup /usr/local/rustup
COPY --from=rust-toolchains /usr/local/cargo/bin /usr/local/cargo/bin
COPY --from=c2rust-build /usr/local/bin/c2rust /usr/local/bin/c2rust-transpile /usr/local/bin/

ENV RUSTUP_HOME=/usr/local/rustup
ENV CARGO_HOME=/usr/local/cargo
ENV PATH="/usr/local/cargo/bin:/opt/llvm/bin:${PATH}"

RUN test -r "$(/usr/lib/llvm-18/bin/clang -print-resource-dir)/include/stddef.h" \
    && c2rust transpile --help >/dev/null \
    && if id -u ubuntu >/dev/null 2>&1; then userdel --remove ubuntu; fi \
    && useradd --create-home --uid 1000 --shell /bin/bash oxidise \
    && mkdir -p /workspaces/Oxidise \
    && chown oxidise:oxidise /workspaces/Oxidise /usr/local/cargo /usr/local/rustup

USER oxidise
WORKDIR /workspaces/Oxidise
