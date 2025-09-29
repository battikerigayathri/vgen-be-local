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

# Switch to builderuser
USER builderuser
WORKDIR /app

# Install Rust as builderuser
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y

# Add Cargo bin to PATH
ENV PATH="/home/builderuser/.cargo/bin:${PATH}"

# Copy source code
COPY --chown=builderuser:buildergroup ./tantra .

# Build the Rust application
RUN cargo build --release

# ---------- Runtime Stage ----------
FROM amazonlinux:2

# Install runtime dependencies including user management tools
RUN yum update -y && \
    yum install -y \
      ca-certificates \
      shadow-utils \
      && yum clean all

# Create a non-root user for runtime with home directory
RUN groupadd -r appgroup && \
    useradd -r -g appgroup -m -d /home/appuser appuser

WORKDIR /app

# Copy built artifact from builder stage
COPY --from=builder /app/target/release/tantra .

# Copy additional files
COPY tantra.yaml .
COPY .env .env
COPY api_keys.json api_keys.json


EXPOSE 3000

# Switch to non-root user
USER appuser

# Run the application
CMD ["./tantra"]