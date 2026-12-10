use chrono::{Datelike, NaiveDate};

use crate::{
    error::DomainError,
    ids::{CategoryId, RecurringPaymentId},
    money::Money,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PaymentMethod {
    Cashea,
    Transfer,
    Cash,
    CreditCard,
    #[default]
    Other,
}

impl PaymentMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cashea => "cashea",
            Self::Transfer => "transfer",
            Self::Cash => "cash",
            Self::CreditCard => "credit_card",
            Self::Other => "other",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Cashea => "Cashea",
            Self::Transfer => "Transferencia",
            Self::Cash => "Efectivo",
            Self::CreditCard => "Tarjeta de crédito",
            Self::Other => "Otro",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "cashea" => Self::Cashea,
            "transfer" => Self::Transfer,
            "cash" => Self::Cash,
            "credit_card" | "creditcard" => Self::CreditCard,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RecurringKind {
    #[default]
    Payment,
    Expense,
}

impl RecurringKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Payment => "payment",
            Self::Expense => "expense",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Payment => "Pago",
            Self::Expense => "Gasto recurrente",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "expense" => Self::Expense,
            _ => Self::Payment,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewRecurringPayment {
    pub kind: RecurringKind,
    pub name: String,
    pub amount: Money,
    pub category_id: CategoryId,
    pub due_day: u8,
    /// Fecha concreta: se paga una sola vez. `None` = pago mensual por `due_day`.
    pub due_date: Option<NaiveDate>,
    pub method: PaymentMethod,
    pub note: Option<String>,
    /// Día de cierre de estado de cuenta (tarjeta de crédito). 0/None = no aplica.
    pub statement_closing_day: Option<u8>,
    /// Día límite de pago (tarjeta de crédito). 0/None = no aplica.
    pub payment_due_day: Option<u8>,
    /// Si es true, el vencimiento mensual es el último día del mes.
    pub due_day_last: bool,
    /// Primer periodo mensual activo (YYYY-MM). Permite iniciar en el mes siguiente.
    pub first_active_period: Option<(i32, u32)>,
    /// Deuda única sin fecha de vencimiento (ej. fiado).
    pub no_due_date: bool,
    /// Importe original ingresado (centavos) cuando se capturó en otra moneda.
    pub original_amount_cents: Option<i64>,
    /// Moneda original ("VES", etc.) para mostrar el valor tal cual se ingresó.
    pub original_currency: Option<String>,
}

impl NewRecurringPayment {
    pub fn validate(&self) -> Result<(), DomainError> {
        let length = self.name.trim().chars().count();
        if length == 0 || length > 40 {
            return Err(DomainError::InvalidPaymentName);
        }
        if self.no_due_date {
            if self.due_date.is_some() || self.due_day_last || self.first_active_period.is_some() {
                return Err(DomainError::InvalidDueDay);
            }
        } else {
            if self.due_date.is_none() && !(1..=31).contains(&self.due_day) {
                return Err(DomainError::InvalidDueDay);
            }
            if self.due_day_last && self.due_date.is_some() {
                return Err(DomainError::InvalidDueDay);
            }
        }
        if self.amount.cents() < 0 {
            return Err(DomainError::InvalidAmount);
        }
        if self.method == PaymentMethod::CreditCard {
            let closing = self.statement_closing_day.unwrap_or(0);
            let due = self.payment_due_day.unwrap_or(0);
            if !(1..=31).contains(&closing) || !(1..=31).contains(&due) {
                return Err(DomainError::InvalidDueDay);
            }
            if self.due_date.is_some() || self.no_due_date {
                return Err(DomainError::InvalidDueDay);
            }
        } else if self.amount.cents() <= 0 {
            return Err(DomainError::InvalidAmount);
        }
        if self
            .note
            .as_ref()
            .is_some_and(|note| note.chars().count() > 200)
        {
            return Err(DomainError::NoteTooLong);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecurringPayment {
    pub id: RecurringPaymentId,
    pub kind: RecurringKind,
    pub name: String,
    pub amount: Money,
    pub category_id: CategoryId,
    pub due_day: u8,
    pub due_date: Option<NaiveDate>,
    pub method: PaymentMethod,
    pub note: Option<String>,
    pub last_paid_period: Option<(i32, u32)>,
    /// Monto ya abonado a un pago de fecha única. Los pagos mensuales no lo usan.
    pub paid_cents: i64,
    pub is_active: bool,
    pub statement_closing_day: Option<u8>,
    pub payment_due_day: Option<u8>,
    /// Si es true, el vencimiento mensual es el último día del mes.
    pub due_day_last: bool,
    /// Primer periodo mensual activo (YYYY-MM).
    pub first_active_period: Option<(i32, u32)>,
    /// Deuda única sin fecha de vencimiento.
    pub no_due_date: bool,
    /// Importe original ingresado (centavos) cuando se capturó en otra moneda.
    pub original_amount_cents: Option<i64>,
    /// Moneda original ("VES", etc.) para mostrar el valor tal cual se ingresó.
    pub original_currency: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaymentStatus {
    Paid,
    Pending(i32),
    DueSoon(i32),
    Overdue(i32),
    NoDue,
}

impl RecurringPayment {
    pub fn is_one_time(&self) -> bool {
        self.due_date.is_some()
    }

    pub fn is_unscheduled(&self) -> bool {
        self.no_due_date
    }

    /// Saldo pendiente de un pago de fecha única (con o sin fecha). Los mensuales
    /// siempre muestran su monto completo porque se reprograman al pagarse.
    pub fn remaining_cents(&self) -> i64 {
        if self.is_one_time() || self.no_due_date {
            (self.amount.cents() - self.paid_cents).max(0)
        } else {
            self.amount.cents()
        }
    }

    pub fn effective_due_day(&self, year: i32, month: u32) -> u8 {
        if self.due_day_last {
            last_day_of_month(year, month)
        } else {
            self.due_day
        }
    }

    pub fn due_date(&self, year: i32, month: u32) -> NaiveDate {
        if let Some(day) = self.due_date {
            return day;
        }
        let day = self.effective_due_day(year, month);
        (1..=day)
            .rev()
            .find_map(|d| NaiveDate::from_ymd_opt(year, month, d.into()))
            .expect("mes válido")
    }

    fn next_period((year, month): (i32, u32)) -> (i32, u32) {
        if month == 12 {
            (year + 1, 1)
        } else {
            (year, month + 1)
        }
    }

    fn period_is_before(a: (i32, u32), b: (i32, u32)) -> bool {
        a.0 < b.0 || (a.0 == b.0 && a.1 < b.1)
    }

    fn active_period(&self, today: NaiveDate) -> (i32, u32) {
        let current = (today.year(), today.month());
        if let Some(first) = self.first_active_period
            && Self::period_is_before(current, first)
        {
            return first;
        }
        current
    }

    pub fn status(&self, today: NaiveDate) -> PaymentStatus {
        if self.no_due_date {
            return if self.last_paid_period.is_some() {
                PaymentStatus::Paid
            } else {
                PaymentStatus::NoDue
            };
        }
        if self.is_one_time() && self.last_paid_period.is_some() {
            return PaymentStatus::Paid;
        }
        let period = self.active_period(today);
        let effective_period = if !self.is_one_time() && self.last_paid_period == Some(period) {
            Self::next_period(period)
        } else {
            period
        };
        let due = self.due_date(effective_period.0, effective_period.1);
        Self::status_from_days((due - today).num_days() as i32)
    }

    fn status_from_days(days: i32) -> PaymentStatus {
        match days {
            days if days < 0 => PaymentStatus::Overdue(-days),
            days if days <= 3 => PaymentStatus::DueSoon(days),
            days => PaymentStatus::Pending(days),
        }
    }
}

fn last_day_of_month(year: i32, month: u32) -> u8 {
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(ny, nm, 1)
        .and_then(|d| d.pred_opt())
        .map(|d| d.day() as u8)
        .unwrap_or(30)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::money::Currency;

    fn payment(due_day: u8) -> RecurringPayment {
        RecurringPayment {
            id: RecurringPaymentId::new(1),
            kind: RecurringKind::Payment,
            name: "Luz".into(),
            amount: Money::new(1500, Currency::new("VES").unwrap()).unwrap(),
            category_id: CategoryId::new(1),
            due_day,
            due_date: None,
            method: PaymentMethod::Other,
            note: None,
            last_paid_period: None,
            paid_cents: 0,
            is_active: true,
            statement_closing_day: None,
            payment_due_day: None,
            due_day_last: false,
            first_active_period: None,
            no_due_date: false,
            original_amount_cents: None,
            original_currency: None,
        }
    }

    #[test]
    fn validates_payment_fields() {
        let mut new = NewRecurringPayment {
            kind: RecurringKind::Payment,
            name: "Agua".into(),
            amount: Money::new(1000, Currency::new("VES").unwrap()).unwrap(),
            category_id: CategoryId::new(1),
            due_day: 15,
            due_date: None,
            method: PaymentMethod::Other,
            note: None,
            statement_closing_day: None,
            payment_due_day: None,
            due_day_last: false,
            first_active_period: None,
            no_due_date: false,
            original_amount_cents: None,
            original_currency: None,
        };
        assert_eq!(new.validate(), Ok(()));
        new.due_day = 32;
        assert_eq!(new.validate(), Err(DomainError::InvalidDueDay));
        new.due_day = 15;
        new.name = " ".into();
        assert_eq!(new.validate(), Err(DomainError::InvalidPaymentName));
    }

    #[test]
    fn validates_credit_card_fields() {
        let mut new = NewRecurringPayment {
            kind: RecurringKind::Payment,
            name: "Visa".into(),
            amount: Money::from_cents(0, Currency::new("USD").unwrap()),
            category_id: CategoryId::new(1),
            due_day: 15,
            due_date: None,
            method: PaymentMethod::CreditCard,
            note: None,
            statement_closing_day: Some(20),
            payment_due_day: Some(15),
            due_day_last: false,
            first_active_period: None,
            no_due_date: false,
            original_amount_cents: None,
            original_currency: None,
        };
        assert_eq!(new.validate(), Ok(()));
        new.statement_closing_day = Some(0);
        assert_eq!(new.validate(), Err(DomainError::InvalidDueDay));
    }

    #[test]
    fn no_due_date_payment_is_pending_without_date() {
        let mut p = payment(1);
        p.no_due_date = true;
        let today = NaiveDate::from_ymd_opt(2026, 3, 5).unwrap();
        assert_eq!(p.status(today), PaymentStatus::NoDue);
        assert!(p.is_unscheduled());
        p.last_paid_period = Some((2026, 3));
        assert_eq!(p.status(today), PaymentStatus::Paid);
    }

    #[test]
    fn clamps_due_day_to_short_months() {
        let payment = payment(31);
        assert_eq!(
            payment.due_date(2026, 2),
            NaiveDate::from_ymd_opt(2026, 2, 28).unwrap()
        );
        assert_eq!(
            payment.due_date(2024, 2),
            NaiveDate::from_ymd_opt(2024, 2, 29).unwrap()
        );
    }

    #[test]
    fn computes_status_from_today() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 20).unwrap();
        assert_eq!(payment(25).status(today), PaymentStatus::Pending(5));
        assert_eq!(payment(22).status(today), PaymentStatus::DueSoon(2));
        assert_eq!(payment(18).status(today), PaymentStatus::Overdue(2));
        assert_eq!(payment(20).status(today), PaymentStatus::DueSoon(0));

        let mut paid = payment(5);
        paid.last_paid_period = Some((2026, 11));
        assert_eq!(paid.status(today), PaymentStatus::Pending(15));
    }

    #[test]
    fn monthly_paid_this_month_rolls_to_next_month() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 28).unwrap();
        let mut paid = payment(30);
        paid.last_paid_period = Some((2026, 11));
        // Mañana es 29, vence el 30 del mes siguiente => 32 días, no "vence mañana"
        assert_eq!(paid.status(today), PaymentStatus::Pending(32));
    }

    #[test]
    fn one_time_payment_keeps_its_date_and_stays_paid() {
        let mut one = payment(25);
        one.due_date = NaiveDate::from_ymd_opt(2026, 11, 25);
        one.method = PaymentMethod::Cashea;
        one.note = Some("Cuota 3/6".into());

        let today = NaiveDate::from_ymd_opt(2026, 11, 20).unwrap();
        assert!(one.is_one_time());
        assert_eq!(one.status(today), PaymentStatus::Pending(5));
        assert_eq!(
            one.due_date(2026, 12),
            NaiveDate::from_ymd_opt(2026, 11, 25).unwrap()
        );

        one.last_paid_period = Some((2026, 11));
        assert_eq!(
            one.status(NaiveDate::from_ymd_opt(2026, 12, 20).unwrap()),
            PaymentStatus::Paid
        );
    }

    #[test]
    fn parses_payment_methods() {
        assert_eq!(PaymentMethod::parse("cashea"), PaymentMethod::Cashea);
        assert_eq!(PaymentMethod::parse("transfer"), PaymentMethod::Transfer);
        assert_eq!(PaymentMethod::parse("cash"), PaymentMethod::Cash);
        assert_eq!(PaymentMethod::parse("otro"), PaymentMethod::Other);
        assert_eq!(PaymentMethod::Cashea.label(), "Cashea");
    }

    #[test]
    fn last_day_of_month_handles_short_months() {
        let mut p = payment(31);
        p.due_day_last = true;
        assert_eq!(
            p.due_date(2026, 2),
            NaiveDate::from_ymd_opt(2026, 2, 28).unwrap()
        );
        assert_eq!(
            p.due_date(2024, 2),
            NaiveDate::from_ymd_opt(2024, 2, 29).unwrap()
        );
        assert_eq!(
            p.due_date(2026, 11),
            NaiveDate::from_ymd_opt(2026, 11, 30).unwrap()
        );
    }

    #[test]
    fn monthly_can_start_next_month() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 28).unwrap();
        let mut p = payment(30);
        p.first_active_period = Some((2026, 12));
        assert_eq!(p.status(today), PaymentStatus::Pending(32));
    }

    #[test]
    fn remaining_only_discounts_one_time_payments() {
        let mut one = payment(25);
        one.due_date = NaiveDate::from_ymd_opt(2026, 11, 25);
        one.paid_cents = 500;
        assert_eq!(one.remaining_cents(), 1000);

        one.paid_cents = 2000;
        assert_eq!(one.remaining_cents(), 0);

        let mut monthly = payment(25);
        monthly.paid_cents = 500;
        assert_eq!(monthly.remaining_cents(), 1500);
    }
}
