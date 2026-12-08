use dioxus::prelude::*;
use finance_core::{AccountId, MovementMethod};

use crate::{components::icon::Icon, state::AppState};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MethodTarget {
    Expense,
    Income,
}

#[component]
pub fn MethodChips(state: Signal<AppState>, target: MethodTarget) -> Element {
    let selected = {
        let snapshot = state.read();
        match target {
            MethodTarget::Expense => snapshot.expense_method,
            MethodTarget::Income => snapshot.income_method,
        }
    };
    let methods: &[MovementMethod] = match target {
        MethodTarget::Expense => &MovementMethod::EXPENSE_ALL,
        MethodTarget::Income => &MovementMethod::ALL,
    };
    rsx! {
        label { class: "field-label", "Tipo de movimiento" }
        div { class: "category-grid two",
            for method in methods.iter().copied() {
                button {
                    class: if selected == method { "chip active" } else { "chip" },
                    onclick: move |_| {
                        let mut state = state.write();
                        match target {
                            MethodTarget::Expense => {
                                state.expense_method = method;
                                if method != MovementMethod::Mixed {
                                    state.split_cash.clear();
                                    state.split_transfer.clear();
                                }
                            }
                            MethodTarget::Income => state.income_method = method,
                        }
                    },
                    Icon { name: method.icon(), class: "chip-icon" }
                    span { "{method.label()}" }
                }
            }
        }
    }
}

#[component]
pub fn AccountPicker(state: Signal<AppState>, target: MethodTarget) -> Element {
    let (selected, options) = {
        let snapshot = state.read();
        let selected = match target {
            MethodTarget::Expense => snapshot.expense_account,
            MethodTarget::Income => snapshot.income_account,
        };
        let options = snapshot
            .accounts
            .iter()
            .map(|account| {
                (
                    account.id.get().to_string(),
                    format!(
                        "{} · {}",
                        account.name,
                        if account.currency.as_str() == "USD" {
                            "USD"
                        } else {
                            "Bs"
                        }
                    ),
                )
            })
            .collect::<Vec<(String, String)>>();
        (selected, options)
    };
    let label = match target {
        MethodTarget::Expense => "Cuenta de origen",
        MethodTarget::Income => "Cuenta de destino",
    };
    let value = selected.map(|id| id.get().to_string()).unwrap_or_default();
    rsx! {
        label { class: "field-label", "{label}" }
        select {
            class: "text-input",
            value: value,
            onchange: move |event| {
                let parsed = event.value().parse::<i64>().ok().map(AccountId::new);
                let mut state = state.write();
                match target {
                    MethodTarget::Expense => state.expense_account = parsed,
                    MethodTarget::Income => state.income_account = parsed,
                }
            },
            option { value: "", "Sin cuenta" },
            for (id, account_label) in options {
                option { value: id, "{account_label}" }
            }
        }
    }
}
