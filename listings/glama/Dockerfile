# Multi-arch image for Glama (glama.ai/mcp/servers/@david-engelmann/telorama),
# the Official MCP Registry (io.github.david-engelmann/telorama), and ToolHive.
# Downloads the SHA256SUMS-verified static musl release binaries and serves
# telorama-mcp over stdio with zero network calls and zero secrets.
FROM debian:bookworm-slim
ARG RELEASE_TAG=latest
LABEL io.modelcontextprotocol.server.name="io.github.david-engelmann/telorama"
LABEL org.opencontainers.image.source="https://github.com/david-engelmann/telorama"
LABEL org.opencontainers.image.description="OpenTelemetry-native visualization engine and MCP Apps server in Rust"
LABEL org.opencontainers.image.licenses="MIT OR Apache-2.0"

RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl \
 && rm -rf /var/lib/apt/lists/*

RUN set -eu; \
    case "$(dpkg --print-architecture)" in \
      amd64) triple=x86_64-unknown-linux-musl ;; \
      arm64) triple=aarch64-unknown-linux-musl ;; \
      *) echo "no telorama release for $(dpkg --print-architecture)" >&2; exit 1 ;; \
    esac; \
    tag="${RELEASE_TAG}"; \
    if [ "$tag" = "latest" ]; then \
      effective="$(curl -fsSLI -o /dev/null -w '%{url_effective}' https://github.com/david-engelmann/telorama/releases/latest)"; \
      tag="${effective##*/}"; \
    fi; \
    base="https://github.com/david-engelmann/telorama/releases/download/${tag}"; \
    archive="telorama-${tag}-${triple}.tar.gz"; \
    cd /tmp; \
    curl -fsSLO "${base}/${archive}"; \
    curl -fsSLO "${base}/SHA256SUMS"; \
    grep " ${archive}\$" SHA256SUMS | sha256sum -c -; \
    mkdir -p /tmp/extract; \
    tar -xzf "${archive}" -C /tmp/extract; \
    install -m 0755 "$(find /tmp/extract -name telorama -type f | head -1)" /usr/local/bin/telorama; \
    install -m 0755 "$(find /tmp/extract -name telorama-mcp -type f | head -1)" /usr/local/bin/telorama-mcp; \
    rm -rf /tmp/extract "/tmp/${archive}" /tmp/SHA256SUMS; \
    telorama --version

USER nobody
CMD ["/usr/local/bin/telorama-mcp"]
