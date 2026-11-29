#![no_main]
//! Fuzz target 2 — the `CreateEscrowRequest` parser.
use dropagentx_contracts::CreateEscrowRequest;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = serde_json::from_slice::<CreateEscrowRequest>(data);
});
