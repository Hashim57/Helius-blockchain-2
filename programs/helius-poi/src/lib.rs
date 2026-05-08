use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, MintTo, Token, TokenAccount};

// !! REPLACE THIS with output of: solana-keygen pubkey target/deploy/helius_poi-keypair.json
declare_id!("FVZ7hhZDkFkCiMGNanoRkBikyDJf2623cZEpzPfupwgM");

#[derive(AnchorSerialize, AnchorDeserialize, Clone, PartialEq, Eq, Debug)]
pub enum ImpactAction {
    Deploy,
    Build,
    Partner,
    Strategic,
    Launch,
    Community,
    Research,
    GpsVerified,
}

impl ImpactAction {
    pub fn base_reward(&self) -> u64 {
        match self {
            ImpactAction::Deploy      => 850_000_000,
            ImpactAction::Build       => 620_000_000,
            ImpactAction::Partner     => 430_000_000,
            ImpactAction::Strategic   => 380_000_000,
            ImpactAction::Launch      => 1_200_000_000,
            ImpactAction::Community   => 200_000_000,
            ImpactAction::Research    => 300_000_000,
            ImpactAction::GpsVerified => 50_000_000,
        }
    }
}

fn calculate_multiplier(impact_score: u64) -> u64 {
    match impact_score {
        0..=9_999          => 100,
        10_000..=49_999    => 110,
        50_000..=99_999    => 125,
        100_000..=499_999  => 150,
        500_000..=999_999  => 175,
        _                  => 200,
    }
}

#[program]
pub mod helius_poi {
    use super::*;

    pub fn initialize_network(
        ctx: Context<InitializeNetwork>,
        epoch_duration_seconds: i64,
        max_daily_emission: u64,
    ) -> Result<()> {
        let network                = &mut ctx.accounts.network_state;
        network.authority          = ctx.accounts.authority.key();
        network.hls_mint           = ctx.accounts.hls_mint.key();
        network.total_poi_events   = 0;
        network.total_hls_emitted  = 0;
        network.epoch_duration     = epoch_duration_seconds;
        network.max_daily_emission = max_daily_emission;
        network.current_epoch      = 0;
        network.epoch_start        = Clock::get()?.unix_timestamp;
        network.impact_score       = 0;
        network.active_validators  = 0;
        network.bump               = ctx.bumps.network_state;
        emit!(NetworkInitialised {
            authority: network.authority,
            hls_mint:  network.hls_mint,
            timestamp: Clock::get()?.unix_timestamp,
        });
        Ok(())
    }

    pub fn register_validator(
        ctx: Context<RegisterValidator>,
        name: String,
        role: String,
    ) -> Result<()> {
        require!(name.len() <= 50, PoiError::NameTooLong);
        require!(role.len() <= 50, PoiError::NameTooLong);
        let validator              = &mut ctx.accounts.validator_account;
        validator.authority        = ctx.accounts.validator.key();
        validator.name             = name.clone();
        validator.role             = role.clone();
        validator.total_verified   = 0;
        validator.total_hls_earned = 0;
        validator.impact_score     = 0;
        validator.registered_at    = Clock::get()?.unix_timestamp;
        validator.is_active        = true;
        validator.bump             = ctx.bumps.validator_account;
        ctx.accounts.network_state.active_validators = ctx.accounts.network_state
            .active_validators.checked_add(1).ok_or(PoiError::Overflow)?;
        emit!(ValidatorRegistered {
            validator: validator.authority,
            name,
            role,
            timestamp: Clock::get()?.unix_timestamp,
        });
        Ok(())
    }

