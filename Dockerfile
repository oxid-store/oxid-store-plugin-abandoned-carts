FROM rust:1.85-slim AS build
RUN apt-get update && apt-get install -y --no-install-recommends zip \
 && rustup target add wasm32-unknown-unknown

WORKDIR /plugin
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --target wasm32-unknown-unknown --locked

COPY manifest.json AGENTS.md ./
RUN cp target/wasm32-unknown-unknown/release/abandoned_carts.wasm plugin.wasm \
 && zip -j abandoned-carts.oxid manifest.json plugin.wasm AGENTS.md

FROM scratch
COPY --from=build /plugin/abandoned-carts.oxid /
