# Must match the runner OS in release.yml: the binary is built there and needs its glibc.
FROM ubuntu:24.04

RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY target/release/bandman /app/bandman
COPY target/site /app/site
COPY migrations /app/migrations

ENV LEPTOS_SITE_ROOT=site \
    LEPTOS_SITE_ADDR=0.0.0.0:3000 \
    RUST_LOG=info

EXPOSE 3000
CMD ["/app/bandman"]
