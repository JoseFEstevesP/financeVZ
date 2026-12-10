use chrono::{DateTime, NaiveDate};
use finance_core::{
    Account, AccountId, Card, CardId, CardTopUp, CardTopUpId, Category, CategoryId, Currency,
    Expense, ExpenseId, Income, IncomeId, Money, MovementMethod, PaymentMethod, RecurringKind,
    RecurringPayment, RecurringPaymentId, Transfer, TransferId,
};
use rusqlite::{Error, Row, types::Type};

pub(crate) fn conversion(error: impl std::error::Error + Send + Sync + 'static) -> Error {
    Error::FromSqlConversionFailure(0, Type::Text, Box::new(error))
}

pub fn category_from_row(row: &Row<'_>) -> Result<Category, Error> {
    Ok(Category {
        id: CategoryId::new(row.get("id")?),
        name: row.get("name")?,
        icon: row.get("icon")?,
        color: row.get("color")?,
        is_active: row.get::<_, i64>("is_active")? == 1,
        sort_order: row.get("sort_order")?,
    })
}

pub fn expense_from_row(row: &Row<'_>) -> Result<Expense, Error> {
    let cents: i64 = row.get("amount_cents")?;
    let currency: String = row.get("currency")?;
    let currency = Currency::new(&currency).map_err(conversion)?;
    let spent_at: String = row.get("spent_at")?;
    let spent_at = DateTime::parse_from_rfc3339(&spent_at).map_err(conversion)?;
    let local_date: String = row.get("local_date")?;
    let local_date = NaiveDate::parse_from_str(&local_date, "%Y-%m-%d").map_err(conversion)?;

    Ok(Expense {
        id: ExpenseId::new(row.get("id")?),
        amount: Money::from_cents(cents, currency),
        category_id: CategoryId::new(row.get("category_id")?),
        account_id: row.get::<_, Option<i64>>("account_id")?.map(AccountId::new),
        note: row.get("note")?,
        spent_at,
        local_date,
        evidence_path: row.get("evidence_path")?,
        rate_cents: row.get("rate_cents")?,
        rate_day: row.get("rate_day")?,
        method: MovementMethod::parse(&row.get::<_, String>("method")?),
        original_amount_cents: row.get("original_amount_cents")?,
        original_currency: row.get("original_currency")?,
        split_cash_cents: row.get("split_cash_cents")?,
        split_transfer_cents: row.get("split_transfer_cents")?,
    })
}

pub fn income_from_row(row: &Row<'_>) -> Result<Income, Error> {
    let cents: i64 = row.get("amount_cents")?;
    let currency: String = row.get("currency")?;
    let currency = Currency::new(&currency).map_err(conversion)?;
    let received_at: String = row.get("received_at")?;
    let received_at = DateTime::parse_from_rfc3339(&received_at).map_err(conversion)?;
    let local_date: String = row.get("local_date")?;
    let local_date = NaiveDate::parse_from_str(&local_date, "%Y-%m-%d").map_err(conversion)?;

    Ok(Income {
        id: IncomeId::new(row.get("id")?),
        amount: Money::from_cents(cents, currency),
        category_id: CategoryId::new(row.get("category_id")?),
        account_id: row.get::<_, Option<i64>>("account_id")?.map(AccountId::new),
        note: row.get("note")?,
        received_at,
        local_date,
        rate_cents: row.get("rate_cents")?,
        rate_day: row.get("rate_day")?,
        method: MovementMethod::parse(&row.get::<_, String>("method")?),
        original_amount_cents: row.get("original_amount_cents")?,
        original_currency: row.get("original_currency")?,
    })
}

