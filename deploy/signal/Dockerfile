# Multi-stage lean build for KAIROS WebRTC Signaling + 16p Arcade Lobby server
FROM rust:1.86-bookworm AS builder
WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates

RUN cargo build --release -j 2 -p kairos-signal

FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/kairos-signal /usr/local/bin/kairos-signal

ENV PORT=8787
EXPOSE 8787
CMD ["kairos-signal"]
