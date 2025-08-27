use solana_client::rpc_client::RpcClient;
use solana_sdk::pubkey::Pubkey;
use std::collections::HashMap;
use std::str::FromStr;
use serde::{Serialize, Deserialize};
use thiserror::Error;

// SPL Token Program ID
const TOKEN_PROGRAM_ID: &str = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";

#[derive(Error, Debug)]
pub enum DietClientError {
    #[error("RPC error: {0}")]
    RpcError(#[from] solana_client::client_error::ClientError),
    #[error("Invalid state transition: {0}")]
    InvalidStateTransition(String),
    #[error("Parse error: {0}")]
    ParseError(String),
}

// Minimal state we track for each token account
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MinimalTokenAccount {
    pub owner: Pubkey,
    pub mint: Pubkey,
    pub amount: u64,
    pub slot: u64,
}

// Fraud proof when we detect invalid state transition
#[derive(Debug, Serialize, Deserialize)]
pub struct FraudProof {
    pub account: Pubkey,
    pub expected_state: Option<MinimalTokenAccount>,
    pub actual_state: MinimalTokenAccount,
    pub transaction: String,
    pub reason: String,
}

// Main Diet Client structure
pub struct TokenDietClient {
    rpc_client: RpcClient,
    state_map: HashMap<Pubkey, MinimalTokenAccount>,
    fraud_proofs: Vec<FraudProof>,
}

impl TokenDietClient {
    pub fn new(rpc_url: &str) -> Self {
        Self {
            rpc_client: RpcClient::new(rpc_url.to_string()),
            state_map: HashMap::new(),
            fraud_proofs: Vec::new(),
        }
    }

    // Get current slot
    pub fn get_current_slot(&self) -> Result<u64, DietClientError> {
        Ok(self.rpc_client.get_slot()?)
    }

    // Sync a single block - with versioned transaction support
    pub fn sync_block(&mut self, slot: u64) -> Result<(), DietClientError> {
        println!("Syncing block at slot {}", slot);
        
        // Get confirmed block with versioned transaction support
        use solana_client::rpc_config::RpcBlockConfig;
        use solana_transaction_status::UiTransactionEncoding;
        
        let config = RpcBlockConfig {
            encoding: Some(UiTransactionEncoding::Json),
            max_supported_transaction_version: Some(0),
            transaction_details: None,
            rewards: None,
            commitment: None,
        };
        
        let block = match self.rpc_client.get_block_with_config(slot, config) {
            Ok(block) => block,
            Err(e) => {
                println!("Skipping slot {} - {}", slot, e);
                return Ok(());
            }
        };

        let mut tx_count = 0;
        let mut token_tx_count = 0;

        // Process each transaction - transactions is now Option<Vec<...>>
        if let Some(transactions) = block.transactions {
            for tx_with_meta in transactions {
                tx_count += 1;
                
                // Check if this involves Token Program
                let involves_token = self.check_involves_token_program(&tx_with_meta);
                
                if involves_token {
                    token_tx_count += 1;
                    self.process_token_transaction(&tx_with_meta, slot)?;
                }
            }
        }

        println!("Processed {} transactions, {} involved Token Program", tx_count, token_tx_count);
        Ok(())
    }

    // Check for Token Program involvement - Fixed for v1.17
    fn check_involves_token_program(&self, tx: &solana_transaction_status::EncodedTransactionWithStatusMeta) -> bool {
        use solana_transaction_status::UiMessage;
        
        if let solana_transaction_status::EncodedTransaction::Json(ui_tx) = &tx.transaction {
            // Check the message variant
            match &ui_tx.message {
                UiMessage::Parsed(_) => false, // Skip parsed messages for now
                UiMessage::Raw(raw_msg) => {
                    // Raw message has account_keys field
                    for key in &raw_msg.account_keys {
                        if key == TOKEN_PROGRAM_ID {
                            return true;
                        }
                    }
                    false
                }
            }
        } else {
            false
        }
    }

    // Process token transaction - Fixed for v1.17
    fn process_token_transaction(
        &mut self,
        tx: &solana_transaction_status::EncodedTransactionWithStatusMeta,
        slot: u64,
    ) -> Result<(), DietClientError> {
        use solana_transaction_status::UiMessage;
        use solana_transaction_status::option_serializer::OptionSerializer;
        
        // Get transaction metadata
        if let Some(meta) = &tx.meta {
            match &meta.post_token_balances {
                OptionSerializer::Some(post_token_balances) => {
                    for balance_info in post_token_balances {
                        let account_index = balance_info.account_index as usize;
                        
                        if let solana_transaction_status::EncodedTransaction::Json(ui_tx) = &tx.transaction {
                            // Get account keys based on message type
                            let account_keys = match &ui_tx.message {
                                UiMessage::Parsed(_) => continue, // Skip parsed messages
                                UiMessage::Raw(raw_msg) => &raw_msg.account_keys,
                            };
                            
                            if account_index < account_keys.len() {
                                let account_pubkey = Pubkey::from_str(&account_keys[account_index])
                                    .map_err(|e| DietClientError::ParseError(e.to_string()))?;
                                
                                // Parse token amount
                                let amount = balance_info.ui_token_amount.amount.parse::<u64>()
                                    .unwrap_or(0);
                                
                                // Get owner and mint
                                let owner = match &balance_info.owner {
                                    OptionSerializer::Some(owner_str) => {
                                        Pubkey::from_str(owner_str).unwrap_or_default()
                                    }
                                    _ => Pubkey::default(),
                                };
                                
                                let mint = Pubkey::from_str(&balance_info.mint)
                                    .unwrap_or_default();
                                
                                // Simple fraud check
                                if let Some(existing) = self.state_map.get(&account_pubkey) {
                                    if amount > existing.amount + 1_000_000_000_000 {
                                        self.fraud_proofs.push(FraudProof {
                                            account: account_pubkey,
                                            expected_state: Some(existing.clone()),
                                            actual_state: MinimalTokenAccount {
                                                owner,
                                                mint,
                                                amount,
                                                slot,
                                            },
                                            transaction: format!("slot_{}", slot),
                                            reason: format!("Suspicious balance increase: {} -> {}", 
                                                existing.amount, amount),
                                        });
                                    }
                                }
                                
                                // Update state
                                self.state_map.insert(
                                    account_pubkey,
                                    MinimalTokenAccount {
                                        owner,
                                        mint,
                                        amount,
                                        slot,
                                    },
                                );
                            }
                        }
                    }
                }
                _ => {} // Skip None or Skip cases
            }
        }
        
        Ok(())
    }

