# syntax=docker/dockerfile:1.4

# ---------- Build Stage ----------
FROM amazonlinux:2 as builder

# Install build dependencies including user management tools
RUN yum update -y && \
    yum install -y \
      gcc \
      gcc-c++ \
      make \
      openssl-devel \
      librdkafka-devel \
      protobuf-compiler \
      ca-certificates \
      curl \
      tar \
      gzip \
      which \
      shadow-utils \
      && yum clean all

# Create non-root builder user with home directory
RUN groupadd -r buildergroup && \
    useradd -r -g buildergroup -m -d /home/builderuser builderuser

# Set permissions on home directory
RUN chown -R builderuser:buildergroup /home/builderuser

# Switch to builder user
USER builderuser
WORKDIR /app

# Set PATH for cargo binaries
ENV PATH="/home/builderuser/.cargo/bin:${PATH}"

# Install Rust as builderuser
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable

# Create Cargo workspace file
RUN touch Cargo.toml && \
    echo '[workspace]' >> Cargo.toml && \
    echo 'members = ["anucha", "prajna"]' >> Cargo.toml

# Copy source code ensuring correct ownership
COPY --chown=builderuser:buildergroup ./lib ./lib
COPY --chown=builderuser:buildergroup ./anucha ./anucha
COPY --chown=builderuser:buildergroup ./prajna ./prajna

# Build the Rust workspace
RUN cargo build --release --workspace

# ---------- Runtime Stage ----------
FROM amazonlinux:2

# Install runtime dependencies including user management tools
RUN yum update -y && \
    yum install -y \
      ca-certificates \
      shadow-utils \
      && yum clean all

# Create non-root runtime user
RUN groupadd -r appgroup && \
    useradd -r -g appgroup -m -d /home/appuser appuser

WORKDIR /app

# Copy built artifacts from builder stage with correct ownership
COPY --from=builder --chown=appuser:appgroup /app/target/release/anucha .
COPY --from=builder --chown=appuser:appgroup /app/target/release/prajna .
COPY --chown=appuser:appgroup prajna.anucha.yaml .
COPY --chown=appuser:appgroup .env .env

# Create start.sh to run both services
RUN echo '#!/bin/bash' > start.sh && \
    echo './prajna &' >> start.sh && \
    echo './anucha prajna.anucha.yaml' >> start.sh && \
    chown appuser:appgroup start.sh && \
    chmod +x start.sh

EXPOSE 5331

# Switch to non-root user
USER appuser

# Run the application
CMD ["/app/start.sh"]
