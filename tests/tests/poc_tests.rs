// =============================================================================
// PoC Test Template for The Graph graph-node Security Audit
// =============================================================================
//
// This file provides ready-to-use test scaffolds for demonstrating security
// vulnerabilities in graph-node. Each test function targets a different
// impact category from The Graph's Immunefi bug bounty program.
//
// SETUP:
//   1. PostgreSQL running on localhost:5432 with `graph-test` database
//   2. IPFS running on localhost:5001
//   3. Environment: THEGRAPH_STORE_POSTGRES_DIESEL_URL=postgresql://graph:graph@127.0.0.1:5432/graph-test
//   4. Build the PoC subgraph fixture:
//        cd tests/runner-tests/poc && pnpm install && pnpm codegen
//
// RUNNING:
//   just test-runner poc              # Run all PoC tests
//   just test-runner test_poc         # Run the main PoC test
//   just test-runner test_poc_poi     # Run the POI divergence PoC
//
// BOUNTY IMPACT CATEGORIES (graph-node / Blockchain/DLT):
//   Critical ($2.5M): >$1M user funds lost from protocol contracts
//   High ($200K):     Private keys stolen, 50%+ network down, incorrect payouts
//   Medium ($20K):    Non-deterministic syncing, indexer halt/delay, griefing
//   Low ($5K):        POI divergence, inaccurate query data, service degraded
//
// =============================================================================

// Allow unused imports -- they are provided for researchers to use in their PoCs.
#![allow(unused_imports)]

use std::sync::Arc;

use assert_json_diff::assert_json_eq;
use graph::blockchain::block_stream::BlockWithTriggers;
use graph::blockchain::{Block, BlockPtr, Blockchain};
use graph::data::subgraph::schema::{SubgraphError, SubgraphHealth};
use graph::env::EnvVars;
use graph::object;
use graph::prelude::alloy::primitives::{B256, U256};
use graph::prelude::{CheapClone, SubgraphName, SubgraphStore};

use graph_tests::fixture::ethereum::{
    chain, empty_block, genesis, push_test_command, push_test_log, push_test_polling_trigger,
};
use graph_tests::fixture::{self, test_ptr, TestContext, TestInfo};
use graph_tests::recipe::RunnerTestRecipe;
use slog::{o, Discard, Logger};

// =============================================================================
// HELPER: Build a simple chain of blocks for testing
// =============================================================================

/// Create a linear chain of `count` blocks (block 0 through block count-1).
/// Block 0 is always the genesis block.
fn build_chain(count: u32) -> Vec<BlockWithTriggers<graph_chain_ethereum::Chain>> {
    let mut blocks = vec![genesis()];
    for i in 1..count {
        let parent = blocks.last().unwrap().block.ptr();
        blocks.push(empty_block(parent, test_ptr(i as i32)));
    }
    blocks
}

/// Create a chain with a reorg: blocks 0..fork_at are canonical,
/// then block `fork_at` has two versions (original and reorged),
/// followed by blocks after the reorg.
fn build_chain_with_reorg(
    total: u32,
    fork_at: u32,
) -> Vec<BlockWithTriggers<graph_chain_ethereum::Chain>> {
    let mut blocks = vec![genesis()];
    for i in 1..fork_at {
        let parent = blocks.last().unwrap().block.ptr();
        blocks.push(empty_block(parent, test_ptr(i as i32)));
    }

    // Original block at fork point
    let parent_before_fork = blocks.last().unwrap().block.ptr();
    let original = empty_block(parent_before_fork.clone(), test_ptr(fork_at as i32));
    blocks.push(original);

    // Reorged version of the same block number (different hash)
    let reorged_ptr = BlockPtr {
        number: fork_at as i32,
        hash: B256::from(U256::from(fork_at as u64 + 1000)).into(),
    };
    let reorged = empty_block(parent_before_fork, reorged_ptr.clone());
    blocks.push(reorged);

    // Continue chain after reorg
    let mut parent = reorged_ptr;
    for i in (fork_at + 1)..total {
        let block = empty_block(parent.clone(), test_ptr(i as i32));
        parent = block.block.ptr();
        blocks.push(block);
    }
    blocks
}

// =============================================================================
// MAIN PoC TEST -- Fill in your exploit here
// =============================================================================

