use crate::models::{Block, Transaction};
use sha2::{Digest, Sha256};
use anyhow::Result;
use chrono::Utc;
use serde::{Serialize, Deserialize};

#[derive(Default, Debug, Serialize, Deserialize)]
pub struct Blockchain {
	chain: Vec<Block>,
	pending_transactions: Vec<Transaction>,
	authorized_validators: Vec<String>,
	difficulty: u32,
}

impl Blockchain {
	pub fn new() -> Self {
		let mut chain = Vec::new();
		let genesis_block = Block {
			index: 0,
			timestamp: Utc::now().to_rfc3339(),
			transactions: Vec::new(),
			previous_hash: String::from("0"),
			hash: String::from("genesis"),
			validator: String::from("admin"),
			nonce: 0,
		};
		chain.push(genesis_block);
		Self {
			chain,
			pending_transactions: Vec::new(),
			authorized_validators: vec!["admin".to_string()],
			difficulty: 4,
		}
	}

	pub fn add_validator(&mut self, validator_id: String) {
		if !self.authorized_validators.contains(&validator_id) {
			self.authorized_validators.push(validator_id);
		}
	}

	pub fn remove_validator(&mut self, validator_id: &str) {
		self.authorized_validators.retain(|id| id != validator_id);
	}

	pub fn add_transaction(&mut self, transaction: Transaction) {
		self.pending_transactions.push(transaction);
	}

	pub fn mine_block(&mut self, validator_id: &str) -> Result<Block> {
		if !self.authorized_validators.contains(&validator_id.to_string()) {
			return Err(anyhow::anyhow!("Unauthorized validator"));
		}
		let last_block = self.chain.last().unwrap();
		let mut new_block = Block {
			index: last_block.index + 1,
			timestamp: Utc::now().to_rfc3339(),
			transactions: self.pending_transactions.clone(),
			previous_hash: last_block.hash.clone(),
			hash: String::new(),
			validator: validator_id.to_string(),
			nonce: 0,
		};
		loop {
			let block_data = format!(
				"{}{}{}{}",
				new_block.index,
				new_block.timestamp,
				serde_json::to_string(&new_block.transactions)?,
				new_block.previous_hash
			);
			let mut hasher = Sha256::new();
			hasher.update(block_data.as_bytes());
			hasher.update(new_block.nonce.to_string().as_bytes());
			hasher.update(validator_id.as_bytes());
			let hash = format!("{:x}", hasher.finalize());
			if hash.starts_with(&"0".repeat(self.difficulty as usize)) {
				new_block.hash = hash;
				break;
			}
			new_block.nonce += 1;
		}
		self.chain.push(new_block.clone());
		self.pending_transactions.clear();
		Ok(new_block)
	}

	pub fn is_chain_valid(&self) -> bool {
		for i in 1..self.chain.len() {
			let current = &self.chain[i];
			let previous = &self.chain[i - 1];
			if current.previous_hash != previous.hash { return false; }
			let block_data = format!(
				"{}{}{}{}",
				current.index,
				current.timestamp,
				serde_json::to_string(&current.transactions).unwrap(),
				current.previous_hash
			);
			let mut hasher = Sha256::new();
			hasher.update(block_data.as_bytes());
			hasher.update(current.nonce.to_string().as_bytes());
			hasher.update(current.validator.as_bytes());
			let hash = format!("{:x}", hasher.finalize());
			if hash != current.hash { return false; }
		}
		true
	}

	pub fn get_chain(&self) -> &Vec<Block> { &self.chain }
	pub fn take_pending_transactions(&mut self) -> Vec<Transaction> { std::mem::take(&mut self.pending_transactions) }

	pub fn len(&self) -> usize { self.chain.len() }

	pub fn try_replace_chain(&mut self, new_chain: Vec<Block>) -> bool {
		// Должна быть длиннее и валидной относительно своих ссылок
		if new_chain.len() <= self.chain.len() { return false; }
		// Валидация структуры (recompute hashes)
		let valid = {
			let mut ok = true;
			for i in 1..new_chain.len() {
				let current = &new_chain[i];
				let previous = &new_chain[i - 1];
				if current.previous_hash != previous.hash { ok = false; break; }
				let block_data = format!(
					"{}{}{}{}",
					current.index,
					current.timestamp,
					serde_json::to_string(&current.transactions).unwrap_or_default(),
					current.previous_hash
				);
				let mut hasher = Sha256::new();
				hasher.update(block_data.as_bytes());
				hasher.update(current.nonce.to_string().as_bytes());
				hasher.update(current.validator.as_bytes());
				let hash = format!("{:x}", hasher.finalize());
				if hash != current.hash { ok = false; break; }
			}
			ok
		};
		if !valid { return false; }
		self.chain = new_chain;
		self.pending_transactions.clear();
		true
	}
}
