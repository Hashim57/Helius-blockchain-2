# Helius Blockchain — Proof-of-Impact on Solana

> "Technology Aligned With Life" — Helius Network Ltd, Anguilla BWI

## What this is

A Solana Anchor program that implements **Proof-of-Impact (PoI)** — the on-chain consensus layer for Helius Chain. Every verified real-world action by the Helius team mints HLS tokens autonomously.

## Prerequisites — install these first

```bash
# 1. Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup component add rustfmt

# 2. Solana CLI
sh -c "$(curl -sSfL https://release.solana.com/v1.18.26/install)"
export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"

# 3. Anchor CLI
cargo install --git https://github.com/coral-xyz/anchor avm --locked --force
avm install 0.30.1
avm use 0.30.1

# 4. Verify
solana --version   # solana-cli 1.18.x
anchor --version   # anchor-cli 0.30.1
```

## Setup

```bash
# Generate your Solana keypair (if you don't have one)
solana-keygen new --outfile ~/.config/solana/id.json

# Set to devnet for testing
solana config set --url devnet

# Airdrop SOL for fees (devnet only)
solana airdrop 2

# Install JS dependencies
npm install
```

## Build & Deploy to Devnet

```bash
# 1. Build the Rust program
anchor build

# 2. Get your program ID from the build output
anchor keys list
# Copy the program ID and update:
#   - Anchor.toml   → [programs.devnet] helius_poi = "YOUR_ID"
#   - src/lib.rs    → declare_id!("YOUR_ID")

# 3. Rebuild with correct program ID
anchor build

# 4. Deploy to devnet
anchor deploy --provider.cluster devnet

# 5. Run deployment script (initialises network + registers founder)
ANCHOR_PROVIDER_URL=https://api.devnet.solana.com \
ANCHOR_WALLET=~/.config/solana/id.json \
ts-node scripts/deploy.ts
```

## Submit a PoI Event (test)

```bash
ts-node scripts/submit-poi.ts \
  --action deploy \
  --description "Helius Chain v1.0 deployed" \
  --lat 18.2267 \
  --lon -63.0509
```

## HLS Token

- **Mainnet mint:** `HSE9iLX7c3AWPRHSdniE5SBKGJ9sPdC5kwmT4yMBDH6a`
- **Treasury:**     `4w6RFNHg6Rz5FexzSV6UAmqxEVAoHDaK9dKG1SKoP3HV`
- On devnet a test mint is created automatically by the deploy script

## PoI Reward Schedule

| Action     | Base HLS | Description                    |
|------------|----------|--------------------------------|
| LAUNCH     | 1,200    | Major product launch           |
| DEPLOY     | 850      | Code deployment                |
| BUILD      | 620      | Feature implementation         |
| PARTNER    | 430      | Partnership / MOU              |
| STRATEGIC  | 380      | Business plan / investor docs  |
| RESEARCH   | 300      | Research contribution          |
| COMMUNITY  | 200      | Community growth               |
| GPS_VERIFIED | 50     | Real-world movement (PoL base) |

Rewards scale with network impact score (1x → 2x multiplier as network grows).

## Roadmap

- [x] Phase 1: Solana Anchor PoI program
- [ ] Phase 2: Cosmos SDK appchain with custom PoI consensus module
- [ ] Phase 3: Full Helius L1 + Solana bridge + validator network