/// Main PoC test. Demonstrates the vulnerability.
///
/// Steps:
///   1. Deploy the PoC subgraph (tests/runner-tests/poc/)
///   2. Build a mock blockchain with trigger data
///   3. Run graph-node indexing to a target block
///   4. Query the resulting state and assert the bug
#[graph::test]
async fn test_poc() -> anyhow::Result<()> {
    let RunnerTestRecipe { stores, test_info } = RunnerTestRecipe::new("poc", "poc").await;

    // Build a chain of blocks. Modify this to inject the triggers your PoC needs.
    let blocks = build_chain(5);

    // If you need event triggers, build blocks manually:
    // let blocks = {
    //     let block_0 = genesis();
    //     let block_1 = empty_block(block_0.ptr(), test_ptr(1));
    //     let mut block_2 = empty_block(block_1.ptr(), test_ptr(2));
    //     push_test_log(&mut block_2, "payload_data");
    //     push_test_command(&mut block_2, "command_name", "command_data");
    //     let block_3 = empty_block(block_2.block.ptr(), test_ptr(3));
    //     vec![block_0, block_1, block_2, block_3]
    // };

    let stop_block = test_ptr(4);

    let chain = chain(&test_info.test_name, blocks, &stores, None).await;
    let ctx = fixture::setup(&test_info, &stores, &chain, None, None).await;

    // Index up to the target block
    ctx.start_and_sync_to(stop_block).await;

    // ---- QUERY AND ASSERT THE BUG ----

    // Example: verify entity state
    let query_res = ctx
        .query(r#"{ proofs(orderBy: blockNumber) { id value blockNumber } }"#)
        .await
        .unwrap();

    // Replace with your actual assertion that demonstrates the bug.
    // For example, show that a value is incorrect, missing, or inconsistent.
    assert!(query_res.is_some(), "Query should return results");

    // Example: check indexing health
    let status = ctx.indexing_status().await;
    assert_eq!(
        status.health,
        SubgraphHealth::Healthy,
        "Subgraph should be healthy"
    );

    Ok(())
}

// =============================================================================
// POI DIVERGENCE PoC (Low: $2.5k-$5k)
// =============================================================================
//
// Demonstrates that Proof of Indexing differs when it shouldn't, meaning
// different indexers would not reach consensus for the same indexing work.
//
// The POI is a hash of all entity operations performed during indexing.
// If two indexers running identical code produce different POIs for the
// same block, that's a determinism bug.

#[graph::test]
async fn test_poc_poi_divergence() -> anyhow::Result<()> {
    let RunnerTestRecipe { stores, test_info } =
        RunnerTestRecipe::new("poc_poi_divergence", "poc").await;

    let blocks = build_chain(5);
    let chain = chain(&test_info.test_name, blocks, &stores, None).await;
    let ctx = fixture::setup(&test_info, &stores, &chain, None, None).await;

    ctx.start_and_sync_to(test_ptr(4)).await;

    let sg_store = stores.network_store.subgraph_store();

    // Get POI at each block
    let poi_1 = sg_store
        .get_proof_of_indexing(&test_info.hash, &None, test_ptr(1))
        .await
        .unwrap();
    let poi_2 = sg_store
        .get_proof_of_indexing(&test_info.hash, &None, test_ptr(2))
        .await
        .unwrap();
    let _poi_3 = sg_store
        .get_proof_of_indexing(&test_info.hash, &None, test_ptr(3))
        .await
        .unwrap();

    // POIs at different blocks should differ (entities are created each block)
    assert_ne!(
        poi_1, poi_2,
        "POI should differ between blocks with state changes"
    );

    // ---- DEMONSTRATE THE BUG ----
    // To prove POI divergence, you need to show that running the same
    // indexing twice produces different POIs, or that the POI includes
    // non-deterministic data.
    //
    // Run indexing again from scratch on the same blocks and compare POIs.
    // If they differ, you've proven non-determinism.

    // Stop and re-run to compare (if your bug is non-deterministic):
    // let stores2 = ... // create fresh stores
    // let ctx2 = fixture::setup(...).await;
    // ctx2.start_and_sync_to(test_ptr(4)).await;
    // let poi_3_run2 = sg_store2.get_proof_of_indexing(...).await.unwrap();
    // assert_ne!(poi_3, poi_3_run2, "POI diverges! Non-determinism proven.");

    Ok(())
}

// =============================================================================
// NON-DETERMINISTIC SYNCING PoC (Medium: $20K)
// =============================================================================
//
// Demonstrates that subgraph data syncing produces different results
// depending on execution conditions (timing, ordering, etc.).

#[graph::test]
async fn test_poc_nondeterministic_sync() -> anyhow::Result<()> {
    let RunnerTestRecipe { stores, test_info } =
        RunnerTestRecipe::new("poc_nondet_sync", "poc").await;

    let blocks = build_chain(5);
    let chain = chain(&test_info.test_name, blocks, &stores, None).await;
    let ctx = fixture::setup(&test_info, &stores, &chain, None, None).await;

    ctx.start_and_sync_to(test_ptr(4)).await;

    // ---- DEMONSTRATE THE BUG ----
    // Query entity state and show it's inconsistent or depends on
    // non-deterministic factors.
    let query_res = ctx
        .query(r#"{ proofs(orderBy: blockNumber) { id value blockNumber } }"#)
        .await
        .unwrap();

    assert!(query_res.is_some());

    // Your assertion here: show the data is wrong or non-deterministic

    Ok(())
}

// =============================================================================
// REORG HANDLING PoC (Medium-High)
// =============================================================================
//
// Demonstrates incorrect state after a chain reorganization.
// After a reorg, graph-node should revert to the fork point and
// re-index from there. If entity state is corrupted after revert,
// that's a bug.

#[graph::test]
async fn test_poc_reorg_handling() -> anyhow::Result<()> {
    let RunnerTestRecipe { stores, test_info } = RunnerTestRecipe::new("poc_reorg", "poc").await;

    // Chain with reorg at block 2
    let blocks = build_chain_with_reorg(6, 2);

    let chain = chain(&test_info.test_name, blocks, &stores, None).await;
    let ctx = fixture::setup(&test_info, &stores, &chain, None, None).await;

    // Sync past the reorg
    ctx.start_and_sync_to(test_ptr(5)).await;

    // ---- DEMONSTRATE THE BUG ----
    // After reorg, entities from the orphaned fork should be gone,
    // and entities from the canonical fork should be present.
    // Show that this invariant is violated.

    let query_res = ctx
        .query(r#"{ proofs(orderBy: blockNumber) { id value blockNumber } }"#)
        .await
        .unwrap();

    assert!(query_res.is_some());

    // Check indexing health after reorg
    let status = ctx.indexing_status().await;
    assert_eq!(status.health, SubgraphHealth::Healthy);

    Ok(())
}

// =============================================================================
// CRASH / LIVENESS PoC (High: $200K)
// =============================================================================
//
// Demonstrates that specific input causes graph-node to crash, panic,
// or enter an infinite loop, halting the indexer.

#[graph::test]
async fn test_poc_crash() -> anyhow::Result<()> {
    let RunnerTestRecipe { stores, test_info } = RunnerTestRecipe::new("poc_crash", "poc").await;

    let blocks = build_chain(5);
    let chain = chain(&test_info.test_name, blocks, &stores, None).await;
    let ctx = fixture::setup(&test_info, &stores, &chain, None, None).await;

    // ---- DEMONSTRATE THE BUG ----
    // Show that indexing specific blocks causes a crash or hang.
    // If the bug is a panic, use start_and_sync_to_error:
    // let err = ctx.start_and_sync_to_error(test_ptr(4)).await;
    // assert!(err.deterministic, "Error should be deterministic");

    // If the bug is a hang/infinite loop, the test will time out,
    // which itself demonstrates the liveness issue.

    ctx.start_and_sync_to(test_ptr(4)).await;

    let status = ctx.indexing_status().await;
    // If we get here and the subgraph failed, that demonstrates the crash
    if status.health == SubgraphHealth::Failed {
        let err = status.fatal_error.unwrap();
        panic!(
            "PoC: Subgraph crashed at block {} (deterministic: {})",
            err.block.number, err.deterministic
        );
    }

    Ok(())
}

// =============================================================================
// QUERY RESULT INCONSISTENCY PoC (Low: $5K)
// =============================================================================
//
// Demonstrates that GraphQL queries return incorrect data, either
// due to SQL generation bugs, time-travel query issues, or incorrect
// entity storage.

#[graph::test]
async fn test_poc_query_inconsistency() -> anyhow::Result<()> {
    let RunnerTestRecipe { stores, test_info } = RunnerTestRecipe::new("poc_query", "poc").await;

    let blocks = build_chain(5);
    let chain = chain(&test_info.test_name, blocks, &stores, None).await;
    let ctx = fixture::setup(&test_info, &stores, &chain, None, None).await;

    ctx.start_and_sync_to(test_ptr(4)).await;

    // ---- DEMONSTRATE THE BUG ----
    // Show that a query returns wrong results.
    // Common patterns:
    //   - Filtering returns entities that shouldn't match
    //   - Ordering is incorrect
    //   - Pagination (first/skip) miscounts
    //   - Derived fields return stale data
    //   - Time-travel queries return wrong historical state

    let query_res = ctx
        .query(r#"{ proofs(first: 2, orderBy: blockNumber, orderDirection: desc) { id value } }"#)
        .await
        .unwrap();

    // Assert the expected correct behavior, showing that actual differs
    assert!(query_res.is_some());

    Ok(())
}

// =============================================================================
// FATAL ERROR DETERMINISM PoC (Medium: $20K)
// =============================================================================
//
// Demonstrates that a fatal error is incorrectly classified as
// deterministic or non-deterministic, which affects whether indexers
// will retry or permanently fail.

#[graph::test]
async fn test_poc_error_classification() -> anyhow::Result<()> {
    let RunnerTestRecipe { stores, test_info } =
        RunnerTestRecipe::new("poc_error_class", "poc").await;

    let blocks = build_chain(5);
    let chain = chain(&test_info.test_name, blocks, &stores, None).await;
    let ctx = fixture::setup(&test_info, &stores, &chain, None, None).await;

    // ---- DEMONSTRATE THE BUG ----
    // Trigger an error and show it's misclassified.
    // A non-deterministic error classified as deterministic means
    // indexers will permanently fail when they should retry.
    // A deterministic error classified as non-deterministic means
    // indexers will waste resources retrying when they should stop.

    // Uncomment and modify for your specific error case:
    // let err = ctx.start_and_sync_to_error(test_ptr(4)).await;
    // assert!(
    //     !err.deterministic,
    //     "PoC: This error is non-deterministic but was classified as deterministic"
    // );

    ctx.start_and_sync_to(test_ptr(4)).await;

    Ok(())
}

