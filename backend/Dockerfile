FROM rust:1-trixie AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY migrations ./migrations
COPY src ./src
RUN cargo build --release

FROM debian:trixie-slim AS runtime

# Security updates for the base packages, plus a non-root user to run as.
RUN apt-get update \
  && apt-get upgrade -y \
  && apt-get install -y --no-install-recommends ca-certificates openssl \
  && rm -rf /var/lib/apt/lists/* \
  && groupadd --system --gid 10001 pantrypulse \
  && useradd --system --uid 10001 --gid 10001 --no-create-home --shell /usr/sbin/nologin pantrypulse

WORKDIR /app
COPY --from=builder /app/target/release/pantrypulse-backend /usr/local/bin/pantrypulse-backend
COPY --chmod=755 docker/pantrypulse-entrypoint.sh /usr/local/bin/pantrypulse-entrypoint
COPY --chmod=755 docker/pantrypulse-init.sh /usr/local/bin/pantrypulse-init

EXPOSE 8080
# The one-shot `init` service overrides this with root to prepare volumes.
USER 10001:10001
ENTRYPOINT ["pantrypulse-entrypoint"]
CMD ["pantrypulse-backend"]
