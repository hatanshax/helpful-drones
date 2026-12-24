# The simulation without a display, for programs on this computer or another.
FROM rust:1.97.1-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/src/target \
    cargo build --profile dist --locked -p hd-cli && cp target/dist/drones /drones

FROM debian:bookworm-slim
COPY --from=build /drones /usr/local/bin/drones
COPY sites /sites
ENV HD_SITES=/sites
USER 65534:65534
EXPOSE 4810
ENTRYPOINT ["drones"]
CMD ["serve", "0.0.0.0:4810"]
