use dioxus::prelude::*;

use crate::{
    components::icon::{Icon, icon_for_category},
    state::{AppState, View, display_ves, format_date, money_usd, money_ves},
};

#[derive(Props, Clone, PartialEq)]
pub struct IncomeProps {
    pub state: Signal<AppState>,
}

#[component]
pub fn Incomes(props: IncomeProps) -> Element {
    let mut app_state = props.state;
    let state = app_state.read();
    let rate = state.exchange_rate_cents;
    let income_total = state.month_income_total();
    let expense_total = state.month_total();
    let balance = state.month_balance();
    let recent = state.income_recent(30);
    let month_income_total_ves = state
        .month_income_total_ves(rate)
        .or_else(|| money_ves(income_total, rate));
    let rows: Vec<_> = recent
        .iter()
        .map(|income| {
            let category = state.income_category_of(income.category_id);
            let cents = income.amount.cents();
            let income_rate = income
                .rate_cents
                .or_else(|| state.rate_value_for(income.local_date))
                .unwrap_or(rate);
            (
                income.id,
                icon_for_category(
                    category
                        .map(|category| category.name.as_str())
                        .unwrap_or("Ingresos"),
                    category.and_then(|category| category.icon.as_deref()),
                ),
                category
                    .map(|category| category.name.clone())
                    .unwrap_or_else(|| "Otros".into()),
                income.note.clone(),
                format_date(income.local_date),
                app_state
                    .read()
                    .account_display_name(income.account_id)
                    .map(|name| format!("{} · {name}", income.method.label()))
                    .unwrap_or_else(|| income.method.label().to_owned()),
                money_usd(cents),
                display_ves(
                    cents,
                    income_rate,
                    income.original_amount_cents,
                    income.original_currency.as_deref(),
                ),
            )
        })
        .collect();
    drop(state);

    let balance_class = if balance >= 0 {
        "balance-positive"
    } else {
        "balance-negative"
    };

    rsx! {
        div { class: "page",
            div { class: "hero compact",
                span { class: "muted", "Ingresos de este mes" }
                h2 { class: "amount", "{money_usd(income_total)}" }
                if let Some(ves) = month_income_total_ves.clone() {
                    p { class: "secondary-amount", "{ves}" }
                }
                div { class: "summary-grid",
                    div {
                        span { class: "muted", "Ingresos" }
                        strong { "{money_usd(income_total)}" }
                    }
                    div {
                        span { class: "muted", "Gastos" }
                        strong { "{money_usd(expense_total)}" }
                    }
                    div {
                        span { class: "muted", "Balance" }
                        strong { class: balance_class, "{money_usd(balance)}" }
                    }
                }
                button {
                    class: "primary",
                    onclick: move |_| app_state.write().set_view(View::AddIncome),
                    "+ Añadir ingreso"
                }
            }

            div { class: "card",
                h3 { "Últimos ingresos" }
                if rows.is_empty() {
                    p { class: "muted", "Tus ingresos aparecerán aquí." }
                } else {
                    for (id, icon, category, note, date, method, amount, secondary) in rows {
                        div { class: "expense-row",
                            div { class: "expense-icon", Icon { name: icon, class: "row-icon" } }
                            div { class: "expense-info",
                                strong { "{category}" }
                                if let Some(note) = note {
                                    small { class: "muted", "{note}" }
                                }
                                small { class: "muted", "{date} · {method}" }
                                if let Some(secondary) = secondary {
                                    small { class: "muted", "{secondary}" }
                                }
                            }
                            span { class: "expense-amount", "{amount}" }
                            button {
                                class: "icon-button",
                                aria_label: "Editar ingreso",
                                onclick: move |_| app_state.write().begin_edit_income(id),
                                Icon { name: "edit", class: "icon" }
                            }
                            button {
                                class: "icon-button",
                                aria_label: "Eliminar ingreso",
                                onclick: move |_| app_state.write().request_remove_income(id),
                                Icon { name: "delete", class: "icon" }
                            }
                        }
                    }
                }
            }
        }
    }
}
