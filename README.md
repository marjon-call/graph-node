# Graph Node

## Overview

[The Graph](https://thegraph.com/) is a decentralized protocol that organizes and distributes blockchain data across the leading Web3 networks. Graph Node is the core Rust-based indexing component.

**Version:** 0.42.1
**Language:** Rust (Cargo workspace)
**Source:** [github.com/graphprotocol/graph-node](https://github.com/graphprotocol/graph-node)

## Architecture

```
Blockchain -> Chain Adapter -> Block Stream -> Trigger Processing -> Runtime -> Store -> GraphQL API
```

### Core Crates

| Crate | Description |
|-------|-------------|
| `graph/` | Core abstractions, traits, and shared types |
| `node/` | Main executable and CLI (graphman) |
| `core/` | Business logic and subgraph management |
| `chain/ethereum` | Ethereum chain support |
| `chain/near` | NEAR protocol support |
| `runtime/wasm` | WebAssembly runtime for subgraph execution |
| `store/postgres` | PostgreSQL-based storage layer |
| `graphql/` | GraphQL query execution engine |
| `server/` | HTTP/WebSocket APIs |
| `gnd/` | Graph Node Developer CLI |

## Build

```bash
make -f nexus.makefile build
```

See `CLAUDE.md` for detailed development instructions.

## License

Dual-licensed under [MIT](LICENSE-MIT) and [Apache 2.0](LICENSE-APACHE).
