FROM rust:1.100-bookworm AS builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY assets/branding/Mark.svg assets/branding/
COPY crates/ crates/
# BuildKit compares contents but Cargo checks mtimes. Always refresh workspace
# crates (including embedded web assets), keeping compiled dependencies cached.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo clean --release --locked -p dayplify-core -p dayplify-server \
    && cargo build --release --locked -p dayplify-server --bin dayplify-server \
    && install -m 0755 target/release/dayplify-server /usr/local/bin/

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl libssl3 \
    && rm -rf /var/lib/apt/lists/* \
    && install -d -o 10001 -g 10001 -m 0700 /data
COPY --from=builder /usr/local/bin/dayplify-server /usr/local/bin/
COPY LICENSE /usr/share/doc/dayplify-server/LICENSE
COPY --chmod=755 scripts/docker-entrypoint.sh /usr/local/bin/dayplify-entrypoint
USER 10001:10001
ENV DAYPLIFY_BIND=0.0.0.0
VOLUME ["/data"]
EXPOSE 45821
HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
    CMD ["curl", "--fail", "--silent", "--show-error", "--noproxy", "*", "http://127.0.0.1:45821/healthz"]
ENTRYPOINT ["/usr/local/bin/dayplify-entrypoint"]
CMD ["serve", "/data/server"]
