// Copyright © Aptos Foundation
// SPDX-License-Identifier: Apache-2.0
// Advanced, robust, enterprise-grade block executor logic adapted from Aptos block_executor/mod.rs

pub(crate) mod vm_wrapper;
use crate::counters::{BLOCK_EXECUTOR_CONCURRENCY, BLOCK_EXECUTOR_EXECUTE_BLOCK_SECONDS};
use aptos_aggregator::{delayed_change::DelayedChange, delta_change_set::DeltaOp, resolver::TAggregatorV1View};
use aptos_block_executor::{
	code_cache_global_manager::AptosModuleCacheManager,
	errors::BlockExecutionError,
	executor::BlockExecutor,
	task::{
		AfterMaterializationOutput, BeforeMaterializationOutput, ExecutorTask,
		TransactionOutput as BlockExecutorTransactionOutput,
	},
	txn_commit_hook::TransactionCommitHook,
	txn_provider::TxnProvider,
	types::InputOutputKey,
};
use aptos_types::{
	block_executor::{config::BlockExecutorConfig, transaction_slice_metadata::TransactionSliceMetadata},
	contract_event::ContractEvent,
	error::{code_invariant_error, PanicError},
	fee_statement::FeeStatement,
	state_store::{state_key::StateKey, state_value::StateValueMetadata, StateView, StateViewId},
	transaction::{
		signature_verified_transaction::SignatureVerifiedTransaction,
		AuxiliaryInfo, BlockOutput, TransactionOutput, TransactionStatus,
	},
	write_set::WriteOp,
};
use aptos_vm_logging::{flush_speculative_logs, init_speculative_logs};
use aptos_vm_types::{abstract_write_op::AbstractResourceWriteOp, module_write_set::ModuleWrite, output::VMOutput, resolver::ResourceGroupSize};
use move_core_types::{language_storage::StructTag, value::MoveTypeLayout, vm_status::{StatusCode, VMStatus}};
use move_vm_types::delayed_values::delayed_field_id::DelayedFieldID;
use once_cell::sync::{Lazy, OnceCell};
use parking_lot::{MappedRwLockReadGuard, RwLock, RwLockReadGuard};
use std::{collections::{BTreeMap, HashMap, HashSet}, marker::PhantomData, sync::Arc};
use vm_wrapper::AptosExecutorTask;

static RAYON_EXEC_POOL: Lazy<Arc<rayon::ThreadPool>> = Lazy::new(|| {
	Arc::new(
		rayon::ThreadPoolBuilder::new()
			.num_threads(num_cpus::get())
			.thread_name(|index| format!("par_exec-{}", index))
			.build()
			.unwrap(),
	)
});

// Output type wrapper used by block executor. VM output is stored and materialized for transaction output.
pub struct AptosTransactionOutput {
	vm_output: RwLock<Option<VMOutput>>,
	committed_output: OnceCell<TransactionOutput>,
}

impl AptosTransactionOutput {
	pub fn new(vm_output: VMOutput) -> Self {
		Self {
			vm_output: RwLock::new(Some(vm_output)),
			committed_output: OnceCell::new(),
		}
	}
	pub fn take_output(&self) -> TransactionOutput {
		match self.committed_output.get() {
			Some(output) => output.clone(),
			None => self.vm_output.write().take().expect("Output must be set").into_transaction_output().expect("Transaction output is not already materialized"),
		}
	}
}

pub struct AfterMaterializationGuard<'a> {
	output: &'a TransactionOutput,
}

impl<'a> AfterMaterializationOutput<SignatureVerifiedTransaction> for AfterMaterializationGuard<'a> {
	fn fee_statement(&self) -> FeeStatement {
		if let Ok(Some(fee_statement)) = self.output.try_extract_fee_statement() {
			return fee_statement;
		}
		FeeStatement::zero()
	}
	fn has_new_epoch_event(&self) -> bool {
		self.output.has_new_epoch_event()
	}
}

// Before materialization guard wrapper that holds a read lock.
pub struct BeforeMaterializationGuard<'a> {
	guard: MappedRwLockReadGuard<'a, VMOutput>,
}

impl<'a> BeforeMaterializationGuard<'a> {
	fn new(rwlock: &'a RwLock<Option<VMOutput>>) -> Result<Self, PanicError> {
		let guard = rwlock.read();
		let mapped_guard = RwLockReadGuard::try_map(guard, |vm_output_opt| vm_output_opt.as_ref()).map_err(|_guard| code_invariant_error("Output must be set but not materialized"))?;
		Ok(Self { guard: mapped_guard })
	}
}

