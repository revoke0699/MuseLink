# MuseLink server：无界面 SSH 网关与网页管理后台。
# 构建：docker build -t muselink-server .

FROM node:22-bookworm-slim AS web
WORKDIR /src/muse-connector
RUN npm install -g pnpm@11.7.0
COPY muse-connector/package.json muse-connector/pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile
COPY muse-connector/ ./
RUN pnpm build:admin

FROM rust:1-bookworm AS server
WORKDIR /src/muse-connector/src-tauri
COPY muse-connector/src-tauri/ ./
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/muse-connector/src-tauri/target \
    cargo build --release --locked --no-default-features --features server --bin muselink-server \
    && cp target/release/muselink-server /usr/local/bin/muselink-server

FROM debian:bookworm-slim
RUN useradd --system --uid 10001 --home-dir /nonexistent --no-create-home --shell /usr/sbin/nologin muselink \
    && mkdir -p /data /keys \
    && chown muselink:muselink /data && chmod 700 /data
COPY --from=server /usr/local/bin/muselink-server /usr/local/bin/muselink-server
COPY --from=web /src/muse-connector/dist-admin /app/web
ENV MUSELINK_LISTEN=0.0.0.0:18790 \
    MUSELINK_DATA_DIR=/data \
    MUSELINK_WEB_DIR=/app/web
USER muselink
VOLUME /data
EXPOSE 18790
ENTRYPOINT ["/usr/local/bin/muselink-server"]
