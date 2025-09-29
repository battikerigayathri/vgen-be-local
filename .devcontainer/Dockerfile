# syntax=docker/dockerfile:1.4

FROM amazonlinux:2

# Install dependencies including user management tools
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

# Create non-root user and group
RUN groupadd -r appgroup && \
    useradd -r -g appgroup -m -d /home/appuser appuser

# Set up workspace
WORKDIR /app
RUN chown -R appuser:appgroup /app

# Switch to appuser before installing Rust
USER appuser

# Set PATH for Rust binaries
ENV PATH="/home/appuser/.cargo/bin:${PATH}"

# Install Rust using rustup for appuser
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable

# Install rustfmt and clippy
RUN rustup component add rustfmt clippy

CMD ["bash"]
