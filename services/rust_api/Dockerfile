FROM rust:1-trixie AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY schema schema
COPY src src
RUN cargo build --release --locked

# The Postgres image brings a matching pg_dump and pg_restore for the backup screen.
FROM postgres:18-trixie
COPY --from=build /src/target/release/rust_api /usr/local/bin/rust_api
RUN mkdir /data && chown postgres /data
WORKDIR /data
USER postgres
EXPOSE 8000
ENTRYPOINT ["rust_api"]
CMD []
