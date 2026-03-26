import { ethereum, log, BigInt } from "@graphprotocol/graph-ts";
import { TestEvent } from "../generated/Contract/Contract";
import { Proof } from "../generated/schema";

// ============================================================================
// PoC Mapping Handlers
//
// This is the AssemblyScript code that graph-node executes in WASM.
// Modify these handlers to trigger the bug you've found.
//
// Common PoC patterns:
//   1. POI divergence: Write entity data that depends on non-deterministic
//      sources (timestamps, gas, external calls that differ between nodes).
//   2. Crash/panic: Trigger an unhandled error that kills the indexer.
//   3. Incorrect data: Show that entity state diverges from expected values
//      due to a bug in graph-node's processing pipeline.
//   4. Reorg handling: Show that reverts produce incorrect state.
//   5. Resource exhaustion: Demonstrate unbounded memory/CPU consumption.
// ============================================================================

/**
 * Called on every new block. Simplest trigger for PoCs.
 *
 * To demonstrate a bug:
 * - Create/modify entities in ways that expose the vulnerability
 * - The Rust test will then query the resulting state and assert
 *   the incorrect behavior
 */
export function handleBlock(block: ethereum.Block): void {
  let id = block.number.toString();
  let entity = new Proof(id);
  entity.value = "block_" + id;
  entity.blockNumber = block.number;
  entity.save();
}

/**
 * Called when a TestEvent log is injected via push_test_log() or
 * push_test_command() in the Rust test. Use this for event-driven PoCs.
 *
 * The test injects events like:
 *   push_test_log(&mut block, "some_payload");
 *   push_test_command(&mut block, "cmd_name", "cmd_data");
 */
export function handleTestEvent(event: TestEvent): void {
  let command = event.params.testCommand;
  log.info("PoC received command: {}", [command]);

  // Add your event-driven PoC logic here.
  // Example: parse the command string and perform specific actions.
}