    // Query account state
    pub fn get_account_state(&self, account: &Pubkey) -> Option<&MinimalTokenAccount> {
        self.state_map.get(account)
    }

    // Get fraud proofs
    pub fn get_fraud_proofs(&self) -> &Vec<FraudProof> {
        &self.fraud_proofs
    }

    // Get statistics
    pub fn get_stats(&self) -> Stats {
        Stats {
            tracked_accounts: self.state_map.len(),
            fraud_proofs_found: self.fraud_proofs.len(),
            total_tokens_tracked: self.state_map.values()
                .map(|acc| acc.amount)
                .sum(),
        }
    }

    // Save snapshot
    pub fn save_snapshot(&self, path: &str) -> Result<(), DietClientError> {
        let json = serde_json::to_string_pretty(&self.state_map)
            .map_err(|e| DietClientError::ParseError(e.to_string()))?;
        std::fs::write(path, json)
            .map_err(|e| DietClientError::ParseError(e.to_string()))?;
        println!("Saved snapshot to {}", path);
        Ok(())
    }

    // Load snapshot
    pub fn load_snapshot(&mut self, path: &str) -> Result<(), DietClientError> {
        let json = std::fs::read_to_string(path)
            .map_err(|e| DietClientError::ParseError(e.to_string()))?;
        self.state_map = serde_json::from_str(&json)
            .map_err(|e| DietClientError::ParseError(e.to_string()))?;
        println!("Loaded {} accounts from {}", self.state_map.len(), path);
        Ok(())
    }
}

#[derive(Debug)]
pub struct Stats {
    pub tracked_accounts: usize,
    pub fraud_proofs_found: usize,
    pub total_tokens_tracked: u64,
}

// CLI Implementation
#[tokio::main]
async fn main() -> Result<(), DietClientError> {
    use clap::{Parser, Subcommand};
    
    #[derive(Parser)]
    #[command(name = "spl-diet-client")]
    #[command(about = "SPL Token Diet Client - Tracks token state with minimal storage")]
    struct Cli {
        #[command(subcommand)]
        command: Commands,
        
        #[arg(short, long, default_value = "https://api.devnet.solana.com")]
        rpc_url: String,
    }
    
    #[derive(Subcommand)]
    enum Commands {
        /// Sync a single block
        SyncBlock {
            #[arg(short, long)]
            slot: u64,
        },
        /// Sync blocks in a range
        SyncRange {
            #[arg(short, long)]
            start: u64,
            #[arg(short, long)]
            end: u64,
        },
        /// Sync recent blocks
        SyncRecent {
            #[arg(short, long, default_value = "10")]
            count: u64,
        },
        /// Query account state
        Query {
            account: String,
        },
        /// Show statistics
        Stats,
        /// Show fraud proofs
        Frauds,
        /// Save snapshot
        Save {
            #[arg(default_value = "snapshot.json")]
            path: String,
        },
        /// Load snapshot
        Load {
            #[arg(default_value = "snapshot.json")]
            path: String,
        },
    }
    
    let cli = Cli::parse();
    let mut client = TokenDietClient::new(&cli.rpc_url);
    
    match cli.command {
        Commands::SyncBlock { slot } => {
            client.sync_block(slot)?;
            println!("\n{:?}", client.get_stats());
        }
        Commands::SyncRange { start, end } => {
            for slot in start..=end {
                client.sync_block(slot)?;
            }
            println!("\n{:?}", client.get_stats());
        }
        Commands::SyncRecent { count } => {
            let current = client.get_current_slot()?;
            let start = current.saturating_sub(count);
            println!("Syncing from slot {} to {}", start, current);
            for slot in start..=current {
                client.sync_block(slot)?;
            }
            println!("\n{:?}", client.get_stats());
        }
        Commands::Query { account } => {
            let pubkey = Pubkey::from_str(&account)
                .map_err(|e| DietClientError::ParseError(e.to_string()))?;
            if let Some(state) = client.get_account_state(&pubkey) {
                println!("Account state: {:#?}", state);
            } else {
                println!("Account not tracked");
            }
        }
        Commands::Stats => {
            let stats = client.get_stats();
            println!("=== Diet Client Statistics ===");
            println!("Tracked accounts: {}", stats.tracked_accounts);
            println!("Fraud proofs found: {}", stats.fraud_proofs_found);
            println!("Total tokens tracked: {}", stats.total_tokens_tracked);
        }
        Commands::Frauds => {
            let proofs = client.get_fraud_proofs();
            if proofs.is_empty() {
                println!("No fraud proofs found");
            } else {
                println!("Found {} fraud proofs:", proofs.len());
                for proof in proofs {
                    println!("\n{:#?}", proof);
                }
            }
        }
        Commands::Save { path } => {
            client.save_snapshot(&path)?;
        }
        Commands::Load { path } => {
            client.load_snapshot(&path)?;
        }
    }
    
    Ok(())
}