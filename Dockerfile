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

# 内置对外入口所用的 Tailscale 与 cloudflared：固定版本，按架构校验 SHA256。
FROM debian:bookworm-slim AS entry
ARG TARGETARCH
ARG TAILSCALE_VERSION=1.106.4
ARG CLOUDFLARED_VERSION=2026.11.2
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*
RUN set -eu; \
    case "$TARGETARCH" in \
      amd64) ts=b2ed0c7b6109669d690ceef57e9112a0fc24f45c5cafacdc2ae999a91d1050f1; \
             cf=56f13335143ec0e22772963290683a84a04114a35ec64cbc794a4d39ff9bb8cf ;; \
      arm64) ts=60f9338104b1fef6cb1a9bfc2343ada46af245f31ec725851df267b8fa4d987d; \
             cf=04a7b7f08bce85d56b26ffe1fdbfbb21a074495a363d16f0783c40e25b5c5281 ;; \
      *) echo "unsupported architecture: $TARGETARCH" >&2; exit 1 ;; \
    esac; \
    mkdir /out; cd /tmp; \
    curl -fsSL -o tailscale.tgz "https://pkgs.tailscale.com/stable/tailscale_${TAILSCALE_VERSION}_${TARGETARCH}.tgz"; \
    echo "$ts  tailscale.tgz" | sha256sum -c -; \
    tar -xzf tailscale.tgz --strip-components=1; \
    install -m 0755 tailscale tailscaled /out/; \
    curl -fsSL -o cloudflared "https://github.com/cloudflare/cloudflared/releases/download/${CLOUDFLARED_VERSION}/cloudflared-linux-${TARGETARCH}"; \
    echo "$cf  cloudflared" | sha256sum -c -; \
    install -m 0755 cloudflared /out/

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
RUN useradd --system --uid 10001 --home-dir /nonexistent --no-create-home --shell /usr/sbin/nologin muselink \
    && mkdir -p /data /keys \
    && chown muselink:muselink /data && chmod 700 /data
COPY --from=server /usr/local/bin/muselink-server /usr/local/bin/muselink-server
COPY --from=entry /out/ /usr/local/bin/
COPY --from=web /src/muse-connector/dist-admin /app/web
ENV MUSELINK_LISTEN=0.0.0.0:18790 \
    MUSELINK_DATA_DIR=/data \
    MUSELINK_WEB_DIR=/app/web
USER muselink
VOLUME /data
EXPOSE 18790
ENTRYPOINT ["/usr/local/bin/muselink-server"]
