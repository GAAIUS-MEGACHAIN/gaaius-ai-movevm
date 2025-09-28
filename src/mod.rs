// Copyright © Aptos Foundation
// SPDX-License-Identifier: Apache-2.0
// Main mod.rs for MoveVM integration. Exposes all modules.
pub mod counters;
pub mod data_cache;
pub mod aptos_vm;
pub mod block_executor;
pub mod errors;
pub mod gas;
pub mod keyless_validation;
pub mod move_vm_ext;
pub mod natives;
// GAAIUS MEGACHAIN MoveVM Integration
// Main mod.rs for GAAIUS MEGACHAIN MoveVM engine. Exposes all modules and advanced features per PROJECT MANIFESTO.
pub mod governance; // AI-Enforced Project Governance

/// GAAIUS MEGACHAIN Governance Integration
/// Exposes AI-Enforced Project Governance for CI/CD and code review enforcement
pub use crate::governance::*;
pub mod transaction_metadata;
pub mod transaction_validation;
pub mod validator_txns;
pub mod verifier;

// Re-export main VM types for downstream use
pub use crate::aptos_vm::{AptosSimulationVM, AptosVM};

// Traits for VM validation and block execution
pub trait VMValidator {
    fn validate_transaction(
        &self,
        transaction: SignedTransaction,
        state_view: &impl StateView,
        module_storage: &impl ModuleStorage,
    ) -> VMValidatorResult;
}

pub trait VMBlockExecutor: Send + Sync {
    fn new() -> Self;
    fn execute_block(
        &self,
        txn_provider: &DefaultTxnProvider<SignatureVerifiedTransaction, AuxiliaryInfo>,
        state_view: &(impl StateView + Sync),
        onchain_config: BlockExecutorConfigFromOnchain,
        transaction_slice_metadata: TransactionSliceMetadata,
    ) -> Result<BlockOutput<SignatureVerifiedTransaction, TransactionOutput>, VMStatus>;
    fn execute_block_no_limit(
        &self,
        txn_provider: &DefaultTxnProvider<SignatureVerifiedTransaction, AuxiliaryInfo>,
        state_view: &(impl StateView + Sync),
    ) -> Result<Vec<TransactionOutput>, VMStatus> {
        self.execute_block(
            txn_provider,
            state_view,
            BlockExecutorConfigFromOnchain::new_no_block_limit(),
            TransactionSliceMetadata::unknown(),
        )
        .map(BlockOutput::into_transaction_outputs_forced)
    }
    fn execute_block_sharded<S: StateView + Sync + Send + 'static, E: ExecutorClient<S>>(
        _sharded_block_executor: &ShardedBlockExecutor<S, E>,
        _transactions: PartitionedTransactions,
        _state_view: Arc<S>,
        _onchain_config: BlockExecutorConfigFromOnchain,
    ) -> Result<Vec<TransactionOutput>, VMStatus> {
        unimplemented!("sharded not supported")
    }
}
