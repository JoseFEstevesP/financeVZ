use chrono::Datelike;
use dioxus::prelude::*;

use crate::{
    components::{
        charts::Donut,
        icon::{Icon, icon_for_category},
    },
    state::{
        AppState, EntryCurrency, View, display_ves, format_date, money_in, money_usd, money_ves,
        payment_status_text,
    },
};

#[derive(Props, Clone, PartialEq)]
pub struct HomeProps {
    pub state: Signal<AppState>,
    pub go_add: EventHandler<()>,
}

struct RecentRow {
    id: finance_core::ExpenseId,
    icon: &'static str,
    category: String,
    date: String,
    method: String,
    amount: String,
    secondary: Option<String>,
    evidence: Option<String>,
    balance_after: i64,
}

#[component]
pub fn Home(props: HomeProps) -> Element {
    let mut app_state = props.state;
    let state = app_state.read();
    let month_total = state.month_total();
    let month_income = state.month_income_total();
    let balance = state.month_balance();
    let total_balance = state.all_time_balance();
    let rate = state.exchange_rate_cents;
    let accounts = state.accounts.clone();
    let due = state.due_payments();
    let pending = state.home_pending_payments();
    let report = state.report();
    // Balance after each recent expense: total actual menos movimientos más nuevos.
    let recent_expenses = state.recent(6);
    let mut movements: Vec<(
        chrono::NaiveDate,
        chrono::DateTime<chrono::FixedOffset>,
        i64,
    )> = Vec::new();
    for e in &state.expenses {
        movements.push((e.local_date, e.spent_at, -e.amount.cents()));
    }
    for i in &state.incomes {
        movements.push((i.local_date, i.received_at, i.amount.cents()));
    }
    movements.sort_by(|a, b| b.1.cmp(&a.1).then(b.0.cmp(&a.0)));
    let recent: Vec<RecentRow> = recent_expenses
        .iter()
        .map(|expense| {
            let category = state.category_of(expense.category_id);
            let cents = expense.amount.cents();
            let expense_rate = expense
                .rate_cents
                .or_else(|| state.rate_value_for(expense.local_date))
                .unwrap_or(rate);
            // balance after this expense: total_balance minus movements that are strictly newer
            let mut bal_after = total_balance;
            for m in &movements {
                if m.1 > expense.spent_at || (m.1 == expense.spent_at && m.0 > expense.local_date) {
                    bal_after -= m.2;
                } else {
                    break;
                }
            }
            // but the expense itself is in movements; ensure we count "after this expense" as including it
            // simpler: balance after = bal_after (we subtracted newer). That means state after this expense applied.
            RecentRow {
                id: expense.id,
                icon: icon_for_category(
                    category
                        .map(|category| category.name.as_str())
                        .unwrap_or("Otros"),
                    category.and_then(|category| category.icon.as_deref()),
                ),
                category: category
                    .map(|category| category.name.clone())
                    .unwrap_or_else(|| "Otros".into()),
                date: format_date(expense.local_date),
                method: app_state
                    .read()
                    .account_display_name(expense.account_id)
                    .map(|name| format!("{} · {name}", expense.method.label()))
                    .unwrap_or_else(|| expense.method.label().to_owned()),
                amount: money_usd(cents),
                secondary: display_ves(
                    cents,
                    expense_rate,
                    expense.original_amount_cents,
                    expense.original_currency.as_deref(),
                ),
                evidence: expense.evidence_path.clone(),
                balance_after: bal_after,
            }
        })
        .collect();
    let segments = report
        .as_ref()
        .map(|report| report.by_category.clone())
        .unwrap_or_default();
    let chart_total = report
        .as_ref()
        .map(|report| report.total.cents())
        .unwrap_or(0);
    let balance_class = if balance >= 0 {
        "balance-positive"
    } else {
        "balance-negative"
    };
    let month_total_ves = state
        .month_total_ves(rate)
        .or_else(|| money_ves(month_total, rate));
    let month_income_ves = state
        .month_income_total_ves(rate)
        .or_else(|| money_ves(month_income, rate));
    let rate_label = state.latest_rate_label();
    let total_pending_usd: i64 = state
        .pending_incomes
        .iter()
        .map(|item| match item.currency {
            EntryCurrency::Usd => item.amount_cents,
            EntryCurrency::Ves => state.convert_amount(item.amount_cents, rate).unwrap_or(0),
        })
        .sum();
    let pending_incomes_home = state.pending_incomes.clone();
    drop(state);

    rsx! {
        div { class: "page",
            if !due.is_empty() {
                div { class: "alert",
                    strong { "Pagos por hacer: {due.len()}" }
                    for (payment, status) in due.iter().take(2) {
                        div { class: "alert-row",
                            span { class: "grow", "{payment.name}" }
                            span { "{payment_status_text(*status)}" }
                        }
                    }
                    button {
                        class: "link",
                        onclick: move |_| app_state.write().set_view(View::Payments),
                        "Ver pagos →"
                    }
                }
            }

            div { class: "hero",
                span { class: "muted", "Gastos de este mes" }
                h2 { class: "amount", "{money_usd(month_total)}" }
                if let Some(ves) = month_total_ves.clone() {
                    p { class: "secondary-amount", "{ves}" }
                }
                div { class: "row-buttons",
                    button { class: "primary", onclick: move |_| props.go_add.call(()), "+ Añadir gasto" }
                }
            }

            div { class: "hero compact",
                span { class: "muted", "Ingresos de este mes" }
                h2 { class: "amount", "{money_usd(month_income)}" }
                if let Some(ves) = month_income_ves.clone() {
                    p { class: "secondary-amount", "{ves}" }
                }
                div { class: "row-buttons",
                    button { class: "primary", onclick: move |_| app_state.write().set_view(View::IncomeEntry),
                        "+ Añadir ingreso"
                    }
                    button { class: "chip", onclick: move |_| app_state.write().set_view(View::IncomeEntry),
                        "Ver ingresos"
                    }
                }
            }

            div { class: "card",
                h3 { "Resumen" }
                div { class: "summary-grid",
                    div {
                        span { class: "muted", "Ingresos (mes)" }
                        strong { "{money_usd(month_income)}" }
                    }
                    div {
                        span { class: "muted", "Gastos (mes)" }
                        strong { "{money_usd(month_total)}" }
                    }
                    div {
                        span { class: "muted", "Balance (mes)" }
                        strong { class: balance_class, "{money_usd(balance)}" }
                    }
                    for account in accounts.iter() {
                        div {
                            span { class: "muted", "{account.name}" }
                            strong { "{money_in(account.balance_cents, account.currency.as_str())}" }
                        }
                    }
                }
                button {
                    class: "link",
                    onclick: move |_| app_state.write().set_view(View::IncomeEntry),
                    "Ver ingresos →"
                }
            }

            div { class: "card",
                h3 { "Pagos pendientes" }
                if pending.is_empty() {
                    p { class: "muted", "No tienes pagos pendientes." }
                } else {
                    for (payment, status) in pending.iter() {
                        {
                            let detail = if payment.no_due_date {
                                "Sin fecha de vencimiento".to_owned()
                            } else {
                                let today = chrono::Local::now().date_naive();
                                let due = payment.due_date(today.year(), today.month());
                                format!("{} · {}", format_date(due), payment_status_text(*status))
                            };
                            let amount_cents = payment.remaining_cents();
                            let amount = money_usd(amount_cents);
                            let show_original = amount_cents == payment.amount.cents();
                            let secondary = display_ves(
                                amount_cents,
                                rate,
                                if show_original {
                                    payment.original_amount_cents
                                } else {
                                    None
                                },
                                if show_original {
                                    payment.original_currency.as_deref()
                                } else {
                                    None
                                },
                            )
                            .or_else(|| money_ves(amount_cents, rate));
                            rsx! {
                                div { class: "expense-row",
                                    div { class: "expense-icon",
                                        Icon { name: "payments", class: "row-icon" }
                                    }
                                    div { class: "expense-info",
                                        strong { "{payment.name}" }
                                        small { class: "muted", "{detail}" }
                                    }
                                    div { class: "expense-amounts",
                                        span { class: "expense-amount", "{amount}" }
                                        if let Some(secondary) = secondary {
                                            small { class: "muted", "{secondary}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    button {
                        class: "link",
                        onclick: move |_| app_state.write().set_view(View::Payments),
                        "Ver pagos →"
                    }
                }
            }

            div { class: "card",
                h3 { "Cobros por recibir" }
                if pending_incomes_home.is_empty() {
                    p { class: "muted", "No tienes cobros pendientes." }
                } else {
                    p { class: "muted", "Total pendiente: {money_usd(total_pending_usd)}" }
                    for item in pending_incomes_home.iter().take(3) {
                        div { class: "expense-row",
                            div { class: "expense-icon",
                                Icon { name: "income", class: "row-icon" }
                            }
                            div { class: "expense-info",
                                strong { "{item.name}" }
                                small { class: "muted", "{item.currency.code()} · {item.method.label()}" }
                            }
                            div { class: "expense-amounts",
                                span { class: "expense-amount", "{crate::state::money_in(item.amount_cents, item.currency.code())}" }
                            }
                        }
                    }
                    if pending_incomes_home.len() > 3 {
                        p { class: "muted", "y {pending_incomes_home.len() - 3} más…" }
                    }
                    button {
                        class: "link",
                        onclick: move |_| app_state.write().set_view(View::Payments),
                        "Ver cobros →"
                    }
                }
            }

            div { class: "card",
                h3 { "Tasa de cambio" }
                p { class: "muted", "{rate_label}" }
                p { class: "muted",
                    "Los importes se guardan en USD. Los bolívares son solo una referencia visual calculada con la tasa vigente en la fecha de cada movimiento."
                }
            }

            div { class: "card",
                h3 { "Más opciones" }
                div { class: "row-buttons",
                    button {
                        class: "chip",
                        onclick: move |_| app_state.write().set_view(View::Search),
                        Icon { name: "search", class: "chip-icon" }
                        span { "Buscar movimientos" }
                    }
                    button {
                        class: "chip",
                        onclick: move |_| app_state.write().set_view(View::Activity),
                        Icon { name: "note", class: "chip-icon" }
                        span { "Historial de actividad" }
                    }
                }
            }

            div { class: "card",
                h3 { "Distribución total" }
                if segments.is_empty() {
                    p { class: "muted", "Aún no hay gastos registrados." }
                } else {
                    div { class: "donut-wrap",
                        Donut { items: segments.clone(), total: chart_total }
                    }
                    div { class: "legend",
                        for item in segments.iter().take(4) {
                            div { class: "legend-row",
                                span { class: "dot", style: "background: {item.category.color};" }
                                span { class: "legend-name", "{item.category.name}" }
                                span { class: "legend-value", "{item.percentage as i32}%" }
                            }
                        }
                    }
                }
            }

            div { class: "card",
                h3 { "Últimos gastos" }
                if recent.is_empty() {
                    p { class: "muted", "Tus gastos aparecerán aquí." }
                } else {
                    for expense in recent {
                        div { class: "expense-row",
                            div { class: "expense-icon", Icon { name: expense.icon, class: "row-icon" } }
                            div { class: "expense-info",
                                strong { "{expense.category}" }
                                small { class: "muted",
                                    "{expense.date} · {expense.method}"
                                    if let Some(path) = expense.evidence {
                                        button {
                                            class: "icon-button",
                                            aria_label: "Ver evidencia",
                                            onclick: move |_| app_state.write().show_evidence(&path),
                                            Icon { name: "paperclip", class: "inline-icon" }
                                        }
                                    }
                                }
                                if let Some(secondary) = expense.secondary {
                                    small { class: "muted", "{secondary}" }
                                }
                            }
                            div { class: "expense-amounts",
                                span { class: "expense-amount", "{expense.amount}" }
                                small { class: "muted balance-after", "Total: {money_usd(expense.balance_after)}" }
                            }
                            div { class: "expense-actions",
                                button {
                                    class: "icon-button",
                                    aria_label: "Devolver gasto",
                                    onclick: move |_| app_state.write().refund_expense(expense.id),
                                    Icon { name: "income", class: "icon" }
                                }
                                button {
                                    class: "icon-button",
                                    aria_label: "Editar gasto",
                                    onclick: move |_| app_state.write().begin_edit_expense(expense.id),
                                    Icon { name: "edit", class: "icon" }
                                }
                                button {
                                    class: "icon-button",
                                    aria_label: "Eliminar gasto",
                                    onclick: move |_| app_state.write().request_remove_expense(expense.id),
                                    Icon { name: "close", class: "icon" }
                                }
                            }
                        }
                    }
                }
                button {
                    class: "link",
                    onclick: move |_| app_state.write().set_view(View::Reports),
                    "Ver reportes →"
                }
            }
        }
    }
}
