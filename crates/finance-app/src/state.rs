use std::{
    sync::{Arc, Mutex},
    time::Duration as StdDuration,
};

use chrono::{DateTime, Datelike, Duration, FixedOffset, Local, NaiveDate, Timelike, Utc};
use finance_core::{
    Account, AccountId, ActivityEntry, ActivityKind, Backup, Card, CardId, CardTopUp, Category,
    CategoryId, Currency, EditTransfer, Expense, ExpenseId, Income, IncomeId, Money,
    MovementMethod, NewAccount, NewCard, NewCardTopUp, NewExpense, NewIncome, NewRecurringPayment,
    NewTransfer, PaymentMethod, PaymentStatus, RecurringKind, RecurringPayment, RecurringPaymentId,
    Report, Transfer, TransferId, build_income_report, build_report, format_cents_input,
    format_money, format_rate, usd_to_ves, ves_to_usd,
};
use finance_store::SqliteRepository;
use sha2::{Digest, Sha256};
use std::io::Read;

#[cfg(feature = "self-update")]
use crate::platform::{UpdateProgress, UpdateSource};
use crate::{bridge, platform};

pub const DEFAULT_CURRENCY: &str = "USD";
const RATE_SETTING: &str = "exchange_rate_cents";
#[cfg(feature = "self-update")]
const UPDATE_URL_SETTING: &str = "update_url";
const PIN_HASH_SETTING: &str = "app_pin_hash";
const WHATS_NEW_SEEN_SETTING: &str = "whats_new_seen_version";
const TEXT_SCALE_SETTING: &str = "text_scale";
const THEME_SETTING: &str = "theme";
const BIOMETRIC_SETTING: &str = "biometric_enabled";
const AUTO_BACKUP_INTERVAL_SETTING: &str = "auto_backup_hours";
const LAST_AUTO_BACKUP_SETTING: &str = "last_auto_backup_at";
#[cfg(feature = "self-update")]
const UPDATE_AVAILABLE_SETTING: &str = "update_available_version";

