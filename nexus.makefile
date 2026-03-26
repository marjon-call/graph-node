.PHONY: build

build: nexus_build_result.yaml

nexus_build_result.yaml:
	@if [ -f nexus_build_result.yaml ]; then \
		echo "nexus_build_result.yaml already exists, skipping build."; \
		exit 0; \
	fi
	OPENSSL_NO_VENDOR=1 OPENSSL_DIR=/opt/homebrew/opt/openssl@3 LIBRARY_PATH="/opt/homebrew/opt/libpq/lib:$$LIBRARY_PATH" cargo check 2>&1
	@echo "language: rust" > nexus_build_result.yaml
	@echo "build_targets:" >> nexus_build_result.yaml
	@echo "  - ." >> nexus_build_result.yaml
	@echo 'installation_script: "rustup install stable && OPENSSL_NO_VENDOR=1 OPENSSL_DIR=/opt/homebrew/opt/openssl@3 LIBRARY_PATH=/opt/homebrew/opt/libpq/lib:$$LIBRARY_PATH cargo check"' >> nexus_build_result.yaml
	@echo 'run_test_command: "OPENSSL_NO_VENDOR=1 OPENSSL_DIR=/opt/homebrew/opt/openssl@3 LIBRARY_PATH=/opt/homebrew/opt/libpq/lib:$$LIBRARY_PATH THEGRAPH_STORE_POSTGRES_DIESEL_URL=postgresql://graph:graph@127.0.0.1:5432/graph-test cargo test --workspace --lib"' >> nexus_build_result.yaml
	@echo 'developer_note: "Requires PostgreSQL with graph-test database (C locale), IPFS daemon, protobuf compiler, openssl and libpq (brew install postgresql@17 kubo libpq protobuf openssl@3). Set OPENSSL_NO_VENDOR=1 OPENSSL_DIR and LIBRARY_PATH for build."' >> nexus_build_result.yaml
	@echo 'blocking_error: ""' >> nexus_build_result.yaml
