use chrono::Local;
use dioxus::prelude::*;
use finance_core::{ActivityKind, TransferId, ves_to_usd};

use crate::{
    components::icon::Icon,
    state::{AppState, View, format_activity_moment, format_date, money_in, money_usd, money_ves},
};

#[derive(Props, Clone, PartialEq)]
pub struct ActivityProps {
    pub state: Signal<AppState>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActivityFilter {
    All,
    Expense,
    Income,
    Payment,
}

fn icon_for_kind(kind: ActivityKind) -> &'static str {
    if kind == ActivityKind::ExpenseRefunded {
        return "repeat";
    }
    if kind.is_expense() {
        "expense"
    } else if kind.is_income() {
        "income"
    } else {
        "payments"
    }
}

#[allow(clippy::type_complexity)]
#[component]
pub fn Activity(props: ActivityProps) -> Element {
    let mut app_state = props.state;
    let mut filter = use_signal(|| ActivityFilter::All);
    let snapshot = app_state.read();
    let entries: Vec<_> = snapshot.activity.clone();
    drop(snapshot);

    let selected = filter();
    let filtered_entries: Vec<_> = entries
        .into_iter()
        .filter(|entry| match selected {
            ActivityFilter::All => true,
            ActivityFilter::Expense => entry.kind.is_expense(),
            ActivityFilter::Income => entry.kind.is_income(),
            ActivityFilter::Payment => entry.kind.is_payment(),
        })
        .collect();

    let mut grouped: Vec<(
        String,
        Vec<(
            finance_core::ActivityEntry,
            Option<(String, i64)>,
            Option<String>,
            Option<String>,
        )>,
    )> = Vec::new();
    let state_read = app_state.read();
    for entry in filtered_entries {
        let day = format_date(entry.occurred_at.with_timezone(&Local).date_naive());
        let account_info = state_read.account_for_activity(&entry);
        let rate = state_read
            .rate_for(entry.occurred_at.with_timezone(&Local).date_naive())
            .map(|(_, r)| r);
        let (original_display, converted_display) = match entry.currency.as_deref() {
            Some("VES") => {
                let original = money_in(entry.amount_cents, "VES");
                let converted = rate
                    .and_then(|r| ves_to_usd(entry.amount_cents, r))
                    .map(money_usd);
                (Some(original), converted)
            }
            _ => {
                let original = money_usd(entry.amount_cents);
                let converted = rate.and_then(|r| money_ves(entry.amount_cents, r));
                (Some(original), converted)
            }
        };
        if grouped.last().is_none_or(|(last_day, _)| last_day != &day) {
            grouped.push((day, Vec::new()));
        }
        grouped.last_mut().expect("grupo activo").1.push((
            entry,
            account_info,
            original_display,
            converted_display,
        ));
    }
    drop(state_read);

    let currency_code = "VES";

    rsx! {
        div { class: "page",
            div { class: "card",
                h3 { "Historial de actividad" }
                p { class: "muted",
                    "Registro de altas, cambios y borrados de gastos, ingresos y pagos."
                }
                div { class: "row-buttons",
                    for (value, label) in [
                        (ActivityFilter::All, "Todos"),
                        (ActivityFilter::Expense, "Gastos"),
                        (ActivityFilter::Income, "Ingresos"),
                        (ActivityFilter::Payment, "Pagos"),
                    ] {
                        button {
                            class: if filter() == value { "chip active" } else { "chip" },
                            onclick: move |_| filter.set(value),
                            "{label}"
                        }
                    }
                }
            }

            if grouped.is_empty() {
                div { class: "card",
                    p { class: "muted", "Todavía no hay acciones registradas." }
                }
            } else {
                for (day, items) in grouped {
                    div { class: "card",
                        h3 { "{day}" }
                        for (entry, account_info, original_display, converted_display) in items {
                            div { class: "expense-row activity-row",
                                div { class: "expense-icon",
                                    Icon { name: icon_for_kind(entry.kind), class: "row-icon" }
                                }
                                div { class: "expense-info",
                                    strong { "{entry.kind.label()}" }
                                    small { class: "muted", "{entry.summary}" }
                                }
                                div { class: "expense-amounts",
                                    if let Some(original) = &original_display {
                                        span { class: "expense-amount", "{original}" }
                                    }
                                    if let Some(converted) = &converted_display {
                                        small { class: "muted", "({converted})" }
                                    }
                                    if let Some((account_name, account_balance)) = account_info {
                                        small { class: "muted balance-after",
                                            "{account_name}: {money_in(account_balance, currency_code)}"
                                        }
                                    }
                                }
                                small { class: "muted",
                                    {format_activity_moment(entry.occurred_at)
                                        .split_once(' ')
                                        .map(|(_, time)| time.to_owned())
                                        .unwrap_or_default()}
                                }
                                if entry.kind == ActivityKind::Transfer {
                                    div { class: "expense-actions",
                                        button {
                                            class: "icon-button",
                                            aria_label: "Editar transferencia",
                                            onclick: move |_| {
                                                app_state.write().begin_edit_transfer(TransferId::new(entry.entity_id));
                                                app_state.write().set_view(View::Transfer);
                                            },
                                            Icon { name: "edit", class: "icon" }
                                        }
                                        button {
                                            class: "icon-button",
                                            aria_label: "Eliminar transferencia",
                                            onclick: move |_| {
                                                app_state.write().remove_transfer(TransferId::new(entry.entity_id));
                                            },
                                            Icon { name: "close", class: "icon" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
