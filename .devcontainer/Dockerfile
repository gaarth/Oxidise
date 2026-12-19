FROM ubuntu:24.04@sha256:168a88cc61bdd95c8f871e3903d4e0a525e340c2b28a70dadd6d1503ecc7c391

ARG LLVM_VERSION=23.1.7
ARG LLVM_SHA256_AMD64=18d3b71c62d87d2593e10fb8043b2c7484f3467fd2628c0055ff4629bfe48d78
ARG LLVM_SHA256_ARM64=66cef051e42dd9b131130495079886549a51c6c03766636a7ec3d505c04ff153
ARG TARGETARCH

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
ENV PATH="/usr/local/cargo/bin:/opt/llvm/bin:${PATH}"
ENV RUSTUP_HOME=/usr/local/rustup
ENV CARGO_HOME=/usr/local/cargo
ENV CMAKE_CXX_STANDARD=20

RUN curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs \
        | sh -s -- -y --default-toolchain 1.100.1 --profile minimal \
            --component rustfmt,clippy,rust-src,rust-analyzer \
    && rustup default 1.100.1

RUN git init /tmp/c2rust \
    && git -C /tmp/c2rust remote add origin https://github.com/immunant/c2rust.git \
    && git -C /tmp/c2rust fetch --depth 1 origin e9ccd715597f7d63e8635629f4450e040a230118 \
    && git -C /tmp/c2rust checkout FETCH_HEAD \
    && test "$(git -C /tmp/c2rust rev-parse HEAD)" = "e9ccd715597f7d63e8635629f4450e040a230118" \
    && cargo install --path /tmp/c2rust/c2rust --locked --root /usr/local \
    && rm -rf /tmp/c2rust \
    && rustup default 1.100.1

RUN useradd --create-home --uid 1000 --shell /bin/bash oxidise \
    && mkdir -p /workspaces/Oxidise \
    && chown oxidise:oxidise /workspaces/Oxidise /usr/local/cargo /usr/local/rustup

USER oxidise
WORKDIR /workspaces/Oxidise
