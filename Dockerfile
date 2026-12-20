FROM rust:bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY data/demo.jsonl data/demo.jsonl
RUN cargo build --locked --release --features cuda -p kitten-cli

FROM nvidia/cuda:13.0.2-devel-ubuntu24.04
ENV CUDA_PATH=/usr/local/cuda
WORKDIR /kitten
COPY --from=build /src/target/release/kitten /usr/local/bin/kitten
COPY configs configs
COPY data/demo.jsonl data/arithmetic.jsonl data/
CMD ["kitten", "--help"]
