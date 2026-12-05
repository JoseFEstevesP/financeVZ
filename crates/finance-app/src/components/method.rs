use dioxus::prelude::*;
use finance_core::MovementMethod;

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
