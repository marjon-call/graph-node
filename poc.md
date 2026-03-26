# PoC Template for The Graph graph-node Security Audit

## Quick Start

### Prerequisites
1. PostgreSQL on localhost:5432 with `graph-test` database
2. IPFS on localhost:5001
3. `THEGRAPH_STORE_POSTGRES_DIESEL_URL=postgresql://graph:graph@127.0.0.1:5432/graph-test`
4. pnpm installed

Start services (if using nix):
```bash
nix run .#unit
```

Or with Homebrew (if not using nix):
```bash
# Install dependencies
brew install postgresql@17 kubo libpq protobuf

# Start services
brew services start postgresql@17
ipfs daemon &

# Create test database with C locale (REQUIRED)
export PATH="/opt/homebrew/opt/postgresql@17/bin:$PATH"
psql -h 127.0.0.1 -U $(whoami) -d postgres -c "CREATE USER graph WITH PASSWORD 'graph' SUPERUSER;"
psql -h 127.0.0.1 -U $(whoami) -d postgres -c "CREATE DATABASE \"graph-test\" OWNER graph LC_COLLATE 'C' LC_CTYPE 'C' TEMPLATE template0;"

# Run diesel migrations (one-time setup)
cargo install diesel_cli --no-default-features --features postgres
cd store/postgres && DATABASE_URL="postgresql://graph:graph@127.0.0.1:5432/graph-test" diesel migration run && cd ../..
```

**Gotchas discovered during validation:**
- Database MUST use `C` locale (`LC_COLLATE='C' LC_CTYPE='C'`), not `en_US.UTF-8`
- Diesel migrations must be run before first test execution
- Entity type names with mixed casing (e.g., `PoCEntity`) produce unexpected GraphQL field names. Use simple PascalCase (e.g., `Proof` -> `proof`/`proofs`)
- Build requires: `OPENSSL_NO_VENDOR=1 OPENSSL_DIR=/opt/homebrew/opt/openssl@3 LIBRARY_PATH="/opt/homebrew/opt/libpq/lib:$LIBRARY_PATH"`

### Build the PoC Subgraph
```bash
cd tests/runner-tests/poc
pnpm install
pnpm codegen
cd ../../..
```

### Run PoC Tests
```bash
# Run all PoC tests
just test-runner poc

# Run a specific PoC test
just test-runner test_poc
just test-runner test_poc_poi
just test-runner test_poc_crash
just test-runner test_poc_reorg
just test-runner test_poc_query
just test-runner test_poc_error
just test-runner test_poc_nondet
```

## File Structure

```
tests/
├── runner-tests/poc/           # Subgraph fixture (modify for your PoC)
│   ├── subgraph.yaml           # Manifest -- add handlers, data sources
│   ├── schema.graphql          # Entities -- define your data model
│   ├── src/mapping.ts          # WASM handlers -- trigger the bug
│   ├── abis/Contract.abi       # ABI for test events
│   └── package.json
├── tests/poc_tests.rs          # Rust tests -- assert the bug
└── src/fixture/                # Test infrastructure (don't modify)
    ├── mod.rs                  # TestContext, setup(), assertions
    └── ethereum.rs             # Block builders, event injection
```

## How It Works

1. **Subgraph fixture** (`tests/runner-tests/poc/`): A minimal subgraph that graph-node indexes. The `mapping.ts` runs as WASM inside graph-node's runtime. Modify this to trigger the bug.

2. **Rust test** (`tests/tests/poc_tests.rs`): Sets up an in-memory graph-node with mock blockchain data, deploys your subgraph, runs indexing, and asserts the buggy behavior.

3. **Mock blockchain**: Tests inject blocks and events programmatically -- no real Ethereum node needed. You control exactly what data graph-node processes.

## Writing a PoC

### Step 1: Modify the Subgraph

Edit `schema.graphql` to define entities that expose the bug:
```graphql
type VulnerableEntity @entity {
  id: ID!
  computedValue: BigInt!
  # ...fields that demonstrate incorrect behavior
}
```

Edit `src/mapping.ts` to trigger the vulnerability:
```typescript
export function handleBlock(block: ethereum.Block): void {
  // Write entity data that exposes the bug
  let entity = new VulnerableEntity(block.number.toString());
  entity.computedValue = /* ... */;
  entity.save();
}
```

Rebuild after changes:
```bash
cd tests/runner-tests/poc && pnpm codegen && cd ../../..
```

### Step 2: Write the Rust Test

In `poc_tests.rs`, build the block sequence and assert the bug:

```rust
#[graph::test]
async fn test_poc() -> anyhow::Result<()> {
    let RunnerTestRecipe { stores, test_info } =
        RunnerTestRecipe::new("poc", "poc").await;

    // Build blocks with triggers
    let blocks = {
        let block_0 = genesis();
        let mut block_1 = empty_block(block_0.ptr(), test_ptr(1));
        push_test_log(&mut block_1, "trigger_data");  // inject event
        let block_2 = empty_block(block_1.block.ptr(), test_ptr(2));
        vec![block_0, block_1, block_2]
    };

    let chain = chain(&test_info.test_name, blocks, &stores, None).await;
    let ctx = fixture::setup(&test_info, &stores, &chain, None, None).await;
    ctx.start_and_sync_to(test_ptr(2)).await;

    // Assert the bug
    let result = ctx.query(r#"{ vulnerableEntities { id computedValue } }"#)
        .await.unwrap();
    // Show that the value is WRONG
    assert!(/* condition proving the bug */);

    Ok(())
}
```

### Step 3: Run and Verify

```bash
just test-runner test_poc
```

Check `tests/runner-tests.log` for detailed output if it fails.

## Test API Reference

### Block Construction
| Function | Description |
|----------|-------------|
| `genesis()` | Create block 0 |
| `empty_block(parent, ptr)` | Create empty block with parent |
| `test_ptr(n)` | Create a BlockPtr for block number n |
| `push_test_log(&mut block, payload)` | Inject a TestEvent log |
| `push_test_command(&mut block, cmd, data)` | Inject a command event |
| `push_test_polling_trigger(&mut block)` | Add block polling trigger |

### Test Context
| Method | Description |
|--------|-------------|
| `ctx.start_and_sync_to(block_ptr)` | Index up to block, assert success |
| `ctx.start_and_sync_to_error(block_ptr)` | Index up to block, expect error |
| `ctx.query(graphql_string)` | Execute GraphQL query |
| `ctx.indexing_status()` | Get health, entity count, errors |
| `ctx.rewind(block_ptr)` | Revert to earlier block |
| `ctx.runner(stop_block)` | Get runner for direct control |

### POI Verification
```rust
let sg_store = stores.network_store.subgraph_store();
let poi = sg_store
    .get_proof_of_indexing(&test_info.hash, &None, test_ptr(N))
    .await.unwrap();
```

### Error Assertions
```rust
let err = ctx.start_and_sync_to_error(stop_block).await;
assert!(err.deterministic);
assert_eq!(err.block_ptr, Some(stop_block));
```

## Bounty Impact Categories

| Severity | Reward | graph-node Examples |
|----------|--------|---------------------|
| Critical | $2.5M | Fund loss via protocol contract interaction |
| High | $200K | Private key theft, 50%+ network down, incorrect payouts |
| Medium | $20K | Non-deterministic syncing, indexer halt, griefing |
| Low | $5K | POI divergence, inaccurate queries, service degraded |

POI divergence bugs have a baseline reward of $2.5k-$5k and require root cause analysis (not just a reproducible PoC).