    pub fn submit_poi_event(
        ctx: Context<SubmitPoiEvent>,
        action: ImpactAction,
        description: String,
        evidence_hash: [u8; 32],
        latitude: i64,
        longitude: i64,
    ) -> Result<()> {
        require!(description.len() <= 200, PoiError::DescriptionTooLong);
        let clock = Clock::get()?;

        let base_reward = action.base_reward();
        let multiplier  = calculate_multiplier(ctx.accounts.network_state.impact_score);
        let hls_reward  = base_reward
            .checked_mul(multiplier).ok_or(PoiError::Overflow)?
            .checked_div(100).ok_or(PoiError::Overflow)?;

        // Epoch management
        {
            let network = &mut ctx.accounts.network_state;
            if clock.unix_timestamp - network.epoch_start >= network.epoch_duration {
                network.current_epoch = network.current_epoch
                    .checked_add(1).ok_or(PoiError::Overflow)?;
                network.epoch_start = clock.unix_timestamp;
            }
        }

        // Record event
        let network_key   = ctx.accounts.network_state.key();
        let current_epoch = ctx.accounts.network_state.current_epoch;
        {
            let poi = &mut ctx.accounts.poi_event;
            poi.network       = network_key;
            poi.validator     = ctx.accounts.validator_signer.key();
            poi.action        = action.clone();
            poi.description   = description.clone();
            poi.evidence_hash = evidence_hash;
            poi.latitude      = latitude;
            poi.longitude     = longitude;
            poi.hls_reward    = hls_reward;
            poi.timestamp     = clock.unix_timestamp;
            poi.epoch         = current_epoch;
            poi.verified      = true;
            poi.bump          = ctx.bumps.poi_event;
        }

        // Update validator
        {
            let v = &mut ctx.accounts.validator_account;
            require!(v.is_active, PoiError::ValidatorInactive);
            v.total_verified   = v.total_verified.checked_add(1).ok_or(PoiError::Overflow)?;
            v.total_hls_earned = v.total_hls_earned.checked_add(hls_reward).ok_or(PoiError::Overflow)?;
            v.impact_score     = v.impact_score.checked_add(base_reward / 1_000_000).ok_or(PoiError::Overflow)?;
        }

        // Update network
        {
            let n = &mut ctx.accounts.network_state;
            n.total_poi_events  = n.total_poi_events.checked_add(1).ok_or(PoiError::Overflow)?;
            n.total_hls_emitted = n.total_hls_emitted.checked_add(hls_reward).ok_or(PoiError::Overflow)?;
            n.impact_score      = n.impact_score.checked_add(base_reward / 1_000_000).ok_or(PoiError::Overflow)?;
        }

        // Mint HLS — extract bump before CPI to avoid borrow conflict
        let bump = ctx.accounts.network_state.bump;
        let seeds: &[&[u8]] = &[b"network-state", &[bump]];
        let signer_seeds = &[seeds];

        token::mint_to(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                MintTo {
                    mint:      ctx.accounts.hls_mint.to_account_info(),
                    to:        ctx.accounts.validator_hls_account.to_account_info(),
                    authority: ctx.accounts.network_state.to_account_info(),
                },
                signer_seeds,
            ),
            hls_reward,
        )?;

        let final_score = ctx.accounts.network_state.impact_score;
        let final_epoch = ctx.accounts.network_state.current_epoch;
        emit!(PoiEventEmitted {
            validator:    ctx.accounts.validator_signer.key(),
            action_type:  format!("{:?}", action),
            description,
            hls_reward,
            impact_score: final_score,
            epoch:        final_epoch,
            timestamp:    clock.unix_timestamp,
        });
        Ok(())
    }

    pub fn update_network_params(
        ctx: Context<UpdateNetworkParams>,
        new_epoch_duration: Option<i64>,
        new_max_emission: Option<u64>,
    ) -> Result<()> {
        let network = &mut ctx.accounts.network_state;
        if let Some(d) = new_epoch_duration {
            require!(d >= 3600, PoiError::EpochTooShort);
            network.epoch_duration = d;
        }
        if let Some(e) = new_max_emission {
            network.max_daily_emission = e;
        }
        emit!(NetworkParamsUpdated {
            authority: ctx.accounts.authority.key(),
            timestamp: Clock::get()?.unix_timestamp,
        });
        Ok(())
    }
}

#[account]
pub struct NetworkState {
    pub authority:           Pubkey,
    pub hls_mint:            Pubkey,
    pub total_poi_events:    u64,
    pub total_hls_emitted:   u64,
    pub epoch_duration:      i64,
    pub max_daily_emission:  u64,
    pub current_epoch:       u64,
    pub epoch_start:         i64,
    pub impact_score:        u64,
    pub active_validators:   u32,
    pub bump:                u8,
}
impl NetworkState {
    pub const LEN: usize = 8 + 32 + 32 + 8 + 8 + 8 + 8 + 8 + 8 + 8 + 4 + 1;
}

#[account]
pub struct ValidatorAccount {
    pub authority:          Pubkey,
    pub name:               String,
    pub role:               String,
    pub total_verified:     u64,
    pub total_hls_earned:   u64,
    pub impact_score:       u64,
    pub registered_at:      i64,
    pub is_active:          bool,
    pub bump:               u8,
}
impl ValidatorAccount {
    pub const LEN: usize = 8 + 32 + (4 + 50) + (4 + 50) + 8 + 8 + 8 + 8 + 1 + 1;
}

