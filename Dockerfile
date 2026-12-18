# syntax=docker/dockerfile:1
#
# perampa production image. Build context: the repository root.
#
# Targets:
#   test-report  FROM scratch: JUnit XML of the Rust and landing unit tests (export with
#                --output type=local,dest=<dir>). Never fails, even when tests fail.
#   runtime      (default) the image. The build fails here when any unit test failed.
#
# Build arg RUN_TESTS (default true): CI passes false everywhere except pull requests, so tests run once, on the PR.
#
# Stage graph:
#   landing-deps -> landing-test  (vitest, never fails itself, records the exit code)
#                -> landing-build (vite build + prerender)
#   rust-base -> rust-deps (cached dependency build) -> rust-src -> tests -> release-build -> runtime

############################################################################
# Landing page
############################################################################
FROM node:26-trixie-slim AS landing-deps
WORKDIR /landing
COPY landing/package.json landing/package-lock.json ./
RUN npm ci

FROM landing-deps AS landing-test
# RUN_TESTS=false (pushes to main and tags in CI; the tests already ran on the pull request) skips the tests and records success.
ARG RUN_TESTS=true
COPY landing/ ./
# A failing test does not fail this step: it writes the JUnit report and the exit code, so CI can export the report
# (target test-report) even when tests fail. The release-build stage fails the image on a non-zero exit code.
RUN mkdir -p /reports; \
    if [ "$RUN_TESTS" = true ]; then \
        npm test -- --run --reporter=default --reporter=junit --outputFile.junit=/reports/junit-landing.xml; \
        echo $? > /reports/landing-exit-code; \
    else echo 0 > /reports/landing-exit-code; fi; \
    true

FROM landing-deps AS landing-build
COPY landing/ ./
# Prerendered output in /landing/dist (index.html, terms/, privacy/, assets, locales, favicon).
RUN npm run build

############################################################################
# Rust server
############################################################################
FROM rust:1-trixie AS rust-base
RUN apt-get update \
    && apt-get install -y --no-install-recommends cmake clang pkg-config \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
ENV CARGO_TERM_COLOR=never \
    CARGO_INCREMENTAL=0 \
    SQLX_OFFLINE=true

FROM rust-base AS rust-deps
# cargo-nextest from the prebuilt release (right architecture), used by the tests stage.
ARG TARGETARCH
RUN case "$TARGETARCH" in \
      amd64) NEXTEST_PLATFORM=linux ;; \
      arm64) NEXTEST_PLATFORM=linux-arm ;; \
      *) echo "unsupported architecture: $TARGETARCH" >&2; exit 1 ;; \
    esac \
    && curl -LsSf "https://get.nexte.st/latest/$NEXTEST_PLATFORM" | tar zxf - -C /usr/local/cargo/bin
# Dependency layer: build every dependency (release and test harness, dev-dependencies included) against a dummy main,
# so source-only changes never recompile them.
COPY Cargo.toml Cargo.lock ./
RUN mkdir src \
    && echo 'fn main() {}' > src/main.rs \
    && cargo build --release --locked \
    && cargo nextest run --release --locked --no-run \
    && rm -rf src \
        target/release/perampa target/release/perampa.d \
        target/release/deps/perampa-* target/release/.fingerprint/perampa-*

FROM rust-deps AS rust-src
# .dockerignore keeps landing/, chart/, docs and CI files out of this layer.
COPY . .
# The copied files keep their old mtimes: make sure cargo rebuilds the crate and not the dummy main.
RUN touch src/main.rs

FROM rust-src AS tests
ARG RUN_TESTS=true
# Failing tests do not fail this step (see landing-test). JUnit output comes from a nextest profile defined inline.
RUN printf '[profile.ci.junit]\npath = "junit.xml"\n' > /nextest-ci.toml \
    && mkdir -p /reports
RUN if [ "$RUN_TESTS" = true ]; then \
        cargo nextest run --release --locked --no-fail-fast --no-tests=pass \
            --config-file /nextest-ci.toml --profile ci; \
        echo $? > /reports/rust-exit-code; \
        cp target/nextest/ci/junit.xml /reports/junit-rust.xml || true; \
    else echo 0 > /reports/rust-exit-code; fi; \
    true
COPY --from=landing-test /reports/ /reports/

# Only the reports: docker build --target test-report --output type=local,dest=<dir> .
FROM scratch AS test-report
COPY --from=tests /reports/ /

FROM tests AS release-build
RUN [ "$(cat /reports/rust-exit-code)" = 0 ] && [ "$(cat /reports/landing-exit-code)" = 0 ] \
    || { echo "Unit tests failed (rust: $(cat /reports/rust-exit-code), landing: $(cat /reports/landing-exit-code)): see the JUnit report (target test-report)"; exit 1; }
RUN cargo build --release --locked

############################################################################
# Runtime
############################################################################
FROM debian:trixie-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 perampa \
    && useradd --uid 10001 --gid 10001 --no-create-home --shell /usr/sbin/nologin perampa
WORKDIR /app
COPY --from=release-build /app/target/release/perampa /app/perampa
COPY --from=landing-build /landing/dist /app/static
ENV PORT=8080 \
    STATIC_DIR=/app/static \
    RUST_LOG=info
USER 10001:10001
EXPOSE 8080
ENTRYPOINT ["/app/perampa"]
