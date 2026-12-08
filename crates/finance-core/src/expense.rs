use chrono::{DateTime, FixedOffset, NaiveDate};

use crate::{
    error::DomainError,
    ids::{AccountId, CategoryId, ExpenseId},
    method::MovementMethod,
    money::Money,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewExpense {
    pub amount: Money,
    pub category_id: CategoryId,
    /// Cuenta bancaria asociada cuando el método es bancario.
    pub account_id: Option<AccountId>,
    pub note: Option<String>,
    pub spent_at: DateTime<FixedOffset>,
    pub local_date: NaiveDate,
    pub evidence_path: Option<String>,
    pub rate_cents: Option<i64>,
    pub rate_day: Option<String>,
    pub method: MovementMethod,
    pub original_amount_cents: Option<i64>,
    pub original_currency: Option<String>,
    /// Partes de un gasto mixto, en la moneda original (USD si no hay
    /// `original_currency`).
    pub split_cash_cents: Option<i64>,
    pub split_transfer_cents: Option<i64>,
}

impl NewExpense {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.amount.cents() <= 0 {
            return Err(DomainError::InvalidAmount);
        }
        match (
            self.method,
            self.split_cash_cents,
            self.split_transfer_cents,
        ) {
            (MovementMethod::Mixed, Some(cash), Some(transfer)) => {
                if cash <= 0 || transfer <= 0 {
                    return Err(DomainError::InvalidAmount);
                }
                let expected = if self.original_currency.as_deref() == Some("VES") {
                    self.original_amount_cents.unwrap_or(self.amount.cents())
                } else {
                    self.amount.cents()
                };
                if cash + transfer != expected {
                    return Err(DomainError::InvalidAmount);
                }
            }
            (MovementMethod::Mixed, _, _) => return Err(DomainError::InvalidAmount),
            (_, None, None) => {}
            _ => return Err(DomainError::InvalidAmount),
        }
        if self
            .note
            .as_ref()
            .is_some_and(|note| note.chars().count() > 200)
        {
            return Err(DomainError::NoteTooLong);
        }
        if self.local_date != self.spent_at.date_naive() {
            return Err(DomainError::DateMismatch);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expense {
    pub id: ExpenseId,
    pub amount: Money,
    pub category_id: CategoryId,
    /// Cuenta bancaria asociada cuando el método es bancario.
    pub account_id: Option<AccountId>,
    pub note: Option<String>,
    pub spent_at: DateTime<FixedOffset>,
    pub local_date: NaiveDate,
    pub evidence_path: Option<String>,
    pub rate_cents: Option<i64>,
    pub rate_day: Option<String>,
    pub method: MovementMethod,
    pub original_amount_cents: Option<i64>,
    pub original_currency: Option<String>,
    /// Partes de un gasto mixto, en la moneda original (USD si no hay
    /// `original_currency`).
    pub split_cash_cents: Option<i64>,
    pub split_transfer_cents: Option<i64>,
}

impl Expense {
    pub fn from_new(id: ExpenseId, new: NewExpense) -> Self {
        Self {
            id,
            amount: new.amount,
            category_id: new.category_id,
            account_id: new.account_id,
            note: new.note,
            spent_at: new.spent_at,
            local_date: new.local_date,
            evidence_path: new.evidence_path,
            rate_cents: new.rate_cents,
            rate_day: new.rate_day,
            method: new.method,
            original_amount_cents: new.original_amount_cents,
            original_currency: new.original_currency,
            split_cash_cents: new.split_cash_cents,
            split_transfer_cents: new.split_transfer_cents,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::money::Currency;

    fn expense(note: Option<String>, local_date: NaiveDate) -> NewExpense {
        let spent_at = DateTime::parse_from_rfc3339("2026-11-21T12:30:00-04:00").unwrap();
        NewExpense {
            amount: Money::new(1250, Currency::new("USD").unwrap()).unwrap(),
            category_id: CategoryId::new(1),
            account_id: None,
            note,
            spent_at,
            local_date,
            evidence_path: None,
            rate_cents: None,
            rate_day: None,
            method: MovementMethod::Other,
            original_amount_cents: None,
            original_currency: None,
            split_cash_cents: None,
            split_transfer_cents: None,
        }
    }

    #[test]
    fn accepts_a_valid_expense() {
        let new = expense(
            Some("almuerzo".into()),
            NaiveDate::from_ymd_opt(2026, 11, 21).unwrap(),
        );
        assert_eq!(new.validate(), Ok(()));
    }

    #[test]
    fn rejects_long_notes_and_wrong_local_date() {
        let long = expense(
            Some("x".repeat(201)),
            NaiveDate::from_ymd_opt(2026, 11, 21).unwrap(),
        );
        assert_eq!(long.validate(), Err(DomainError::NoteTooLong));

        let wrong_date = expense(None, NaiveDate::from_ymd_opt(2026, 11, 20).unwrap());
        assert_eq!(wrong_date.validate(), Err(DomainError::DateMismatch));
    }

    #[test]
    fn validates_split_expense_parts() {
        let day = NaiveDate::from_ymd_opt(2026, 11, 21).unwrap();
        let mut new = expense(None, day);
        new.method = MovementMethod::Mixed;
        new.split_cash_cents = Some(500);
        new.split_transfer_cents = Some(750);
        assert_eq!(new.validate(), Ok(()));

        new.split_transfer_cents = Some(751);
        assert_eq!(new.validate(), Err(DomainError::InvalidAmount));

        new.method = MovementMethod::Cash;
        assert_eq!(new.validate(), Err(DomainError::InvalidAmount));
    }
}