#[account]
pub struct PoiEventAccount {
    pub network:        Pubkey,
    pub validator:      Pubkey,
    pub action:         ImpactAction,
    pub description:    String,
    pub evidence_hash:  [u8; 32],
    pub latitude:       i64,
    pub longitude:      i64,
    pub hls_reward:     u64,
    pub timestamp:      i64,
    pub epoch:          u64,
    pub verified:       bool,
    pub bump:           u8,
}
impl PoiEventAccount {
    pub const LEN: usize = 8 + 32 + 32 + 2 + (4 + 200) + 32 + 8 + 8 + 8 + 8 + 8 + 1 + 1;
}

#[derive(Accounts)]
pub struct InitializeNetwork<'info> {
    #[account(init, payer = authority, space = NetworkState::LEN, seeds = [b"network-state"], bump)]
    pub network_state:  Account<'info, NetworkState>,
    #[account(mut)]
    pub hls_mint:       Account<'info, Mint>,
    #[account(mut)]
    pub authority:      Signer<'info>,
    pub system_program: Program<'info, System>,
    pub token_program:  Program<'info, Token>,
    pub rent:           Sysvar<'info, Rent>,
}

#[derive(Accounts)]
pub struct RegisterValidator<'info> {
    #[account(mut, seeds = [b"network-state"], bump = network_state.bump, has_one = authority)]
    pub network_state:     Account<'info, NetworkState>,
    #[account(init, payer = authority, space = ValidatorAccount::LEN, seeds = [b"validator", validator.key().as_ref()], bump)]
    pub validator_account: Account<'info, ValidatorAccount>,
    pub validator:         SystemAccount<'info>,
    #[account(mut)]
    pub authority:         Signer<'info>,
    pub system_program:    Program<'info, System>,
}

#[derive(Accounts)]
pub struct SubmitPoiEvent<'info> {
    #[account(mut, seeds = [b"network-state"], bump = network_state.bump)]
    pub network_state:         Account<'info, NetworkState>,
    #[account(mut, seeds = [b"validator", validator_signer.key().as_ref()], bump = validator_account.bump, constraint = validator_account.authority == validator_signer.key())]
    pub validator_account:     Account<'info, ValidatorAccount>,
    #[account(init, payer = validator_signer, space = PoiEventAccount::LEN, seeds = [b"poi-event", validator_signer.key().as_ref(), &network_state.total_poi_events.to_le_bytes()], bump)]
    pub poi_event:             Account<'info, PoiEventAccount>,
    #[account(mut, constraint = hls_mint.key() == network_state.hls_mint)]
    pub hls_mint:              Account<'info, Mint>,
    #[account(mut, constraint = validator_hls_account.owner == validator_signer.key())]
    pub validator_hls_account: Account<'info, TokenAccount>,
    #[account(mut)]
    pub validator_signer:      Signer<'info>,
    pub system_program:        Program<'info, System>,
    pub token_program:         Program<'info, Token>,
    pub rent:                  Sysvar<'info, Rent>,
}

#[derive(Accounts)]
pub struct UpdateNetworkParams<'info> {
    #[account(mut, seeds = [b"network-state"], bump = network_state.bump, has_one = authority)]
    pub network_state: Account<'info, NetworkState>,
    pub authority:     Signer<'info>,
}

#[event]
pub struct NetworkInitialised { pub authority: Pubkey, pub hls_mint: Pubkey, pub timestamp: i64 }
#[event]
pub struct ValidatorRegistered { pub validator: Pubkey, pub name: String, pub role: String, pub timestamp: i64 }
#[event]
pub struct PoiEventEmitted { pub validator: Pubkey, pub action_type: String, pub description: String, pub hls_reward: u64, pub impact_score: u64, pub epoch: u64, pub timestamp: i64 }
#[event]
pub struct NetworkParamsUpdated { pub authority: Pubkey, pub timestamp: i64 }

#[error_code]
pub enum PoiError {
    #[msg("Name or role exceeds 50 characters")]   NameTooLong,
    #[msg("Description exceeds 200 characters")]   DescriptionTooLong,
    #[msg("Arithmetic overflow")]                  Overflow,
    #[msg("Validator account is inactive")]        ValidatorInactive,
    #[msg("Epoch duration must be at least 1 hour")] EpochTooShort,
    #[msg("Daily emission cap exceeded")]          EmissionCapExceeded,
}