# Convenience targets. Everything also works with plain cargo.

.PHONY: build test check bench-smoke viewer

build:
	cargo build --release

test:
	cargo test --release

check: build
	./target/release/eqloom-check small
	./target/release/eqloom-check large --profile full
	./target/release/eqloom-check determinism

bench-smoke: build
	./target/release/eqloom-bench --scale smoke

viewer:
	cd web && npm run build
