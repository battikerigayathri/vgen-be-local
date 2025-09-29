# syntax=docker/dockerfile:1.4

# ---------- Build Stage ----------
FROM amazonlinux:2 as builder

# Install necessary tools and dependencies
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

# Create a non-root user and group
RUN groupadd -r buildergroup && \
    useradd -r -g buildergroup -d /home/builderuser -m -s /sbin/nologin builderuser

# Switch to non-root user
USER builderuser
WORKDIR /app

# Set PATH to include Rust binaries
ENV PATH="/home/builderuser/.cargo/bin:${PATH}"

# Create Cargo.toml for workspace
RUN touch Cargo.toml && \
    echo '[workspace]' >> Cargo.toml && \
    echo 'members = ["anucha", "smriti"]' >> Cargo.toml

# Copy application source code
COPY --chown=builderuser:buildergroup ./lib ./lib
COPY --chown=builderuser:buildergroup ./anucha ./anucha
COPY --chown=builderuser:buildergroup ./smriti ./smriti

# Install Rust and build the project in one go
RUN curl https://sh.rustup.rs -sSf | sh -s -- -y --default-toolchain stable && \
    /home/builderuser/.cargo/bin/cargo build --release --workspace

# ---------- Runtime Stage ----------
FROM amazonlinux:2

# Install runtime dependencies
RUN yum update -y && \
    yum install -y ca-certificates shadow-utils && \
    yum clean all

# Create non-root user for running the application
RUN groupadd -r appgroup && \
    useradd -r -g appgroup -d /home/appuser -m -s /sbin/nologin appuser

WORKDIR /app

# Copy built artifacts from builder
COPY --from=builder --chown=appuser:appgroup /app/target/release/anucha .
COPY --from=builder --chown=appuser:appgroup /app/target/release/smriti .
COPY --chown=appuser:appgroup smriti.anucha.yaml .
COPY --chown=appuser:appgroup .env .

# Create start script
RUN echo '#!/bin/bash' > start.sh && \
    echo './smriti &' >> start.sh && \
    echo './anucha smriti.anucha.yaml' >> start.sh && \
    chown appuser:appgroup start.sh && \
    chmod +x start.sh

EXPOSE 6222

# Run as non-root user without dumb-init
USER appuser
CMD ["/app/start.sh"]
