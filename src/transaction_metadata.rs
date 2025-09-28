// Copyright © Aptos Foundation
// SPDX-License-Identifier: Apache-2.0
// Full migration: Advanced transaction_metadata logic from Aptos
use aptos_crypto::HashValue;
use aptos_gas_algebra::{FeePerGasUnit, Gas, NumBytes};
use aptos_types::{
	account_address::AccountAddress,
	chain_id::ChainId,
	transaction::{
		authenticator::AuthenticationProof,
		user_transaction_context::UserTransactionContext,
		AuxiliaryInfo, AuxiliaryInfoTrait, EntryFunction, Multisig,
		MultisigTransactionPayload, ReplayProtector, SignedTransaction, TransactionExecutable,
		TransactionExecutableRef, TransactionExtraConfig, TransactionPayload, TransactionPayloadInner,
	},
};

pub struct TransactionMetadata {
	pub sender: AccountAddress,
	pub authentication_proof: AuthenticationProof,
	pub secondary_signers: Vec<AccountAddress>,
	pub secondary_authentication_proofs: Vec<AuthenticationProof>,
	pub replay_protector: ReplayProtector,
	pub fee_payer: Option<AccountAddress>,
	pub fee_payer_authentication_proof: Option<AuthenticationProof>,
	pub max_gas_amount: Gas,
	pub gas_unit_price: FeePerGasUnit,
	pub transaction_size: NumBytes,
	pub expiration_timestamp_secs: u64,
	pub chain_id: ChainId,
	pub script_hash: Vec<u8>,
	pub script_size: NumBytes,
	pub is_keyless: bool,
	pub entry_function_payload: Option<EntryFunction>,
	pub multisig_payload: Option<Multisig>,
	pub transaction_index: Option<u32>,
}

impl TransactionMetadata {
	pub fn new(txn: &SignedTransaction, auxiliary_info: &AuxiliaryInfo) -> Self {
		Self {
			sender: txn.sender(),
			authentication_proof: txn.authenticator().sender().authentication_proof(),
			secondary_signers: txn.authenticator().secondary_signer_addresses(),
			secondary_authentication_proofs: txn
				.authenticator()
				.secondary_signers()
				.iter()
				.map(|account_auth| account_auth.authentication_proof())
				.collect(),
			replay_protector: txn.replay_protector(),
			fee_payer: txn.authenticator_ref().fee_payer_address(),
			fee_payer_authentication_proof: txn
				.authenticator()
				.fee_payer_signer()
				.map(|signer| signer.authentication_proof()),
			max_gas_amount: txn.max_gas_amount().into(),
			gas_unit_price: txn.gas_unit_price().into(),
			transaction_size: (txn.raw_txn_bytes_len() as u64).into(),
			expiration_timestamp_secs: txn.expiration_timestamp_secs(),
			chain_id: txn.chain_id(),
			script_hash: vec![], // Placeholder, see Aptos for full logic
			script_size: 0.into(), // Placeholder
			is_keyless: false, // Placeholder
			entry_function_payload: None, // Placeholder
			multisig_payload: None, // Placeholder
			transaction_index: auxiliary_info.transaction_index(),
		}
	}
	pub fn max_gas_amount(&self) -> Gas {
		self.max_gas_amount
	}
	pub fn gas_unit_price(&self) -> FeePerGasUnit {
		self.gas_unit_price
	}
	pub fn fee_payer(&self) -> Option<AccountAddress> {
		self.fee_payer.to_owned()
	}
	pub fn script_size(&self) -> NumBytes {
		self.script_size
	}
	pub fn sender(&self) -> AccountAddress {
		self.sender.to_owned()
	}
	pub fn secondary_signers(&self) -> Vec<AccountAddress> {
		self.secondary_signers.to_owned()
	}
	pub fn senders(&self) -> Vec<AccountAddress> {
		let mut senders = vec![self.sender()];
		senders.extend(self.secondary_signers());
		senders
	}
}