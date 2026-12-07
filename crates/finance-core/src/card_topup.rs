use crate::{
    error::DomainError,
    ids::{AccountId, CardId, CardTopUpId},
    money::Currency,
};

/// Recarga de saldo a una tarjeta desde una cuenta propia. No es un gasto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardTopUp {
    pub id: CardTopUpId,
    pub from_account_id: AccountId,
    pub to_card_id: CardId,
    pub amount_cents: i64,
    pub currency: Currency,
    pub occurred_at: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewCardTopUp {
    pub from_account_id: AccountId,
    pub to_card_id: CardId,
    pub amount_cents: i64,
    pub currency: Currency,
    pub note: Option<String>,
}

impl NewCardTopUp {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.amount_cents <= 0 {
            return Err(DomainError::InvalidAmount);
        }
        if let Some(note) = &self.note
            && note.chars().count() > 200
        {
            return Err(DomainError::NoteTooLong);
        }
        Ok(())
    }
}

impl CardTopUp {
    pub fn from_new(id: CardTopUpId, new: NewCardTopUp, occurred_at: String) -> Self {
        Self {
            id,
            from_account_id: new.from_account_id,
            to_card_id: new.to_card_id,
            amount_cents: new.amount_cents,
            currency: new.currency,
            occurred_at,
            note: new.note,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::money::Currency;

    fn topup() -> NewCardTopUp {
        NewCardTopUp {
            from_account_id: AccountId::new(1),
            to_card_id: CardId::new(1),
            amount_cents: 200000,
            currency: Currency::new("VES").unwrap(),
            note: Some("Recarga SuVe".into()),
        }
    }

    #[test]
    fn topup_rejects_non_positive_amount() {
        let mut t = topup();
        t.amount_cents = 0;
        assert_eq!(t.validate(), Err(DomainError::InvalidAmount));
    }
}
