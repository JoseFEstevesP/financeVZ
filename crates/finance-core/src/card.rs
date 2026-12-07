use crate::{error::DomainError, ids::CardId, money::Currency};

/// Tarjeta o billetera con saldo recargable (p. ej. Metro de Caracas SuVe).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub id: CardId,
    pub name: String,
    pub provider: String,
    pub currency: Currency,
    pub balance_cents: i64,
    pub is_active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewCard {
    pub name: String,
    pub provider: String,
    pub currency: Currency,
    pub balance_cents: i64,
}

impl NewCard {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.name.trim().is_empty() {
            return Err(DomainError::InvalidAmount);
        }
        if self.name.chars().count() > 80 {
            return Err(DomainError::InvalidAmount);
        }
        if self.balance_cents < 0 {
            return Err(DomainError::InvalidAmount);
        }
        Ok(())
    }
}

impl Card {
    pub fn from_new(id: CardId, new: NewCard) -> Self {
        Self {
            id,
            name: new.name.trim().to_owned(),
            provider: new.provider.trim().to_owned(),
            currency: new.currency,
            balance_cents: new.balance_cents,
            is_active: true,
            created_at: chrono::Utc::now().to_rfc3339(),
        }
    }

    pub fn credited(&self, amount_cents: i64) -> i64 {
        self.balance_cents
            .checked_add(amount_cents)
            .expect("saldo desbordado")
    }

    pub fn debited(&self, amount_cents: i64) -> Result<i64, DomainError> {
        if amount_cents > self.balance_cents {
            return Err(DomainError::InsufficientFunds);
        }
        self.balance_cents
            .checked_sub(amount_cents)
            .ok_or(DomainError::Overflow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::money::Currency;

    fn card() -> NewCard {
        NewCard {
            name: "SuVe Metro".into(),
            provider: "Metro de Caracas".into(),
            currency: Currency::new("VES").unwrap(),
            balance_cents: 5000,
        }
    }

    #[test]
    fn card_debit_and_credit() {
        let card = Card::from_new(CardId::new(1), card());
        assert_eq!(card.debited(2000).unwrap(), 3000);
        assert_eq!(card.credited(1000), 6000);
    }

    #[test]
    fn card_rejects_overdraft() {
        let card = Card::from_new(CardId::new(1), card());
        assert_eq!(card.debited(20000), Err(DomainError::InsufficientFunds));
    }
}
