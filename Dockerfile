FROM node:22-bookworm-slim AS ui
WORKDIR /ui
COPY web/package*.json ./
RUN npm ci
COPY web/ .
RUN npm run build

FROM rust:1-bookworm AS build
WORKDIR /build
COPY Cargo.toml Cargo.lock schema.sql ./
COPY src ./src
RUN cargo build --release --locked

FROM debian:bookworm-slim
WORKDIR /app
COPY --from=ui /ui/dist web/dist
COPY --from=build /build/target/release/taverna /app/taverna
USER 10001
ENV BIND=0.0.0.0:8080
CMD ["/app/taverna"]
