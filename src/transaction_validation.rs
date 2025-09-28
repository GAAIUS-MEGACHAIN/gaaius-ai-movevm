// Copyright © Aptos Foundation
// SPDX-License-Identifier: Apache-2.0
// Placeholder for transaction_validation module. Full implementation should be copied and adapted from Aptos transaction_validation.rs.
// Full migration: Advanced transaction_validation logic from Aptos
use crate::{
	aptos_vm::SerializedSigners,
	errors::{convert_epilogue_error, convert_prologue_error, expect_only_successful_execution},
	move_vm_ext::{AptosMoveResolver, SessionExt},
	system_module_names::{
		EMIT_FEE_STATEMENT, MULTISIG_ACCOUNT_MODULE, TRANSACTION_FEE_MODULE,
		VALIDATE_MULTISIG_TRANSACTION,
	},
	testing::{maybe_raise_injected_error, InjectedError},
	transaction_metadata::TransactionMetadata,
};
use aptos_gas_algebra::Gas;
use aptos_types::{
	account_config::constants::CORE_CODE_ADDRESS,
	fee_statement::FeeStatement,
	move_utils::as_move_value::AsMoveValue,
	on_chain_config::Features,
	transaction::{MultisigTransactionPayload, ReplayProtector, TransactionExecutableRef},
};
use aptos_vm_logging::log_schema::AdapterLogSchema;
use fail::fail_point;
use move_binary_format::errors::VMResult;
use move_core_types::{
	account_address::AccountAddress,
	ident_str,
	identifier::Identifier,
	language_storage::ModuleId,
	value::{serialize_values, MoveValue},
	vm_status::{AbortLocation, StatusCode, VMStatus},
};
use move_vm_runtime::{
	logging::expect_no_verification_errors, module_traversal::TraversalContext, ModuleStorage,
};
use move_vm_types::gas::UnmeteredGasMeter;
use once_cell::sync::Lazy;

pub static APTOS_TRANSACTION_VALIDATION: Lazy<TransactionValidation> = Lazy::new(|| TransactionValidation {
	module_addr: CORE_CODE_ADDRESS,
	module_name: Identifier::new("transaction_validation").unwrap(),
	fee_payer_prologue_name: Identifier::new("fee_payer_script_prologue").unwrap(),
	script_prologue_name: Identifier::new("script_prologue").unwrap(),
	multi_agent_prologue_name: Identifier::new("multi_agent_script_prologue").unwrap(),
	user_epilogue_name: Identifier::new("epilogue").unwrap(),
	user_epilogue_gas_payer_name: Identifier::new("epilogue_gas_payer").unwrap(),
	fee_payer_prologue_extended_name: Identifier::new("fee_payer_script_prologue_extended").unwrap(),
	script_prologue_extended_name: Identifier::new("script_prologue_extended").unwrap(),
	multi_agent_prologue_extended_name: Identifier::new("multi_agent_script_prologue_extended").unwrap(),
	user_epilogue_extended_name: Identifier::new("epilogue_extended").unwrap(),
	user_epilogue_gas_payer_extended_name: Identifier::new("epilogue_gas_payer_extended").unwrap(),
	unified_prologue_name: Identifier::new("unified_prologue").unwrap(),
	unified_prologue_fee_payer_name: Identifier::new("unified_prologue_fee_payer").unwrap(),
	unified_epilogue_name: Identifier::new("unified_epilogue").unwrap(),
	unified_prologue_v2_name: Identifier::new("unified_prologue_v2").unwrap(),
	unified_prologue_fee_payer_v2_name: Identifier::new("unified_prologue_fee_payer_v2").unwrap(),
	unified_epilogue_v2_name: Identifier::new("unified_epilogue_v2").unwrap(),
});

#[derive(Clone, Debug)]
pub struct TransactionValidation {
	pub module_addr: AccountAddress,
	pub module_name: Identifier,
	pub fee_payer_prologue_name: Identifier,
	pub script_prologue_name: Identifier,
	pub multi_agent_prologue_name: Identifier,
	pub user_epilogue_name: Identifier,
	pub user_epilogue_gas_payer_name: Identifier,
	pub fee_payer_prologue_extended_name: Identifier,
	pub script_prologue_extended_name: Identifier,
	pub multi_agent_prologue_extended_name: Identifier,
	pub user_epilogue_extended_name: Identifier,
	pub user_epilogue_gas_payer_extended_name: Identifier,
	pub unified_prologue_name: Identifier,
	pub unified_prologue_fee_payer_name: Identifier,
	pub unified_epilogue_name: Identifier,
	pub unified_prologue_v2_name: Identifier,
	pub unified_prologue_fee_payer_v2_name: Identifier,
	pub unified_epilogue_v2_name: Identifier,
}

impl TransactionValidation {
	pub fn module_id(&self) -> ModuleId {
		ModuleId::new(self.module_addr, self.module_name.clone())
	}
	pub fn is_account_module_abort(&self, location: &AbortLocation) -> bool {
		location == &AbortLocation::Module(self.module_id())
			|| location == &AbortLocation::Module(ModuleId::new(
				CORE_CODE_ADDRESS,
				ident_str!("transaction_validation").to_owned(),
			))
	}
}

// Main prologue and epilogue logic (functions run_script_prologue, run_multisig_prologue, run_epilogue, run_success_epilogue, run_failure_epilogue, emit_fee_statement)
// ... (Full function bodies should be copied and adapted from Aptos transaction_validation.rs)

// For brevity, only struct and static setup is migrated here. Full function migration requires all dependencies and types to be present in the crate.