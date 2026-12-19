FROM rust:1.100-trixie AS build
WORKDIR /app
ENV SQLX_OFFLINE=true
COPY Cargo.toml Cargo.lock ./
COPY .cargo ./.cargo
RUN mkdir src && echo 'fn main() {}' > src/main.rs \
    && cargo build --release --locked \
    && rm -rf src
COPY migrations ./migrations
COPY .sqlx ./.sqlx
COPY src ./src
RUN touch src/main.rs && cargo build --release --locked

FROM debian:trixie-slim
ARG TARGETARCH
ARG LITESTREAM_VERSION=0.5.21
ARG LITESTREAM_SHA256_AMD64=c6bf22d41d4d33a1b7bdcab72babba74f412d20b3404ac4079dd32902c914cb6
ARG LITESTREAM_SHA256_ARM64=9633042e7586712b44412c8e4326175cb27ffd23f44696a2cea82100685be066
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl sqlite3 \
    && case "$TARGETARCH" in \
         amd64) arch=x86_64; sha="$LITESTREAM_SHA256_AMD64" ;; \
         arm64) arch=arm64; sha="$LITESTREAM_SHA256_ARM64" ;; \
         *) echo "Unsupported architecture: $TARGETARCH" >&2; exit 1 ;; \
       esac \
    && curl -fsSL -o /tmp/litestream.tar.gz \
         "https://github.com/benbjohnson/litestream/releases/download/v${LITESTREAM_VERSION}/litestream-${LITESTREAM_VERSION}-linux-${arch}.tar.gz" \
    && echo "$sha  /tmp/litestream.tar.gz" | sha256sum -c - \
    && tar -xzf /tmp/litestream.tar.gz --no-same-owner -C /usr/local/bin litestream \
    && rm /tmp/litestream.tar.gz \
    && apt-get purge -y curl && apt-get autoremove -y \
    && rm -rf /var/lib/apt/lists/*
RUN useradd --system --uid 10001 --home-dir /app birdplan \
    && mkdir /data && chown birdplan:birdplan /data
WORKDIR /app
COPY --from=build /app/target/release/birdplan-api /usr/local/bin/birdplan-api
COPY litestream.yml /etc/litestream.yml
COPY --chmod=755 start.sh /app/start.sh
USER birdplan
ENV PORT=5100 \
    DATABASE_PATH=/data/birdplan.db
EXPOSE 5100
CMD ["/app/start.sh"]