pub fn sha256_hex(value: &str) -> String {
    let digest = Sha256::digest(value.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Formato venezolano: dd/mm/aaaa.
pub fn format_date(day: NaiveDate) -> String {
    day.format("%d/%m/%Y").to_string()
}

/// Rango amplio (2000–2100) para listar historiales completos.
fn history_range() -> Option<(NaiveDate, NaiveDate)> {
    Some((
        NaiveDate::from_ymd_opt(2000, 1, 1)?,
        NaiveDate::from_ymd_opt(2100, 1, 1)?,
    ))
}

fn format_clock<T: Timelike>(time: &T) -> String {
    let (is_pm, hour) = time.hour12();
    let period = if is_pm { "p. m." } else { "a. m." };
    format!("{}:{:02} {}", hour, time.minute(), period)
}

fn format_timestamp(seconds: i64) -> String {
    DateTime::from_timestamp(seconds, 0)
        .map(|moment| {
            let local = moment.with_timezone(&Local);
            format!(
                "{} {}",
                format_date(local.date_naive()),
                format_clock(&local)
            )
        })
        .unwrap_or_else(|| "desconocida".to_owned())
}

pub fn format_activity_moment(moment: DateTime<Utc>) -> String {
    let local = moment.with_timezone(&Local);
    format!(
        "{} {}",
        format_date(local.date_naive()),
        format_clock(&local)
    )
}

fn local_moment_at(day: NaiveDate) -> DateTime<FixedOffset> {
    let now = Local::now();
    let offset = *now.offset();
    day.and_time(now.time())
        .and_local_timezone(offset)
        .single()
        .unwrap_or_else(|| now.fixed_offset())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Home,
    Add,
    Income,
    AddIncome,
    Reports,
    Categories,
    Payments,
    Search,
    Activity,
    Settings,
    Accounts,
    Cards,
    Transfer,
    CardTopUp,
    ShoppingList,
    IncomeEntry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaymentKind {
    Monthly,
    OneTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingRestore {
    pub json: String,
    pub summary: String,
    pub exported_at: String,
    pub expenses: usize,
    pub incomes: usize,
    pub accounts: usize,
    pub cards: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestorePhase {
    Confirm,
    Running,
    Done,
    Error,
}

/// Novedades de la versión actual. Actualizar este texto en cada release
/// para que el modal "Novedades de la versión" muestre los cambios reales.
pub fn whats_new_items() -> Vec<String> {
    vec![
        "Compras: nuevo botón «Agregar producto» que abre un modal con el formulario.".to_owned(),
        "La lista de compras y el total quedan debajo del botón de registro.".to_owned(),
        "Versión 0.1.125.".to_owned(),
    ]
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingDelete {
    Expense(ExpenseId),
    Income(IncomeId),
    Payment(RecurringPaymentId),
    Transfer(TransferId),
}

/// Cuenta por cobrar: alguien le debe dinero al usuario, aún no recibido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingIncome {
    pub id: u64,
    pub name: String,
    pub amount_cents: i64,
    pub currency: EntryCurrency,
    pub method: MovementMethod,
    pub note: String,
}

/// Ítem de lista de compras: algo que el usuario necesita comprar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShoppingItem {
    pub id: u64,
    pub name: String,
    pub quantity: String,
    pub price_cents: Option<i64>,
    pub iva_cents: Option<i64>,
    pub bought: bool,
    pub bought_date: Option<String>,
    pub category_id: Option<CategoryId>,
    pub account_id: Option<AccountId>,
    pub currency: EntryCurrency,
}

impl ShoppingItem {
    pub fn total_cents(&self) -> i64 {
        self.price_cents.unwrap_or(0) + self.iva_cents.unwrap_or(0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchKind {
    All,
    Expense,
    Income,
    Payment,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryCurrency {
    Usd,
    Ves,
}

impl EntryCurrency {
    pub fn code(self) -> &'static str {
        match self {
            Self::Usd => "USD",
            Self::Ves => "VES",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Usd => "USD",
            Self::Ves => "Bs",
        }
    }
}

#[derive(Clone)]
pub struct AppState {
    pub repo: Arc<Mutex<SqliteRepository>>,
    pub view: View,
    pub expenses: Vec<Expense>,
    pub incomes: Vec<Income>,
    pub categories: Vec<Category>,
    pub income_categories: Vec<Category>,
    pub income_category_id: Option<CategoryId>,
    pub payments: Vec<RecurringPayment>,
    /// Dígitos del importe; el número de centavos es exactamente este valor.
    pub amount: String,
    pub note: String,
    pub expense_date: String,
    /// Tasa manual para este gasto; vacía = usar la última tasa conocida de la fecha.
    pub expense_rate_input: String,
    pub evidence_path: Option<String>,
    pub evidence_name: Option<String>,
    pub expense_method: MovementMethod,
    pub income_method: MovementMethod,
    pub expense_account: Option<AccountId>,
    pub income_account: Option<AccountId>,
    pub split_cash: String,
    pub split_transfer: String,
    pub accounts: Vec<Account>,
    pub cards: Vec<Card>,
    pub account_name: String,
    pub account_bank: String,
    pub account_balance: String,
    pub account_currency: EntryCurrency,
    pub account_bank_custom: String,
    pub show_bank_custom: bool,
    pub card_name: String,
    pub card_provider: String,
    pub card_balance: String,
    pub card_currency: EntryCurrency,
    pub transfer_from_account: Option<AccountId>,
    pub transfer_to_account: Option<AccountId>,
    pub transfer_amount: String,
    pub transfer_currency: EntryCurrency,
    pub transfer_date: String,
    pub editing_transfer: Option<TransferId>,
    pub transfer_history: Vec<Transfer>,
    pub topup_history: Vec<CardTopUp>,
    pub topup_from_account: Option<AccountId>,
    pub topup_to_card: Option<CardId>,
    pub topup_amount: String,
    pub topup_currency: EntryCurrency,
    pub pending_delete: Option<PendingDelete>,
    pub pending_abono: Option<RecurringPaymentId>,
    pub abono_amount: String,
    pub abono_currency: EntryCurrency,
    pub pending_payment: Option<RecurringPaymentId>,
    pub payment_pay_amount: String,
    // Pagos por recibir (cuentas por cobrar)
    pub pending_incomes: Vec<PendingIncome>,
    pub next_pending_income_id: u64,
    pub pending_income_name: String,
    pub pending_income_amount: String,
    pub pending_income_currency: EntryCurrency,
    pub pending_income_method: MovementMethod,
    pub pending_income_note: String,
    pub pending_receive_income: Option<u64>,
    pub receive_amount: String,
    pub receive_method: MovementMethod,
    pub receive_category: Option<CategoryId>,
    pub receive_account: Option<AccountId>,
    pub receive_date: String,
    pub receive_note: String,
    // Lista de compras
    pub shopping_items: Vec<ShoppingItem>,
    pub next_shopping_item_id: u64,
    pub shopping_item_name: String,
    pub shopping_item_quantity: String,
    pub shopping_currency: EntryCurrency,
    pub income_amount: String,
    pub income_date: String,
    pub income_rate_input: String,
    pub income_note: String,
    pub income_entry_currency: EntryCurrency,
    pub category_id: Option<CategoryId>,
    pub new_category_name: String,
    pub new_category_color: String,
    pub new_income_category_name: String,
    pub new_income_category_color: String,
    pub entry_currency: EntryCurrency,
    pub exchange_rate_cents: i64,
    pub rate_input: String,
    pub payment_name: String,
    pub payment_amount: String,
    pub payment_day: String,
    pub payment_kind: PaymentKind,
    pub payment_no_due: bool,
    pub payment_date: String,
    pub payment_method: PaymentMethod,
    pub payment_note: String,
    pub cashea_initial: String,
    pub cashea_installments: String,
    pub cashea_installment: String,
    pub cashea_purchase_date: String,
    pub credit_closing_day: String,
    pub credit_due_day: String,
    pub payment_due_day_last: bool,
    pub payment_start_next_month: bool,
    pub show_payment_options: bool,
    pub payment_category_id: Option<CategoryId>,
    pub feedback: Option<String>,
    pub toast: Option<String>,
    #[cfg(feature = "self-update")]
    pub update_url: String,
    #[cfg(feature = "self-update")]
    pub update_status: Option<String>,
    #[cfg(feature = "self-update")]
    pub update_available: Option<String>,
    #[cfg(feature = "self-update")]
    pub update_downloading: bool,
    #[cfg(feature = "self-update")]
    pub notifications_enabled: bool,
    pub editing_expense: Option<ExpenseId>,
    pub editing_income: Option<IncomeId>,
    pub budgets: Vec<(CategoryId, i64)>,
    pub budget_category_id: Option<CategoryId>,
    pub budget_input: String,
    pub search_query: String,
    pub search_category_id: Option<CategoryId>,
    pub search_kind: SearchKind,
    pub search_from: String,
    pub search_to: String,
    pub import_input: String,
    pub pending_restore: Option<PendingRestore>,
    pub restore_phase: RestorePhase,
    pub show_whats_new: bool,
    pub pin_hash: Option<String>,
    pub pin_input: String,
    pub setup_pin: String,
    pub confirm_pin: String,
    pub pin_error: Option<String>,
    pub locked: bool,
    pub text_scale: String,
    pub theme_id: String,
    pub themes: Vec<crate::theme::ThemeDef>,
    pub theme_catalog: Vec<crate::theme::ThemeCatalogEntry>,
    pub theme_catalog_status: Option<String>,
    pub biometric_enabled: bool,
    pub show_fan_menu: bool,
    pub show_expense_modal: bool,
    pub show_income_modal: bool,
    pub show_payment_modal: bool,
    pub auto_backup_hours: i64,
    pub evidence_viewer: Option<String>,
    pub rate_history: Vec<(NaiveDate, i64, String, String)>,
    pub activity: Vec<ActivityEntry>,
    pub recurring_kind: RecurringKind,
}

impl AppState {
    pub fn new(repo: SqliteRepository) -> Self {
        let mut state = Self {
            repo: Arc::new(Mutex::new(repo)),
            view: View::Home,
            expenses: Vec::new(),
            incomes: Vec::new(),
            categories: Vec::new(),
            income_categories: Vec::new(),
            income_category_id: None,
            payments: Vec::new(),
            amount: String::new(),
            note: String::new(),
            expense_date: Local::now().date_naive().to_string(),
            expense_rate_input: String::new(),
            evidence_path: None,
            evidence_name: None,
            expense_method: MovementMethod::Other,
            income_method: MovementMethod::Other,
            expense_account: None,
            income_account: None,
            split_cash: String::new(),
            split_transfer: String::new(),
            accounts: Vec::new(),
            cards: Vec::new(),
            account_name: String::new(),
            account_bank: String::new(),
            account_balance: String::new(),
            account_currency: EntryCurrency::Usd,
            account_bank_custom: String::new(),
            show_bank_custom: false,
            card_name: String::new(),
            card_provider: String::new(),
            card_balance: String::new(),
            card_currency: EntryCurrency::Usd,
            transfer_from_account: None,
            transfer_to_account: None,
            transfer_amount: String::new(),
            transfer_currency: EntryCurrency::Usd,
            transfer_date: Local::now().date_naive().to_string(),
            editing_transfer: None,
            transfer_history: Vec::new(),
            topup_history: Vec::new(),
            topup_from_account: None,
            topup_to_card: None,
            topup_amount: String::new(),
            topup_currency: EntryCurrency::Usd,
            pending_delete: None,
            pending_abono: None,
            abono_amount: String::new(),
            abono_currency: EntryCurrency::Usd,
            pending_payment: None,
            payment_pay_amount: String::new(),
            // Pagos por recibir
            pending_incomes: Vec::new(),
            next_pending_income_id: 1,
            pending_income_name: String::new(),
            pending_income_amount: String::new(),
            pending_income_currency: EntryCurrency::Usd,
            pending_income_method: MovementMethod::Cash,
            pending_income_note: String::new(),
            pending_receive_income: None,
            receive_amount: String::new(),
            receive_method: MovementMethod::Cash,
            receive_category: None,
            receive_account: None,
            receive_date: String::new(),
            receive_note: String::new(),
            // Lista de compras
            shopping_items: Vec::new(),
            next_shopping_item_id: 1,
            shopping_item_name: String::new(),
            shopping_item_quantity: String::new(),
            shopping_currency: EntryCurrency::Usd,
            income_amount: String::new(),
            income_date: Local::now().date_naive().to_string(),
            income_rate_input: String::new(),
            income_note: String::new(),
            income_entry_currency: EntryCurrency::Usd,
            category_id: None,
            new_category_name: String::new(),
            new_category_color: "#4f8cff".to_owned(),
            new_income_category_name: String::new(),
            new_income_category_color: "#2dd4a7".to_owned(),
            entry_currency: EntryCurrency::Usd,
            exchange_rate_cents: 0,
            rate_input: String::new(),
            payment_name: String::new(),
            payment_amount: String::new(),
            payment_day: String::new(),
            payment_kind: PaymentKind::Monthly,
            payment_no_due: false,
            payment_date: Local::now().date_naive().to_string(),
            payment_method: PaymentMethod::Other,
            payment_note: String::new(),
            cashea_initial: String::new(),
            cashea_installments: "3".to_owned(),
            cashea_installment: String::new(),
            cashea_purchase_date: Local::now().date_naive().to_string(),
            credit_closing_day: String::new(),
            credit_due_day: String::new(),
            payment_due_day_last: false,
            payment_start_next_month: false,
            show_payment_options: false,
            payment_category_id: None,
            feedback: None,
            toast: None,
            #[cfg(feature = "self-update")]
            update_url: String::new(),
            #[cfg(feature = "self-update")]
            update_status: None,
            #[cfg(feature = "self-update")]
            update_available: None,
            #[cfg(feature = "self-update")]
            update_downloading: false,
            #[cfg(feature = "self-update")]
            notifications_enabled: true,
            editing_expense: None,
            editing_income: None,
            budgets: Vec::new(),
            budget_category_id: None,
            budget_input: String::new(),
            search_query: String::new(),
            search_category_id: None,
            search_kind: SearchKind::All,
            search_from: String::new(),
            search_to: String::new(),
            import_input: String::new(),
            pending_restore: None,
            restore_phase: RestorePhase::Confirm,
            show_whats_new: false,
            pin_hash: None,
            pin_input: String::new(),
            setup_pin: String::new(),
            confirm_pin: String::new(),
            pin_error: None,
            locked: false,
            text_scale: "normal".to_owned(),
            theme_id: crate::theme::default_theme_id().to_owned(),
            themes: crate::theme::builtin_themes(),
            theme_catalog: Vec::new(),
            theme_catalog_status: None,
            biometric_enabled: false,
            show_fan_menu: false,
            show_expense_modal: false,
            show_income_modal: false,
            show_payment_modal: false,
            auto_backup_hours: 12,
            evidence_viewer: None,
            rate_history: Vec::new(),
            activity: Vec::new(),
            recurring_kind: RecurringKind::Payment,
        };
        if let Ok(repo) = state.repo.lock() {
            state.pin_hash = repo.get_setting(PIN_HASH_SETTING).ok().flatten();
            let seen_whats_new = repo
                .get_setting(WHATS_NEW_SEEN_SETTING)
                .ok()
                .flatten()
                .unwrap_or_default();
            let (local_code, _) = crate::platform::local_version();
            let seen_code: i64 = seen_whats_new.parse().unwrap_or(0);
            state.show_whats_new = seen_code != local_code;
            state.text_scale = repo
                .get_setting(TEXT_SCALE_SETTING)
                .ok()
                .flatten()
                .unwrap_or_else(|| "normal".to_owned());
            let mut themes = crate::theme::builtin_themes();
            themes.extend(crate::theme::load_installed_themes());
            state.themes = themes;
            state.theme_id = repo
                .get_setting(THEME_SETTING)
                .ok()
                .flatten()
                .map(|value| crate::theme::resolve(&value, &state.themes).id.clone())
                .unwrap_or_else(|| crate::theme::default_theme_id().to_owned());
            state.biometric_enabled = repo
                .get_setting(BIOMETRIC_SETTING)
                .ok()
                .flatten()
                .as_deref()
                == Some("1");
            state.auto_backup_hours = repo
                .get_setting(AUTO_BACKUP_INTERVAL_SETTING)
                .ok()
                .flatten()
                .and_then(|value| value.parse().ok())
                .unwrap_or(12);
            #[cfg(feature = "self-update")]
            {
                state.update_available = repo
                    .get_setting(UPDATE_AVAILABLE_SETTING)
                    .ok()
                    .flatten()
                    .filter(|v| !v.is_empty());
            }
        }
        state.locked = state.pin_hash.is_some();
        state.seed_categories();
        state.seed_income_categories();
        state.refresh();
        state
    }

    fn seed_categories(&self) {
        let seeds = [
            ("Comida", "🍔", "#e76f51"),
            ("Transporte", "🚗", "#2a9d8f"),
            ("Hogar", "🏠", "#e9c46a"),
            ("Familia", "👨‍👩‍👧", "#c77dff"),
            ("Ocio", "🎬", "#8e7dbe"),
            ("Salud", "💊", "#57a6a1"),
            ("Otros", "📦", "#888888"),
        ];
        let Ok(repo) = self.repo.lock() else {
            return;
        };
        for (name, icon, color) in seeds {
            let _ = repo.ensure_category(name, Some(icon), color);
        }
    }

    fn seed_income_categories(&mut self) {
        let seeds = [
            ("Sueldo", "💼", "#2dd4a7"),
            ("Freelance", "🧑‍💻", "#4f8cff"),
            ("Ventas", "🛒", "#e9c46a"),
            ("Regalos", "🎁", "#e76f51"),
            ("Otros", "📦", "#888888"),
        ];
        let Ok(repo) = self.repo.lock() else {
            return;
        };
        if repo
            .income_categories()
            .map(|c| c.is_empty())
            .unwrap_or(false)
        {
            for (name, icon, color) in seeds {
                let _ = repo.add_income_category(name, Some(icon), color);
            }
        }
    }

    pub fn refresh(&mut self) {
        let Ok(repo) = self.repo.lock() else {
            return;
        };
        if let Ok(categories) = repo.categories() {
            self.categories = categories;
        }
        if let Ok(categories) = repo.income_categories() {
            self.income_categories = categories;
        }
        if let Ok(payments) = repo.recurring_payments() {
            self.payments = payments;
        }
        if let Ok(accounts) = repo.accounts() {
            self.accounts = accounts;
        }
        if let Ok(cards) = repo.cards() {
            self.cards = cards;
        }
        if let Ok(budgets) = repo.budgets() {
            self.budgets = budgets;
        }
        if let Ok(history) = repo.rate_details() {
            self.rate_history = history;
        }
        if let Ok(activity) = repo.activities(300) {
            self.activity = activity;
        }
        if let Some((from, to)) = history_range() {
            if let Ok(transfers) = repo.transfers_between(from, to) {
                self.transfer_history = transfers;
            }
            if let Ok(topups) = repo.card_topups_between(from, to) {
                self.topup_history = topups;
            }
        }
        if self.budget_category_id.is_none() {
            self.budget_category_id = self.categories.first().map(|category| category.id);
        }
        if let Ok(Some(rate)) = repo.get_setting(RATE_SETTING) {
            self.exchange_rate_cents = rate.parse().unwrap_or(0);
        }
        let today = Local::now().date_naive();
        if let Ok(Some((_, rate))) = repo.rate_on(today) {
            self.exchange_rate_cents = rate;
        }
        if self.rate_input.is_empty() {
            self.rate_input = input_from_cents(self.exchange_rate_cents);
        }
        #[cfg(feature = "self-update")]
        {
            if self.update_url.is_empty()
                && let Ok(Some(url)) = repo.get_setting(UPDATE_URL_SETTING)
            {
                self.update_url = url;
            }
            self.update_available = load_update_available(&repo);
        }
        let from = NaiveDate::from_ymd_opt(2000, 1, 1).expect("valid date");
        let to = NaiveDate::from_ymd_opt(2100, 12, 31).expect("valid date");
        if let Ok(expenses) = repo.expenses_between(from, to) {
            self.expenses = expenses;
        }
        if let Ok(incomes) = repo.incomes_between(from, to) {
            self.incomes = incomes;
        }
        if self.category_id.is_none() {
            self.category_id = self.categories.first().map(|category| category.id);
        }
        if self.income_category_id.is_none() {
            self.income_category_id = self.income_categories.first().map(|category| category.id);
        }
        if self.payment_category_id.is_none() {
            self.payment_category_id = self.categories.first().map(|category| category.id);
        }
    }

    pub fn set_view(&mut self, view: View) {
        self.view = view;
        self.show_fan_menu = false;
        self.expense_account = None;
        self.income_account = None;
        self.feedback = None;
        self.toast = None;
        self.expense_rate_input.clear();
        self.income_rate_input.clear();
        self.editing_expense = None;
        self.editing_income = None;
        self.evidence_viewer = None;
        self.pending_delete = None;
        self.pending_abono = None;
        // Al entrar a la vista de Transfer se preserva editing_transfer (si se
        // precargó con begin_edit_transfer). Al salir de Transfer a otra vista
        // se limpian los campos y la edición.
        if view != View::Transfer {
            self.transfer_from_account = None;
            self.transfer_to_account = None;
            self.transfer_amount.clear();
            self.transfer_date = Local::now().date_naive().to_string();
            self.editing_transfer = None;
        }
        self.account_bank_custom.clear();
        self.show_bank_custom = false;
        self.topup_from_account = None;
        self.topup_to_card = None;
        self.topup_amount.clear();
    }

    pub fn set_show_fan_menu(&mut self, open: bool) {
        self.show_fan_menu = open;
    }

    pub fn apply_account_balance(&mut self, account_id: AccountId, balance_cents: i64) -> bool {
        let result = self.repo.lock().map_err(|_| ()).and_then(|repo| {
            repo.update_account_balance(account_id, balance_cents)
                .map_err(|_| ())
        });
        result.is_ok()
    }

    /// Texto del aviso de confirmación; `None` cuando no hay borrado pendiente.
    pub fn pending_delete_message(&self) -> Option<String> {
        let target = self.pending_delete.clone()?;
        let (label, detail) = match target {
            PendingDelete::Expense(id) => (
                "el gasto",
                self.expenses
                    .iter()
                    .find(|item| item.id == id)
                    .and_then(|item| item.note.clone())
                    .unwrap_or_else(|| "seleccionado".into()),
            ),
            PendingDelete::Income(id) => (
                "el ingreso",
                self.incomes
                    .iter()
                    .find(|item| item.id == id)
                    .and_then(|item| item.note.clone())
                    .unwrap_or_else(|| "seleccionado".into()),
            ),
            PendingDelete::Payment(id) => (
                "el pago",
                self.payments
                    .iter()
                    .find(|item| item.id == id)
                    .map(|item| item.name.clone())
                    .unwrap_or_else(|| "seleccionado".into()),
            ),
            PendingDelete::Transfer(_) => ("la transferencia", "seleccionada".into()),
        };
        Some(format!(
            "¿Eliminar {label} «{detail}»? Esta acción no se puede deshacer."
        ))
    }

    pub fn clear_toast(&mut self) {
        self.toast = None;
    }

    pub fn dismiss_whats_new(&mut self) {
        let (local_code, _) = crate::platform::local_version();
        if let Ok(repo) = self.repo.lock() {
            let _ = repo.set_setting(WHATS_NEW_SEEN_SETTING, &local_code.to_string());
        }
        self.show_whats_new = false;
    }

    pub fn open_whats_new(&mut self) {
        self.show_whats_new = true;
    }

    fn log_activity(
        &self,
        kind: ActivityKind,
        entity_id: i64,
        summary: impl Into<String>,
        amount_cents: i64,
        currency: Option<&str>,
    ) {
        if let Ok(repo) = self.repo.lock() {
            let _ = repo.insert_activity(kind, entity_id, &summary.into(), amount_cents, currency);
        }
    }

    #[cfg(feature = "self-update")]
    pub fn set_update_url(&mut self, value: String) {
        self.update_url = value;
        self.update_status = None;
    }

    /// El importe de una compra Cashea es la inicial más todas las cuotas.
    pub fn sync_cashea_total(&mut self) {
        let initial = self.cashea_initial.trim().parse::<i64>().unwrap_or(0);
        let count = self
            .cashea_installments
            .trim()
            .parse::<i64>()
            .unwrap_or(0)
            .clamp(0, 12);
        let installment = self.cashea_installment.trim().parse::<i64>().unwrap_or(0);
        self.payment_amount = (initial + count * installment).to_string();
    }

    #[cfg(feature = "self-update")]
    pub fn prepare_update(&mut self) -> Result<UpdateSource, String> {
        let base = if self.update_url.trim().is_empty() {
            String::new()
        } else {
            platform::validate_update_base_url(&self.update_url)?
        };
        if let Ok(repo) = self.repo.lock() {
            let _ = repo.set_setting(UPDATE_URL_SETTING, &base);
        }
        self.prepare_update_source()
    }

    #[cfg(feature = "self-update")]
    pub fn update_app(&mut self, progress: &(dyn Fn(UpdateProgress) + Send + Sync)) {
        let source = match self.prepare_update() {
            Ok(source) => source,
            Err(message) => {
                self.update_status = Some(message);
                return;
            }
        };
        self.update_status = Some("Buscando actualización…".into());
        self.update_status = Some(match platform::install_update(&source, progress) {
            Ok(message) | Err(message) => message,
        });
    }

    #[cfg(feature = "self-update")]
    pub fn resolve_update_for_download(&self) -> Result<crate::platform::ResolvedUpdate, String> {
        let source = self.prepare_update_source()?;
        crate::platform::resolve_update(&source)
    }

    #[cfg(feature = "self-update")]
    fn prepare_update_source(&self) -> Result<UpdateSource, String> {
        let base = self.update_url.trim().trim_end_matches('/').to_owned();
        if base.is_empty() {
            return Ok(UpdateSource::GitHub);
        }
        Ok(UpdateSource::Local(platform::validate_update_base_url(
            &self.update_url,
        )?))
    }

    #[cfg(feature = "self-update")]
    pub fn finish_background_download(&mut self, status: &str, message: &str) {
        match status {
            "started" => {
                self.update_downloading = true;
                self.update_status = Some(message.to_owned());
            }
            "completed" => {
                self.update_downloading = false;
                self.update_status = Some(message.to_owned());
                self.refresh();
            }
            _ => {
                self.update_downloading = false;
                self.update_status = Some(message.to_owned());
            }
        }
    }

    pub fn set_entry_currency(&mut self, currency: EntryCurrency) {
        self.entry_currency = currency;
        self.feedback = None;
    }

    pub fn set_income_entry_currency(&mut self, currency: EntryCurrency) {
        self.income_entry_currency = currency;
        self.feedback = None;
    }

    /// Tasa vigente en `day`: la del día o la última anterior.
    pub fn rate_for(&self, day: NaiveDate) -> Option<(NaiveDate, i64)> {
        let historic = self
            .repo
            .lock()
            .ok()
            .and_then(|repo| repo.rate_on(day).ok().flatten());
        historic
            .or_else(|| (self.exchange_rate_cents > 0).then_some((day, self.exchange_rate_cents)))
    }

    pub fn rate_value_for(&self, day: NaiveDate) -> Option<i64> {
        self.rate_for(day).map(|(_, rate)| rate)
    }

    fn convert_for(currency: EntryCurrency, cents: i64, rate: i64) -> Option<i64> {
        match currency {
            EntryCurrency::Usd => Some(cents),
            EntryCurrency::Ves => ves_to_usd(cents, rate),
        }
    }

    pub fn to_usd(&self, cents: i64, day: NaiveDate) -> Option<i64> {
        if self.entry_currency == EntryCurrency::Usd {
            return Some(cents);
        }
        let rate = self.rate_value_for(day)?;
        Self::convert_for(self.entry_currency, cents, rate)
    }

    pub fn convert_amount(&self, cents: i64, rate: i64) -> Option<i64> {
        Self::convert_for(self.entry_currency, cents, rate)
    }

    pub fn income_to_usd(&self, cents: i64, day: NaiveDate) -> Option<i64> {
        if self.income_entry_currency == EntryCurrency::Usd {
            return Some(cents);
        }
        let rate = self.rate_value_for(day)?;
        Self::convert_for(self.income_entry_currency, cents, rate)
    }

    pub fn convert_income_amount(&self, cents: i64, rate: i64) -> Option<i64> {
        Self::convert_for(self.income_entry_currency, cents, rate)
    }

    pub fn update_rate_from_api(&mut self) {
        match platform::fetch_exchange_rate() {
            Some((rate, day, source)) => {
                self.exchange_rate_cents = rate;
                self.rate_input = input_from_cents(rate);
                if let Ok(repo) = self.repo.lock() {
                    let _ = repo.set_setting(RATE_SETTING, &rate.to_string());
                    let _ = repo.set_rate_for_day(day, rate, source);
                }
                self.refresh();
                self.feedback = Some(format!("Tasa actualizada: {}", format_rate(rate)));
            }
            None => {
                self.feedback = Some("No se pudo consultar la tasa; escríbela manualmente".into());
            }
        }
    }

    pub fn save_rate(&mut self) {
        let Some(cents) = parse_cents(&self.rate_input) else {
            self.feedback = Some("Escribe una tasa válida, por ejemplo 857,89".into());
            return;
        };
        self.exchange_rate_cents = cents;
        self.rate_input = input_from_cents(cents);
        let today = Local::now().date_naive();
        if let Ok(repo) = self.repo.lock() {
            let _ = repo.set_setting(RATE_SETTING, &cents.to_string());
            let _ = repo.set_rate_for_day(today, cents, "manual");
        }
        self.feedback = Some(format!("Tasa guardada: {}", format_rate(cents)));
    }

    pub fn attach_evidence(&mut self, name: String, bytes: &[u8]) {
        match platform::save_evidence(bytes, &name) {
            Ok((path, name)) => {
                self.evidence_path = Some(path);
                self.evidence_name = Some(name);
                self.feedback = Some("Evidencia adjuntada".into());
            }
            Err(error) => self.feedback = Some(format!("No se pudo guardar la imagen: {error}")),
        }
    }

    pub fn clear_evidence(&mut self) {
        self.evidence_path = None;
        self.evidence_name = None;
    }

    pub fn add_expense(&mut self) {
        let day = NaiveDate::parse_from_str(&self.expense_date, "%Y-%m-%d")
            .unwrap_or_else(|_| Local::now().date_naive());
        let raw_rate = self.expense_rate_input.trim();
        let manual_rate = if raw_rate.is_empty() {
            None
        } else {
            match parse_cents(raw_rate) {
                Some(rate) => Some(rate),
                None => {
                    self.feedback = Some("Escribe una tasa válida, por ejemplo 857,89".into());
                    return;
                }
            }
        };
        let split = self.expense_method == MovementMethod::Mixed;
        let (cents, split_cash_input, split_transfer_input) = if split {
            let (Some(cash), Some(transfer)) = (
                parse_cents(&self.split_cash),
                parse_cents(&self.split_transfer),
            ) else {
                self.feedback = Some("Escribe las partes en efectivo y transferencia".into());
                return;
            };
            if cash <= 0 || transfer <= 0 {
                self.feedback = Some("Cada parte del gasto debe ser mayor a 0".into());
                return;
            }
            (cash + transfer, Some(cash), Some(transfer))
        } else {
            let Some(cents) = parse_cents(&self.amount) else {
                self.feedback = Some("Escribe un importe válido, por ejemplo 12.50".into());
                return;
            };
            (cents, None, None)
        };
        let convert = |cents: i64| match manual_rate {
            Some(rate) => self.convert_amount(cents, rate),
            None => self.to_usd(cents, day),
        };
        let Some(usd_cents) = (match (split_cash_input, split_transfer_input) {
            (Some(cash), Some(transfer)) => convert(cash)
                .zip(convert(transfer))
                .map(|(cash, transfer)| cash + transfer),
            _ => convert(cents),
        }) else {
            self.feedback = Some("Configura la tasa del dólar para convertir bolívares".into());
            return;
        };
        let Some(category_id) = self.category_id else {
            self.feedback = Some("Elige una categoría".into());
            return;
        };
        let currency = match Currency::new(DEFAULT_CURRENCY) {
            Ok(currency) => currency,
            Err(error) => {
                self.feedback = Some(error.to_string());
                return;
            }
        };
        let amount = match Money::new(usd_cents, currency) {
            Ok(amount) => amount,
            Err(error) => {
                self.feedback = Some(error.to_string());
                return;
            }
        };
        let (rate_day, rate_cents) = match manual_rate {
            Some(rate) => (Some(day), Some(rate)),
            None => self.rate_for(day).unzip(),
        };
        let (original_amount_cents, original_currency) =
            if self.entry_currency == EntryCurrency::Ves {
                (Some(cents), Some("VES".to_owned()))
            } else {
                (None, None)
            };
        let account_id = if self.expense_method.uses_account() {
            self.expense_account
        } else {
            None
        };
        let new = NewExpense {
            amount: amount.clone(),
            category_id,
            account_id,
            note: (!self.note.trim().is_empty()).then(|| self.note.trim().to_owned()),
            spent_at: local_moment_at(day),
            local_date: day,
            evidence_path: self.evidence_path.clone(),
            rate_cents,
            rate_day: rate_day.map(|value| value.to_string()),
            method: self.expense_method,
            original_amount_cents,
            original_currency,
            split_cash_cents: split_cash_input,
            split_transfer_cents: split_transfer_input,
        };

        let editing = self.editing_expense;
        // Valores originales del gasto para revertir su saldo anterior al editar
        let (
            old_account_id,
            old_amount_cents,
            old_original_amount_cents,
            old_original_currency,
            old_rate_cents,
            old_local_date,
        ) = if let Some(id) = editing {
            match self.expenses.iter().find(|item| item.id == id).cloned() {
                Some(expense) => (
                    expense.account_id,
                    expense.amount.cents(),
                    expense.original_amount_cents,
                    expense.original_currency.clone(),
                    expense.rate_cents,
                    expense.local_date,
                ),
                None => (None, 0, None, None, None, day),
            }
        } else {
            (None, 0, None, None, None, day)
        };
        let result = if let Some(id) = editing {
            match self.expenses.iter().find(|item| item.id == id).cloned() {
                Some(mut expense) => {
                    expense.amount = amount.clone();
                    expense.category_id = category_id;
                    expense.account_id = account_id;
                    expense.note = new.note.clone();
                    expense.spent_at = new.spent_at;
                    expense.local_date = new.local_date;
                    expense.evidence_path = new.evidence_path.clone();
                    expense.rate_cents = new.rate_cents;
                    expense.rate_day = new.rate_day.clone();
                    expense.method = new.method;
                    expense.original_amount_cents = new.original_amount_cents;
                    expense.original_currency = new.original_currency.clone();
                    expense.split_cash_cents = new.split_cash_cents;
                    expense.split_transfer_cents = new.split_transfer_cents;
                    self.repo
                        .lock()
                        .map_err(|_| ())
                        .and_then(|repo| repo.update_expense(&expense).map(|_| id).map_err(|_| ()))
                }
                None => Err(()),
            }
        } else {
            self.repo
                .lock()
                .map_err(|_| ())
                .and_then(|repo| repo.insert_expense(&new).map_err(|_| ()))
        };

        match result {
            Ok(id) => {
                self.log_activity(
                    if editing.is_some() {
                        ActivityKind::ExpenseUpdated
                    } else {
                        ActivityKind::ExpenseCreated
                    },
                    id.get(),
                    new.note.clone().unwrap_or_else(|| "Gasto".into()),
                    usd_cents,
                    Some("USD"),
                );
                if let Some(rate) = manual_rate
                    && let Ok(repo) = self.repo.lock()
                {
                    let _ = repo.set_rate_for_day(day, rate, "manual_gasto");
                }
                // Revertir el descuento previo de la cuenta original al editar
                if let Some(old_account_id) = old_account_id
                    && let Some(old_account) = self
                        .accounts
                        .iter()
                        .find(|a| a.id == old_account_id)
                        .cloned()
                {
                    let old_usd_cents = if old_original_currency.as_deref() == Some("VES") {
                        self.to_usd(old_amount_cents, old_local_date)
                            .unwrap_or(old_amount_cents)
                    } else {
                        old_amount_cents
                    };
                    let old_mag = movement_account_magnitude(
                        old_amount_cents,
                        old_original_amount_cents,
                        old_original_currency.as_deref(),
                        old_usd_cents,
                        old_rate_cents,
                        &old_account,
                    );
                    let _ = self.repo.lock().map_err(|_| ()).and_then(|repo| {
                        repo.update_account_balance(
                            old_account_id,
                            old_account.balance_cents + old_mag,
                        )
                        .map_err(|_| ())
                    });
                }
                if let Some(account_id) = new.account_id
                    && let Some(account) =
                        self.accounts.iter().find(|a| a.id == account_id).cloned()
                {
                    let mag = if split {
                        let transfer_cents = split_transfer_input.unwrap_or(0);
                        let transfer_usd = convert(transfer_cents).unwrap_or(usd_cents);
                        movement_account_magnitude(
                            transfer_cents,
                            Some(transfer_cents),
                            new.original_currency.as_deref(),
                            transfer_usd,
                            rate_cents,
                            &account,
                        )
                    } else {
                        movement_account_magnitude(
                            cents,
                            original_amount_cents,
                            new.original_currency.as_deref(),
                            usd_cents,
                            rate_cents,
                            &account,
                        )
                    };
                    let _ = self.apply_account_balance(account_id, account.balance_cents - mag);
                }
                self.amount.clear();
                self.note.clear();
                self.expense_rate_input.clear();
                self.split_cash.clear();
                self.split_transfer.clear();
                self.clear_evidence();
                self.editing_expense = None;
                self.show_expense_modal = false;
                self.refresh();
                self.view = View::Add;
                self.feedback = None;
                self.toast = Some(if editing.is_some() {
                    "Gasto actualizado".into()
                } else {
                    "Gasto guardado".into()
                });
            }
            Err(()) => self.feedback = Some("No se pudo guardar el gasto".into()),
        }
    }

    pub fn open_expense_modal(&mut self) {
        self.reset_expense_form();
        self.show_expense_modal = true;
    }

    pub fn close_expense_modal(&mut self) {
        self.show_expense_modal = false;
        self.reset_expense_form();
    }

    pub fn reset_expense_form(&mut self) {
        self.amount.clear();
        self.note.clear();
        self.expense_date = Local::now().date_naive().to_string();
        self.expense_rate_input.clear();
        self.split_cash.clear();
        self.split_transfer.clear();
        self.clear_evidence();
        self.category_id = None;
        self.expense_method = MovementMethod::Other;
        self.expense_account = None;
        self.entry_currency = EntryCurrency::Usd;
        self.editing_expense = None;
        self.feedback = None;
    }

    /// Retorna los gastos agrupados por día, ordenados del más reciente al más antiguo.
    pub fn expenses_by_day(&self) -> Vec<(String, Vec<finance_core::Expense>)> {
        let mut by_day: std::collections::BTreeMap<String, Vec<finance_core::Expense>> =
            std::collections::BTreeMap::new();
        for expense in self.expenses.iter() {
            let day = crate::state::format_date(expense.local_date);
            by_day.entry(day).or_default().push(expense.clone());
        }
        let mut result: Vec<(String, Vec<finance_core::Expense>)> = by_day.into_iter().collect();
        result.sort_by(|a, b| b.0.cmp(&a.0));
        result
    }

    pub fn open_income_modal(&mut self) {
        self.reset_income_form();
        self.show_income_modal = true;
    }

    pub fn close_income_modal(&mut self) {
        self.show_income_modal = false;
        self.reset_income_form();
    }

    pub fn reset_income_form(&mut self) {
        self.income_amount.clear();
        self.income_note.clear();
        self.income_date = Local::now().date_naive().to_string();
        self.income_rate_input.clear();
        self.income_category_id = None;
        self.income_method = MovementMethod::Other;
        self.income_account = None;
        self.income_entry_currency = EntryCurrency::Usd;
        self.editing_income = None;
        self.feedback = None;
    }

    /// Retorna los ingresos agrupados por día, ordenados del más reciente al más antiguo.
    pub fn incomes_by_day(&self) -> Vec<(String, Vec<finance_core::Income>)> {
        let mut by_day: std::collections::BTreeMap<String, Vec<finance_core::Income>> =
            std::collections::BTreeMap::new();
        for income in self.incomes.iter() {
            let day = crate::state::format_date(income.local_date);
            by_day.entry(day).or_default().push(income.clone());
        }
        let mut result: Vec<(String, Vec<finance_core::Income>)> = by_day.into_iter().collect();
        result.sort_by(|a, b| b.0.cmp(&a.0));
        result
    }

    pub fn open_payment_modal(&mut self) {
        self.reset_payment_form();
        self.show_payment_modal = true;
    }

    pub fn close_payment_modal(&mut self) {
        self.show_payment_modal = false;
        self.reset_payment_form();
    }

    pub fn reset_payment_form(&mut self) {
        self.payment_name.clear();
        self.payment_amount.clear();
        self.payment_date = Local::now().date_naive().to_string();
        self.payment_note.clear();
        self.entry_currency = EntryCurrency::Usd;
        self.payment_method = PaymentMethod::Other;
        self.payment_category_id = None;
        self.payment_kind = PaymentKind::Monthly;
        self.payment_no_due = false;
        self.payment_due_day_last = false;
        self.payment_start_next_month = false;
        self.expense_rate_input.clear();
        self.clear_evidence();
        self.feedback = None;
    }

    /// Retorna los pagos agrupados por día, ordenados del más reciente al más antiguo.
    pub fn payments_by_day(&self) -> Vec<(String, Vec<&finance_core::RecurringPayment>)> {
        use chrono::Local;
        let mut by_day: std::collections::BTreeMap<String, Vec<&finance_core::RecurringPayment>> =
            std::collections::BTreeMap::new();
        for payment in self.payments.iter() {
            let day = if let Some(d) = payment.due_date {
                crate::state::format_date(d)
            } else if payment.no_due_date {
                "Sin fecha".to_owned()
            } else {
                let today = Local::now().date_naive();
                crate::state::format_date(today)
            };
            by_day.entry(day).or_default().push(payment);
        }
        let mut result: Vec<(String, Vec<&finance_core::RecurringPayment>)> =
            by_day.into_iter().collect();
        result.sort_by(|a, b| b.0.cmp(&a.0));
        result
    }

    /// Transferencias agrupadas por día (fecha de ocurrida), más reciente primero.
    pub fn transfers_by_day(&self) -> Vec<(String, Vec<&Transfer>)> {
        let mut by_day: std::collections::BTreeMap<NaiveDate, Vec<&Transfer>> =
            std::collections::BTreeMap::new();
        for transfer in self.transfer_history.iter() {
            let day = transfer
                .occurred_at
                .split('T')
                .next()
                .and_then(|raw| raw.parse::<NaiveDate>().ok())
                .unwrap_or_else(|| Local::now().date_naive());
            by_day.entry(day).or_default().push(transfer);
        }
        by_day
            .into_iter()
            .rev()
            .map(|(day, transfers)| (format_date(day), transfers))
            .collect()
    }

    /// Nombre de una cuenta por su id, para mostrar el historial de transferencias.
    pub fn account_name(&self, id: AccountId) -> String {
        self.accounts
            .iter()
            .find(|account| account.id == id)
            .map(|account| account.name.clone())
            .unwrap_or_else(|| "Cuenta".to_owned())
    }

    /// Nombre de una tarjeta por su id, para mostrar el historial de recargas.
    pub fn card_name(&self, id: CardId) -> String {
        self.cards
            .iter()
            .find(|card| card.id == id)
            .map(|card| card.name.clone())
            .unwrap_or_else(|| "Tarjeta".to_owned())
    }

    /// Recargas agrupadas por día (fecha de ocurrida), más reciente primero.
    pub fn topups_by_day(&self) -> Vec<(String, Vec<&CardTopUp>)> {
        let mut by_day: std::collections::BTreeMap<NaiveDate, Vec<&CardTopUp>> =
            std::collections::BTreeMap::new();
        for topup in self.topup_history.iter() {
            let day = topup
                .occurred_at
                .split('T')
                .next()
                .and_then(|raw| raw.parse::<NaiveDate>().ok())
                .unwrap_or_else(|| Local::now().date_naive());
            by_day.entry(day).or_default().push(topup);
        }
        by_day
            .into_iter()
            .rev()
            .map(|(day, topups)| (format_date(day), topups))
            .collect()
    }

    /// Monto de una recarga en su moneda y, si es en bolívares, el
    /// equivalente en dólares del día de la operación.
    pub fn topup_amount_display(&self, topup: &CardTopUp) -> (String, Option<String>) {
        let day = topup
            .occurred_at
            .split('T')
            .next()
            .and_then(|raw| raw.parse::<NaiveDate>().ok());
        let base = money_in(topup.amount_cents, topup.currency.as_str());
        let converted = if topup.currency.as_str() == "VES" {
            day.and_then(|date| self.rate_value_for(date))
                .and_then(|rate| ves_to_usd(topup.amount_cents, rate))
                .map(money_usd)
        } else {
            None
        };
        (base, converted)
    }

    /// Monto de una transferencia en su moneda y, si es en bolívares, el
    /// equivalente en dólares del día de la operación.
    pub fn transfer_amount_display(&self, transfer: &Transfer) -> (String, Option<String>) {
        let day = transfer
            .occurred_at
            .split('T')
            .next()
            .and_then(|raw| raw.parse::<NaiveDate>().ok());
        let base = money_in(transfer.amount_cents, transfer.currency.as_str());
        let converted = if transfer.currency.as_str() == "VES" {
            day.and_then(|date| self.rate_value_for(date))
                .and_then(|rate| ves_to_usd(transfer.amount_cents, rate))
                .map(money_usd)
        } else {
            None
        };
        (base, converted)
    }

    pub fn request_remove_expense(&mut self, id: ExpenseId) {
        self.pending_delete = Some(PendingDelete::Expense(id));
    }

    pub fn remove_expense(&mut self, id: ExpenseId) -> bool {
        let expense = self.expenses.iter().find(|item| item.id == id).cloned();
        let result = self
            .repo
            .lock()
            .map_err(|_| ())
            .and_then(|repo| repo.delete_expense(id).map_err(|_| ()));
        if result.is_err() {
            return false;
        }
        if let Some(expense) = expense {
            if let Some(path) = expense.evidence_path {
                platform::delete_evidence(&path);
            }
            let usd_cents = if expense.original_currency.as_deref() == Some("VES") {
                self.to_usd(expense.amount.cents(), expense.local_date)
                    .unwrap_or(expense.amount.cents())
            } else {
                expense.amount.cents()
            };
            self.log_activity(
                ActivityKind::ExpenseDeleted,
                id.get(),
                expense.note.unwrap_or_else(|| "Gasto".into()),
                usd_cents,
                expense.original_currency.as_deref(),
            );
            // Devolver el saldo a la cuenta si el gasto tenía una asignada
            if let Some(account_id) = expense.account_id
                && let Some(account) = self.accounts.iter().find(|a| a.id == account_id).cloned()
            {
                let mag = movement_account_magnitude(
                    expense.amount.cents(),
                    expense.original_amount_cents,
                    expense.original_currency.as_deref(),
                    usd_cents,
                    expense.rate_cents,
                    &account,
                );
                let _ = self.apply_account_balance(account_id, account.balance_cents + mag);
            }
        }
        self.refresh();
        true
    }

    /// Una devolución conserva el gasto y crea el ingreso inverso, para que el
    /// historial no pierda información y el balance vuelva a cuadrar.
    pub fn refund_expense(&mut self, id: ExpenseId) {
        let Some(expense) = self.expenses.iter().find(|item| item.id == id).cloned() else {
            return;
        };
        let Some(category_id) = self
            .income_categories
            .iter()
            .find(|category| category.name.trim().eq_ignore_ascii_case("otros"))
            .or_else(|| self.income_categories.first())
            .map(|category| category.id)
        else {
            self.feedback = Some("No hay categoría de ingreso para la devolución".into());
            return;
        };
        let original = expense
            .note
            .as_deref()
            .unwrap_or("")
            .trim()
            .chars()
            .take(185)
            .collect::<String>();
        let detail = if original.is_empty() {
            "gasto sin nota".to_owned()
        } else {
            original
        };
        let refund_amount = expense.amount.cents();
        let new = NewIncome {
            amount: expense.amount,
            category_id,
            account_id: expense.account_id,
            note: Some(format!("Devolución de {detail}")),
            received_at: expense.spent_at,
            local_date: expense.local_date,
            rate_cents: expense.rate_cents,
            rate_day: expense.rate_day.clone(),
            method: expense.method,
            original_amount_cents: expense.original_amount_cents,
            original_currency: expense.original_currency.clone(),
        };
        let result = self
            .repo
            .lock()
            .map_err(|_| ())
            .and_then(|repo| repo.insert_income(&new).map_err(|_| ()));
        match result {
            Ok(_) => {
                self.log_activity(
                    ActivityKind::ExpenseRefunded,
                    expense.id.get(),
                    format!("Devolución de {detail}"),
                    refund_amount,
                    Some("USD"),
                );
                self.refresh();
                self.toast = Some("Devolución registrada como ingreso".into());
            }
            Err(()) => self.feedback = Some("No se pudo registrar la devolución".into()),
        }
    }

    pub fn add_income(&mut self) {
        let Some(cents) = parse_cents(&self.income_amount) else {
            self.feedback = Some("Escribe un importe válido, por ejemplo 12.50".into());
            return;
        };
        let day = NaiveDate::parse_from_str(&self.income_date, "%Y-%m-%d")
            .unwrap_or_else(|_| Local::now().date_naive());
        let raw_rate = self.income_rate_input.trim();
        let manual_rate = if raw_rate.is_empty() {
            None
        } else {
            match parse_cents(raw_rate) {
                Some(rate) => Some(rate),
                None => {
                    self.feedback = Some("Escribe una tasa válida, por ejemplo 857,89".into());
                    return;
                }
            }
        };
        let Some(usd_cents) = (match manual_rate {
            Some(rate) => self.convert_income_amount(cents, rate),
            None => self.income_to_usd(cents, day),
        }) else {
            self.feedback = Some("Configura la tasa del dólar para convertir bolívares".into());
            return;
        };
        let Some(category_id) = self.income_category_id else {
            self.feedback = Some("Elige una categoría de ingreso".into());
            return;
        };
        let Ok(currency) = Currency::new(DEFAULT_CURRENCY) else {
            return;
        };
        let Ok(amount) = Money::new(usd_cents, currency) else {
            return;
        };
        let (rate_day, rate_cents) = match manual_rate {
            Some(rate) => (Some(day), Some(rate)),
            None => self.rate_for(day).unzip(),
        };
        let (original_amount_cents, original_currency) =
            if self.income_entry_currency == EntryCurrency::Ves {
                (Some(cents), Some("VES".to_owned()))
            } else {
                (None, None)
            };
        let account_id = if self.income_method.uses_account() {
            self.income_account
        } else {
            None
        };
        let new = NewIncome {
            amount: amount.clone(),
            category_id,
            account_id,
            note: (!self.income_note.trim().is_empty()).then(|| self.income_note.trim().to_owned()),
            received_at: local_moment_at(day),
            local_date: day,
            rate_cents,
            rate_day: rate_day.map(|value| value.to_string()),
            method: self.income_method,
            original_amount_cents,
            original_currency,
        };

        let editing = self.editing_income;
        let result = if let Some(id) = editing {
            match self.incomes.iter().find(|item| item.id == id).cloned() {
                Some(mut income) => {
                    income.amount = amount.clone();
                    income.category_id = category_id;
                    income.account_id = account_id;
                    income.note = new.note.clone();
                    income.received_at = new.received_at;
                    income.local_date = new.local_date;
                    income.rate_cents = new.rate_cents;
                    income.rate_day = new.rate_day.clone();
                    income.method = new.method;
                    income.original_amount_cents = new.original_amount_cents;
                    income.original_currency = new.original_currency.clone();
                    let update_result =
                        self.repo.lock().map_err(|_| ()).and_then(|repo| {
                            repo.update_income(&income).map(|_| id).map_err(|_| ())
                        });
                    if let Some(account_id) = account_id
                        && let Some(account) =
                            self.accounts.iter().find(|a| a.id == account_id).cloned()
                    {
                        let old_mag = movement_account_magnitude(
                            income
                                .original_amount_cents
                                .unwrap_or(income.amount.cents()),
                            income.original_amount_cents,
                            income.original_currency.as_deref(),
                            income.amount.cents(),
                            income.rate_cents,
                            &account,
                        );
                        let mag = movement_account_magnitude(
                            cents,
                            original_amount_cents,
                            new.original_currency.as_deref(),
                            usd_cents,
                            rate_cents,
                            &account,
                        );
                        let _ = self.apply_account_balance(
                            account_id,
                            account.balance_cents - old_mag + mag,
                        );
                    }
                    update_result
                }
                None => Err(()),
            }
        } else {
            self.repo
                .lock()
                .map_err(|_| ())
                .and_then(|repo| repo.insert_income(&new).map_err(|_| ()))
        };

        match result {
            Ok(id) => {
                self.log_activity(
                    if editing.is_some() {
                        ActivityKind::IncomeUpdated
                    } else {
                        ActivityKind::IncomeCreated
                    },
                    id.get(),
                    new.note.clone().unwrap_or_else(|| "Ingreso".into()),
                    usd_cents,
                    Some("USD"),
                );
                if let Some(rate) = manual_rate
                    && let Ok(repo) = self.repo.lock()
                {
                    let _ = repo.set_rate_for_day(day, rate, "manual_ingreso");
                }
                if editing.is_none()
                    && let Some(account_id) = new.account_id
                    && let Some(account) =
                        self.accounts.iter().find(|a| a.id == account_id).cloned()
                {
                    let mag = movement_account_magnitude(
                        cents,
                        original_amount_cents,
                        new.original_currency.as_deref(),
                        usd_cents,
                        rate_cents,
                        &account,
                    );
                    let _ = self.apply_account_balance(account_id, account.balance_cents + mag);
                }
                self.income_amount.clear();
                self.income_note.clear();
                self.income_rate_input.clear();
                self.editing_income = None;
                self.refresh();
                self.view = View::Home;
                self.feedback = None;
                self.toast = Some(if editing.is_some() {
                    "Ingreso actualizado".into()
                } else {
                    "Ingreso guardado".into()
                });
            }
            Err(()) => self.feedback = Some("No se pudo guardar el ingreso".into()),
        }
    }

    pub fn request_remove_income(&mut self, id: IncomeId) {
        self.pending_delete = Some(PendingDelete::Income(id));
    }

    pub fn remove_income(&mut self, id: IncomeId) -> bool {
        let income = self.incomes.iter().find(|item| item.id == id).cloned();
        let result = self
            .repo
            .lock()
            .map_err(|_| ())
            .and_then(|repo| repo.delete_income(id).map_err(|_| ()));
        if result.is_err() {
            return false;
        }
        if let Some(income) = income {
            let usd_cents = if income.original_currency.as_deref() == Some("VES") {
                self.to_usd(income.amount.cents(), income.local_date)
                    .unwrap_or(income.amount.cents())
            } else {
                income.amount.cents()
            };
            self.log_activity(
                ActivityKind::IncomeDeleted,
                id.get(),
                income.note.unwrap_or_else(|| "Ingreso".into()),
                usd_cents,
                income.original_currency.as_deref(),
            );
        }
        self.refresh();
        true
    }

    /// Crea una categoría de gasto. Devuelve `true` si se guardó correctamente.
    pub fn add_category(&mut self) -> bool {
        let name = self.new_category_name.trim().to_owned();
        if name.is_empty() {
            self.feedback = Some("Escribe un nombre para la categoría".into());
            return false;
        }
        let color = if self.new_category_color.trim().is_empty() {
            "#4f8cff".to_owned()
        } else {
            self.new_category_color.trim().to_owned()
        };
        let result = self
            .repo
            .lock()
            .map_err(|_| ())
            .and_then(|repo| repo.add_category(&name, None, &color).map_err(|_| ()));
        match result {
            Ok(_) => {
                self.new_category_name.clear();
                self.new_category_color.clear();
                self.feedback = Some("Categoría creada".into());
                self.refresh();
                true
            }
            Err(()) => {
                self.feedback = Some("No se pudo crear la categoría".into());
                false
            }
        }
    }

    /// Crea una categoría de ingreso. Devuelve `true` si se guardó correctamente.
    pub fn add_income_category(&mut self) -> bool {
        let name = self.new_income_category_name.trim().to_owned();
        if name.is_empty() {
            self.feedback = Some("Escribe un nombre para la categoría de ingreso".into());
            return false;
        }
        let color = if self.new_income_category_color.trim().is_empty() {
            "#2dd4a7".to_owned()
        } else {
            self.new_income_category_color.trim().to_owned()
        };
        let result = self.repo.lock().map_err(|_| ()).and_then(|repo| {
            repo.add_income_category(&name, None, &color)
                .map_err(|_| ())
        });
        match result {
            Ok(_) => {
                self.new_income_category_name.clear();
                self.new_income_category_color.clear();
                self.feedback = Some("Categoría de ingreso creada".into());
                self.refresh();
                true
            }
            Err(()) => {
                self.feedback = Some("No se pudo crear la categoría de ingreso".into());
                false
            }
        }
    }

    /* ── Cuentas bancarias ── */

    /// Crea una cuenta. Devuelve `true` si se guardó correctamente.
    pub fn add_account(&mut self) -> bool {
        let name = self.account_name.trim().to_owned();
        if name.is_empty() {
            self.feedback = Some("Escribe el nombre de la cuenta".into());
            return false;
        }
        let bank = if self.show_bank_custom {
            self.account_bank_custom.trim().to_owned()
        } else {
            self.account_bank.trim().to_owned()
        };
        if bank.is_empty() {
            self.feedback = Some("Escribe el banco, por ejemplo Banco Venezuela".into());
            return false;
        }
        let Some(balance) = parse_cents_non_negative(&self.account_balance) else {
            self.feedback = Some("Escribe un saldo válido, por ejemplo 100.00".into());
            return false;
        };
        let currency = match self.account_currency {
            EntryCurrency::Usd => Currency::new("USD").unwrap(),
            EntryCurrency::Ves => Currency::new("VES").unwrap(),
        };
        let new = NewAccount {
            name,
            bank,
            currency,
            balance_cents: balance,
        };
        let result = self
            .repo
            .lock()
            .map_err(|_| ())
            .and_then(|repo| repo.add_account(&new).map_err(|_| ()));
        match result {
            Ok(_) => {
                self.account_name.clear();
                self.account_bank.clear();
                self.account_bank_custom.clear();
                self.account_balance.clear();
                self.account_currency = EntryCurrency::Usd;
                self.show_bank_custom = false;
                self.feedback = Some("Cuenta creada".into());
                self.refresh();
                true
            }
            Err(()) => {
                self.feedback = Some("No se pudo crear la cuenta".into());
                false
            }
        }
    }

    pub fn delete_account(&mut self, id: AccountId) {
        let result = self
            .repo
            .lock()
            .map_err(|_| ())
            .and_then(|repo| repo.delete_account(id).map_err(|_| ()));
        match result {
            Ok(true) => {
                self.feedback = Some("Cuenta eliminada".into());
                self.refresh();
            }
            Ok(false) => self.feedback = Some("No se encontró la cuenta".into()),
            Err(()) => self.feedback = Some("No se pudo eliminar la cuenta".into()),
        }
    }

    /* ── Tarjetas / billeteras ── */

    /// Crea una tarjeta. Devuelve `true` si se guardó correctamente.
    pub fn add_card(&mut self) -> bool {
        let name = self.card_name.trim().to_owned();
        if name.is_empty() {
            self.feedback = Some("Escribe el nombre de la tarjeta".into());
            return false;
        }
        let provider = self.card_provider.trim().to_owned();
        if provider.is_empty() {
            self.feedback = Some("Escribe el proveedor, por ejemplo Metro de Caracas".into());
            return false;
        }
        let Some(balance) = parse_cents_non_negative(&self.card_balance) else {
            self.feedback = Some("Escribe un saldo válido, por ejemplo 50.00".into());
            return false;
        };
        let currency = match self.card_currency {
            EntryCurrency::Usd => Currency::new("USD").unwrap(),
            EntryCurrency::Ves => Currency::new("VES").unwrap(),
        };
        let new = NewCard {
            name,
            provider,
            currency,
            balance_cents: balance,
        };
        let result = self
            .repo
            .lock()
            .map_err(|_| ())
            .and_then(|repo| repo.add_card(&new).map_err(|_| ()));
        match result {
            Ok(_) => {
                self.card_name.clear();
                self.card_provider.clear();
                self.card_balance.clear();
                self.card_currency = EntryCurrency::Usd;
                self.feedback = Some("Tarjeta creada".into());
                self.refresh();
                true
            }
            Err(()) => {
                self.feedback = Some("No se pudo crear la tarjeta".into());
                false
            }
        }
    }

    pub fn delete_card(&mut self, id: CardId) {
        let result = self
            .repo
            .lock()
            .map_err(|_| ())
            .and_then(|repo| repo.delete_card(id).map_err(|_| ()));
        match result {
            Ok(true) => {
                self.feedback = Some("Tarjeta eliminada".into());
                self.refresh();
            }
            Ok(false) => self.feedback = Some("No se encontró la tarjeta".into()),
            Err(()) => self.feedback = Some("No se pudo eliminar la tarjeta".into()),
        }
    }

    /* ── Transferencias entre cuentas ── */

    pub fn request_transfer(&mut self) {
        self.transfer_from_account = None;
        self.transfer_to_account = None;
        self.transfer_amount.clear();
        self.transfer_currency = EntryCurrency::Usd;
        self.feedback = None;
    }

    pub fn cancel_transfer(&mut self) {
        self.transfer_from_account = None;
        self.transfer_to_account = None;
        self.transfer_amount.clear();
        self.transfer_date = Local::now().date_naive().to_string();
        self.editing_transfer = None;
        self.feedback = None;
    }

    pub fn begin_edit_transfer(&mut self, id: TransferId) {
        let Some(repo) = self.repo.lock().ok() else {
            return;
        };
        let Ok(Some(original)) = repo.transfer_by_id(id) else {
            return;
        };
        self.editing_transfer = Some(id);
        self.transfer_from_account = Some(original.from_account_id);
        self.transfer_to_account = Some(original.to_account_id);
        self.transfer_amount = original.amount_cents.to_string();
        self.transfer_currency = match original.currency.as_str() {
            "VES" => EntryCurrency::Ves,
            _ => EntryCurrency::Usd,
        };
        // occurred_at guarda RFC3339; extraemos solo la fecha para el input.
        self.transfer_date = original
            .occurred_at
            .split('T')
            .next()
            .unwrap_or(&Local::now().date_naive().to_string())
            .to_owned();
        self.feedback = None;
    }

    pub fn confirm_transfer(&mut self) -> bool {
        let Some(from) = self.transfer_from_account else {
            self.feedback = Some("Elige la cuenta de origen".into());
            return false;
        };
        let Some(to) = self.transfer_to_account else {
            self.feedback = Some("Elige la cuenta de destino".into());
            return false;
        };
        if from == to {
            self.feedback = Some("La cuenta origen y destino deben ser distintas".into());
            return false;
        }
        let Some(amount) = parse_cents(&self.transfer_amount) else {
            self.feedback = Some("Escribe un importe válido, por ejemplo 2400.00".into());
            return false;
        };
        if amount <= 0 {
            self.feedback = Some("El importe debe ser mayor a 0".into());
            return false;
        }
        let currency = match self.transfer_currency {
            EntryCurrency::Usd => Currency::new("USD").unwrap(),
            EntryCurrency::Ves => Currency::new("VES").unwrap(),
        };
        let day = self
            .transfer_date
            .parse::<chrono::NaiveDate>()
            .unwrap_or_else(|_| Local::now().date_naive());
        let Some(usd_cents) = self.to_usd(amount, day) else {
            self.feedback = Some("Configura la tasa del dólar para convertir bolívares".into());
            return false;
        };
        let Some(from_acc) = self.accounts.iter().find(|a| a.id == from).cloned() else {
            self.feedback = Some("Cuenta de origen no encontrada".into());
            return false;
        };
        if usd_cents > from_acc.balance_cents {
            self.feedback = Some("Saldo insuficiente en la cuenta de origen".into());
            return false;
        }
        let editing = self.editing_transfer;
        let occurred_at = day
            .and_hms_opt(0, 0, 0)
            .unwrap_or_else(|| Utc::now().naive_utc())
            .and_utc()
            .to_rfc3339();

        let result = self.repo.lock().map_err(|_| ()).and_then(|repo| {
            let tx = repo.conn().unchecked_transaction().map_err(|_| ())?;

            let transfer_id = match editing {
                Some(id) => {
                    // Revertir la transferencia original: devolver dinero a las cuentas originales.
                    let Some(original) = repo.transfer_by_id(id).map_err(|_| ())? else {
                        return Err(());
                    };
                    let original_amount = original.amount_cents;

                    let Some(orig_from) = self
                        .accounts
                        .iter()
                        .find(|a| a.id == original.from_account_id)
                        .cloned()
                    else {
                        return Err(());
                    };
                    let orig_from_credited = orig_from.credited(original_amount);
                    let _ = repo
                        .update_account_balance(original.from_account_id, orig_from_credited)
                        .map_err(|_| ())?;
                    let Some(orig_to) = self
                        .accounts
                        .iter()
                        .find(|a| a.id == original.to_account_id)
                        .cloned()
                    else {
                        return Err(());
                    };
                    let orig_to_debited = orig_to.debited(original_amount).map_err(|_| ())?;
                    let _ = repo
                        .update_account_balance(original.to_account_id, orig_to_debited)
                        .map_err(|_| ())?;

                    // Aplicar la nueva transferencia.
                    let from_debited = from_acc.debited(amount).map_err(|_| ())?;
                    let _ = repo
                        .update_account_balance(from, from_debited)
                        .map_err(|_| ())?;
                    let Some(to_acc) = self.accounts.iter().find(|a| a.id == to).cloned() else {
                        return Err(());
                    };
                    let to_credited = to_acc.credited(amount);
                    let _ = repo
                        .update_account_balance(to, to_credited)
                        .map_err(|_| ())?;

                    let edit = EditTransfer {
                        from_account_id: from,
                        to_account_id: to,
                        amount_cents: amount,
                        currency: currency.clone(),
                        occurred_at: occurred_at.clone(),
                        note: None,
                    };
                    repo.update_transfer(id, &edit).map_err(|_| ())?;
                    let _ = repo.insert_activity(
                        ActivityKind::TransferUpdated,
                        id.get(),
                        &format!("Transferencia de {}", format_money(amount, &currency)),
                        usd_cents,
                        Some("USD"),
                    );
                    id
                }
                None => {
                    let new = NewTransfer {
                        from_account_id: from,
                        to_account_id: to,
                        amount_cents: amount,
                        currency: currency.clone(),
                        note: None,
                    };
                    let from_debited = from_acc.debited(amount).map_err(|_| ())?;
                    let _ = repo
                        .update_account_balance(from, from_debited)
                        .map_err(|_| ())?;
                    let Some(to_acc) = self.accounts.iter().find(|a| a.id == to).cloned() else {
                        return Err(());
                    };
                    let to_credited = to_acc.credited(amount);
                    let _ = repo
                        .update_account_balance(to, to_credited)
                        .map_err(|_| ())?;
                    let new_id = repo.insert_transfer(&new).map_err(|_| ())?;
                    let _ = repo.insert_activity(
                        ActivityKind::Transfer,
                        new_id.get(),
                        &format!("Transferencia de {}", format_money(amount, &currency)),
                        usd_cents,
                        Some("USD"),
                    );
                    new_id
                }
            };

            tx.commit().map_err(|_| ())?;
            Ok(transfer_id)
        });

        match result {
            Ok(_) => {
                self.transfer_from_account = None;
                self.transfer_to_account = None;
                self.transfer_amount.clear();
                self.transfer_date = Local::now().date_naive().to_string();
                self.editing_transfer = None;
                self.refresh();
                self.feedback = Some(if editing.is_some() {
                    "Transferencia actualizada".into()
                } else {
                    "Transferencia realizada".into()
                });
            }
            Err(()) => {
                self.feedback = Some("No se pudo realizar la transferencia".into());
                return false;
            }
        }
        true
    }

    /* ── Recargas a tarjetas ── */

    pub fn request_topup(&mut self) {
        self.topup_from_account = None;
        self.topup_to_card = None;
        self.topup_amount.clear();
        self.topup_currency = EntryCurrency::Usd;
        self.feedback = None;
    }

    pub fn cancel_topup(&mut self) {
        self.topup_from_account = None;
        self.topup_to_card = None;
        self.topup_amount.clear();
        self.feedback = None;
    }

    pub fn confirm_topup(&mut self) -> bool {
        let Some(from) = self.topup_from_account else {
            self.feedback = Some("Elige la cuenta de origen".into());
            return false;
        };
        let Some(to) = self.topup_to_card else {
            self.feedback = Some("Elige la tarjeta de destino".into());
            return false;
        };
        let Some(amount) = parse_cents(&self.topup_amount) else {
            self.feedback = Some("Escribe un importe válido, por ejemplo 2000.00".into());
            return false;
        };
        if amount <= 0 {
            self.feedback = Some("El importe debe ser mayor a 0".into());
            return false;
        }
        let currency = match self.topup_currency {
            EntryCurrency::Usd => Currency::new("USD").unwrap(),
            EntryCurrency::Ves => Currency::new("VES").unwrap(),
        };
        let day = Local::now().date_naive();
        let Some(usd_cents) = self.to_usd(amount, day) else {
            self.feedback = Some("Configura la tasa del dólar para convertir bolívares".into());
            return false;
        };
        let Some(from_acc) = self.accounts.iter().find(|a| a.id == from).cloned() else {
            self.feedback = Some("Cuenta de origen no encontrada".into());
            return false;
        };
        if usd_cents > from_acc.balance_cents {
            self.feedback = Some("Saldo insuficiente en la cuenta de origen".into());
            return false;
        }
        let new = NewCardTopUp {
            from_account_id: from,
            to_card_id: to,
            amount_cents: amount,
            currency,
            note: None,
        };
        let result = self.repo.lock().map_err(|_| ()).and_then(|repo| {
            let tx = repo.conn().unchecked_transaction().map_err(|_| ())?;
            let from_debited = from_acc.debited(amount).map_err(|_| ())?;
            let _ = repo
                .update_account_balance(from, from_debited)
                .map_err(|_| ())?;
            let card = self.cards.iter().find(|c| c.id == to).cloned().ok_or(())?;
            let to_credited = card.credited(amount);
            let _ = repo.update_card_balance(to, to_credited).map_err(|_| ())?;
            let topup_id = repo.insert_card_topup(&new).map_err(|_| ())?;
            let _ = repo.insert_activity(
                ActivityKind::CardTopUp,
                topup_id.get(),
                &format!(
                    "Recarga a {}",
                    new.note.clone().unwrap_or_else(|| "tarjeta".into())
                ),
                usd_cents,
                Some("USD"),
            );
            tx.commit().map_err(|_| ())?;
            Ok(topup_id)
        });
        match result {
            Ok(_) => {
                self.topup_from_account = None;
                self.topup_to_card = None;
                self.topup_amount.clear();
                self.refresh();
                self.feedback = Some("Recarga realizada".into());
            }
            Err(()) => {
                self.feedback = Some("No se pudo realizar la recarga".into());
                return false;
            }
        }
        true
    }

    pub fn add_payment(&mut self) {
        let name = self.payment_name.trim().to_owned();
        if name.is_empty() {
            self.feedback = Some("Escribe el nombre del pago, por ejemplo Luz".into());
            return;
        }
        let Some(category_id) = self.payment_category_id else {
            self.feedback = Some("Elige una categoría".into());
            return;
        };
        if self.payment_method == PaymentMethod::Cashea {
            return self.add_cashea_payment(name, category_id);
        }
        let is_credit = self.payment_method == PaymentMethod::CreditCard;
        let cents = if is_credit && self.payment_amount.trim().is_empty() {
            Some(0)
        } else {
            parse_cents(&self.payment_amount)
        };
        let Some(cents) = cents else {
            self.feedback = Some("Escribe un importe válido".into());
            return;
        };
        let Some(usd_cents) = self.to_usd(cents, Local::now().date_naive()) else {
            self.feedback = Some("Configura la tasa del dólar para convertir bolívares".into());
            return;
        };
        let (due_day, due_date, statement_closing_day, payment_due_day, due_day_last, no_due_date) =
            if is_credit {
                let Ok(closing) = self.credit_closing_day.trim().parse::<u8>() else {
                    self.feedback = Some("Escribe el día de corte (1-31)".into());
                    return;
                };
                let Ok(due) = self.credit_due_day.trim().parse::<u8>() else {
                    self.feedback = Some("Escribe el día límite de pago (1-31)".into());
                    return;
                };
                if !(1..=31).contains(&closing) || !(1..=31).contains(&due) {
                    self.feedback =
                        Some("Los días de corte y límite deben estar entre 1 y 31".into());
                    return;
                }
                (due, None, Some(closing), Some(due), false, false)
            } else if self.payment_no_due {
                (1, None, None, None, false, true)
            } else {
                match self.payment_kind {
                    PaymentKind::Monthly => {
                        let day = if self.payment_due_day_last {
                            31
                        } else {
                            let Ok(day) = self.payment_day.trim().parse::<u8>() else {
                                self.feedback = Some("Escribe el día de vencimiento (1-31)".into());
                                return;
                            };
                            if !(1..=31).contains(&day) {
                                self.feedback = Some("El día debe estar entre 1 y 31".into());
                                return;
                            }
                            day
                        };
                        (day, None, None, None, self.payment_due_day_last, false)
                    }
                    PaymentKind::OneTime => {
                        let Ok(date) = NaiveDate::parse_from_str(&self.payment_date, "%Y-%m-%d")
                        else {
                            self.feedback = Some("Elige la fecha del pago".into());
                            return;
                        };
                        (date.day() as u8, Some(date), None, None, false, false)
                    }
                }
            };
        let Ok(currency) = Currency::new(DEFAULT_CURRENCY) else {
            return;
        };
        let Ok(amount) = Money::new(usd_cents, currency) else {
            return;
        };
        let (original_amount_cents, original_currency) =
            if self.entry_currency == EntryCurrency::Ves {
                (Some(cents), Some("VES".to_owned()))
            } else {
                (None, None)
            };
        let note = self.payment_note.trim();
        let note = (!note.is_empty()).then(|| note.to_owned());
        let summary = match &note {
            Some(note) => format!("{name} · {note}"),
            None => name.clone(),
        };
        let first_active_period = if !is_credit
            && !no_due_date
            && self.payment_kind == PaymentKind::Monthly
            && self.payment_start_next_month
        {
            let today = Local::now().date_naive();
            Some(if today.month() == 12 {
                (today.year() + 1, 1)
            } else {
                (today.year(), today.month() + 1)
            })
        } else {
            None
        };
        let payment = NewRecurringPayment {
            kind: self.recurring_kind,
            name,
            amount,
            category_id,
            due_day,
            due_date,
            method: self.payment_method,
            note,
            statement_closing_day,
            payment_due_day,
            due_day_last,
            first_active_period,
            no_due_date,
            original_amount_cents,
            original_currency,
        };
        let result = self
            .repo
            .lock()
            .map_err(|e| e.to_string())
            .and_then(|repo| {
                repo.add_recurring_payment(&payment)
                    .map_err(|e| e.to_string())
            });
        match result {
            Ok(id) => {
                self.log_activity(
                    ActivityKind::PaymentCreated,
                    id.get(),
                    summary,
                    usd_cents,
                    Some("USD"),
                );
                self.payment_name.clear();
                self.payment_amount.clear();
                self.payment_day.clear();
                self.payment_note.clear();
                self.credit_closing_day.clear();
                self.credit_due_day.clear();
                self.payment_due_day_last = false;
                self.payment_start_next_month = false;
                let was_no_due = self.payment_no_due;
                self.payment_no_due = false;
                self.feedback = Some(if is_credit {
                    "Tarjeta de crédito creada".into()
                } else if was_no_due {
                    "Deuda sin fecha creada".into()
                } else {
                    match self.payment_kind {
                        PaymentKind::Monthly => "Pago mensual creado".into(),
                        PaymentKind::OneTime => "Pago en fecha única creado".into(),
                    }
                });
                self.refresh();
            }
            Err(e) => {
                self.feedback = Some(format!("No se pudo crear el pago: {e}"));
            }
        }
    }

    pub fn add_cashea_payment(&mut self, name: String, category_id: CategoryId) {
        let initial_digits: String = self
            .cashea_initial
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        let Some(initial) = (if initial_digits.is_empty() {
            None
        } else {
            initial_digits.parse::<i64>().ok()
        }) else {
            self.feedback = Some("Escribe el pago inicial (puede ser 0)".into());
            return;
        };
        if initial < 0 {
            self.feedback = Some("El pago inicial no puede ser negativo".into());
            return;
        }
        let Ok(count) = self.cashea_installments.trim().parse::<u8>() else {
            self.feedback = Some("Escribe cuántas cuotas (1-12)".into());
            return;
        };
        if !(1..=12).contains(&count) {
            self.feedback = Some("Las cuotas deben estar entre 1 y 12".into());
            return;
        }
        let Some(installment) = parse_cents(&self.cashea_installment) else {
            self.feedback = Some("Escribe el monto de cada cuota".into());
            return;
        };
        if initial == 0 && installment == 0 {
            self.feedback = Some("El total de la compra debe ser mayor a 0".into());
            return;
        }
        let purchase_date = NaiveDate::parse_from_str(&self.cashea_purchase_date, "%Y-%m-%d")
            .unwrap_or_else(|_| Local::now().date_naive());
        let Some((_, initial_rate)) = self.rate_for(purchase_date) else {
            self.feedback = Some("Configura la tasa del dólar para convertir bolívares".into());
            return;
        };
        let Ok(currency) = Currency::new(DEFAULT_CURRENCY) else {
            return;
        };
        let detail = self.payment_note.trim();

        let mut initial_ok = true;
        if initial > 0
            && let Some(usd) = self.convert_amount(initial, initial_rate)
            && let Ok(amount) = Money::new(usd, currency.clone())
        {
            let new = NewExpense {
                amount,
                category_id,
                account_id: None,
                note: Some(format!("{name} · inicial Cashea")),
                spent_at: local_moment_at(purchase_date),
                local_date: purchase_date,
                evidence_path: None,
                rate_cents: Some(initial_rate),
                rate_day: self.rate_for(purchase_date).map(|(day, _)| day.to_string()),
                method: MovementMethod::ExternalPage,
                original_amount_cents: (self.entry_currency == EntryCurrency::Ves)
                    .then_some(initial),
                original_currency: (self.entry_currency == EntryCurrency::Ves)
                    .then(|| "VES".to_owned()),
                split_cash_cents: None,
                split_transfer_cents: None,
            };
            let initial_summary = new.note.clone().unwrap_or_else(|| "Gasto".into());
            let initial_amount = new.amount.cents();
            match self
                .repo
                .lock()
                .map_err(|_| ())
                .and_then(|repo| repo.insert_expense(&new).map_err(|_| ()))
            {
                Ok(id) => {
                    self.log_activity(
                        ActivityKind::ExpenseCreated,
                        id.get(),
                        initial_summary,
                        initial_amount,
                        Some("USD"),
                    );
                }
                Err(()) => initial_ok = false,
            }
        } else if initial > 0 {
            initial_ok = false;
        }

        let mut created = 0usize;
        let mut failed = 0usize;
        for index in 1..=count {
            let due = purchase_date + Duration::days(14 * index as i64);
            let Some((rate_day, usd_rate)) = self.rate_for(due) else {
                failed += 1;
                continue;
            };
            let Some(usd) = self.convert_amount(installment, usd_rate) else {
                failed += 1;
                continue;
            };
            let Ok(amount) = Money::new(usd, currency.clone()) else {
                failed += 1;
                continue;
            };
            let note = if detail.is_empty() {
                format!("Cuota {index}/{count}")
            } else {
                format!("Cuota {index}/{count} · {detail} (tasa {rate_day})")
            };
            let (original_amount_cents, original_currency) =
                if self.entry_currency == EntryCurrency::Ves {
                    (Some(installment), Some("VES".to_owned()))
                } else {
                    (None, None)
                };
            let payment = NewRecurringPayment {
                kind: RecurringKind::Payment,
                name: format!("{name} · cuota {index}/{count}"),
                amount,
                category_id,
                due_day: due.day() as u8,
                due_date: Some(due),
                method: PaymentMethod::Cashea,
                note: Some(note),
                statement_closing_day: None,
                payment_due_day: None,
                due_day_last: false,
                first_active_period: None,
                no_due_date: false,
                original_amount_cents,
                original_currency,
            };
            match self
                .repo
                .lock()
                .map_err(|_| ())
                .and_then(|repo| repo.add_recurring_payment(&payment).map_err(|_| ()))
            {
                Ok(id) => {
                    self.log_activity(
                        ActivityKind::PaymentCreated,
                        id.get(),
                        payment.name.clone(),
                        payment.amount.cents(),
                        Some("USD"),
                    );
                    created += 1;
                }
                Err(()) => failed += 1,
            }
        }
        self.payment_name.clear();
        self.cashea_initial.clear();
        self.cashea_installments = "3".to_owned();
        self.cashea_installment.clear();
        self.cashea_purchase_date = Local::now().date_naive().to_string();
        self.payment_note.clear();
        self.payment_amount.clear();
        self.feedback = Some(if failed == 0 && initial_ok {
            if initial == 0 {
                format!("Cashea: {created} cuotas creadas cada 14 días (sin inicial)")
            } else {
                format!("Cashea: inicial + {created} cuotas creadas cada 14 días")
            }
        } else {
            format!("Cashea: {created} cuotas creadas, {failed} fallidas")
        });
        self.refresh();
    }

    /// Abre el modal de pago con el saldo pendiente precargado (editable).
    pub fn request_payment(&mut self, id: RecurringPaymentId) {
        let Some(payment) = self
            .payments
            .iter()
            .find(|payment| payment.id == id)
            .cloned()
        else {
            return;
        };
        let remaining = payment.remaining_cents();
        if remaining <= 0 {
            self.feedback = Some("Ese pago ya no tiene saldo pendiente".into());
            return;
        }
        self.pending_payment = Some(id);
        self.payment_pay_amount = remaining.to_string();
        self.feedback = None;
    }

    pub fn cancel_payment(&mut self) {
        self.pending_payment = None;
        self.payment_pay_amount.clear();
        self.feedback = None;
    }

    // ── Pagos por recibir (cuentas por cobrar) ──────────────────────────

    pub fn add_pending_income(&mut self) {
        let Some(cents) = parse_cents(&self.pending_income_amount) else {
            self.feedback = Some("Escribe un monto válido, por ejemplo 12.50".into());
            return;
        };
        if cents <= 0 {
            self.feedback = Some("El monto debe ser mayor a 0".into());
            return;
        }
        if self.pending_income_name.trim().is_empty() {
            self.feedback = Some("Escribe un nombre para el cobro".into());
            return;
        }
        let id = self.next_pending_income_id;
        self.next_pending_income_id += 1;
        self.pending_incomes.push(PendingIncome {
            id,
            name: self.pending_income_name.trim().to_owned(),
            amount_cents: cents,
            currency: self.pending_income_currency,
            method: self.pending_income_method,
            note: self.pending_income_note.trim().to_owned(),
        });
        self.pending_income_name.clear();
        self.pending_income_amount.clear();
        self.pending_income_note.clear();
        self.feedback = None;
    }

    pub fn remove_pending_income(&mut self, id: u64) {
        self.pending_incomes.retain(|item| item.id != id);
    }

    /// Abre el modal de recibir con el monto y los datos del ingreso precargados.
    pub fn request_receive_income(&mut self, id: u64) {
        let Some(item) = self.pending_incomes.iter().find(|item| item.id == id) else {
            return;
        };
        self.pending_receive_income = Some(id);
        self.receive_amount = item.amount_cents.to_string();
        self.receive_method = item.method;
        self.receive_category = self.income_categories.first().map(|c| c.id);
        self.receive_account = None;
        self.receive_date = Local::now().date_naive().to_string();
        self.receive_note = if item.note.trim().is_empty() {
            format!("Cobro: {}", item.name)
        } else {
            format!("Cobro: {} . {}", item.name, item.note.trim())
        };
        self.feedback = None;
    }

    pub fn cancel_receive_income(&mut self) {
        self.pending_receive_income = None;
        self.receive_amount.clear();
        self.receive_method = MovementMethod::Cash;
        self.receive_category = None;
        self.receive_account = None;
        self.receive_date.clear();
        self.receive_note.clear();
        self.feedback = None;
    }

    /// Registra el cobro como ingreso real y elimina el pendiente.
    pub fn confirm_receive_income(&mut self) {
        let Some(id) = self.pending_receive_income else {
            return;
        };
        let Some(pos) = self.pending_incomes.iter().position(|item| item.id == id) else {
            self.pending_receive_income = None;
            return;
        };
        let Some(input_cents) = parse_cents(&self.receive_amount) else {
            self.feedback = Some("Escribe un monto válido, por ejemplo 12.50".into());
            return;
        };
        if input_cents <= 0 {
            self.feedback = Some("El monto debe ser mayor a 0".into());
            return;
        }
        let Some(category_id) = self.receive_category else {
            self.feedback = Some("Elige una categoría para el ingreso".into());
            return;
        };
        let pending_currency = self.pending_incomes[pos].currency;
        let receive_cents = input_cents.min(self.pending_incomes[pos].amount_cents);
        let day = NaiveDate::parse_from_str(&self.receive_date, "%Y-%m-%d")
            .unwrap_or_else(|_| Local::now().date_naive());
        let now = Local::now();
        let (rate_day, rate_cents) = self.rate_for(day).unzip();
        let Some(usd_cents) = (match pending_currency {
            EntryCurrency::Usd => Some(receive_cents),
            EntryCurrency::Ves => match rate_cents {
                Some(rate) => ves_to_usd(receive_cents, rate),
                None => None,
            },
        }) else {
            self.feedback = Some("Configura la tasa del dólar para convertir bolívares".into());
            return;
        };

        let Ok(currency) = Currency::new(DEFAULT_CURRENCY) else {
            return;
        };
        let Ok(amount) = Money::new(usd_cents, currency) else {
            return;
        };
        let item = self.pending_incomes.remove(pos);
        let note = if self.receive_note.trim().is_empty() {
            Some(format!("Cobro: {}", item.name))
        } else {
            Some(self.receive_note.trim().to_owned())
        };
        let account_id = if self.receive_method.uses_account() {
            self.receive_account
        } else {
            None
        };

        let new_income = finance_core::NewIncome {
            amount,
            category_id,
            account_id,
            note,
            received_at: now.fixed_offset(),
            local_date: day,
            rate_cents,
            rate_day: rate_day.map(|value| value.to_string()),
            method: self.receive_method,
            original_amount_cents: (pending_currency == EntryCurrency::Ves)
                .then_some(receive_cents),
            original_currency: (pending_currency == EntryCurrency::Ves).then(|| "VES".to_owned()),
        };

        let result = self
            .repo
            .lock()
            .map_err(|_| ())
            .and_then(|repo| repo.insert_income(&new_income).map_err(|_| ()));

        match result {
            Ok(income_id) => {
                self.log_activity(
                    ActivityKind::IncomeCreated,
                    income_id.get(),
                    item.name.clone(),
                    usd_cents,
                    Some("USD"),
                );
                self.cancel_receive_income();
                self.feedback = Some(format!("{} recibido · {}", item.name, money_usd(usd_cents)));
                self.refresh();
            }
            Err(()) => {
                self.cancel_receive_income();
                self.feedback = Some("No se pudo registrar el ingreso".into());
            }
        }
    }

    // ── Lista de compras ────────────────────────────────────────────────

    pub fn add_shopping_item(&mut self) -> bool {
        if self.shopping_item_name.trim().is_empty() {
            self.feedback = Some("Escribe el nombre del producto".into());
            return false;
        }
        let id = self.next_shopping_item_id;
        self.next_shopping_item_id += 1;
        self.shopping_items.push(ShoppingItem {
            id,
            name: self.shopping_item_name.trim().to_owned(),
            quantity: self.shopping_item_quantity.trim().to_owned(),
            price_cents: None,
            iva_cents: None,
            bought: false,
            bought_date: None,
            category_id: self.category_id,
            account_id: None,
            currency: self.shopping_currency,
        });
        self.shopping_item_name.clear();
        self.shopping_item_quantity.clear();
        self.feedback = Some("Producto agregado a la lista".into());
        true
    }

    /// Limpia el formulario de producto y el feedback (al cancelar el modal).
    pub fn cancel_shopping_item(&mut self) {
        self.shopping_item_name.clear();
        self.shopping_item_quantity.clear();
        self.feedback = None;
    }

    pub fn remove_shopping_item(&mut self, id: u64) {
        self.shopping_items.retain(|item| item.id != id);
    }

    pub fn edit_shopping_item_iva(&mut self, id: u64, iva: String) {
        let Some(item) = self.shopping_items.iter_mut().find(|item| item.id == id) else {
            return;
        };
        if iva.trim().is_empty() {
            item.iva_cents = None;
        } else {
            let digits: String = iva.chars().filter(|c| c.is_ascii_digit()).collect();
            item.iva_cents = if digits.is_empty() {
                None
            } else {
                digits.parse::<i64>().ok().filter(|c| *c >= 0)
            };
        }
    }

    pub fn toggle_shopping_item_bought(&mut self, id: u64) {
        let Some(item) = self.shopping_items.iter_mut().find(|item| item.id == id) else {
            return;
        };
        item.bought = !item.bought;
        if item.bought && item.bought_date.is_none() {
            item.bought_date = Some(Local::now().date_naive().to_string());
        }
    }

    pub fn set_shopping_item_date(&mut self, id: u64, date: String) {
        let Some(item) = self.shopping_items.iter_mut().find(|item| item.id == id) else {
            return;
        };
        item.bought_date = if date.trim().is_empty() {
            None
        } else {
            Some(date.trim().to_owned())
        };
    }

    pub fn set_shopping_item_category(&mut self, id: u64, category_id: Option<CategoryId>) {
        let Some(item) = self.shopping_items.iter_mut().find(|item| item.id == id) else {
            return;
        };
        item.category_id = category_id;
    }

    pub fn set_shopping_item_account(&mut self, id: u64, account_id: Option<AccountId>) {
        let Some(item) = self.shopping_items.iter_mut().find(|item| item.id == id) else {
            return;
        };
        item.account_id = account_id;
    }

    pub fn edit_shopping_item_price(&mut self, id: u64, price: String) {
        let Some(item) = self.shopping_items.iter_mut().find(|item| item.id == id) else {
            return;
        };
        if price.trim().is_empty() {
            item.price_cents = None;
        } else {
            let digits: String = price.chars().filter(|c| c.is_ascii_digit()).collect();
            item.price_cents = if digits.is_empty() {
                None
            } else {
                digits.parse::<i64>().ok().filter(|c| *c > 0)
            };
        }
    }

    /// Total estimado de la lista de compras (solo items con precio).
    pub fn shopping_total_cents(&self) -> i64 {
        self.shopping_items
            .iter()
            .filter_map(|item| item.price_cents)
            .sum()
    }

    /// Cuántos items de la lista aún no tienen precio.
    pub fn shopping_pending_count(&self) -> usize {
        self.shopping_items
            .iter()
            .filter(|item| item.price_cents.is_none())
            .count()
    }

    /// Convierte los ítems de la lista de compras que tienen precio en gastos.
    pub fn confirm_shopping_purchase(&mut self) {
        let items_with_price: Vec<ShoppingItem> = self
            .shopping_items
            .iter()
            .filter(|item| item.price_cents.is_some() && item.bought)
            .cloned()
            .collect();
        if items_with_price.is_empty() {
            self.feedback = Some("Agregá al menos un producto comprado con precio".into());
            return;
        }
        let Ok(currency) = Currency::new(DEFAULT_CURRENCY) else {
            self.feedback = Some("Error de moneda".into());
            return;
        };
        let mut created = 0;
        for item in &items_with_price {
            let price_cents = item.price_cents.unwrap();
            let iva_cents = item.iva_cents.unwrap_or(0);
            let total_cents = price_cents + iva_cents;
            let item_day = item
                .bought_date
                .as_deref()
                .and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
                .unwrap_or_else(|| Local::now().date_naive());
            let (rate_day, rate_cents) = self.rate_for(item_day).unzip();
            let Some(usd_cents) = (match item.currency {
                EntryCurrency::Usd => Some(total_cents),
                EntryCurrency::Ves => match rate_cents {
                    Some(rate) => ves_to_usd(total_cents, rate),
                    None => None,
                },
            }) else {
                self.feedback = Some("Configura la tasa del dólar para convertir bolívares".into());
                return;
            };
            let Some(item_category_id) = item.category_id else {
                continue;
            };
            let Ok(amount) = Money::new(usd_cents, currency.clone()) else {
                continue;
            };
            let qty_suffix = if item.quantity.is_empty() {
                String::new()
            } else {
                format!(" ({})", item.quantity)
            };
            let note = Some(format!("Compra: {}{}", item.name, qty_suffix));
            let new = NewExpense {
                amount,
                category_id: item_category_id,
                account_id: item.account_id,
                note,
                spent_at: local_moment_at(item_day),
                local_date: item_day,
                evidence_path: None,
                rate_cents,
                rate_day: rate_day.map(|value| value.to_string()),
                method: MovementMethod::Cash,
                original_amount_cents: (item.currency == EntryCurrency::Ves).then_some(total_cents),
                original_currency: (item.currency == EntryCurrency::Ves).then(|| "VES".to_owned()),
                split_cash_cents: None,
                split_transfer_cents: None,
            };
            let result = self
                .repo
                .lock()
                .map_err(|_| ())
                .and_then(|repo| repo.insert_expense(&new).map_err(|_| ()));
            if let Ok(expense_id) = result {
                self.log_activity(
                    ActivityKind::ExpenseCreated,
                    expense_id.get(),
                    item.name.clone(),
                    usd_cents,
                    Some("USD"),
                );
                created += 1;
            }
        }
        self.shopping_items
            .retain(|item| !(item.bought && item.price_cents.is_some()));
        self.feedback = Some(if created == items_with_price.len() {
            format!("{} compra(s) registrada(s) en gastos", created)
        } else if created > 0 {
            format!(
                "{} de {} compra(s) registrada(s)",
                created,
                items_with_price.len()
            )
        } else {
            "No se pudo registrar ninguna compra".into()
        });
        self.refresh();
    }

    /// Nombre, saldo pendiente y código de moneda del pago seleccionado.
    pub fn pending_payment_info(&self) -> Option<(String, i64, String)> {
        let id = self.pending_payment?;
        self.payments
            .iter()
            .find(|payment| payment.id == id)
            .map(|payment| {
                (
                    payment.name.clone(),
                    payment.remaining_cents(),
                    payment.amount.currency().as_str().to_owned(),
                )
            })
    }

    /// Nombre, monto y moneda de un cobro pendiente por recibir.
    pub fn pending_income_info(&self, id: u64) -> Option<(String, i64, String)> {
        self.pending_incomes
            .iter()
            .find(|item| item.id == id)
            .map(|item| {
                (
                    item.name.clone(),
                    item.amount_cents,
                    item.currency.code().to_owned(),
                )
            })
    }

    /// Registra el pago usando el monto escrito (o el saldo pendiente si está
    /// vacío). Nunca supera el saldo pendiente.
    pub fn confirm_payment(&mut self) {
        let Some(id) = self.pending_payment else {
            return;
        };
        let Some(payment) = self
            .payments
            .iter()
            .find(|payment| payment.id == id)
            .cloned()
        else {
            self.pending_payment = None;
            return;
        };
        let remaining = payment.remaining_cents();
        if remaining <= 0 {
            self.feedback = Some("Ese pago ya no tiene saldo pendiente".into());
            self.pending_payment = None;
            return;
        }
        let now = Local::now();
        let (rate_day, rate_cents) = self.rate_for(now.date_naive()).unzip();
        let detail = payment.note.as_deref().unwrap_or("").trim();
        let kind = if payment.is_one_time() {
            "pago único"
        } else {
            "pago mensual"
        };
        let note = if detail.is_empty() {
            format!("{} ({} · {})", payment.name, kind, payment.method.label())
        } else {
            format!(
                "{} · {} ({} · {})",
                payment.name,
                detail,
                kind,
                payment.method.label()
            )
        };
        let input_cents = parse_cents(&self.payment_pay_amount).unwrap_or(remaining);
        let pay_usd = if payment.amount.currency().as_str() == "VES" {
            rate_cents
                .and_then(|rate| ves_to_usd(input_cents, rate))
                .unwrap_or(remaining)
        } else {
            input_cents
        }
        .min(remaining);
        if pay_usd <= 0 {
            self.feedback = Some("Escribe un monto válido, por ejemplo 5.00".into());
            return;
        }
        let fully_paid = pay_usd >= remaining;
        let (original_amount_cents, original_currency) = if payment.paid_cents == 0 {
            (
                payment.original_amount_cents,
                payment.original_currency.clone(),
            )
        } else {
            (None, None)
        };
        let currency = payment.amount.currency().clone();
        let Ok(amount) = Money::new(pay_usd, currency) else {
            self.feedback = Some("No se pudo registrar el pago".into());
            return;
        };
        let new = NewExpense {
            amount,
            category_id: payment.category_id,
            account_id: None,
            note: Some(note),
            spent_at: now.fixed_offset(),
            local_date: now.date_naive(),
            evidence_path: None,
            rate_cents,
            rate_day: rate_day.map(|value| value.to_string()),
            method: MovementMethod::from_payment_method(payment.method),
            original_amount_cents,
            original_currency,
            split_cash_cents: None,
            split_transfer_cents: None,
        };
        let result = self
            .repo
            .lock()
            .map_err(|_| ())
            .and_then(|repo| repo.pay_recurring_payment(id, &new).map_err(|_| ()));
        match result {
            Ok(()) => {
                self.log_activity(
                    ActivityKind::PaymentPaid,
                    id.get(),
                    payment.name.clone(),
                    pay_usd,
                    Some("USD"),
                );
                self.pending_payment = None;
                self.payment_pay_amount.clear();
                self.feedback = Some(if fully_paid {
                    format!("{} pagado por completo", payment.name)
                } else {
                    format!(
                        "{} pagado · restan {}",
                        payment.name,
                        money_usd(remaining - pay_usd)
                    )
                });
                self.refresh();
            }
            Err(()) => self.feedback = Some("No se pudo registrar el pago".into()),
        }
    }

    pub fn request_abono(&mut self, id: RecurringPaymentId) {
        let Some(payment) = self.payments.iter().find(|payment| payment.id == id) else {
            return;
        };
        if (!payment.is_one_time() && !payment.no_due_date) || payment.remaining_cents() <= 0 {
            return;
        }
        self.pending_abono = Some(id);
        self.abono_amount.clear();
        self.abono_currency = EntryCurrency::Usd;
        self.feedback = None;
    }

    pub fn cancel_abono(&mut self) {
        self.pending_abono = None;
        self.abono_amount.clear();
        self.feedback = None;
    }

    /// Nombre y saldo pendiente de la cuota que se está abonando.
    pub fn pending_abono_info(&self) -> Option<(String, i64)> {
        let id = self.pending_abono?;
        self.payments
            .iter()
            .find(|payment| payment.id == id)
            .map(|payment| (payment.name.clone(), payment.remaining_cents()))
    }

    pub fn confirm_abono(&mut self) {
        let Some(id) = self.pending_abono else {
            return;
        };
        let Some(payment) = self
            .payments
            .iter()
            .find(|payment| payment.id == id)
            .cloned()
        else {
            return;
        };
        if !payment.is_one_time() && !payment.no_due_date {
            self.feedback = Some("Solo puedes abonar deudas de fecha única o sin fecha".into());
            return;
        }
        let remaining = payment.remaining_cents();
        if remaining <= 0 {
            self.feedback = Some("Esa cuota ya está pagada".into());
            return;
        }
        let Some(input) = parse_cents(&self.abono_amount) else {
            self.feedback = Some("Escribe un abono válido, por ejemplo 5.00".into());
            return;
        };
        if input <= 0 {
            self.feedback = Some("El abono debe ser mayor a 0".into());
            return;
        }
        let day = Local::now().date_naive();
        let rate = self.rate_for(day);
        let usd = match self.abono_currency {
            EntryCurrency::Usd => input,
            EntryCurrency::Ves => match rate.and_then(|(_, rate)| ves_to_usd(input, rate)) {
                Some(usd) => usd,
                None => {
                    self.feedback =
                        Some("Configura la tasa del dólar para convertir el abono".into());
                    return;
                }
            },
        };
        let (rate_day, rate_cents) = rate.unzip();
        let abono_usd = usd.min(remaining);
        if abono_usd <= 0 {
            self.feedback = Some("El abono debe ser mayor a 0".into());
            return;
        }
        let fully_paid = abono_usd >= remaining;
        let paid_cents = if fully_paid {
            payment.amount.cents()
        } else {
            payment.paid_cents + abono_usd
        };
        let Ok(currency) = Currency::new(DEFAULT_CURRENCY) else {
            return;
        };
        let Ok(amount) = Money::new(abono_usd, currency) else {
            self.feedback = Some("El abono debe ser mayor a 0".into());
            return;
        };
        let note = if fully_paid {
            format!(
                "{} · abono final (saldo {})",
                payment.name,
                money_usd(remaining)
            )
        } else {
            format!(
                "{} · abono (resta {})",
                payment.name,
                money_usd(remaining - abono_usd)
            )
        };
        let new = NewExpense {
            amount,
            category_id: payment.category_id,
            account_id: None,
            note: Some(note),
            spent_at: Local::now().fixed_offset(),
            local_date: day,
            evidence_path: None,
            rate_cents,
            rate_day: rate_day.map(|day| day.to_string()),
            method: MovementMethod::from_payment_method(PaymentMethod::Cashea),
            original_amount_cents: (self.abono_currency == EntryCurrency::Ves).then_some(input),
            original_currency: (self.abono_currency == EntryCurrency::Ves)
                .then(|| "VES".to_owned()),
            split_cash_cents: None,
            split_transfer_cents: None,
        };
        let result = self.repo.lock().map_err(|_| ()).and_then(|repo| {
            repo.abonar_recurring_payment(id, &new, paid_cents, fully_paid)
                .map_err(|_| ())
        });
        match result {
            Ok(()) => {
                self.log_activity(
                    ActivityKind::PaymentAbono,
                    id.get(),
                    payment.name.clone(),
                    abono_usd,
                    Some("USD"),
                );
                self.pending_abono = None;
                self.abono_amount.clear();
                self.feedback = Some(if fully_paid {
                    format!("{} pagado por completo", payment.name)
                } else {
                    format!(
                        "Abono registrado; restan {}",
                        money_usd(remaining - abono_usd)
                    )
                });
                self.refresh();
            }
            Err(()) => self.feedback = Some("No se pudo registrar el abono".into()),
        }
    }

    pub fn request_remove_payment(&mut self, id: RecurringPaymentId) {
        self.pending_delete = Some(PendingDelete::Payment(id));
    }

    pub fn remove_payment(&mut self, id: RecurringPaymentId) -> bool {
        let payment = self.payments.iter().find(|item| item.id == id).cloned();
        let result = self
            .repo
            .lock()
            .map_err(|_| ())
            .and_then(|repo| repo.delete_recurring_payment(id).map_err(|_| ()));
        if result.is_err() {
            return false;
        }
        if let Some(payment) = payment {
            self.log_activity(
                ActivityKind::PaymentDeleted,
                id.get(),
                payment.name,
                payment.amount.cents(),
                Some("USD"),
            );
        }
        self.refresh();
        true
    }

    pub fn request_remove_transfer(&mut self, id: TransferId) {
        self.pending_delete = Some(PendingDelete::Transfer(id));
    }

    pub fn remove_transfer(&mut self, id: TransferId) -> bool {
        let Ok(repo) = self.repo.lock() else {
            return false;
        };
        let Ok(Some(original)) = repo.transfer_by_id(id) else {
            return false;
        };
        // Revertir saldos: devolver dinero a las cuentas originales.
        let original_amount = original.amount_cents;
        let Some(orig_from) = self
            .accounts
            .iter()
            .find(|a| a.id == original.from_account_id)
            .cloned()
        else {
            return false;
        };
        let orig_from_credited = orig_from.credited(original_amount);
        if repo
            .update_account_balance(original.from_account_id, orig_from_credited)
            .is_err()
        {
            return false;
        }
        let Some(orig_to) = self
            .accounts
            .iter()
            .find(|a| a.id == original.to_account_id)
            .cloned()
        else {
            return false;
        };
        let Ok(orig_to_debited) = orig_to.debited(original_amount) else {
            return false;
        };
        if repo
            .update_account_balance(original.to_account_id, orig_to_debited)
            .is_err()
        {
            return false;
        }
        // Borrar la transferencia.
        if repo.delete_transfer(id).is_err() {
            return false;
        }
        // Registrar la eliminación en el historial de actividad.
        let summary = format!(
            "Transferencia de {}",
            format_money(original_amount, &original.currency)
        );
        let original_day = original
            .occurred_at
            .split('T')
            .next()
            .unwrap_or(&Local::now().date_naive().to_string())
            .parse::<chrono::NaiveDate>()
            .unwrap_or(Local::now().date_naive());
        let usd_cents = self
            .to_usd(original_amount, original_day)
            .unwrap_or(original_amount);
        let _ = repo.insert_activity(
            ActivityKind::TransferDeleted,
            id.get(),
            &summary,
            usd_cents,
            Some("USD"),
        );
        drop(repo);
        self.refresh();
        true
    }

    pub fn confirm_remove(&mut self) {
        let Some(target) = self.pending_delete.take() else {
            return;
        };
        let deleted = match target {
            PendingDelete::Expense(id) => self.remove_expense(id),
            PendingDelete::Income(id) => self.remove_income(id),
            PendingDelete::Payment(id) => self.remove_payment(id),
            PendingDelete::Transfer(id) => self.remove_transfer(id),
        };
        if deleted {
            self.toast = Some("Registro eliminado".into());
        }
    }

    pub fn cancel_remove(&mut self) {
        self.pending_delete = None;
    }

    pub fn begin_edit_expense(&mut self, id: ExpenseId) {
        let Some(expense) = self.expenses.iter().find(|item| item.id == id).cloned() else {
            return;
        };
        self.editing_expense = Some(id);
        self.editing_income = None;
        let original_ves = expense.original_currency.as_deref() == Some("VES")
            && expense.original_amount_cents.is_some();
        if original_ves {
            self.amount = expense
                .original_amount_cents
                .unwrap_or_default()
                .to_string();
            self.entry_currency = EntryCurrency::Ves;
        } else {
            self.amount = expense.amount.cents().to_string();
            self.entry_currency = EntryCurrency::Usd;
        }
        self.split_cash = expense
            .split_cash_cents
            .map(|cents| cents.to_string())
            .unwrap_or_default();
        self.split_transfer = expense
            .split_transfer_cents
            .map(|cents| cents.to_string())
            .unwrap_or_default();
        self.note = expense.note.clone().unwrap_or_default();
        self.expense_date = expense.local_date.to_string();
        self.category_id = Some(expense.category_id);
        self.expense_method = expense.method;
        self.expense_account = expense.account_id;
        self.expense_rate_input = expense
            .rate_cents
            .map(|cents| cents.to_string())
            .unwrap_or_default();
        self.evidence_path = expense.evidence_path.clone();
        self.evidence_name = expense
            .evidence_path
            .as_deref()
            .and_then(|path| path.rsplit('/').next())
            .map(str::to_owned);
        self.feedback = None;
        self.view = View::Add;
    }

    pub fn begin_edit_income(&mut self, id: IncomeId) {
        let Some(income) = self.incomes.iter().find(|item| item.id == id).cloned() else {
            return;
        };
        self.editing_income = Some(id);
        self.editing_expense = None;
        let original_ves = income.original_currency.as_deref() == Some("VES")
            && income.original_amount_cents.is_some();
        if original_ves {
            self.income_amount = income.original_amount_cents.unwrap_or_default().to_string();
            self.income_entry_currency = EntryCurrency::Ves;
        } else {
            self.income_amount = income.amount.cents().to_string();
            self.income_entry_currency = EntryCurrency::Usd;
        }
        self.income_note = income.note.clone().unwrap_or_default();
        self.income_date = income.local_date.to_string();
        self.income_category_id = Some(income.category_id);
        self.income_method = income.method;
        self.income_account = income.account_id;
        self.income_rate_input = income
            .rate_cents
            .map(|cents| cents.to_string())
            .unwrap_or_default();
        self.feedback = None;
        self.view = View::AddIncome;
    }

    pub fn cancel_edit(&mut self) {
        self.editing_expense = None;
        self.editing_income = None;
        self.amount.clear();
        self.note.clear();
        self.income_amount.clear();
        self.income_note.clear();
        self.clear_evidence();
        self.view = View::Home;
    }

    pub fn budget_for(&self, id: CategoryId) -> Option<i64> {
        self.budgets
            .iter()
            .find(|(category_id, _)| *category_id == id)
            .map(|(_, limit)| *limit)
    }

    pub fn spent_this_month(&self, id: CategoryId) -> i64 {
        let now = Local::now();
        self.expenses
            .iter()
            .filter(|expense| {
                expense.category_id == id
                    && expense.local_date.year() == now.year()
                    && expense.local_date.month() == now.month()
            })
            .map(|expense| expense.amount.cents())
            .sum()
    }

    /// Guarda el presupuesto. Devuelve `true` si se guardó correctamente.
    pub fn save_budget(&mut self) -> bool {
        let Some(category_id) = self.budget_category_id else {
            self.feedback = Some("Elige una categoría".into());
            return false;
        };
        let Some(cents) = parse_cents(&self.budget_input) else {
            self.feedback = Some("Escribe un límite válido, por ejemplo 100.00".into());
            return false;
        };
        let result = self
            .repo
            .lock()
            .map_err(|_| ())
            .and_then(|repo| repo.set_budget(category_id, cents).map_err(|_| ()));
        if result.is_ok() {
            self.budget_input.clear();
            self.feedback = Some("Presupuesto guardado".into());
            self.refresh();
            true
        } else {
            self.feedback = Some("No se pudo guardar el presupuesto".into());
            false
        }
    }

    pub fn remove_budget(&mut self, id: CategoryId) {
        let result = self
            .repo
            .lock()
            .map_err(|_| ())
            .and_then(|repo| repo.remove_budget(id).map_err(|_| ()));
        if result.is_ok() {
            self.refresh();
        }
    }

    fn matches_search(&self, text: &str, category_id: CategoryId) -> bool {
        let query = self.search_query.trim().to_lowercase();
        if let Some(selected) = self.search_category_id
            && selected != category_id
        {
            return false;
        }
        query.is_empty() || text.to_lowercase().contains(&query)
    }

    pub fn searched_expenses(&self) -> Vec<Expense> {
        let from = self.search_from.trim();
        let to = self.search_to.trim();
        self.expenses
            .iter()
            .filter(|expense| {
                let category = self
                    .category_of(expense.category_id)
                    .map(|c| c.name.as_str())
                    .unwrap_or("");
                if !self.matches_search(
                    &format!("{} {}", expense.note.as_deref().unwrap_or(""), category),
                    expense.category_id,
                ) {
                    return false;
                }
                if !from.is_empty() {
                    let Ok(start) = NaiveDate::parse_from_str(from, "%Y-%m-%d") else {
                        return false;
                    };
                    if expense.local_date < start {
                        return false;
                    }
                }
                if !to.is_empty() {
                    let Ok(end) = NaiveDate::parse_from_str(to, "%Y-%m-%d") else {
                        return false;
                    };
                    if expense.local_date > end {
                        return false;
                    }
                }
                true
            })
            .cloned()
            .collect()
    }

    pub fn searched_incomes(&self) -> Vec<Income> {
        let from = self.search_from.trim();
        let to = self.search_to.trim();
        self.incomes
            .iter()
            .filter(|income| {
                let category = self
                    .income_category_of(income.category_id)
                    .map(|c| c.name.as_str())
                    .unwrap_or("");
                if !self.matches_search(
                    &format!("{} {}", income.note.as_deref().unwrap_or(""), category),
                    income.category_id,
                ) {
                    return false;
                }
                if !from.is_empty() {
                    let Ok(start) = NaiveDate::parse_from_str(from, "%Y-%m-%d") else {
                        return false;
                    };
                    if income.local_date < start {
                        return false;
                    }
                }
                if !to.is_empty() {
                    let Ok(end) = NaiveDate::parse_from_str(to, "%Y-%m-%d") else {
                        return false;
                    };
                    if income.local_date > end {
                        return false;
                    }
                }
                true
            })
            .cloned()
            .collect()
    }

    pub fn searched_payments(&self) -> Vec<RecurringPayment> {
        let from = self.search_from.trim();
        let to = self.search_to.trim();
        let today = Local::now().date_naive();
        self.payments
            .iter()
            .filter(|payment| {
                let category = self
                    .category_of(payment.category_id)
                    .map(|item| item.name.as_str())
                    .unwrap_or("");
                if !self.matches_search(
                    &format!(
                        "{} {} {}",
                        payment.name,
                        payment.note.as_deref().unwrap_or(""),
                        category
                    ),
                    payment.category_id,
                ) {
                    return false;
                }
                let due = payment.due_date(today.year(), today.month());
                if !from.is_empty() {
                    let Ok(start) = NaiveDate::parse_from_str(from, "%Y-%m-%d") else {
                        return false;
                    };
                    if due < start {
                        return false;
                    }
                }
                if !to.is_empty() {
                    let Ok(end) = NaiveDate::parse_from_str(to, "%Y-%m-%d") else {
                        return false;
                    };
                    if due > end {
                        return false;
                    }
                }
                true
            })
            .cloned()
            .collect()
    }

    pub fn export_backup_json(&mut self) -> Option<String> {
        let result = self
            .repo
            .lock()
            .map_err(|_| "No se pudo abrir la base de datos".to_owned())
            .and_then(|repo| repo.export_backup().map_err(|error| error.to_string()));
        match result.and_then(|backup| {
            let summary = backup.summary();
            serde_json::to_string_pretty(&backup)
                .map(|json| (json, summary))
                .map_err(|error| error.to_string())
        }) {
            Ok((json, summary)) => {
                self.feedback = Some(format!(
                    "Copia lista ({summary}). Selecciona dónde guardarla."
                ));
                Some(json)
            }
            Err(error) => {
                self.feedback = Some(format!("No se pudo exportar: {error}"));
                None
            }
        }
    }

    pub fn preview_backup_import(&mut self, json: &str) {
        let backup: Backup = match serde_json::from_str(json) {
            Ok(backup) => backup,
            Err(error) => {
                self.feedback = Some(format!("Copia no válida: {error}"));
                return;
            }
        };
        if let Err(error) = backup.validate() {
            self.feedback = Some(format!("Copia no válida: {error}"));
            return;
        }
        self.pending_restore = Some(PendingRestore {
            json: json.to_owned(),
            summary: backup.summary(),
            exported_at: backup.exported_at.clone(),
            expenses: backup.expenses.len(),
            incomes: backup.incomes.len(),
            accounts: backup.accounts.len(),
            cards: backup.cards.len(),
        });
        self.restore_phase = RestorePhase::Confirm;
        self.feedback = None;
    }

    pub fn cancel_restore(&mut self) {
        self.pending_restore = None;
        self.restore_phase = RestorePhase::Confirm;
    }

    pub fn start_restore(&mut self) {
        if self.pending_restore.is_some() {
            self.restore_phase = RestorePhase::Running;
        }
    }

    pub fn finish_restore(&mut self) {
        let Some(pending) = self.pending_restore.clone() else {
            self.restore_phase = RestorePhase::Confirm;
            return;
        };
        let backup: Backup = match serde_json::from_str(&pending.json) {
            Ok(backup) => backup,
            Err(error) => {
                self.restore_phase = RestorePhase::Error;
                self.feedback = Some(format!("Copia no válida: {error}"));
                return;
            }
        };
        let result = self
            .repo
            .lock()
            .map_err(|_| "No se pudo abrir la base de datos".to_owned())
            .and_then(|repo| {
                repo.import_backup(&backup)
                    .map_err(|error| error.to_string())
            });
        match result {
            Ok(()) => {
                self.seed_categories();
                self.refresh();
                self.import_input.clear();
                self.feedback = Some(format!("Copia restaurada: {}.", backup.summary()));
                self.restore_phase = RestorePhase::Done;
            }
            Err(error) => {
                self.restore_phase = RestorePhase::Error;
                self.feedback = Some(format!("No se pudo restaurar: {error}"));
            }
        }
    }

    pub fn import_backup_text(&mut self, json: &str) {
        // Compat: importa directo (usado por código interno/antiguo). La UI usa preview.
        let backup: Backup = match serde_json::from_str(json) {
            Ok(backup) => backup,
            Err(error) => {
                self.feedback = Some(format!("Copia no válida: {error}"));
                return;
            }
        };
        let result = self
            .repo
            .lock()
            .map_err(|_| "No se pudo abrir la base de datos".to_owned())
            .and_then(|repo| {
                repo.import_backup(&backup)
                    .map_err(|error| error.to_string())
            });
        match result {
            Ok(()) => {
                self.seed_categories();
                self.refresh();
                self.feedback = Some(format!("Copia restaurada: {}.", backup.summary()));
            }
            Err(error) => self.feedback = Some(format!("No se pudo restaurar: {error}")),
        }
    }

    pub fn set_pin(&mut self) {
        let pin = self.setup_pin.trim();
        if pin.len() != 4 || !pin.bytes().all(|byte| byte.is_ascii_digit()) {
            self.pin_error = Some("El PIN debe tener 4 dígitos".into());
            return;
        }
        if pin != self.confirm_pin.trim() {
            self.pin_error = Some("Los PIN no coinciden".into());
            return;
        }
        let hash = sha256_hex(pin);
        let saved = self
            .repo
            .lock()
            .map_err(|_| ())
            .and_then(|repo| repo.set_setting(PIN_HASH_SETTING, &hash).map_err(|_| ()));
        if saved.is_ok() {
            self.pin_hash = Some(hash);
            self.setup_pin.clear();
            self.confirm_pin.clear();
            self.pin_error = None;
            self.feedback = Some("PIN activado".into());
        } else {
            self.pin_error = Some("No se pudo guardar el PIN".into());
        }
    }

    pub fn remove_pin(&mut self) {
        let hash = sha256_hex(self.pin_input.trim());
        if self.pin_hash.as_deref() != Some(hash.as_str()) {
            self.pin_error = Some("PIN incorrecto".into());
            return;
        }
        let saved = self
            .repo
            .lock()
            .map_err(|_| ())
            .and_then(|repo| repo.set_setting(PIN_HASH_SETTING, "").map_err(|_| ()));
        if saved.is_ok() {
            self.pin_hash = None;
            self.pin_input.clear();
            self.pin_error = None;
            self.feedback = Some("PIN desactivado".into());
        }
    }

    pub fn unlock(&mut self) {
        let hash = sha256_hex(self.pin_input.trim());
        if self.pin_hash.as_deref() == Some(hash.as_str()) {
            self.locked = false;
            self.pin_input.clear();
            self.pin_error = None;
        } else {
            self.pin_error = Some("PIN incorrecto".into());
            self.pin_input.clear();
        }
    }

    pub fn lock(&mut self) {
        self.locked = self.pin_hash.is_some();
        self.pin_input.clear();
        self.evidence_viewer = None;
    }

    pub fn set_text_scale(&mut self, value: &str) {
        let scale = match value {
            "small" | "large" => value.to_owned(),
            _ => "normal".to_owned(),
        };
        if let Ok(repo) = self.repo.lock() {
            let _ = repo.set_setting(TEXT_SCALE_SETTING, &scale);
        }
        self.text_scale = scale;
        self.feedback = Some("Tamaño de texto actualizado".into());
    }

    pub fn text_scale_factor(&self) -> f64 {
        match self.text_scale.as_str() {
            "small" => 0.92,
            "large" => 1.14,
            _ => 1.0,
        }
    }

    pub fn current_theme(&self) -> &crate::theme::ThemeDef {
        crate::theme::resolve(&self.theme_id, &self.themes)
    }

    pub fn set_theme(&mut self, value: &str) {
        let theme = crate::theme::resolve(value, &self.themes).clone();
        if let Ok(repo) = self.repo.lock() {
            let _ = repo.set_setting(THEME_SETTING, &theme.id);
        }
        self.theme_id = theme.id;
        self.feedback = Some(format!("Tema actualizado: {}.", theme.name));
    }

    pub fn reload_themes(&mut self) {
        let mut themes = crate::theme::builtin_themes();
        themes.extend(crate::theme::load_installed_themes());
        self.themes = themes;
        self.theme_id = crate::theme::resolve(&self.theme_id, &self.themes)
            .id
            .clone();
    }

    pub fn install_theme_from_catalog(&mut self, entry: crate::theme::ThemeCatalogEntry) {
        let result = (|| -> Result<crate::theme::ThemeDef, String> {
            let resp = platform::http_agent()
                .get(&entry.download_url)
                .call()
                .map_err(|e| format!("No se pudo descargar el tema: {e}"))?;
            let mut body = String::new();
            resp.into_body()
                .into_reader()
                .read_to_string(&mut body)
                .map_err(|e| e.to_string())?;
            let mut theme: crate::theme::ThemeDef =
                serde_json::from_str(&body).map_err(|e| format!("Tema inválido: {e}"))?;
            theme.builtin = false;
            theme.id = crate::theme::sanitize_id(&theme.id)
                .ok_or_else(|| "ID de tema inválido".to_owned())?;
            if crate::theme::builtin_themes()
                .iter()
                .any(|t| t.id == theme.id)
            {
                return Err("Ese tema ya viene integrado en la app".to_owned());
            }
            theme.css_class = format!("theme-{}", theme.id);
            crate::theme::save_installed_theme(&theme)?;
            Ok(theme)
        })();
        match result {
            Ok(theme) => {
                self.reload_themes();
                self.feedback = Some(format!("Tema instalado: {}.", theme.name));
            }
            Err(err) => self.feedback = Some(err),
        }
    }

    pub fn remove_installed_theme(&mut self, id: &str) {
        match crate::theme::remove_installed_theme(id) {
            Ok(()) => {
                self.reload_themes();
                self.feedback = Some("Tema eliminado.".into());
            }
            Err(err) => self.feedback = Some(err),
        }
    }

    pub fn refresh_theme_catalog(&mut self) {
        self.theme_catalog_status = Some("Cargando temas...".into());
        let result = (|| -> Result<Vec<crate::theme::ThemeCatalogEntry>, String> {
            let resp = platform::http_agent()
                .get(crate::theme::THEME_CATALOG_URL)
                .call()
                .map_err(|e| format!("No se pudo cargar el catálogo: {e}"))?;
            let mut body = String::new();
            resp.into_body()
                .into_reader()
                .read_to_string(&mut body)
                .map_err(|e| e.to_string())?;
            let catalog: Vec<crate::theme::ThemeCatalogEntry> =
                serde_json::from_str(&body).map_err(|e| format!("Catálogo inválido: {e}"))?;
            Ok(catalog)
        })();
        match result {
            Ok(catalog) => {
                self.theme_catalog_status = if catalog.is_empty() {
                    Some("No hay temas disponibles por ahora.".into())
                } else {
                    None
                };
                self.theme_catalog = catalog;
            }
            Err(err) => self.theme_catalog_status = Some(err),
        }
    }

    pub fn request_biometric(&mut self, action: &str) {
        if action == "enroll" && self.pin_hash.is_none() {
            self.pin_error = Some("Activa el PIN antes de guardar la huella.".into());
            return;
        }
        self.pin_error = None;
        bridge::request_biometric(action);
    }

    pub fn finish_biometric(&mut self, action: &str, ok: bool, message: &str) {
        if !ok {
            self.pin_error = Some(if message.trim().is_empty() {
                "No se pudo verificar la huella".to_owned()
            } else {
                message.to_owned()
            });
            return;
        }
        match action {
            "enroll" => {
                if let Ok(repo) = self.repo.lock() {
                    let _ = repo.set_setting(BIOMETRIC_SETTING, "1");
                }
                self.biometric_enabled = true;
                self.feedback = Some("Huella guardada. Podrás usarla al abrir la app.".into());
            }
            "unlock" => {
                self.locked = false;
                self.pin_input.clear();
                self.pin_error = None;
            }
            _ => {}
        }
    }

    pub fn remove_biometric(&mut self) {
        if let Ok(repo) = self.repo.lock() {
            let _ = repo.set_setting(BIOMETRIC_SETTING, "");
        }
        self.biometric_enabled = false;
        self.feedback = Some("Huella desactivada. El PIN sigue activo.".into());
    }

    pub fn set_auto_backup_hours(&mut self, hours: i64) {
        let hours = hours.clamp(1, 168);
        if let Ok(repo) = self.repo.lock() {
            let _ = repo.set_setting(AUTO_BACKUP_INTERVAL_SETTING, &hours.to_string());
        }
        self.auto_backup_hours = hours;
        self.feedback = Some(format!("Copia automática cada {hours} h."));
    }

    pub fn auto_backup_status(&self) -> String {
        let last = self
            .repo
            .lock()
            .ok()
            .and_then(|repo| repo.get_setting(LAST_AUTO_BACKUP_SETTING).ok().flatten())
            .and_then(|value| value.parse::<i64>().ok());
        match last {
            Some(seconds) => format!("Última copia automática: {}", format_timestamp(seconds)),
            None => "Aún no se ha generado ninguna copia automática.".to_owned(),
        }
    }

    pub fn auto_backup_now(&mut self) -> Option<String> {
        let result = self
            .repo
            .lock()
            .map_err(|_| "No se pudo abrir la base de datos".to_owned())
            .and_then(|repo| {
                auto_backup(&repo, true).ok_or_else(|| "No se pudo guardar".to_owned())
            });
        match result {
            Ok(path) => {
                self.feedback = Some(format!(
                    "Copia automática guardada en almacenamiento privado de la app ({path})."
                ));
                std::fs::read_to_string(&path).ok()
            }
            Err(error) => {
                self.feedback = Some(format!("No se pudo crear la copia: {error}"));
                None
            }
        }
    }

    pub fn latest_auto_backup_json(&mut self) -> Option<String> {
        let path = platform::latest_auto_backup_path()?;
        match std::fs::read_to_string(&path) {
            Ok(json) => Some(json),
            Err(error) => {
                self.feedback = Some(format!("No se pudo leer la copia automática: {error}"));
                None
            }
        }
    }

    pub fn show_evidence(&mut self, path: &str) {
        self.evidence_viewer = platform::read_evidence_data_url(path);
    }

    pub fn close_evidence(&mut self) {
        self.evidence_viewer = None;
    }

    pub fn latest_rate_label(&self) -> String {
        match self.rate_history.first() {
            Some((day, rate, source, _)) => {
                let origin = match source.as_str() {
                    "dolarapi" => "automática (DolarAPI)",
                    "bcv" => "automática (BCV)",
                    value if value.starts_with("manual") => "manual",
                    _ => source.as_str(),
                };
                format!("{} · {origin} · {}", format_date(*day), format_rate(*rate))
            }
            None => "Sin tasa registrada".into(),
        }
    }

    pub fn report(&self) -> Option<Report> {
        build_report(&self.expenses, &self.categories).ok()
    }

    pub fn income_report(&self) -> Option<Report> {
        build_income_report(&self.incomes, &self.income_categories).ok()
    }

    pub fn month_total(&self) -> i64 {
        let now = Local::now();
        let (year, month) = (now.year(), now.month());
        self.expenses
            .iter()
            .filter(|expense| {
                expense.local_date.year() == year && expense.local_date.month() == month
            })
            .map(|expense| expense.amount.cents())
            .sum()
    }

    pub fn month_income_total(&self) -> i64 {
        let now = Local::now();
        let (year, month) = (now.year(), now.month());
        self.incomes
            .iter()
            .filter(|income| income.local_date.year() == year && income.local_date.month() == month)
            .map(|income| income.amount.cents())
            .sum()
    }

    pub fn month_total_ves(&self, rate_cents: i64) -> Option<String> {
        let now = Local::now();
        let (year, month) = (now.year(), now.month());
        let mut original_sum: i64 = 0;
        let mut any = false;
        for expense in self.expenses.iter().filter(|expense| {
            expense.local_date.year() == year && expense.local_date.month() == month
        }) {
            any = true;
            match (
                expense.original_currency.as_deref(),
                expense.original_amount_cents,
            ) {
                (Some("VES"), Some(cents)) => original_sum += cents,
                _ => return money_ves(self.month_total(), rate_cents),
            }
        }
        if !any {
            return money_ves(0, rate_cents);
        }
        Some(format_money(
            original_sum,
            &Currency::new("VES").expect("VES válida"),
        ))
    }

    pub fn month_income_total_ves(&self, rate_cents: i64) -> Option<String> {
        let now = Local::now();
        let (year, month) = (now.year(), now.month());
        let mut original_sum: i64 = 0;
        let mut any = false;
        for income in self
            .incomes
            .iter()
            .filter(|income| income.local_date.year() == year && income.local_date.month() == month)
        {
            any = true;
            match (
                income.original_currency.as_deref(),
                income.original_amount_cents,
            ) {
                (Some("VES"), Some(cents)) => original_sum += cents,
                _ => return money_ves(self.month_income_total(), rate_cents),
            }
        }
        if !any {
            return money_ves(0, rate_cents);
        }
        Some(format_money(
            original_sum,
            &Currency::new("VES").expect("VES válida"),
        ))
    }

    pub fn month_balance(&self) -> i64 {
        self.month_income_total() - self.month_total()
    }

    pub fn all_time_balance(&self) -> i64 {
        let income: i64 = self.incomes.iter().map(|i| i.amount.cents()).sum();
        let expense: i64 = self.expenses.iter().map(|e| e.amount.cents()).sum();
        income - expense
    }

    /// Saldo acumulado después de cada actividad (en el mismo orden que `self.activity`).
    /// Calcula el impacto de cada acción sobre el balance; los edits se tratan como
    /// impacto 0 porque el log solo guarda el monto final, no el delta.
    pub fn activity_running_balances(&self) -> Vec<i64> {
        fn delta(kind: ActivityKind, amount_cents: i64) -> i64 {
            match kind {
                ActivityKind::IncomeCreated
                | ActivityKind::ExpenseRefunded
                | ActivityKind::ExpenseDeleted => amount_cents,
                ActivityKind::ExpenseCreated
                | ActivityKind::PaymentPaid
                | ActivityKind::PaymentAbono
                | ActivityKind::IncomeDeleted => -amount_cents,
                ActivityKind::ExpenseUpdated
                | ActivityKind::IncomeUpdated
                | ActivityKind::PaymentCreated
                | ActivityKind::PaymentDeleted
                | ActivityKind::Transfer
                | ActivityKind::TransferUpdated
                | ActivityKind::TransferDeleted
                | ActivityKind::CardTopUp => 0,
            }
        }
        // self.activity está en orden desc (más reciente primero). Calculamos hacia atrás.
        let mut balances = vec![0i64; self.activity.len()];
        let mut running = self.all_time_balance();
        for (i, entry) in self.activity.iter().enumerate() {
            balances[i] = running;
            running -= delta(entry.kind, entry.amount_cents);
        }
        balances
    }

    /// Devuelve (nombre de la cuenta, balance actual en centavos) de la cuenta
    /// afectada por esta entrada de actividad, si se puede determinar.
    pub fn account_for_activity(&self, entry: &ActivityEntry) -> Option<(String, i64)> {
        let account_id: Option<AccountId> = match entry.kind {
            ActivityKind::ExpenseCreated
            | ActivityKind::ExpenseUpdated
            | ActivityKind::ExpenseDeleted
            | ActivityKind::ExpenseRefunded => self
                .expenses
                .iter()
                .find(|e| e.id.get() == entry.entity_id)
                .and_then(|e| e.account_id),
            ActivityKind::IncomeCreated
            | ActivityKind::IncomeUpdated
            | ActivityKind::IncomeDeleted => self
                .incomes
                .iter()
                .find(|i| i.id.get() == entry.entity_id)
                .and_then(|i| i.account_id),
            // Los pagos no tienen account_id directo; se crea un expense aparte.
            ActivityKind::PaymentCreated
            | ActivityKind::PaymentPaid
            | ActivityKind::PaymentAbono
            | ActivityKind::PaymentDeleted => None,
            ActivityKind::Transfer
            | ActivityKind::TransferUpdated
            | ActivityKind::TransferDeleted => {
                let repo = self.repo.lock().ok()?;
                let transfer = repo
                    .transfer_by_id(TransferId::new(entry.entity_id))
                    .ok()??;
                Some(transfer.from_account_id)
            }
            ActivityKind::CardTopUp => {
                let repo = self.repo.lock().ok()?;
                let from = NaiveDate::from_ymd_opt(2000, 1, 1)?;
                let to = NaiveDate::from_ymd_opt(2030, 12, 31)?;
                let topups = repo.card_topups_between(from, to).ok()?;
                topups
                    .iter()
                    .find(|t| t.id.get() == entry.entity_id)
                    .map(|t| t.from_account_id)
            }
        };
        let account_id = account_id?;
        let account = self.accounts.iter().find(|a| a.id == account_id)?;
        Some((account.name.clone(), account.balance_cents))
    }

    pub fn recent(&self, limit: usize) -> Vec<Expense> {
        self.expenses.iter().take(limit).cloned().collect()
    }

    pub fn income_recent(&self, limit: usize) -> Vec<Income> {
        self.incomes.iter().take(limit).cloned().collect()
    }

    pub fn category_of(&self, id: CategoryId) -> Option<&Category> {
        self.categories.iter().find(|category| category.id == id)
    }

    pub fn income_category_of(&self, id: CategoryId) -> Option<&Category> {
        self.income_categories
            .iter()
            .find(|category| category.id == id)
    }

    pub fn account_display_name(&self, account_id: Option<AccountId>) -> Option<String> {
        let id = account_id?;
        self.accounts
            .iter()
            .find(|account| account.id == id)
            .map(|account| account.name.clone())
    }

    pub fn due_payments(&self) -> Vec<(RecurringPayment, PaymentStatus)> {
        let today = Local::now().date_naive();
        let mut items: Vec<_> = self
            .payments
            .iter()
            .filter_map(|payment| {
                let status = payment.status(today);
                matches!(
                    status,
                    PaymentStatus::Overdue(_) | PaymentStatus::DueSoon(_)
                )
                .then(|| (payment.clone(), status))
            })
            .collect();
        items.sort_by_key(|(payment, _)| payment.due_date(today.year(), today.month()));
        items
    }

    /// Pagos pendientes para mostrar en Inicio: con fecha ordenados por la más próxima,
    /// y los sin fecha al final.
    pub fn home_pending_payments(&self) -> Vec<(RecurringPayment, PaymentStatus)> {
        let today = Local::now().date_naive();
        let mut dated: Vec<_> = self
            .payments
            .iter()
            .filter_map(|payment| {
                let status = payment.status(today);
                matches!(
                    status,
                    PaymentStatus::Pending(_)
                        | PaymentStatus::DueSoon(_)
                        | PaymentStatus::Overdue(_)
                )
                .then(|| (payment.clone(), status))
            })
            .collect();
        dated.sort_by_key(|(payment, _)| payment.due_date(today.year(), today.month()));

        let mut no_due: Vec<_> = self
            .payments
            .iter()
            .filter_map(|payment| {
                let status = payment.status(today);
                matches!(status, PaymentStatus::NoDue).then(|| (payment.clone(), status))
            })
            .collect();
        no_due.sort_by_key(|(a, _)| a.name.to_lowercase());

        dated.extend(no_due);
        dated
    }
}

/// Los dígitos del input son centavos, igual que en el POS de inventorySystem.
pub fn parse_cents(input: &str) -> Option<i64> {
    let digits: String = input.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    let cents: i64 = digits.parse().ok()?;
    (cents > 0).then_some(cents)
}

/// Como `parse_cents` pero permite saldo cero (útil para cuentas y tarjetas nuevas).
pub fn parse_cents_non_negative(input: &str) -> Option<i64> {
    let digits: String = input.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return Some(0);
    }
    digits.parse::<i64>().ok()
}

/// Extrae solo los dígitos de un texto de input, ignorando puntos, comas y otros
/// separadores de formato. Mantiene el estado con dígitos crudos mientras el
/// input muestra el monto formateado como moneda.
pub fn raw_digits_from_input(input: &str) -> String {
    input.chars().filter(|c| c.is_ascii_digit()).collect()
}

pub fn input_from_cents(cents: i64) -> String {
    format_cents_input(&cents.to_string(), "VES")
}

pub fn payment_status_text(status: PaymentStatus) -> String {
    match status {
        PaymentStatus::Paid => "Pagado".into(),
        PaymentStatus::Pending(days) => format!("Vence en {days} días"),
        PaymentStatus::DueSoon(0) => "Vence hoy".into(),
        PaymentStatus::DueSoon(days) => format!("Vence en {days} días"),
        PaymentStatus::Overdue(days) => format!("Vencido hace {days} días"),
        PaymentStatus::NoDue => "Sin fecha de vencimiento".into(),
    }
}

pub fn money_usd(cents: i64) -> String {
    format_money(cents, &Currency::new("USD").expect("USD válida"))
}

/// Formatea centavos en la moneda indicada; cae a USD si el código no es válido.
pub fn money_in(cents: i64, currency_code: &str) -> String {
    Currency::new(currency_code)
        .map(|currency| format_money(cents, &currency))
        .unwrap_or_else(|_| money_usd(cents))
}

/// Magnitud de un movimiento expresada en la moneda de la cuenta que lo recibe.
pub fn movement_account_magnitude(
    entry_cents: i64,
    original_amount_cents: Option<i64>,
    original_currency: Option<&str>,
    usd_cents: i64,
    rate_cents: Option<i64>,
    account: &Account,
) -> i64 {
    if account.currency.as_str() == "VES" {
        if original_currency == Some("VES") {
            original_amount_cents.unwrap_or(entry_cents)
        } else {
            usd_to_ves(usd_cents, rate_cents.unwrap_or(0)).unwrap_or(usd_cents)
        }
    } else {
        usd_cents
    }
}

pub fn money_ves(usd_cents: i64, rate_cents: i64) -> Option<String> {
    usd_to_ves(usd_cents, rate_cents)
        .map(|cents| format_money(cents, &Currency::new("VES").expect("VES válida")))
}

pub fn display_ves(
    usd_cents: i64,
    rate_cents: i64,
    original_amount_cents: Option<i64>,
    original_currency: Option<&str>,
) -> Option<String> {
    if original_currency == Some("VES")
        && let Some(cents) = original_amount_cents
    {
        return Some(format_money(
            cents,
            &Currency::new("VES").expect("VES válida"),
        ));
    }
    money_ves(usd_cents, rate_cents)
}

/// Escribe una copia automática local si han pasado las horas configuradas.
/// Devuelve la ruta cuando se creó una copia.
pub fn auto_backup(repo: &SqliteRepository, force: bool) -> Option<String> {
    let hours = repo
        .get_setting(AUTO_BACKUP_INTERVAL_SETTING)
        .ok()
        .flatten()
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(12)
        .clamp(1, 168);
    let now = Local::now().timestamp();
    if !force {
        let last = repo
            .get_setting(LAST_AUTO_BACKUP_SETTING)
            .ok()
            .flatten()
            .and_then(|value| value.parse::<i64>().ok())
            .unwrap_or(0);
        if now - last < hours * 3600 {
            return None;
        }
    }
    let backup = repo.export_backup().ok()?;
    let json = serde_json::to_string(&backup).ok()?;
    let path = platform::write_auto_backup(&json, 3)?;
    let _ = repo.set_setting(LAST_AUTO_BACKUP_SETTING, &now.to_string());
    log::info!("copia automática guardada en {path}");
    Some(path)
}

/// Revisa periódicamente si toca una copia automática mientras la app está abierta.
pub fn start_auto_backup_loop(repo: Arc<Mutex<SqliteRepository>>) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(StdDuration::from_secs(600));
            if let Ok(guard) = repo.lock() {
                let _ = auto_backup(&guard, false);
            }
        }
    });
}

#[cfg(feature = "self-update")]
fn check_update_available(repo: &SqliteRepository) -> Option<String> {
    let source = repo
        .get_setting(UPDATE_URL_SETTING)
        .ok()
        .flatten()
        .unwrap_or_default();
    let source = if source.trim().is_empty() {
        UpdateSource::GitHub
    } else {
        UpdateSource::Local(source.trim().trim_end_matches('/').to_owned())
    };
    let resolved = platform::resolve_update(&source).ok()?;
    let (local_code, _) = platform::local_version();
    if resolved.info.version_code > local_code {
        Some(resolved.info.version_name)
    } else {
        None
    }
}

/// Actualiza la tasa en segundo plano y la persiste; la UI la recoge en el próximo refresh.
pub fn start_rate_refresh_loop(repo: Arc<Mutex<SqliteRepository>>) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(StdDuration::from_secs(30 * 60));
            if let Some((rate, day, source)) = platform::fetch_exchange_rate()
                && let Ok(guard) = repo.lock()
            {
                let _ = guard.set_setting(RATE_SETTING, &rate.to_string());
                let _ = guard.set_rate_for_day(day, rate, source);
            }
        }
    });
}

