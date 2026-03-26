# Graph Node Documentation Summary

This document consolidates all documentation from the `docs/` folder into a single reference.

---

## Table of Contents

1. [Configuration](#configuration)
2. [Environment Variables](#environment-variables)
3. [Sharding](#sharding)
4. [Subgraph Manifest](#subgraph-manifest)
5. [Timeseries and Aggregations](#timeseries-and-aggregations)
6. [Amp-Powered Subgraphs](#amp-powered-subgraphs)
7. [Graphman CLI Commands](#graphman-cli-commands)
8. [Graphman GraphQL API](#graphman-graphql-api)
9. [Common Maintenance Tasks](#common-maintenance-tasks)
10. [Metrics](#metrics)
11. [Adding a New API Version](#adding-a-new-api-version)
12. [Implementation Details](#implementation-details)
    - [Metadata Storage](#metadata-storage)
    - [Schema Generation](#schema-generation)
    - [Time-Travel Queries](#time-travel-queries)
    - [SQL Query Generation](#sql-query-generation)
    - [Pruning](#pruning)
    - [Offchain Data Sources](#offchain-data-sources)
    - [SQL Query Interface](#sql-query-interface)
    - [Dump and Restore](#dump-and-restore)
13. [Specs and Plans](#specs-and-plans)
    - [Runner Refactor Spec](#runner-refactor-spec)
    - [gnd CLI Expansion Spec](#gnd-cli-expansion-spec)
    - [Dump/Restore Spec](#dumprestore-spec)

---

## Configuration

A TOML configuration file can be used to set more complex configurations than those exposed in the CLI. Passed via `--config`. When using a config file, `--postgres-url`, `--postgres-secondary-hosts`, and `--postgres-host-weights` cannot be used.

The TOML file has three sections:
- `[chains]` - Available chains and how to access them
- `[store]` - Available databases
- `[deployment]` - How to place newly deployed subgraphs

Environment variable expansion is supported in Postgres connection strings.

### Multiple Databases (Shards)

The `[store]` section must always have a `primary` shard. Each shard can have read replicas for queries. Additional shards can be configured with their own replicas. Query traffic is split between main database and replicas according to `weight`.

```toml
[store]
[store.primary]
connection = "postgresql://graph:${PGPASSWORD}@primary/graph"
weight = 0
pool_size = 10
[store.primary.replicas.repl1]
connection = "postgresql://graph:${PGPASSWORD}@primary-repl1/graph"
weight = 1
```

**Pool size** can be a number or a set of rules keyed off `node_id`:
```toml
pool_size = [
  { node = "index_node_general_.*", size = 20 },
  { node = "query_node_.*", size = 80 }
]
```

### Configuring Chains

The `[chains]` section controls providers. Block ingestion runs on the node whose `--node-id` matches the `ingestor` value.

Each chain has: `shard`, `protocol` (default `ethereum`), `polling_interval`, `amp`, and `provider` list.

Provider details include: `type` (web3/firehose/web3call), `transport` (rpc/ws/ipc), `url`, `features` (traces, archive, no_eip1898, no_eip2718, compression), `headers`, `limit`, `token`, `key`.

### Deployment Rules

Rules are evaluated in order; first match determines placement. Rules can match on `name` (regex) and `network`. Each rule specifies `shard` (or `shards` for automatic selection) and `indexers`.

```toml
[deployment]
[[deployment.rule]]
match = { name = "(vip|important)/.*" }
shard = "vip"
indexers = [ "index_node_vip_0", "index_node_vip_1" ]
[[deployment.rule]]
# No match = catch-all
shards = [ "sharda", "shardb" ]
indexers = [ "index_node_community_0" ]
```

### Query Nodes

```toml
[general]
query = "<regular expression>"
```

Nodes matching this regex only respond to queries (no Ethereum provider connections).

### Validation

```shell
graph-node --config $CONFIG_FILE config check
graphman --config $CONFIG_FILE config place some/subgraph mainnet
```

---

## Environment Variables

### JSON-RPC (EVM Chains)

| Variable | Description | Default |
|----------|-------------|---------|
| `ETHEREUM_REORG_THRESHOLD` | Maximum expected reorg size | 250 |
| `ETHEREUM_POLLING_INTERVAL` | Poll interval (ms) | 500 |
| `GRAPH_ETHEREUM_TARGET_TRIGGERS_PER_BLOCK_RANGE` | Ideal triggers per batch | 100 |
| `ETHEREUM_TRACE_STREAM_STEP_SIZE` | Blocks per trace RPC request | 50 |
| `DISABLE_BLOCK_INGESTOR` | Disable block ingestion | false |
| `ETHEREUM_BLOCK_BATCH_SIZE` | Parallel block requests | 10 |
| `GRAPH_ETHEREUM_MAX_BLOCK_RANGE_SIZE` | Max trigger scan range | 1000 |
| `GRAPH_ETHEREUM_MAX_EVENT_ONLY_RANGE` | Max range for unfiltered getLogs | 500 |
| `GRAPH_ETHEREUM_JSON_RPC_TIMEOUT` | RPC timeout | - |
| `GRAPH_ETHEREUM_REQUEST_RETRIES` | RPC retry count | 10 |
| `GRAPH_ETHEREUM_BLOCK_INGESTOR_MAX_CONCURRENT_JSON_RPC_CALLS_FOR_TXN_RECEIPTS` | Concurrent receipt requests | 1000 |
| `GRAPH_ETHEREUM_FETCH_TXN_RECEIPTS_IN_BATCHES` | Use batched receipt fetching | false (true on macOS) |
| `GRAPH_ETHEREUM_CLEANUP_BLOCKS` | Clean unused cached blocks (dev only) | false |
| `GRAPH_ETHEREUM_GENESIS_BLOCK_NUMBER` | Genesis block number | 0 |
| `GRAPH_ETH_GET_LOGS_MAX_CONTRACTS` | Max contracts per getLogs | 2000 |

### Firehose

| Variable | Description | Default |
|----------|-------------|---------|
| `GRAPH_NODE_FIREHOSE_MAX_DECODE_SIZE` | Max message decode size | 25MB |

### Mapping Handlers

| Variable | Description | Default |
|----------|-------------|---------|
| `GRAPH_MAPPING_HANDLER_TIMEOUT` | Handler timeout (seconds) | unlimited |
| `GRAPH_ENTITY_CACHE_SIZE` | Entity cache size (KB) | 10000 |
| `GRAPH_MAX_API_VERSION` | Max apiVersion | 0.0.7 |
| `GRAPH_MAX_SPEC_VERSION` | Max specVersion | 0.0.5 |
| `GRAPH_RUNTIME_MAX_STACK_SIZE` | WASM max stack | 512KiB |

### IPFS

| Variable | Description | Default |
|----------|-------------|---------|
| `GRAPH_IPFS_TIMEOUT` | IPFS timeout (seconds) | 60 |
| `GRAPH_MAX_IPFS_FILE_BYTES` | Max IPFS file size | 25 MiB |
| `GRAPH_MAX_IPFS_MAP_FILE_SIZE` | Max ipfs.map file size | 256MB |
| `GRAPH_MAX_IPFS_CACHE_SIZE` | Max cached files | 50 |
| `GRAPH_MAX_IPFS_CACHE_FILE_SIZE` | Max cached file size | 1MiB |
| `GRAPH_IPFS_REQUEST_LIMIT` | Requests/sec to IPFS | 100 |
| `GRAPH_IPFS_MAX_ATTEMPTS` | Max IPFS retry attempts | 100000 |
| `GRAPH_IPFS_CACHE_LOCATION` | IPFS cache location (redis:// or path) | - |

### GraphQL

| Variable | Description | Default |
|----------|-------------|---------|
| `GRAPH_GRAPHQL_QUERY_TIMEOUT` | Query timeout (seconds) | unlimited |
| `GRAPH_GRAPHQL_MAX_COMPLEXITY` | Max query complexity | unlimited |
| `GRAPH_GRAPHQL_MAX_DEPTH` | Max query depth | 255 |
| `GRAPH_GRAPHQL_MAX_FIRST` | Max `first` argument | 1000 |
| `GRAPH_GRAPHQL_MAX_SKIP` | Max `skip` argument | unlimited |
| `GRAPH_GRAPHQL_WARN_RESULT_SIZE` | Warn on result size (bytes) | unlimited |
| `GRAPH_GRAPHQL_ERROR_RESULT_SIZE` | Error on result size (bytes) | unlimited |
| `GRAPH_GRAPHQL_HTTP_PORT` | GraphQL HTTP port | - |
| `GRAPH_SQL_STATEMENT_TIMEOUT` | SQL timeout during GraphQL (seconds) | unlimited |
| `ENABLE_GRAPHQL_VALIDATIONS` | Enable spec validations | false |
| `GRAPH_GRAPHQL_DISABLE_BOOL_FILTERS` | Disable AND/OR filters | false |
| `GRAPH_GRAPHQL_DISABLE_CHILD_SORTING` | Disable child-based sorting | false |
| `GRAPH_GRAPHQL_TRACE_TOKEN` | Token for SQL query tracing | "" |

### GraphQL Caching

| Variable | Description | Default |
|----------|-------------|---------|
| `GRAPH_CACHED_SUBGRAPH_IDS` | Subgraphs to cache (`*` for all) | * |
| `GRAPH_QUERY_CACHE_BLOCKS` | Recent blocks to cache | 1 |
| `GRAPH_QUERY_CACHE_MAX_MEM` | Max cache memory (MB) | 1000 |
| `GRAPH_QUERY_CACHE_STALE_PERIOD` | Queries before stale | 100 |
| `GRAPH_QUERY_CACHE_MAX_ENTRY_RATIO` | Max cache entry size ratio | 3 |

### Store / Misc

| Variable | Description | Default |
|----------|-------------|---------|
| `GRAPH_NODE_ID` | Node ID for parallel operation | - |
| `GRAPH_LOG` | Log levels (like RUST_LOG) | - |
| `GRAPH_KILL_IF_UNRESPONSIVE` | Kill if unresponsive | false |
| `GRAPH_LOG_QUERY_TIMING` | Log query timing (sql,gql,cache) | none |
| `STORE_CONNECTION_POOL_SIZE` | DB connection pool size | 10 |
| `GRAPH_LOAD_THRESHOLD` | Query throttle threshold (ms) | 0 (off) |
| `GRAPH_STORE_CONNECTION_TIMEOUT` | DB connection timeout (ms) | 5000 |
| `GRAPH_STORE_WRITE_BATCH_DURATION` | Write batch duration (seconds) | 300 |
| `GRAPH_STORE_WRITE_BATCH_SIZE` | Write batch size (KB) | 10000 |
| `GRAPH_STORE_HISTORY_SLACK_FACTOR` | Pruning slack factor | 1.2 |
| `GRAPH_STORE_HISTORY_REBUILD_THRESHOLD` | Prune rebuild threshold | 0.5 |
| `GRAPH_STORE_HISTORY_DELETE_THRESHOLD` | Prune delete threshold | 0.05 |
| `GRAPH_STORE_BATCH_TARGET_DURATION` | Batch operation duration (seconds) | 180 |
| `GRAPH_REMOVE_UNUSED_INTERVAL` | Unused deployment removal delay (minutes) | 360 |
| `GRAPH_ALLOW_NON_DETERMINISTIC_IPFS` | Allow ipfs.cat in mappings (experimental) | false |
| `GRAPH_MIN_HISTORY_BLOCKS` | Min blocks for auto historyBlocks | 2x reorg threshold |
| `GRAPH_ENABLE_SQL_QUERIES` | Enable experimental SQL interface | false |
| `GRAPH_STORE_DISABLE_CALL_CACHE` | Disable eth_call cache | false |

### Amp-Powered Subgraphs

| Variable | Description | Default |
|----------|-------------|---------|
| `GRAPH_AMP_FLIGHT_SERVICE_ADDRESS` | Amp Flight gRPC address | None (disabled) |
| `GRAPH_AMP_FLIGHT_SERVICE_TOKEN` | Auth token | None |
| `GRAPH_AMP_BUFFER_SIZE` | Response batch buffer size | 1000 |
| `GRAPH_AMP_BLOCK_RANGE` | Max blocks per stream | 100000 |
| `GRAPH_AMP_QUERY_RETRY_MIN_DELAY_SECONDS` | Min retry delay | 1 |
| `GRAPH_AMP_QUERY_RETRY_MAX_DELAY_SECONDS` | Max retry delay | 600 |

---

## Sharding

When a single Postgres instance is insufficient, graph-node can scale horizontally by adding more Postgres instances (shards). One shard is the **primary**, storing system-wide metadata (subgraph name mappings, directory of all subgraphs, configured chains). Frequently-changing metadata (e.g., subgraph head pointer) is stored in the shard alongside the data.

### Setup

Requires a [configuration file](#configuration). Shards communicate using `postgres_fdw`. Connection strings must be in `postgres://USER:PASSWORD@HOST[:PORT]/DB` format. Firewall rules and `pg_hba.conf` must allow cross-shard connections.

Verify connectivity: `select count(*) from primary_public.chains;`

### Best Practices

- Start with a single shard, add new ones as needed
- Use deployment rules to route subgraphs to specific shards
- Possible setup: small primary for metadata, multiple shards for low-traffic subgraphs, dedicated shards for high-traffic subgraphs, dedicated shards for block caches

### Copying Between Shards

`graphman copy create` copies deployments between shards. Options: `--activate` (mark copy as active when caught up), `--replace` (mark source as unused). Monitor with `graphman copy stats sgdDEST`. List operations with `graphman copy list`. Max 5 active copies per source/destination pair.

### Namespaces

- `primary_public`: maps tables from primary into each shard
- `shard_<name>_subgraphs`: maps tables from each shard into every other shard

Rebuild with `graphman database remap`.

---

## Subgraph Manifest

**Version**: 0.0.4

### Top-Level Fields

| Field | Type | Description |
|-------|------|-------------|
| `specVersion` | String | API version |
| `schema` | Schema | GraphQL schema (file path) |
| `description` | String | Optional description |
| `repository` | String | Optional repo link |
| `graft` | Graft Base | Optional graft base |
| `dataSources` | Data Source[] | Data ingestion and transformation specs |
| `templates` | Data Source Template[] | Dynamic data source templates |
| `features` | String[] | Feature names used (required from specVersion 0.0.4) |

### Data Source

| Field | Type | Description |
|-------|------|-------------|
| `kind` | String | e.g., `ethereum/contract` |
| `name` | String | Source name |
| `network` | String | Network name |
| `source` | EthereumContractSource | Contract address, ABI, startBlock |
| `mapping` | Mapping | Transformation logic |

### Mapping (Ethereum)

Includes `kind`, `apiVersion`, `language`, `entities`, `abis`, `eventHandlers`, `callHandlers`, `blockHandlers`, `file`.

### Event Handlers

Support `event`, `handler`, optional `topic0` (for anonymous events), and optional `calls` (predeclared eth_calls executed in parallel before handler).

### Declared Calls (spec 1.2.0+)

Format: `<ABI>[<address>].<function>(<args>)`. Expressions can reference `event.address`, `event.params.<name>`, struct fields by index or name (spec 1.4.0+).

### Data Source Templates

Same as data sources but without contract address (provided dynamically).

### Grafting

`base` (subgraph ID) + `block` (block number) -- initializes from base subgraph data up to that block.

### Features (specVersion 0.0.4+)

Must declare: `nonFatalErrors`, `fullTextSearch`, `grafting`, `ipfsOnEthereumContracts`.

---

## Timeseries and Aggregations

Available from spec version 1.1.0.

### Timeseries

Declared with `@entity(timeseries: true)`. Must have `id: Int8!` and `timestamp: Timestamp!`. Immutable. `id` is auto-set in insertion order. `timestamp` is auto-set to current block timestamp.

### Aggregations

Declared with `@aggregation(intervals: ["hour", "day"], source: "SourceType")`. Must have `id: Int8!` and `timestamp: Timestamp!` (both auto-set). Fields with `@aggregate` directive are aggregates; fields without are **dimensions** (grouping).

```graphql
type Stats @aggregation(intervals: ["hour", "day"], source: "Data") {
  id: Int8!
  timestamp: Timestamp!
  sum: BigDecimal! @aggregate(fn: "sum", arg: "price")
}
```

### Aggregation Functions

`sum`, `count`, `min`, `max`, `first`, `last`

### Aggregation Expressions

The `arg` can be expressions using SQL syntax: `price * amount`, `greatest(amount0, amount1)`, `case when ... end`. Supported operators: `+`, `-`, `*`, `/`, `%`, `^`, comparisons, `and/or/not`, `is [not] null/true/false`. Supported functions: `abs`, `ceil`, `floor`, `div`, `gcd`, `lcm`, `mod`, `power`, `sign`, `coalesce`, `nullif`, `greatest`, `least`.

### Cumulative Aggregations

`@aggregate(fn: "count", cumulative: true)` -- aggregates over entire timeseries up to bucket end, not just within the bucket.

### Querying Aggregations

Mandatory `interval` argument. Optional `current: include|exclude` (default: exclude). Supports `timestamp_{gte|gt|lt|lte|eq|in}` filters. Default sort: `timestamp` and `id` descending.

**Current bucket**: `current: include` adds a partially-filled bucket computed on-the-fly from unrolled timeseries data.

---

## Amp-Powered Subgraphs

**Experimental** -- available from spec version 1.5.0.

SQL data sources that query and index data from Amp servers. Significantly faster indexing (days/weeks reduced to minutes/hours).

### Prerequisites

- `GRAPH_AMP_FLIGHT_SERVICE_ADDRESS` must be set
- Optional: `GRAPH_AMP_FLIGHT_SERVICE_TOKEN` for authentication

### Manifest Structure

- `kind: amp` (required for all data sources)
- `source`: `dataset`, `tables`, optional `address`, `startBlock`, `endBlock`
- `transformer`: `apiVersion`, `tables` (each with `name` matching a schema entity and `query` or `file` for SQL)
- Optional `transformer.abis` for `sg_event_signature()` resolution

### SQL Query Requirements

- Must return block numbers (`_block_num`, `block_num`, `blockNum`, `block`, `block_number`, `blockNumber`)
- Should return block hashes (`hash`, `block_hash`, `blockHash`)
- For aggregations: must return block timestamps
- Names must not start with `amp_`
- Special functions: `sg_source_address()`, `sg_event_signature('CONTRACT', 'EVENT')`

### Features

- Schema generation (remove `schema` field from manifest)
- Full aggregation support
- Composition support

---

## Graphman CLI Commands

### Info

```
graphman --config <CONFIG> info [OPTIONS] <DEPLOYMENT>
```

Shows name, status, id, namespace, shard, active, chain, graph node id. With `--status`: synced, health, latest block, chain head.

### Remove

```
graphman --config <CONFIG> remove <NAME>
```

Removes association between subgraph name and deployment. No data lost.

### Unassign

```
graphman --config <CONFIG> unassign <DEPLOYMENT>
```

Stops indexing permanently. No data lost.

### Unused Record / Remove

```
graphman unused record           # Find and record unused deployments
graphman unused remove           # Remove recorded unused deployments
graphman unused remove --older 720   # Only remove if recorded 12+ hours ago
```

A deployment is unused if: not assigned to a node, not active/current/pending, not source of a copy operation.

### Drop

```
graphman --config <CONFIG> drop <DEPLOYMENT>
```

Combines: info -> unassign -> remove -> unused record -> unused remove. **Irreversible.**

### Chain Check Blocks

```
graphman chain check-blocks <chain> by-hash <hash>
graphman chain check-blocks <chain> by-number <number> [--delete-duplicates]
graphman chain check-blocks <chain> by-range [--from N] [--to N] [--delete-duplicates]
```

Compares cached blocks with fresh ones from RPC provider. Removes mismatches.

### Chain Call Cache Remove

```
graphman chain call-cache <CHAIN> remove [--from N] [--to N]
graphman chain call-cache <CHAIN> remove --remove-entire-cache
graphman chain call-cache <CHAIN> remove --ttl-days 7 [--ttl-max-contracts 100]
```

---

## Graphman GraphQL API

Started when `GRAPHMAN_SERVER_AUTH_TOKEN` is set. Port: `GRAPHMAN_PORT` (default 8050). **Should not be exposed externally.**

### Authentication

```json
{ "Authorization": "Bearer GRAPHMAN_SERVER_AUTH_TOKEN" }
```

### Supported Operations

- **Deployment Info**: `query { deployment { info(deployment: { hash: "Qm..." }) { status { isPaused } } } }`
- **Pause**: `mutation { deployment { pause(deployment: { hash: "Qm..." }) { success } } }`
- **Resume**: `mutation { deployment { resume(deployment: { hash: "Qm..." }) { success } } }`
- **Restart**: `mutation { deployment { restart(deployment: { hash: "Qm..." }) { id } } }` (long-running, returns execution ID)
- **Execution status**: `query { execution { info(id: "ID") { status errorMessage } } }`

---

## Common Maintenance Tasks

### Removing Unused Deployments

```bash
graphman unused record    # Compile list
graphman unused list -e   # Inspect
graphman unused remove    # Delete data
```

### Removing a Subgraph

```bash
graphman remove some/subgraph
```

Removes name mapping; data becomes eligible for removal via `unused` workflow.

### Modifying Assignments

```bash
graphman reassign <deployment> <node>   # Change indexing node
graphman unassign <deployment>          # Stop indexing permanently
```

To pause: assign to non-existent node (e.g., `paused_<real_node>`). Resume by reassigning.

---

## Metrics

Exposed via Prometheus on port 8040.

| Metric | Description |
|--------|-------------|
| `deployment_block_processing_duration` | Block processing duration |
| `deployment_block_trigger_count` | Triggers per block |
| `deployment_count` | Number of deployments being indexed |
| `deployment_eth_rpc_errors` | ETH RPC errors |
| `deployment_eth_rpc_request_duration` | ETH RPC request duration |
| `deployment_failed` | Whether deployment has failed (1=failed) |
| `deployment_handler_execution_time` | Handler execution time |
| `deployment_head` | Head block number |
| `deployment_host_fn_execution_time` | Host function execution time |
| `deployment_reverted_blocks` | Last reverted block |
| `deployment_sync_secs` | Total sync time |
| `deployment_transact_block_operations_duration` | Entity operation commit duration |
| `deployment_trigger_processing_duration` | Trigger processing duration |
| `eth_rpc_errors` | Global ETH RPC errors |
| `eth_rpc_request_duration` | Global ETH RPC duration |
| `ethereum_chain_head_number` | Most recent synced block |
| `query_cache_status_count` | GraphQL fields executed + cache status |
| `query_effort_ms` | Moving avg query time |
| `query_execution_time` | Successful query execution time |
| `query_result_size` | Query result size |
| `query_semaphore_wait_ms` | Avg wait for postgres semaphore |
| `query_blocks_behind` | How far behind queries are from head |
| `query_kill_rate` | Load manager query kill rate |
| `store_connection_checkout_count` | Checked out DB connections |
| `store_connection_error_count` | DB connection errors |
| `store_connection_wait_time_ms` | Avg DB connection wait time |

Amp-powered subgraphs add: `deployment_target`, `deployment_indexing_duration_seconds`.

---

## Adding a New API Version

Steps (after graph-node changes are deployed):

1. Update `GRAPH_MAX_API_VERSION` default in `graph/src/data/subgraph/mod.rs`
2. Update graph-node minor version, create release
3. Update graph-ts version, create release
4. For graph-cli: write migrations, update version restrictions, update scaffolded code versions, recompile examples, release to NPM
5. Update graph-docs

---

## Implementation Details

### Metadata Storage

**Key tables:**

- `subgraphs.subgraph` (primary): subgraph names -> versions
- `subgraphs.subgraph_version` (primary): versions -> deployment hashes
- `public.deployment_schemas` (primary): directory of all deployments (shard, namespace, active flag)
- `subgraphs.head` (per-shard): block hash, block number, entity count, firehose cursor
- `subgraphs.deployment` (per-shard): health, errors, graft info, reorg tracking, sync timestamps
- `subgraphs.subgraph_manifest` (per-shard): spec version, schema, features, start block, history_blocks
- `subgraphs.subgraph_deployment_assignment` (primary): which node indexes which deployment
- `subgraphs.subgraph_error`: indexing error details
- `subgraphs.table_stats`: account-like optimization flags
- `subgraphs.subgraph_features` (primary): feature usage details

Primary tables are periodically copied to other shards for query availability when primary is down.

### Schema Generation

- Each subgraph's data lives in a `sgdNNNN` namespace
- One table per entity type, following GraphQL schema
- Enums stored as Postgres enum types
- Interfaces not stored directly (only concrete types)

**Table structure:**
```sql
create table sgd42.account(
    vid int8 serial primary key,
    id text not null,
    .. attributes ..
    block_range int4range not null
);
```

**Type mappings:** `BigDecimal`/`BigInt` -> `numeric`, `Bytes` -> `bytea`, entity refs -> target's id type, enums -> SQL enum, lists -> arrays.

**Immutable entities** (`@entity(immutable: true)`): use `block$ int` instead of `block_range`, with `unique(id)` constraint and BTree indexes.

**Timeseries** (`@entity(timeseries: true)`): same as immutable but must have `timestamp`.

**Aggregations** (`@aggregation`): one table per interval, named `TYPE_INTERVAL`.

**Indexes:** Exclusion index on `(id, block_range)` for mutable types; BRIN indexes; BTree per attribute; GiST for entity references. String attributes indexed on `left(attribute, STRING_PREFIX_SIZE)` prefix.

### Time-Travel Queries

Uses `block_range int4range` to track entity version validity. The range `[7, 15)` means valid for blocks 7-14. Current version has unlimited upper bound.

- **Query**: `WHERE block_range @> $B`
- **Create**: `INSERT ... VALUES ($ID, '[$B,]', ...)`
- **Delete**: `UPDATE SET block_range = int4range(lower(block_range), $B) WHERE id = $ID AND block_range @> $INTMAX`
- **Update**: Delete + Insert
- **Rollback**: Delete future versions (`lower(block_range) >= $B`), open range of current version

Immutable entities: `block$ <= $B` instead of range containment.

### SQL Query Generation

For nested GraphQL queries like `parents { children }`, generates only two SQL queries: one for parents, one for all matching children.

Uses lateral joins for `first`/`skip` pagination per parent:
```sql
select c.*, p.id from unnest({parent_ids}) as p(id)
  cross join lateral (select * from children c where c.parent_id = p.id
    order by c.{sort_key}, c.id limit {first} offset {skip}) c
```

**Four join types** based on relationship modeling:
- Type A: child stores list of parents (`child.parents ∋ parent.id`)
- Type B: child stores single parent (`child.parent = parent.id`)
- Type C: parent stores list of children (`child.id ∈ parent.children`)
- Type D: parent stores single child (`child.id = parent.child`)

**Interfaces**: resolved to concrete types, combined via `union all`. Uses CTE to first select minimal columns (entity type, vid, id, sort_key, parent_id), then join back for full data.

### Pruning

Deletes entity versions older than a certain block. Controlled by `history_blocks` setting.

**Start**: `graphman prune` (initial prune + sets `history_blocks` for ongoing auto-prune)

**Strategies** (per table):
- **Rebuild**: copy kept data to new tables (when removing > `REBUILD_THRESHOLD` fraction)
- **Delete**: delete old rows (between `REBUILD_THRESHOLD` and `DELETE_THRESHOLD`)
- **Skip**: no change (below `DELETE_THRESHOLD`)

Re-prune happens every `history_blocks * (1 - GRAPH_STORE_HISTORY_SLACK_FACTOR)` blocks.

**Caveats**: restricts time-travel query depth and graft depth.

### Offchain Data Sources

Supports syncing offchain data (e.g., IPFS files). Currently only `file/ipfs` kind. Implementation in `graph/data_source/offchain.rs`.

**OffchainMonitor** (in `subgraph/context.rs`): tracks and fetches offchain data. When a template creates an offchain data source, `add_source` is called. Background tasks monitor availability. Runner calls `ready_offchain_events` periodically.

**Limitations**: only dynamic (from templates, not static manifest), one-shot (single trigger per data source), entities don't influence PoI, causality region ids not deterministic.

### SQL Query Interface

**Experimental** -- enabled via `GRAPH_ENABLE_SQL_QUERIES=true`.

POST JSON to `/subgraphs/sql`:
```json
{
  "deployment": "QmSoMeThInG",
  "query": "select number, hash from block order by number desc limit 2",
  "mode": "data"
}
```

Tables use snake_cased entity names. Aggregation tables accessed as `my_stats('hour')`. System columns (`vid`, `block_range`) are hidden. Supports arbitrary SQL including aggregations and Postgres functions.

**Limitations**: no bind variables, queries at subgraph head only, no cross-subgraph joins, JSON response format.

### Dump and Restore

**Experimental** -- exports subgraph entity data to Parquet files for backup/migration.

```bash
graphman dump <deployment> <directory>    # Full or incremental dump
graphman restore <directory> [--shard X] [--replace|--add|--force]
```

**Directory layout:**
```
<dump-dir>/
  metadata.json          # Deployment metadata + per-table state
  schema.graphql         # Raw GraphQL schema
  subgraph.yaml          # Raw manifest (optional)
  <EntityType>/
    chunk_000000.parquet # Rows ordered by vid
  data_sources$/
    chunk_000000.parquet # Dynamic data sources
```

**metadata.json**: version, deployment hash, network, manifest info, block pointers, entity count, health snapshot, index definitions, per-table metadata (immutable flag, causality_region, chunks with vid ranges).

**Parquet schema**: system columns (vid, block$/block_range_start+end, causality_region) + data columns in GraphQL declaration order. Type mapping: Boolean->Boolean, Int->Int32, Int8->Int64, Bytes->Binary, BigInt/BigDecimal->Utf8, Timestamp->TimestampMicrosecond, String/Enum->Utf8, TSVector->skipped. Lists -> `List<T>`. ZSTD compression. Rows ordered by vid ascending.

**Incremental dumps**: reads existing metadata, queries rows with `vid > max_vid`, writes new chunk files.

**Restore**: parses schema, creates Site + deployment entries, creates tables via `Layout::create_relational_schema()`, batch-inserts from Parquet, resets vid sequences.

---

## Specs and Plans

### Runner Refactor Spec

Simplification of `core/src/subgraph/runner.rs`. Key changes:

1. **RunnerState FSM**: replaces nested loops with explicit states (Initializing, AwaitingBlock, ProcessingBlock, Reverting, Restarting, Stopped)
2. **Block processing pipeline**: explicit stages (TriggerMatch, TriggerExecute, DynamicDataSource, OffchainTrigger, Persist)
3. **TriggerRunner component**: eliminates duplicated trigger processing loops
4. **Error classification**: `ProcessingErrorKind` enum (Deterministic->stop, NonDeterministic->retry, PossibleReorg->restart)
5. **BlockState checkpoints**: lightweight rollback capability before dynamic DS processing

**Status**: All 7 phases complete.

### gnd CLI Expansion Spec

Extends `gnd` (Graph Node Dev) CLI to be a drop-in replacement for the TypeScript-based `graph-cli`. Ethereum protocol only.

**Commands**: codegen, build, deploy, init, add, create, remove, auth, publish, test, clean, dev. Not implemented: local, node.

**Key requirements**: identical code generation (byte-for-byte after prettier formatting), same flags/output/exit codes, reuses graph-node internals (manifest parsing, validation, IPFS, schema parsing).

**Known differences from graph-cli**: Int8 import always included, trailing commas, fixes graph-cli 2D array bug, correct tuple component names, stable subgraph data source filenames.

**Status**: ~99% complete (~15,000 lines Rust, 158 unit tests, 11 verification tests). Only publish and test commands need manual verification.

### Dump/Restore Spec

Detailed implementation spec for Parquet-based dump/restore (see [Dump and Restore](#dump-and-restore) above for the user-facing format). Key implementation details:

- Uses existing `OidValue`-based dynamic column reading (`dsl::Table::select_cols()` + `DynamicRow<OidValue>`)
- Adds `OidValue::Int4Range` variant for block range handling
- PG -> Arrow conversion without JSON intermediate
- Adaptive batching via `VidBatcher`
- Preserves original vid values on restore
- Atomic metadata writes (write tmp, rename)