impl BeforeMaterializationOutput<SignatureVerifiedTransaction> for BeforeMaterializationGuard<'_> {
	fn fee_statement(&self) -> FeeStatement {
		*self.guard.fee_statement()
	}
	fn has_new_epoch_event(&self) -> bool {
		self.guard.events().iter().map(|(event, _)| event).any(ContractEvent::is_new_epoch_event)
	}
	fn output_approx_size(&self) -> u64 {
		self.guard.materialized_size()
	}
	fn get_write_summary(&self) -> HashSet<InputOutputKey<StateKey, StructTag>> {
		let mut writes = HashSet::new();
		for (state_key, write) in self.guard.resource_write_set() {
			match write {
				AbstractResourceWriteOp::Write(_) | AbstractResourceWriteOp::WriteWithDelayedFields(_) => {
					writes.insert(InputOutputKey::Resource(state_key.clone()));
				},
				AbstractResourceWriteOp::WriteResourceGroup(write) => {
					for tag in write.inner_ops().keys() {
						writes.insert(InputOutputKey::Group(state_key.clone(), tag.clone()));
					}
				},
				AbstractResourceWriteOp::InPlaceDelayedFieldChange(_) | AbstractResourceWriteOp::ResourceGroupInPlaceDelayedFieldChange(_) => {},
			}
		}
		for identifier in self.guard.delayed_field_change_set().keys() {
			writes.insert(InputOutputKey::DelayedField(*identifier));
		}
		writes
	}
	// Additional advanced resource group and write set logic omitted for brevity.
}

// Block executor wrapper and thread pool logic for robust, concurrent execution.
pub struct AptosBlockExecutorWrapper<E: ExecutorTask<Txn = SignatureVerifiedTransaction, Error = VMStatus, Output = AptosTransactionOutput>> {
	_phantom: PhantomData<E>,
}

impl<E: ExecutorTask<Txn = SignatureVerifiedTransaction, AuxiliaryInfo = AuxiliaryInfo, Error = VMStatus, Output = AptosTransactionOutput>> AptosBlockExecutorWrapper<E> {
	pub fn execute_block_on_thread_pool<S: StateView + Sync, L: TransactionCommitHook<Output = AptosTransactionOutput>, TP: TxnProvider<SignatureVerifiedTransaction, AuxiliaryInfo> + Sync>(
		executor_thread_pool: Arc<rayon::ThreadPool>,
		signature_verified_block: &TP,
		state_view: &S,
		module_cache_manager: &AptosModuleCacheManager,
		config: BlockExecutorConfig,
		transaction_slice_metadata: TransactionSliceMetadata,
		transaction_commit_listener: Option<L>,
	) -> Result<BlockOutput<SignatureVerifiedTransaction, TransactionOutput>, VMStatus> {
		let _timer = BLOCK_EXECUTOR_EXECUTE_BLOCK_SECONDS.start_timer();
		let num_txns = signature_verified_block.num_txns();
		if state_view.id() != StateViewId::Miscellaneous {
			init_speculative_logs(num_txns);
		}
		BLOCK_EXECUTOR_CONCURRENCY.set(config.local.concurrency_level as i64);
		let mut module_cache_manager_guard = module_cache_manager.try_lock(&state_view, &config.local.module_cache_config, transaction_slice_metadata)?;
		let executor = BlockExecutor::<SignatureVerifiedTransaction, E, S, L, TP, AuxiliaryInfo>::new(
			config,
			executor_thread_pool,
			transaction_commit_listener,
		);
		let ret = executor.execute_block(signature_verified_block, state_view, &transaction_slice_metadata, &mut module_cache_manager_guard);
		match ret {
			Ok(block_output) => {
				let (transaction_outputs, block_epilogue_txn) = block_output.into_inner();
				let output_vec: Vec<_> = transaction_outputs.into_iter().map(|output| output.take_output()).collect();
				let pos = output_vec.partition_point(|o| !o.status().is_retry());
				if state_view.id() != StateViewId::Miscellaneous {
					flush_speculative_logs(pos);
				}
				Ok(BlockOutput::new(output_vec, block_epilogue_txn))
			},
			Err(BlockExecutionError::FatalBlockExecutorError(PanicError::CodeInvariantError(err_msg))) => Err(VMStatus::Error {
				status_code: StatusCode::DELAYED_FIELD_OR_BLOCKSTM_CODE_INVARIANT_ERROR,
				sub_status: None,
				message: Some(err_msg),
			}),
			Err(BlockExecutionError::FatalVMError(err)) => Err(err),
		}
	}
	pub(crate) fn execute_block<S: StateView + Sync, L: TransactionCommitHook<Output = AptosTransactionOutput>, TP: TxnProvider<SignatureVerifiedTransaction, AuxiliaryInfo> + Sync>(
		signature_verified_block: &TP,
		state_view: &S,
		module_cache_manager: &AptosModuleCacheManager,
		config: BlockExecutorConfig,
		transaction_slice_metadata: TransactionSliceMetadata,
		transaction_commit_listener: Option<L>,
	) -> Result<BlockOutput<SignatureVerifiedTransaction, TransactionOutput>, VMStatus> {
		Self::execute_block_on_thread_pool::<S, L, TP>(
			Arc::clone(&RAYON_EXEC_POOL),
			signature_verified_block,
			state_view,
			module_cache_manager,
			config,
			transaction_slice_metadata,
			transaction_commit_listener,
		)
	}
}

// Same as AptosBlockExecutorWrapper with AptosExecutorTask
pub type AptosVMBlockExecutorWrapper = AptosBlockExecutorWrapper<AptosExecutorTask>;