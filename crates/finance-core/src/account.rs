use crate::{error::DomainError, ids::AccountId, money::Currency};

/// Cuenta bancaria con saldo propio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: AccountId,
    pub name: String,
    pub bank: String,
    pub currency: Currency,
    pub balance_cents: i64,
    pub is_active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewAccount {
    pub name: String,
    pub bank: String,
    pub currency: Currency,
    pub balance_cents: i64,
}

impl NewAccount {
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

impl Account {
    pub fn from_new(id: AccountId, new: NewAccount) -> Self {
        Self {
            id,
            name: new.name.trim().to_owned(),
            bank: new.bank.trim().to_owned(),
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

    fn account() -> NewAccount {
        NewAccount {
            name: "Banco Venezuela".into(),
            bank: "Banco Venezuela".into(),
            currency: Currency::new("VES").unwrap(),
            balance_cents: 10000,
        }
    }

    #[test]
    fn account_debit_and_credit() {
        let acc = Account::from_new(AccountId::new(1), account());
        assert_eq!(acc.debited(4000).unwrap(), 6000);
        assert_eq!(acc.credited(2000), 12000);
    }

    #[test]
    fn account_rejects_overdraft() {
        let acc = Account::from_new(AccountId::new(1), account());
        assert_eq!(acc.debited(20000), Err(DomainError::InsufficientFunds));
    }
}