#[cfg(feature = "self-update")]
fn load_update_available(repo: &SqliteRepository) -> Option<String> {
    let value = repo
        .get_setting(UPDATE_AVAILABLE_SETTING)
        .ok()
        .flatten()
        .filter(|v| !v.is_empty())?;
    Some(value)
}

#[cfg(feature = "self-update")]
fn store_update_available(repo: &SqliteRepository, available: Option<String>) {
    let _ = repo.set_setting(UPDATE_AVAILABLE_SETTING, available.as_deref().unwrap_or(""));
}

/// Revisa periódicamente si hay una versión nueva publicada.
#[cfg(feature = "self-update")]
pub fn start_update_check_loop(repo: Arc<Mutex<SqliteRepository>>) {
    std::thread::spawn(move || {
        loop {
            let available = repo.lock().ok().and_then(|g| check_update_available(&g));
            if let Ok(guard) = repo.lock() {
                store_update_available(&guard, available);
            }
            std::thread::sleep(StdDuration::from_secs(6 * 60 * 60));
        }
    });
}

#[cfg(feature = "self-update")]
pub fn check_update_on_start(repo: Arc<Mutex<SqliteRepository>>) {
    std::thread::spawn(move || {
        let available = repo.lock().ok().and_then(|g| check_update_available(&g));
        if let Ok(guard) = repo.lock() {
            store_update_available(&guard, available);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_amounts_as_digit_centavos() {
        assert_eq!(parse_cents("1250"), Some(1250));
        assert_eq!(parse_cents("1,250"), Some(1250));
        assert_eq!(parse_cents("1.250.00"), Some(125000));
        assert_eq!(parse_cents("0"), None);
        assert_eq!(parse_cents("abc"), None);
        assert_eq!(parse_cents(""), None);
    }

    #[cfg(feature = "self-update")]
    #[test]
    fn prepare_update_uses_github_unless_local_url_is_set() {
        let repo = finance_store::SqliteRepository::open_in_memory().expect("repo en memoria");
        let mut state = AppState::new(repo);
        assert_eq!(state.prepare_update().unwrap(), UpdateSource::GitHub);

        state.set_update_url("http://192.168.0.10:8000".into());
        assert_eq!(
            state.prepare_update().unwrap(),
            UpdateSource::Local("http://192.168.0.10:8000".into())
        );

        state.set_update_url("http://example.com:8000".into());
        assert!(state.prepare_update().is_err());

        state.set_update_url(String::new());
        assert_eq!(state.prepare_update().unwrap(), UpdateSource::GitHub);
    }

    #[test]
    fn formats_money_using_each_currency_convention() {
        assert_eq!(money_usd(123456), "USD 1,234.56");
        assert_eq!(money_ves(100, 85789).as_deref(), Some("Bs.S 857,89"));
        assert_eq!(money_ves(1000, 0), None);
        assert_eq!(money_in(123456, "USD"), "USD 1,234.56");
        assert_eq!(money_in(123456, "VES"), "Bs.S 1.234,56");
        assert_eq!(money_in(123456, "BTC"), "BTC 1,234.56");
    }

    #[test]
    fn formats_visible_dates_for_venezuela() {
        let day = NaiveDate::from_ymd_opt(2026, 11, 5).expect("fecha válida");
        assert_eq!(format_date(day), "05/11/2026");
    }

    #[test]
    fn formats_visible_clock_in_twelve_hour_style() {
        let cases = [
            (0, 5, "12:05 a. m."),
            (9, 5, "9:05 a. m."),
            (12, 0, "12:00 p. m."),
            (22, 31, "10:31 p. m."),
        ];
        for (hour, minute, expected) in cases {
            let time = chrono::NaiveTime::from_hms_opt(hour, minute, 0).expect("hora válida");
            assert_eq!(format_clock(&time), expected);
        }
    }

    #[test]
    fn rate_input_round_trips_without_losing_zeros() {
        assert_eq!(input_from_cents(85789), "857,89");
        assert_eq!(input_from_cents(85705), "857,05");
        assert_eq!(parse_cents(&input_from_cents(85789)), Some(85789));
        assert_eq!(parse_cents(&input_from_cents(85705)), Some(85705));
    }

    #[test]
    fn manual_expense_rate_overrides_history_and_is_saved() {
        let repo = finance_store::SqliteRepository::open_in_memory().expect("repo en memoria");
        let mut state = AppState::new(repo);
        let day = NaiveDate::from_ymd_opt(2026, 10, 15).expect("fecha válida");
        state
            .repo
            .lock()
            .unwrap()
            .set_rate_for_day(day, 10000, "test")
            .unwrap();

        state.expense_date = day.to_string();
        state.entry_currency = EntryCurrency::Ves;
        state.amount = "10000".into();
        state.expense_rate_input = "120,00".into();
        state.add_expense();

        assert!(state.toast.is_some(), "feedback: {:?}", state.feedback);
        let repo = state.repo.lock().unwrap();
        assert_eq!(repo.rate_on(day).unwrap().unwrap().1, 12000);
        let expenses = repo.expenses_between(day, day).unwrap();
        assert_eq!(expenses.len(), 1);
        assert_eq!(expenses[0].rate_cents, Some(12000));
    }

    #[test]
    fn refund_creates_income_and_keeps_the_expense() {
        let repo = finance_store::SqliteRepository::open_in_memory().expect("repo en memoria");
        let mut state = AppState::new(repo);
        let day = chrono::NaiveDate::from_ymd_opt(2026, 11, 23).unwrap();
        state.refresh();
        state.category_id = Some(state.categories[0].id);
        state.amount = "1550".into();
        state.note = "Almuerzo".into();
        state.expense_date = day.to_string();
        state.expense_method = MovementMethod::BankTransfer;
        state.add_expense();

        let expense = state.expenses[0].clone();
        state.refund_expense(expense.id);

        assert_eq!(state.expenses.len(), 1, "el gasto original se conserva");
        assert_eq!(state.incomes.len(), 1);
        let income = &state.incomes[0];
        assert_eq!(income.amount, expense.amount);
        assert_eq!(income.local_date, expense.local_date);
        assert_eq!(income.method, MovementMethod::BankTransfer);
        assert_eq!(income.note.as_deref(), Some("Devolución de Almuerzo"));
        let category = state
            .income_categories
            .iter()
            .find(|c| c.id == income.category_id)
            .unwrap();
        assert!(
            category.name.eq_ignore_ascii_case("otros")
                || category.name.eq_ignore_ascii_case("other")
        );
    }

    #[test]
    fn cashea_inputs_add_up_to_the_purchase_total() {
        let repo = finance_store::SqliteRepository::open_in_memory().expect("repo en memoria");
        let mut state = AppState::new(repo);
        state.cashea_initial = "1000".into();
        state.cashea_installments = "3".into();
        state.cashea_installment = "5000".into();
        state.sync_cashea_total();
        assert_eq!(state.payment_amount, "16000");
        state.cashea_installments = "abc".into();
        state.sync_cashea_total();
        assert_eq!(state.payment_amount, "1000");
    }

    #[test]
    fn cashea_creates_initial_expense_and_installments_every_14_days() {
        let repo = finance_store::SqliteRepository::open_in_memory().expect("repo en memoria");
        let mut state = AppState::new(repo);
        let today = Local::now().date_naive();
        state
            .repo
            .lock()
            .unwrap()
            .set_rate_for_day(today, 10000, "test")
            .unwrap();
        state.refresh();
        let category = state.categories[0].id;
        state.payment_name = "Nevera".into();
        state.payment_note = "prueba".into();
        state.cashea_initial = "10000".into();
        state.cashea_installments = "3".into();
        state.cashea_installment = "5000".into();

        state.add_cashea_payment("Nevera".into(), category);

        assert!(
            state.feedback.as_deref().unwrap_or("").contains("3 cuotas"),
            "{:?}",
            state.feedback
        );
        let repo = state.repo.lock().unwrap();
        assert_eq!(repo.expenses_between(today, today).unwrap().len(), 1);
        let payments = repo.recurring_payments().unwrap();
        assert_eq!(payments.len(), 3);
        assert!(payments.iter().all(|p| p.method == PaymentMethod::Cashea));
        assert!(payments.iter().all(|p| p.is_one_time()));
        let mut dates: Vec<_> = payments.iter().filter_map(|p| p.due_date).collect();
        dates.sort();
        assert_eq!(dates[0], today + Duration::days(14));
        assert_eq!(dates[1], today + Duration::days(28));
        assert_eq!(dates[2], today + Duration::days(42));
    }

    #[test]
    fn cashea_allows_zero_initial() {
        let repo = finance_store::SqliteRepository::open_in_memory().expect("repo en memoria");
        let mut state = AppState::new(repo);
        let today = Local::now().date_naive();
        state
            .repo
            .lock()
            .unwrap()
            .set_rate_for_day(today, 10000, "test")
            .unwrap();
        state.refresh();
        let category = state.categories[0].id;
        state.cashea_initial = "0".into();
        state.cashea_installments = "2".into();
        state.cashea_installment = "5000".into();
        state.add_cashea_payment("Teléfono".into(), category);

        assert!(
            state
                .feedback
                .as_deref()
                .unwrap_or("")
                .contains("sin inicial"),
            "{:?}",
            state.feedback
        );
        let repo = state.repo.lock().unwrap();
        assert_eq!(repo.expenses_between(today, today).unwrap().len(), 0);
        assert_eq!(repo.recurring_payments().unwrap().len(), 2);
    }

    #[test]
    fn adds_an_income_and_updates_the_balance() {
        let repo = finance_store::SqliteRepository::open_in_memory().expect("repo en memoria");
        let mut state = AppState::new(repo);

        state.income_amount = "25000000".into();
        state.income_note = "sueldo".into();
        state.add_income();

        assert!(state.toast.is_some(), "feedback: {:?}", state.feedback);
        assert_eq!(state.view, View::Home);
        assert_eq!(state.month_income_total(), 25000000);
        assert_eq!(state.month_balance(), 25000000);
        assert_eq!(state.incomes.len(), 1);
        assert_eq!(state.income_recent(1)[0].note.as_deref(), Some("sueldo"));

        let id = state.incomes[0].id;
        state.remove_income(id);
        assert!(state.incomes.is_empty());
        assert_eq!(state.month_balance(), 0);
    }

    #[test]
    fn searches_payments_and_logs_their_creation() {
        let repo = finance_store::SqliteRepository::open_in_memory().expect("repo en memoria");
        let mut state = AppState::new(repo);
        state.refresh();
        state.payment_category_id = Some(state.categories[0].id);
        state.payment_name = "Luz".into();
        state.payment_amount = "1500".into();
        state.payment_day = "5".into();
        state.add_payment();

        assert!(
            state.feedback.as_deref().unwrap_or("").contains("creado"),
            "feedback: {:?}",
            state.feedback
        );
        assert_eq!(state.searched_payments().len(), 1);
        state.search_query = "luz".into();
        assert_eq!(state.searched_payments().len(), 1);
        state.search_query = "agua".into();
        assert!(state.searched_payments().is_empty());
        assert!(state.activity.iter().any(
            |entry| entry.kind == ActivityKind::PaymentCreated && entry.summary.contains("Luz")
        ));
    }

    #[test]
    fn payment_in_bolivars_keeps_original_amount_for_display() {
        let repo = finance_store::SqliteRepository::open_in_memory().expect("repo en memoria");
        let today = Local::now().date_naive();
        repo.set_rate_for_day(today, 93696, "test").unwrap();
        let mut state = AppState::new(repo);
        state.refresh();
        state.payment_category_id = Some(state.categories[0].id);
        state.entry_currency = EntryCurrency::Ves;
        state.payment_name = "Servicio".into();
        state.payment_amount = "260000".into(); // Bs 2.600,00
        state.payment_day = "5".into();
        state.add_payment();

        assert_eq!(state.payments.len(), 1, "feedback: {:?}", state.feedback);
        let payment = &state.payments[0];
        assert_eq!(payment.original_amount_cents, Some(260000));
        assert_eq!(payment.original_currency.as_deref(), Some("VES"));
        assert_eq!(
            display_ves(
                payment.amount.cents(),
                93696,
                payment.original_amount_cents,
                payment.original_currency.as_deref(),
            ),
            Some("Bs.S 2.600,00".into())
        );
    }

    #[test]
    fn edit_prefills_raw_digits_for_amounts_and_rates() {
        let repo = finance_store::SqliteRepository::open_in_memory().expect("repo en memoria");
        let mut state = AppState::new(repo);
        state.refresh();
        let day = NaiveDate::from_ymd_opt(2026, 11, 23).expect("fecha válida");
        state.category_id = Some(state.categories[0].id);
        state.entry_currency = EntryCurrency::Ves;
        state.amount = "4499203".into();
        state.expense_rate_input = "85789".into();
        state.expense_date = day.to_string();
        state.add_expense();

        assert_eq!(state.expenses.len(), 1, "feedback: {:?}", state.feedback);
        let expense = state.expenses[0].clone();
        let original = expense.original_amount_cents.expect("monto original en Bs");

        state.begin_edit_expense(expense.id);
        assert_eq!(state.amount, original.to_string());
        assert_eq!(format_cents_input(&state.amount, "VES"), "44.992,03");
        assert_eq!(state.expense_rate_input, "85789");
        assert_eq!(
            format_cents_input(&state.expense_rate_input, "VES"),
            "857,89"
        );
    }

    #[test]
    fn mixed_expense_saves_parts_and_prefills_on_edit() {
        let repo = finance_store::SqliteRepository::open_in_memory().expect("repo en memoria");
        let mut state = AppState::new(repo);
        state.refresh();
        state.category_id = Some(state.categories[0].id);
        state.entry_currency = EntryCurrency::Usd;
        state.expense_method = MovementMethod::Mixed;
        state.split_cash = "500".into();
        state.split_transfer = "750".into();
        state.add_expense();

        assert_eq!(state.expenses.len(), 1, "feedback: {:?}", state.feedback);
        let expense = state.expenses[0].clone();
        assert_eq!(expense.method, MovementMethod::Mixed);
        assert_eq!(expense.amount.cents(), 1250);
        assert_eq!(expense.split_cash_cents, Some(500));
        assert_eq!(expense.split_transfer_cents, Some(750));

        state.begin_edit_expense(expense.id);
        assert_eq!(state.expense_method, MovementMethod::Mixed);
        assert_eq!(state.split_cash, "500");
        assert_eq!(state.split_transfer, "750");
    }

    #[test]
    fn abono_partial_converts_bolivars_and_reduces_balance() {
        let repo = finance_store::SqliteRepository::open_in_memory().expect("repo en memoria");
        let category_id = repo.add_category("Compras", None, "#ffffff").unwrap();
        let today = Local::now().date_naive();
        repo.set_rate_for_day(today, 10000, "test").unwrap();
        let due = NaiveDate::from_ymd_opt(2026, 12, 1).expect("fecha válida");
        let id = repo
            .add_recurring_payment(&NewRecurringPayment {
                kind: RecurringKind::Payment,
                name: "Cashea".into(),
                amount: Money::new(1000, Currency::new("USD").unwrap()).unwrap(),
                category_id,
                due_day: 1,
                due_date: Some(due),
                method: PaymentMethod::Cashea,
                note: None,
                statement_closing_day: None,
                payment_due_day: None,
                due_day_last: false,
                first_active_period: None,
                no_due_date: false,
                original_amount_cents: None,
                original_currency: None,
            })
            .unwrap();

        let mut state = AppState::new(repo);
        state.refresh();
        state.request_abono(id);
        state.abono_currency = EntryCurrency::Ves;
        state.abono_amount = "50000".into();
        state.confirm_abono();

        assert!(
            state.pending_abono.is_none(),
            "feedback: {:?}",
            state.feedback
        );
        let payment = &state.payments[0];
        assert_eq!(payment.paid_cents, 500);
        assert_eq!(payment.remaining_cents(), 500);
        assert_eq!(state.expenses.len(), 1);
        assert_eq!(state.expenses[0].amount.cents(), 500);
        assert_eq!(state.expenses[0].original_amount_cents, Some(50000));
        assert!(
            state
                .activity
                .iter()
                .any(|entry| entry.kind == ActivityKind::PaymentAbono)
        );
    }
}

// ═════════════════════════════════════════════════════════════════════════════
// Capa tipo API: funciones de conveniencia para control de la app por IA
// ═════════════════════════════════════════════════════════════════════════════

/// Punto único de entrada para operaciones de la app.
/// Una IA puede llamar a `execute_command` con cualquier variante en lugar de
/// manipular campos del estado directamente.
#[derive(Debug, Clone)]
pub enum AppCommand {
    /// Crear una cuenta bancaria.
    CreateAccount {
        name: String,
        bank: String,
        balance_cents: i64,
        currency_code: String,
    },
    /// Crear un gasto.
    CreateExpense {
        name: String,
        amount_cents: i64,
        category_id: CategoryId,
        note: Option<String>,
        date: String, // "YYYY-MM-DD"
        method: MovementMethod,
        account_id: Option<AccountId>,
    },
    /// Crear un ingreso.
    CreateIncome {
        name: String,
        amount_cents: i64,
        category_id: CategoryId,
        note: Option<String>,
        date: String, // "YYYY-MM-DD"
        method: MovementMethod,
        account_id: Option<AccountId>,
    },
    /// Crear un pago recurrente (deuda).
    CreatePayment {
        name: String,
        amount_cents: i64,
        due_day: u8,
        method: PaymentMethod,
        category_id: CategoryId,
        note: Option<String>,
    },
    /// Transferir saldo entre cuentas propias.
    TransferBetweenAccounts {
        from: AccountId,
        to: AccountId,
        amount_cents: i64,
        note: Option<String>,
    },
    /// Recargar una tarjeta desde una cuenta.
    TopUpCard {
        from_account: AccountId,
        to_card: CardId,
        amount_cents: i64,
        note: Option<String>,
    },
    /// Ajustar el saldo de una cuenta manualmente.
    SetAccountBalance { id: AccountId, balance_cents: i64 },
    /// Eliminar una cuenta.
    DeleteAccount { id: AccountId },
    /// Eliminar una tarjeta.
    DeleteCard { id: CardId },
    /// Eliminar un gasto.
    DeleteExpense { id: ExpenseId },
    /// Eliminar un ingreso.
    DeleteIncome { id: IncomeId },
    /// Eliminar un pago recurrente.
    DeletePayment { id: RecurringPaymentId },
}

/// Ejecuta un comando de la capa API. Devuelve un mensaje legible de éxito o error.
impl AppState {
    pub fn execute_command(&mut self, command: AppCommand) -> Result<String, String> {
        match command {
            AppCommand::CreateAccount {
                name,
                bank,
                balance_cents,
                currency_code,
            } => self
                .api_create_account(&name, &bank, balance_cents, &currency_code)
                .map(|id| format!("Cuenta creada (id {})", id.get())),
            AppCommand::CreateExpense {
                name,
                amount_cents,
                category_id,
                note,
                date,
                method,
                account_id,
            } => self
                .api_create_expense(
                    &name,
                    amount_cents,
                    category_id,
                    note,
                    &date,
                    method,
                    account_id,
                )
                .map(|id| format!("Gasto creado (id {})", id.get())),
            AppCommand::CreateIncome {
                name,
                amount_cents,
                category_id,
                note,
                date,
                method,
                account_id,
            } => self
                .api_create_income(
                    &name,
                    amount_cents,
                    category_id,
                    note,
                    &date,
                    method,
                    account_id,
                )
                .map(|id| format!("Ingreso creado (id {})", id.get())),
            AppCommand::CreatePayment {
                name,
                amount_cents,
                due_day,
                method,
                category_id,
                note,
            } => self
                .api_create_payment(&name, amount_cents, due_day, method, category_id, note)
                .map(|id| format!("Pago creado (id {})", id.get())),
            AppCommand::TransferBetweenAccounts {
                from,
                to,
                amount_cents,
                note,
            } => self
                .api_transfer_between_accounts(from, to, amount_cents, note)
                .map(|_| "Transferencia registrada".to_owned()),
            AppCommand::TopUpCard {
                from_account,
                to_card,
                amount_cents,
                note,
            } => self
                .api_topup_card(from_account, to_card, amount_cents, note)
                .map(|_| "Recarga de tarjeta registrada".to_owned()),
            AppCommand::SetAccountBalance { id, balance_cents } => self
                .api_set_account_balance(id, balance_cents)
                .map(|_| "Saldo de cuenta actualizado".to_owned()),
            AppCommand::DeleteAccount { id } => self
                .api_delete_account(id)
                .map(|_| "Cuenta eliminada".to_owned()),
            AppCommand::DeleteCard { id } => self
                .api_delete_card(id)
                .map(|_| "Tarjeta eliminada".to_owned()),
            AppCommand::DeleteExpense { id } => self
                .api_delete_expense(id)
                .map(|_| "Gasto eliminado".to_owned()),
            AppCommand::DeleteIncome { id } => self
                .api_delete_income(id)
                .map(|_| "Ingreso eliminado".to_owned()),
            AppCommand::DeletePayment { id } => self
                .api_delete_payment(id)
                .map(|_| "Pago eliminado".to_owned()),
        }
    }

    // ═════════════════════════════════════════════════════════════════════════════
    // Consultas read-only
    // ═════════════════════════════════════════════════════════════════════════════

    /// Cantidad de cuentas registradas.
    pub fn account_count(&self) -> usize {
        self.accounts.len()
    }

    /// Cantidad de tarjetas registradas.
    pub fn card_count(&self) -> usize {
        self.cards.len()
    }

    /// Cantidad de categorías registradas.
    pub fn category_count(&self) -> usize {
        self.categories.len()
    }

    /// Cantidad de gastos registrados.
    pub fn expense_count(&self) -> usize {
        self.expenses.len()
    }

    /// Cantidad de ingresos registrados.
    pub fn income_count(&self) -> usize {
        self.incomes.len()
    }

    /// Cantidad de pagos recurrentes registrados.
    pub fn payment_count(&self) -> usize {
        self.payments.len()
    }

    /// Saldo actual de una cuenta en centavos.
    pub fn account_balance(&self, id: AccountId) -> Option<i64> {
        self.accounts
            .iter()
            .find(|a| a.id == id)
            .map(|a| a.balance_cents)
    }

    /// Lista de categorías con id y nombre (útil para que una IA sepa qué id usar).
    pub fn list_categories(&self) -> Vec<(CategoryId, String)> {
        self.categories
            .iter()
            .map(|c| (c.id, c.name.clone()))
            .collect()
    }

    /// Lista de cuentas con id, nombre y saldo.
    pub fn list_accounts(&self) -> Vec<(AccountId, String, i64, String)> {
        self.accounts
            .iter()
            .map(|a| {
                (
                    a.id,
                    a.name.clone(),
                    a.balance_cents,
                    a.currency.as_str().to_owned(),
                )
            })
            .collect()
    }

    // ═════════════════════════════════════════════════════════════════════════════
    // Escritura con parámetros directos (wrappers sobre las funciones existentes)
    // ═════════════════════════════════════════════════════════════════════════════

    fn api_create_account(
        &mut self,
        name: &str,
        bank: &str,
        balance_cents: i64,
        currency_code: &str,
    ) -> Result<AccountId, String> {
        let trimmed_name = name.trim();
        if trimmed_name.is_empty() {
            return Err("El nombre de la cuenta no puede estar vacío".to_owned());
        }
        let trimmed_bank = bank.trim();
        if trimmed_bank.is_empty() {
            return Err("El banco no puede estar vacío".to_owned());
        }
        if balance_cents < 0 {
            return Err("El saldo no puede ser negativo".to_owned());
        }
        let currency = Currency::new(currency_code)
            .map_err(|_| format!("Moneda inválida: {}", currency_code))?;
        let new = NewAccount {
            name: trimmed_name.to_owned(),
            bank: trimmed_bank.to_owned(),
            currency,
            balance_cents,
        };
        new.validate()
            .map_err(|e| format!("Validación falló: {:?}", e))?;
        let result = self
            .repo
            .lock()
            .map_err(|_| "No se pudo acceder a la base de datos".to_owned())
            .and_then(|repo| repo.add_account(&new).map_err(|e| format!("{:?}", e)));
        match result {
            Ok(id) => {
                self.refresh();
                Ok(id)
            }
            Err(msg) => Err(msg),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn api_create_expense(
        &mut self,
        name: &str,
        amount_cents: i64,
        category_id: CategoryId,
        note: Option<String>,
        date: &str,
        method: MovementMethod,
        account_id: Option<AccountId>,
    ) -> Result<ExpenseId, String> {
        let day = NaiveDate::parse_from_str(date, "%Y-%m-%d")
            .map_err(|_| format!("Fecha inválida: {} (usa YYYY-MM-DD)", date))?;
        if amount_cents <= 0 {
            return Err("El monto debe ser mayor a 0".to_owned());
        }
        let currency =
            Currency::new(DEFAULT_CURRENCY).map_err(|_| "Moneda USD inválida".to_owned())?;
        let amount = Money::new(amount_cents, currency).map_err(|_| "Monto inválido".to_owned())?;
        let (rate_day, rate_cents) = self.rate_for(day).unzip();
        let new = NewExpense {
            amount,
            category_id,
            account_id,
            note: note.clone().filter(|n| !n.trim().is_empty()),
            spent_at: local_moment_at(day),
            local_date: day,
            evidence_path: None,
            rate_cents,
            rate_day: rate_day.map(|v| v.to_string()),
            method,
            original_amount_cents: None,
            original_currency: None,
            split_cash_cents: None,
            split_transfer_cents: None,
        };
        new.validate()
            .map_err(|e| format!("Validación falló: {:?}", e))?;
        let result = self
            .repo
            .lock()
            .map_err(|_| "No se pudo acceder a la base de datos".to_owned())
            .and_then(|repo| repo.insert_expense(&new).map_err(|e| format!("{:?}", e)));
        match result {
            Ok(id) => {
                self.log_activity(
                    ActivityKind::ExpenseCreated,
                    id.get(),
                    name.to_owned(),
                    amount_cents,
                    Some("USD"),
                );
                self.refresh();
                Ok(id)
            }
            Err(msg) => Err(msg),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn api_create_income(
        &mut self,
        name: &str,
        amount_cents: i64,
        category_id: CategoryId,
        note: Option<String>,
        date: &str,
        method: MovementMethod,
        account_id: Option<AccountId>,
    ) -> Result<IncomeId, String> {
        let day = NaiveDate::parse_from_str(date, "%Y-%m-%d")
            .map_err(|_| format!("Fecha inválida: {} (usa YYYY-MM-DD)", date))?;
        if amount_cents <= 0 {
            return Err("El monto debe ser mayor a 0".to_owned());
        }
        let currency =
            Currency::new(DEFAULT_CURRENCY).map_err(|_| "Moneda USD inválida".to_owned())?;
        let amount = Money::new(amount_cents, currency).map_err(|_| "Monto inválido".to_owned())?;
        let (rate_day, rate_cents) = self.rate_for(day).unzip();
        let new = NewIncome {
            amount,
            category_id,
            account_id,
            note: note.clone().filter(|n| !n.trim().is_empty()),
            received_at: local_moment_at(day),
            local_date: day,
            rate_cents,
            rate_day: rate_day.map(|v| v.to_string()),
            method,
            original_amount_cents: None,
            original_currency: None,
        };
        new.validate()
            .map_err(|e| format!("Validación falló: {:?}", e))?;
        let result = self
            .repo
            .lock()
            .map_err(|_| "No se pudo acceder a la base de datos".to_owned())
            .and_then(|repo| repo.insert_income(&new).map_err(|e| format!("{:?}", e)));
        match result {
            Ok(id) => {
                self.log_activity(
                    ActivityKind::IncomeCreated,
                    id.get(),
                    name.to_owned(),
                    amount_cents,
                    Some("USD"),
                );
                self.refresh();
                Ok(id)
            }
            Err(msg) => Err(msg),
        }
    }

    fn api_create_payment(
        &mut self,
        name: &str,
        amount_cents: i64,
        due_day: u8,
        method: PaymentMethod,
        category_id: CategoryId,
        note: Option<String>,
    ) -> Result<RecurringPaymentId, String> {
        if amount_cents <= 0 {
            return Err("El monto debe ser mayor a 0".to_owned());
        }
        if name.trim().is_empty() {
            return Err("El nombre del pago no puede estar vacío".to_owned());
        }
        if name.trim().chars().count() > 40 {
            return Err("El nombre del pago es demasiado largo (máx. 40 caracteres)".to_owned());
        }
        let today = Local::now().date_naive();
        let due_date = NaiveDate::from_ymd_opt(today.year(), today.month(), due_day as u32)
            .or_else(|| NaiveDate::from_ymd_opt(today.year(), today.month() + 1, due_day as u32))
            .ok_or("Día de vencimiento inválido")?;
        let currency =
            Currency::new(DEFAULT_CURRENCY).map_err(|_| "Moneda USD inválida".to_owned())?;
        let amount = Money::new(amount_cents, currency).map_err(|_| "Monto inválido".to_owned())?;
        let first_active_period = Some((today.year(), today.month()));
        let new = NewRecurringPayment {
            kind: RecurringKind::Payment,
            name: name.trim().to_owned(),
            amount,
            category_id,
            due_day,
            due_date: Some(due_date),
            method,
            note: note.clone().filter(|n| !n.trim().is_empty()),
            statement_closing_day: None,
            payment_due_day: None,
            due_day_last: false,
            first_active_period,
            no_due_date: false,
            original_amount_cents: None,
            original_currency: None,
        };
        new.validate()
            .map_err(|e| format!("Validación falló: {:?}", e))?;
        let result = self
            .repo
            .lock()
            .map_err(|_| "No se pudo acceder a la base de datos".to_owned())
            .and_then(|repo| {
                repo.add_recurring_payment(&new)
                    .map_err(|e| format!("{:?}", e))
            });
        match result {
            Ok(id) => {
                self.refresh();
                Ok(id)
            }
            Err(msg) => Err(msg),
        }
    }

    fn api_transfer_between_accounts(
        &mut self,
        from: AccountId,
        to: AccountId,
        amount_cents: i64,
        note: Option<String>,
    ) -> Result<(), String> {
        if amount_cents <= 0 {
            return Err("El monto debe ser mayor a 0".to_owned());
        }
        if from == to {
            return Err("Las cuentas de origen y destino deben ser distintas".to_owned());
        }
        let from_account = self
            .accounts
            .iter()
            .find(|a| a.id == from)
            .ok_or("Cuenta de origen no encontrada")?;
        if from_account.balance_cents < amount_cents {
            return Err("Saldo insuficiente en la cuenta de origen".to_owned());
        }
        let currency =
            Currency::new(DEFAULT_CURRENCY).map_err(|_| "Moneda USD inválida".to_owned())?;
        let new = NewTransfer {
            from_account_id: from,
            to_account_id: to,
            amount_cents,
            currency,
            note: note.clone().filter(|n| !n.trim().is_empty()),
        };
        new.validate()
            .map_err(|e| format!("Validación falló: {:?}", e))?;
        let result = self
            .repo
            .lock()
            .map_err(|_| "No se pudo acceder a la base de datos".to_owned())
            .and_then(|repo| repo.insert_transfer(&new).map_err(|e| format!("{:?}", e)));
        match result {
            Ok(id) => {
                self.log_activity(
                    ActivityKind::Transfer,
                    id.get(),
                    note.unwrap_or_else(|| "Transferencia".to_owned()),
                    amount_cents,
                    Some("USD"),
                );
                self.refresh();
                Ok(())
            }
            Err(msg) => Err(msg),
        }
    }

    fn api_topup_card(
        &mut self,
        from_account: AccountId,
        to_card: CardId,
        amount_cents: i64,
        note: Option<String>,
    ) -> Result<(), String> {
        if amount_cents <= 0 {
            return Err("El monto debe ser mayor a 0".to_owned());
        }
        let account = self
            .accounts
            .iter()
            .find(|a| a.id == from_account)
            .ok_or("Cuenta de origen no encontrada")?;
        if account.balance_cents < amount_cents {
            return Err("Saldo insuficiente en la cuenta".to_owned());
        }
        let currency =
            Currency::new(DEFAULT_CURRENCY).map_err(|_| "Moneda USD inválida".to_owned())?;
        let new = NewCardTopUp {
            from_account_id: from_account,
            to_card_id: to_card,
            amount_cents,
            currency,
            note: note.clone().filter(|n| !n.trim().is_empty()),
        };
        new.validate()
            .map_err(|e| format!("Validación falló: {:?}", e))?;
        let result = self
            .repo
            .lock()
            .map_err(|_| "No se pudo acceder a la base de datos".to_owned())
            .and_then(|repo| repo.insert_card_topup(&new).map_err(|e| format!("{:?}", e)));
        match result {
            Ok(id) => {
                self.log_activity(
                    ActivityKind::CardTopUp,
                    id.get(),
                    note.unwrap_or_else(|| "Recarga de tarjeta".to_owned()),
                    amount_cents,
                    Some("USD"),
                );
                self.refresh();
                Ok(())
            }
            Err(msg) => Err(msg),
        }
    }

    fn api_set_account_balance(&mut self, id: AccountId, balance_cents: i64) -> Result<(), String> {
        if balance_cents < 0 {
            return Err("El saldo no puede ser negativo".to_owned());
        }
        let exists = self.accounts.iter().any(|a| a.id == id);
        if !exists {
            return Err("Cuenta no encontrada".to_owned());
        }
        let result = self
            .repo
            .lock()
            .map_err(|_| "No se pudo acceder a la base de datos".to_owned())
            .and_then(|repo| {
                repo.update_account_balance(id, balance_cents)
                    .map_err(|e| format!("{:?}", e))
            });
        match result {
            Ok(true) => {
                self.refresh();
                Ok(())
            }
            Ok(false) => Err("Cuenta no encontrada".to_owned()),
            Err(msg) => Err(msg),
        }
    }

    fn api_delete_account(&mut self, id: AccountId) -> Result<(), String> {
        let result = self
            .repo
            .lock()
            .map_err(|_| "No se pudo acceder a la base de datos".to_owned())
            .and_then(|repo| repo.delete_account(id).map_err(|e| format!("{:?}", e)));
        match result {
            Ok(true) => {
                self.refresh();
                Ok(())
            }
            Ok(false) => Err("Cuenta no encontrada".to_owned()),
            Err(msg) => Err(msg),
        }
    }

    fn api_delete_card(&mut self, id: CardId) -> Result<(), String> {
        let result = self
            .repo
            .lock()
            .map_err(|_| "No se pudo acceder a la base de datos".to_owned())
            .and_then(|repo| repo.delete_card(id).map_err(|e| format!("{:?}", e)));
        match result {
            Ok(true) => {
                self.refresh();
                Ok(())
            }
            Ok(false) => Err("Tarjeta no encontrada".to_owned()),
            Err(msg) => Err(msg),
        }
    }

    fn api_delete_expense(&mut self, id: ExpenseId) -> Result<(), String> {
        let result = self
            .repo
            .lock()
            .map_err(|_| "No se pudo acceder a la base de datos".to_owned())
            .and_then(|repo| repo.delete_expense(id).map_err(|e| format!("{:?}", e)));
        match result {
            Ok(true) => {
                self.refresh();
                Ok(())
            }
            Ok(false) => Err("Gasto no encontrado".to_owned()),
            Err(msg) => Err(msg),
        }
    }

    fn api_delete_income(&mut self, id: IncomeId) -> Result<(), String> {
        let result = self
            .repo
            .lock()
            .map_err(|_| "No se pudo acceder a la base de datos".to_owned())
            .and_then(|repo| repo.delete_income(id).map_err(|e| format!("{:?}", e)));
        match result {
            Ok(true) => {
                self.refresh();
                Ok(())
            }
            Ok(false) => Err("Ingreso no encontrado".to_owned()),
            Err(msg) => Err(msg),
        }
    }

    fn api_delete_payment(&mut self, id: RecurringPaymentId) -> Result<(), String> {
        let result = self
            .repo
            .lock()
            .map_err(|_| "No se pudo acceder a la base de datos".to_owned())
            .and_then(|repo| {
                repo.delete_recurring_payment(id)
                    .map_err(|e| format!("{:?}", e))
            });
        match result {
            Ok(true) => {
                self.refresh();
                Ok(())
            }
            Ok(false) => Err("Pago no encontrado".to_owned()),
            Err(msg) => Err(msg),
        }
    }
}
