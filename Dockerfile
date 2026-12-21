# Packages the binary built by the workflow. Nothing is compiled here.
FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends bluez ca-certificates \
 && rm -rf /var/lib/apt/lists/*
ARG TARGETARCH
COPY --chmod=755 dist/${TARGETARCH}/bluez-web /usr/local/bin/bluez-web
ENTRYPOINT ["/usr/local/bin/bluez-web"]
