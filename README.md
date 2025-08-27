# SPL Token Diet Client

A lightweight Solana validator client that selectively tracks SPL Token Program state transitions with minimal storage requirements, implementing fraud proof generation for invalid state transitions.

## Overview

This project implements a "diet client" for Solana that demonstrates how to achieve blockchain validation with dramatically reduced resource requirements. Instead of storing the entire blockchain (~2-3TB), this client only tracks SPL Token accounts, reducing storage by >99.9999%.

### Key Features

- **Selective State Tracking**: Only monitors transactions involving the SPL Token Program
- **Minimal Storage**: Tracks only essential token account data (owner, mint, amount)
- **Fraud Proof Generation**: Detects and records suspicious balance changes
- **State Persistence**: Save/load snapshots for continuity across sessions
- **Efficient Processing**: Processes blocks in parallel, filtering out non-token transactions

## Architecture

The diet client works by:
1. Connecting to Solana RPC nodes to fetch blocks
2. Filtering transactions for only those involving the Token Program
3. Extracting token balance changes from transaction metadata
4. Maintaining a minimal state map of token accounts
5. Generating fraud proofs when detecting invalid state transitions

## Installation

### Prerequisites

- Rust 1.70+ (install via [rustup](https://rustup.rs/))
- Cargo (comes with Rust)

### Build

```bash
# Clone the repository
git clone https://github.com/yourusername/spl_diet_client.git
cd spl_diet_client

# Build the project
cargo build --release
```

## Usage

### Basic Commands

```bash
# Sync recent blocks (default: 10)
./target/release/spl_diet_client --rpc-url https://api.devnet.solana.com sync-recent --count 5

# Sync specific block
./target/release/spl_diet_client --rpc-url https://api.devnet.solana.com sync-block --slot 403870148

# Sync block range
./target/release/spl_diet_client --rpc-url https://api.devnet.solana.com sync-range --start 403870140 --end 403870150

# Show statistics
./target/release/spl_diet_client --rpc-url https://api.devnet.solana.com stats

# Query specific account
./target/release/spl_diet_client --rpc-url https://api.devnet.solana.com query <ACCOUNT_PUBKEY>

# Show fraud proofs
./target/release/spl_diet_client --rpc-url https://api.devnet.solana.com frauds

# Save state snapshot
./target/release/spl_diet_client --rpc-url https://api.devnet.solana.com save snapshot.json

# Load state snapshot
./target/release/spl_diet_client --rpc-url https://api.devnet.solana.com load snapshot.json
```

### RPC Endpoints

- **Devnet** (recommended for testing): `https://api.devnet.solana.com`
- **Mainnet**: `https://api.mainnet-beta.solana.com` (use sparingly, blocks are large)

## Project Structure

```
spl_diet_client/
├── Cargo.toml          # Project dependencies
├── src/
│   └── main.rs         # Main implementation
├── target/             # Build artifacts (git-ignored)
└── README.md           # This file
```

## Implementation Details

### Core Components

1. **`TokenDietClient`**: Main client structure managing RPC connection and state
2. **`MinimalTokenAccount`**: Reduced account representation (owner, mint, amount, slot)
3. **`FraudProof`**: Evidence structure for invalid state transitions
4. **Transaction Processing**: Filters and processes only Token Program transactions

### Fraud Detection

The client implements a simple fraud detection mechanism that flags:
- Suspicious balance increases (>1 trillion tokens in a single transaction)
- Invalid state transitions
- Unauthorized token mints

### Storage Efficiency

| Component | Full Node | Diet Client | Reduction |
|-----------|-----------|-------------|-----------|
| Storage | ~2-3 TB | <1 MB | >99.9999% |
| Tracked Accounts | All | Token only | ~99% |
| Transaction History | Complete | None | 100% |

## Dependencies

- `solana-client`: RPC client for Solana
- `solana-sdk`: Core Solana types
- `solana-transaction-status`: Transaction parsing
- `spl-token`: SPL Token program types
- `tokio`: Async runtime
- `serde`: Serialization
- `clap`: CLI parsing

## Future Improvements

- [ ] Merkle proof generation for state transitions
- [ ] Network gossip protocol for fraud proof sharing
- [ ] WebSocket support for real-time updates
- [ ] Web dashboard for visualization
- [ ] Support for multiple token programs (Token-2022)
- [ ] Configurable fraud detection thresholds
- [ ] Database backend for larger deployments

## Use Cases

- **Light Clients**: Enable mobile and resource-constrained devices to validate transactions
- **Selective Auditing**: Monitor specific programs without full node requirements
- **Fraud Detection**: Identify suspicious activity in real-time
- **State Channels**: Build layer-2 solutions with minimal on-chain footprint

## Contributing

Contributions are welcome! Please feel free to submit pull requests or open issues for bugs and feature requests.

## License

MIT

## Acknowledgments

- Built as a capstone project for Advanced SVM Course
- Inspired by Solana's vision for lightweight validation
- Thanks to Turbin3

## Author

Chiamaka Ezemba

## Contact

https://github.com/ChiamakaUI | https://x.com/Ada_ezemba