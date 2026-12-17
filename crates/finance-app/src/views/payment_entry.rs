use dioxus::prelude::*;

use crate::{
    components::icon::{Icon, icon_for_category},
    state::{AppState, money_usd, money_ves},
};

#[derive(Props, Clone, PartialEq)]
pub struct PaymentEntryProps {
    pub state: Signal<AppState>,
}

/// Datos precargados para una fila del historial de pagos por día.
struct PaymentRow {
    name: String,
    amount_usd: String,
    converted: Option<String>,
    kind: String,
    time: String,
}

/// Historial de pagos registrados, agrupados por día. Los botones y modales
/// de registro viven en `views/payments.rs`.
#[component]
pub fn PaymentEntry(props: PaymentEntryProps) -> Element {
    let state = props.state;
    let snapshot = state.read();

    // ── Historial por día: precalcular todo antes del RSX ──
    let payments_by_day = snapshot.payments_by_day();
    let payment_days: Vec<(String, Vec<PaymentRow>, i64)> = payments_by_day
        .into_iter()
        .map(|(day, payments)| {
            let total: i64 = payments.iter().map(|e| e.amount.cents()).sum();
            let rows: Vec<PaymentRow> = payments
                .into_iter()
                .map(|payment| {
                    let rate = payment.due_date.and_then(|d| snapshot.rate_value_for(d));
                    let converted = rate.map(|r| money_ves(payment.amount.cents(), r));
                    let kind_label = match payment.kind {
                        finance_core::RecurringKind::Payment => "Pago",
                        finance_core::RecurringKind::Expense => "Gasto recurrente",
                    };
                    PaymentRow {
                        name: payment.name.clone(),
                        amount_usd: money_usd(payment.amount.cents()),
                        converted: converted.flatten(),
                        kind: kind_label.to_owned(),
                        time: payment
                            .due_date
                            .map(|d| d.format("%d/%m/%Y").to_string())
                            .unwrap_or_else(|| "--/--/----".to_owned()),
                    }
                })
                .collect();
            (day, rows, total)
        })
        .collect();
    drop(snapshot);

    rsx! {
        div { class: "page",
            if payment_days.is_empty() {
                div { class: "card",
                    p { class: "muted", "Todavía no hay pagos registrados." }
                }
            } else {
                for (day, rows, total_day_cents) in payment_days {
                    div { class: "card",
                        h3 { "{day}" }
                        for row in rows {
                            div { class: "expense-row",
                                div { class: "expense-icon",
                                    Icon { name: icon_for_category(&row.name, None), class: "row-icon" }
                                }
                                div { class: "expense-info",
                                    strong { "{row.name}" }
                                    small { class: "muted", "{row.kind}" }
                                }
                                div { class: "expense-amounts",
                                    span { class: "expense-amount", "{row.amount_usd}" }
                                    if let Some(converted) = &row.converted {
                                        small { class: "muted", "({converted})" }
                                    }
                                }
                                small { class: "muted", "{row.time}" }
                            }
                        }
                        div { class: "muted", "Total del día: {money_usd(total_day_cents)}" }
                    }
                }
            }
        }
    }
}
