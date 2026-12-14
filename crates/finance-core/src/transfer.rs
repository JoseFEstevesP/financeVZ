use crate::{
    error::DomainError,
    ids::{AccountId, TransferId},
    money::Currency,
};

/// Movimiento interno de dinero entre dos cuentas propias. No es un gasto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transfer {
    pub id: TransferId,
    pub from_account_id: AccountId,
    pub to_account_id: AccountId,
    pub amount_cents: i64,
    pub currency: Currency,
    pub occurred_at: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTransfer {
    pub from_account_id: AccountId,
    pub to_account_id: AccountId,
    pub amount_cents: i64,
    pub currency: Currency,
    pub note: Option<String>,
}

impl NewTransfer {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.from_account_id == self.to_account_id {
            return Err(DomainError::SameAccount);
        }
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

/// Datos para editar una transferencia existente. Incluye la fecha porque
/// el usuario puede modificarla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditTransfer {
    pub from_account_id: AccountId,
    pub to_account_id: AccountId,
    pub amount_cents: i64,
    pub currency: Currency,
    pub occurred_at: String,
    pub note: Option<String>,
}

impl EditTransfer {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.from_account_id == self.to_account_id {
            return Err(DomainError::SameAccount);
        }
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

impl Transfer {
    pub fn from_new(id: TransferId, new: NewTransfer, occurred_at: String) -> Self {
        Self {
            id,
            from_account_id: new.from_account_id,
            to_account_id: new.to_account_id,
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

    fn transfer() -> NewTransfer {
        NewTransfer {
            from_account_id: AccountId::new(1),
            to_account_id: AccountId::new(2),
            amount_cents: 240000,
            currency: Currency::new("VES").unwrap(),
            note: Some("Banco Venezuela → Banco Tesoro".into()),
        }
    }

    #[test]
    fn transfer_rejects_same_account() {
        let mut t = transfer();
        t.to_account_id = t.from_account_id;
        assert_eq!(t.validate(), Err(DomainError::SameAccount));
    }

    #[test]
    fn transfer_rejects_non_positive_amount() {
        let mut t = transfer();
        t.amount_cents = 0;
        assert_eq!(t.validate(), Err(DomainError::InvalidAmount));
    }
}
