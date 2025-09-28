// Copyright © Aptos Foundation
// SPDX-License-Identifier: Apache-2.0
// Full migration: Advanced errors logic from Aptos
// GAAIUS MEGACHAIN Advanced Errors Module
// This module provides advanced error handling for GAAIUS MEGACHAIN MoveVM, supporting governance, transformation, and automation as per the PROJECT MANIFESTO.
use crate::transaction_validation::APTOS_TRANSACTION_VALIDATION;
use aptos_types::transaction::TransactionStatus;
use aptos_vm_logging::{log_schema::AdapterLogSchema, prelude::*};
use move_binary_format::errors::VMError;
use move_core_types::vm_status::{StatusCode, VMStatus};

// Error codes emitted by the prologue
pub const EBAD_ACCOUNT_AUTHENTICATION_KEY: u64 = 1001;
pub const ESEQUENCE_NUMBER_TOO_OLD: u64 = 1002;
pub const ESEQUENCE_NUMBER_TOO_NEW: u64 = 1003;
pub const EACCOUNT_DOES_NOT_EXIST: u64 = 1004;
pub const ECANT_PAY_GAS_DEPOSIT: u64 = 1005;
pub const ETRANSACTION_EXPIRED: u64 = 1006;
pub const EBAD_CHAIN_ID: u64 = 1007;
pub const ESEQUENCE_NUMBER_TOO_BIG: u64 = 1008;
// ... (Add more error codes as needed)

const INVALID_ARGUMENT: u8 = 0x1;
const LIMIT_EXCEEDED: u8 = 0x2;
const INVALID_STATE: u8 = 0x3;
const PERMISSION_DENIED: u8 = 0x5;
const NOT_FOUND: u8 = 0x6;

fn error_split(code: u64) -> (u8, u64) {
	let reason = code & 0xFFFF;
	let category = ((code >> 16) & 0xFF) as u8;
	(category, reason)
}

/// Converts Move abort codes to validation error codes for the prologue
pub fn convert_prologue_error(error: VMError, log_context: &AdapterLogSchema) -> Result<(), VMStatus> {
	let status = error.into_vm_status();
	Err(match status {
		VMStatus::Executed => VMStatus::Executed,
		VMStatus::MoveAbort(location, code)
			if !APTOS_TRANSACTION_VALIDATION.is_account_module_abort(&location) => {
			let (category, reason) = error_split(code);
			let err_msg = format!(
				"[gaaius_megachain_vm] Unexpected prologue Move abort: {:?}::{:?} (Category: {:?} Reason: {:?})",
				location, code, category, reason
			);
			speculative_error!(log_context, err_msg.clone());
			VMStatus::error(StatusCode::UNEXPECTED_ERROR_FROM_KNOWN_MOVE_FUNCTION, Some(err_msg))
		},
		VMStatus::MoveAbort(location, code) => {
			let (category, reason) = error_split(code);
			match (category, reason) {
				(INVALID_ARGUMENT, EBAD_ACCOUNT_AUTHENTICATION_KEY) => StatusCode::INVALID_AUTH_KEY,
				(INVALID_ARGUMENT, ESEQUENCE_NUMBER_TOO_OLD) => StatusCode::SEQUENCE_NUMBER_TOO_OLD,
				(INVALID_ARGUMENT, ESEQUENCE_NUMBER_TOO_NEW) => StatusCode::SEQUENCE_NUMBER_TOO_NEW,
				(INVALID_ARGUMENT, EACCOUNT_DOES_NOT_EXIST) => StatusCode::SENDING_ACCOUNT_DOES_NOT_EXIST,
				(INVALID_ARGUMENT, ECANT_PAY_GAS_DEPOSIT) => StatusCode::INSUFFICIENT_BALANCE_FOR_TRANSACTION_FEE,
				(INVALID_ARGUMENT, ETRANSACTION_EXPIRED) => StatusCode::TRANSACTION_EXPIRED,
				(INVALID_ARGUMENT, EBAD_CHAIN_ID) => StatusCode::BAD_CHAIN_ID,
				(LIMIT_EXCEEDED, ESEQUENCE_NUMBER_TOO_BIG) => StatusCode::SEQUENCE_NUMBER_TOO_BIG,
				// ... (Add more mappings as needed)
				_ => {
					let err_msg = format!(
						"[gaaius_megachain_vm] Unexpected prologue Move abort: {:?}::{:?} (Category: {:?} Reason: {:?})",
						location, code, category, reason
					);
					speculative_error!(log_context, err_msg.clone());
					return Err(VMStatus::error(
						StatusCode::UNEXPECTED_ERROR_FROM_KNOWN_MOVE_FUNCTION,
						Some(err_msg),
					));
				},
			}
		},
		status => {
			let err_msg = format!("[gaaius_megachain_vm] Unexpected prologue error: {:?}", status);
			speculative_error!(log_context, err_msg.clone());
			VMStatus::error(StatusCode::UNEXPECTED_ERROR_FROM_KNOWN_MOVE_FUNCTION, Some(err_msg))
		},
	})
}

