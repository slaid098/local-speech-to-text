FROM rust:1.100.1-bookworm AS builder

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        build-essential \
        ca-certificates \
        cmake \
        pkg-config \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /build

COPY Cargo.toml Cargo.lock ./
COPY src ./src

RUN cargo build --release --locked

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 stt \
    && useradd --uid 10001 --gid stt --no-create-home --shell /bin/false stt \
    && mkdir -p /models \
    && chown stt:stt /models

COPY --from=builder /build/target/release/local-speech-to-text /usr/local/bin/local-speech-to-text

USER stt

EXPOSE 8001
VOLUME ["/models"]

ENTRYPOINT ["local-speech-to-text"]
CMD ["--host", "0.0.0.0", "--models-dir", "/models"]
