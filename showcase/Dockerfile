FROM rust:1.100-slim-trixie AS builder
WORKDIR /src
COPY . .
RUN cargo build --release --locked --bin storkvd --bin storkvctl --bin storkv-top

FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=builder /src/target/release/storkvd /usr/local/bin/storkvd
COPY --from=builder /src/target/release/storkvctl /usr/local/bin/storkvctl
COPY --from=builder /src/target/release/storkv-top /usr/local/bin/storkv-top
COPY showcase/storkv.showcase.toml /etc/storkv/storkv.showcase.toml
EXPOSE 7878 8080 6379 11211
ENTRYPOINT ["/usr/local/bin/storkvd", "--config", "/etc/storkv/storkv.showcase.toml"]