/// Converts Move abort codes to validation error codes for the epilogue
pub fn convert_epilogue_error(error: VMError, log_context: &AdapterLogSchema) -> Result<(), VMStatus> {
	let status = error.into_vm_status();
	Err(match status {
		VMStatus::Executed => VMStatus::Executed,
		VMStatus::MoveAbort(location, code)
			if !APTOS_TRANSACTION_VALIDATION.is_account_module_abort(&location) => {
			let (category, reason) = error_split(code);
			let err_msg = format!(
				"[gaaius_megachain_vm] Unexpected success epilogue Move abort: {:?}::{:?} (Category: {:?} Reason: {:?})",
				location, code, category, reason
			);
			speculative_error!(log_context, err_msg.clone());
			VMStatus::error(StatusCode::UNEXPECTED_ERROR_FROM_KNOWN_MOVE_FUNCTION, Some(err_msg))
		},
		VMStatus::MoveAbort(location, code) => match error_split(code) {
			(LIMIT_EXCEEDED, ECANT_PAY_GAS_DEPOSIT) => VMStatus::MoveAbort(location, code),
			_ => {
				let (category, reason) = error_split(code);
				let err_msg = format!(
					"[gaaius_megachain_vm] Unexpected success epilogue Move abort: {:?}::{:?} (Category: {:?} Reason: {:?})",
					location, code, category, reason
				);
				speculative_error!(log_context, err_msg.clone());
				VMStatus::error(StatusCode::UNEXPECTED_ERROR_FROM_KNOWN_MOVE_FUNCTION, Some(err_msg))
			},
		},
		status => {
			let err_msg = format!("[gaaius_megachain_vm] Unexpected success epilogue error: {:?}", status);
			speculative_error!(log_context, err_msg.clone());
			VMStatus::error(StatusCode::UNEXPECTED_ERROR_FROM_KNOWN_MOVE_FUNCTION, Some(err_msg))
		},
	})
}

/// Checks for only successful execution
/// Any errors are mapped to the invariant violation
/// `UNEXPECTED_ERROR_FROM_KNOWN_MOVE_FUNCTION`
pub fn expect_only_successful_execution(error: VMError, function_name: &str, log_context: &AdapterLogSchema) -> Result<(), VMStatus> {
	let status = error.into_vm_status();
	Err(match status {
		VMStatus::Executed => VMStatus::Executed,
		status => {
			let err_msg = format!(
				"[gaaius_megachain_vm] Unexpected error from known Move function, '{}'. Error: {:?}",
				function_name, status
			);
			speculative_warn!(log_context, err_msg.clone());
			VMStatus::error(StatusCode::UNEXPECTED_ERROR_FROM_KNOWN_MOVE_FUNCTION, Some(err_msg))
		},
	})
}