pub fn recurring_from_row(row: &Row<'_>) -> Result<RecurringPayment, Error> {
    let cents: i64 = row.get("amount_cents")?;
    let currency: String = row.get("currency")?;
    let currency = Currency::new(&currency).map_err(conversion)?;
    let period: Option<String> = row.get("last_paid_period")?;
    let last_paid_period = period.and_then(|value| {
        let mut parts = value.split('-');
        let year = parts.next()?.parse().ok()?;
        let month = parts.next()?.parse().ok()?;
        Some((year, month))
    });
    let due_date = row
        .get::<_, Option<String>>("due_date")?
        .and_then(|value| NaiveDate::parse_from_str(&value, "%Y-%m-%d").ok());
    let method = PaymentMethod::parse(&row.get::<_, String>("payment_method")?);

    let closing: Option<i64> = row.get("statement_closing_day")?;
    let payment_due: Option<i64> = row.get("payment_due_day")?;
    let due_day_last: i64 = row.get("due_day_last").unwrap_or(0);
    let first_active: Option<String> = row.get("first_active_period").unwrap_or(None);
    let first_active_period = first_active.and_then(|value| {
        let mut parts = value.split('-');
        let year = parts.next()?.parse().ok()?;
        let month = parts.next()?.parse().ok()?;
        Some((year, month))
    });
    let no_due_date: i64 = row.get("no_due_date").unwrap_or(0);
    Ok(RecurringPayment {
        id: RecurringPaymentId::new(row.get("id")?),
        kind: RecurringKind::parse(&row.get::<_, String>("kind")?),
        name: row.get("name")?,
        amount: Money::from_cents(cents, currency),
        category_id: CategoryId::new(row.get("category_id")?),
        due_day: row.get::<_, i64>("due_day")? as u8,
        due_date,
        method,
        note: row.get("note")?,
        last_paid_period,
        paid_cents: row.get("paid_cents")?,
        is_active: row.get::<_, i64>("is_active")? == 1,
        statement_closing_day: closing.filter(|d| *d > 0).map(|d| d as u8),
        payment_due_day: payment_due.filter(|d| *d > 0).map(|d| d as u8),
        due_day_last: due_day_last != 0,
        first_active_period,
        no_due_date: no_due_date != 0,
        original_amount_cents: row.get("original_amount_cents")?,
        original_currency: row.get("original_currency")?,
    })
}

pub fn account_from_row(row: &Row<'_>) -> Result<Account, Error> {
    let currency: String = row.get("currency")?;
    let currency = Currency::new(&currency).map_err(conversion)?;
    Ok(Account {
        id: AccountId::new(row.get("id")?),
        name: row.get("name")?,
        bank: row.get("bank")?,
        currency,
        balance_cents: row.get("balance_cents")?,
        is_active: row.get::<_, i64>("is_active")? == 1,
        created_at: row.get("created_at")?,
    })
}

pub fn card_from_row(row: &Row<'_>) -> Result<Card, Error> {
    let currency: String = row.get("currency")?;
    let currency = Currency::new(&currency).map_err(conversion)?;
    Ok(Card {
        id: CardId::new(row.get("id")?),
        name: row.get("name")?,
        provider: row.get("provider")?,
        currency,
        balance_cents: row.get("balance_cents")?,
        is_active: row.get::<_, i64>("is_active")? == 1,
        created_at: row.get("created_at")?,
    })
}

pub fn transfer_from_row(row: &Row<'_>) -> Result<Transfer, Error> {
    let currency: String = row.get("currency")?;
    let currency = Currency::new(&currency).map_err(conversion)?;
    Ok(Transfer {
        id: TransferId::new(row.get("id")?),
        from_account_id: AccountId::new(row.get("from_account_id")?),
        to_account_id: AccountId::new(row.get("to_account_id")?),
        amount_cents: row.get("amount_cents")?,
        currency,
        occurred_at: row.get("occurred_at")?,
        note: row.get("note")?,
    })
}

pub fn card_topup_from_row(row: &Row<'_>) -> Result<CardTopUp, Error> {
    let currency: String = row.get("currency")?;
    let currency = Currency::new(&currency).map_err(conversion)?;
    Ok(CardTopUp {
        id: CardTopUpId::new(row.get("id")?),
        from_account_id: AccountId::new(row.get("from_account_id")?),
        to_card_id: CardId::new(row.get("to_card_id")?),
        amount_cents: row.get("amount_cents")?,
        currency,
        occurred_at: row.get("occurred_at")?,
        note: row.get("note")?,
    })
}
