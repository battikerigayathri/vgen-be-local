# syntax=docker/dockerfile:1.4

# ---------- Build Stage ----------
FROM amazonlinux:2 as builder

# Install build dependencies
RUN yum update -y && \
    yum groupinstall -y "Development Tools" && \
    yum install -y \
    gcc \
    gcc-c++ \
    make \
    openssl-devel \
    librdkafka-devel \
    protobuf-compiler \
    ca-certificates \
    curl \
    which \
    tar \
    gzip \
    gnupg2 \
    shadow-utils && \
    yum clean all

# Create non-root user for building
RUN groupadd -r appgroup && \
    useradd -r -g appgroup -d /home/appuser -m -s /sbin/nologin appuser

# Switch to non-root user
USER appuser
WORKDIR /app

# Set PATH to include Rust binaries
ENV PATH="/home/appuser/.cargo/bin:${PATH}"

# Create Cargo workspace file
RUN touch Cargo.toml && \
    echo '[workspace]' >> Cargo.toml && \
    echo 'members = ["anucha", "kriya"]' >> Cargo.toml

# Copy source code with correct ownership
COPY --chown=appuser:appgroup ./lib ./lib
COPY --chown=appuser:appgroup ./anucha ./anucha
COPY --chown=appuser:appgroup ./kriya ./kriya

# Install Rust and build the application
RUN curl https://sh.rustup.rs -sSf | sh -s -- -y --default-toolchain stable && \
    /home/appuser/.cargo/bin/cargo build --release --workspace

# ---------- Runtime Stage ----------
FROM amazonlinux:2

# Install runtime dependencies
RUN yum update -y && \
    yum install -y ca-certificates shadow-utils && \
    yum clean all

# Create non-root user for runtime
RUN groupadd -r appgroup && \
    useradd -r -g appgroup -d /home/appuser -m -s /sbin/nologin appuser

WORKDIR /app

# Copy built artifacts from builder stage with correct ownership
COPY --from=builder --chown=appuser:appgroup /app/target/release/anucha .
COPY --from=builder --chown=appuser:appgroup /app/target/release/kriya .
COPY --chown=appuser:appgroup kriya.anucha.yaml .
COPY --chown=appuser:appgroup .env .

# Create start script
RUN echo '#!/bin/bash' > start.sh && \
    echo './kriya &' >> start.sh && \
    echo './anucha kriya.anucha.yaml' >> start.sh && \
    chown appuser:appgroup start.sh && \
    chmod +x start.sh

# Expose port
EXPOSE 9319

# Run as non-root user without dumb-init
USER appuser
CMD ["/app/start.sh"]
