use dioxus::prelude::*;
use finance_core::format_cents_input;

use crate::{
    components::icon::Icon,
    state::{AppState, EntryCurrency, money_in, raw_digits_from_input},
};

#[derive(Props, Clone, PartialEq)]
pub struct AccountsProps {
    pub state: Signal<AppState>,
}

#[component]
pub fn Accounts(props: AccountsProps) -> Element {
    let mut state = props.state;
    let snapshot = state.read();
    let feedback = snapshot.feedback.clone();
    let show_bank_custom = snapshot.show_bank_custom;
    let bank_custom = snapshot.account_bank_custom.clone();
    let bank_names: Vec<String> = snapshot
        .accounts
        .iter()
        .map(|a| a.bank.clone())
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .collect();
    let accounts_rows: Vec<(i64, String, String, String, &'static str)> = snapshot
        .accounts
        .iter()
        .map(|account| {
            let label = if account.currency.as_str() == "USD" {
                "USD"
            } else {
                "Bs"
            };
            (
                account.id.get(),
                account.name.clone(),
                account.bank.clone(),
                money_in(account.balance_cents, account.currency.as_str()),
                label,
            )
        })
        .collect();
    drop(snapshot);

    let mut show_new_account = use_signal(|| false);

    rsx! {
        div { class: "page",
            // ── Botón principal (ancho completo) ──
            div { class: "stack-buttons",
                button {
                    class: "primary wide",
                    onclick: move |_| {
                        state.write().feedback = None;
                        show_new_account.set(true);
                    },
                    "Registrar cuenta"
                }
            }

            div { class: "card",
                h3 { "Cuentas bancarias" }
                p { class: "muted",
                    "Moví dinero entre tus propias cuentas sin registrarlo como gasto."
                }
                if accounts_rows.is_empty() {
                    p { class: "muted", "Aún no hay cuentas creadas." }
                } else {
                    for (id, name, bank, balance, label) in accounts_rows {
                        div { class: "category-row",
                            Icon { name: "transfer", class: "icon" }
                            span { class: "grow account-meta",
                                strong { "{name}" }
                                small { class: "muted", "{bank} · {label}" }
                            }
                            span { class: "mono",
                                "{balance}"
                            }
                            button {
                                class: "icon-button",
                                aria_label: "Eliminar cuenta",
                                onclick: move |_| state.write().delete_account(
                                    finance_core::AccountId::new(id)
                                ),
                                Icon { name: "delete", class: "icon" }
                            }
                        }
                    }
                }
                if !show_new_account() {
                    if let Some(message) = &feedback {
                        p { class: "feedback", "{message}" }
                    }
                }
            }

            // ── Modal: Nueva cuenta ──
            if show_new_account() {
                div { class: "overlay", role: "dialog", aria_label: "Nueva cuenta",
                    div { class: "modal",
                        h3 { "Nueva cuenta" }

                        div { class: "modal-body",
                            label { class: "field-label", "Nombre de la cuenta" }
                            input {
                                class: "text-input",
                                value: snapshot_account_name(&state),
                                placeholder: "Ej. Cuenta sueldo",
                                maxlength: "80",
                                oninput: move |event| { state.write().account_name = event.value(); },
                            }
                            label { class: "field-label", "Banco" }
                            select {
                                class: "text-input",
                                value: if show_bank_custom { "custom" } else { snapshot_account_bank(&state) },
                                onchange: move |event| {
                                    let val = event.value();
                                    if val == "custom" {
                                        state.write().show_bank_custom = true;
                                    } else {
                                        state.write().show_bank_custom = false;
                                        state.write().account_bank = val;
                                    }
                                },
                                option { value: "custom", "Otro banco…" }
                                option { value: "Banco Venezuela", "Banco Venezuela" }
                                option { value: "Banco Tesoro", "Banco Tesoro" }
                                option { value: "Banco Mercantil", "Banco Mercantil" }
                                option { value: "Banco Provincial", "Banco Provincial" }
                                option { value: "Banesco", "Banesco" }
                                for bank in &bank_names {
                                    option { value: "{bank}", "{bank}" }
                                }
                            }
                            if show_bank_custom {
                                label { class: "field-label", "Nombre del banco" }
                                input {
                                    class: "text-input",
                                    value: bank_custom,
                                    placeholder: "Ej. Banco Mercantil",
                                    maxlength: "80",
                                    oninput: move |event| { state.write().account_bank_custom = event.value(); },
                                }
                            }
                            label { class: "field-label", "Moneda" }
                            select {
                                class: "text-input",
                                value: if snapshot_account_currency(&state) == EntryCurrency::Ves { "VES" } else { "USD" },
                                onchange: move |event| {
                                    state.write().account_currency = match event.value().as_str() {
                                        "VES" => EntryCurrency::Ves,
                                        _ => EntryCurrency::Usd,
                                    };
                                },
                                option { value: "USD", "USD" }
                                option { value: "VES", "Bs" }
                            }
                            label { class: "field-label", "Saldo inicial (ej. 100.00)" }
                            input {
                                class: "text-input",
                                value: format_cents_input(&snapshot_account_balance(&state), snapshot_account_currency_code(&state)),
                                inputmode: "decimal",
                                placeholder: "100.00",
                                oninput: move |event| { state.write().account_balance = raw_digits_from_input(&event.value()); },
                            }
                            if let Some(message) = &feedback {
                                p { class: "feedback", "{message}" }
                            }
                            button {
                                class: "primary wide",
                                onclick: move |_| {
                                    if state.write().add_account() {
                                        show_new_account.set(false);
                                    }
                                },
                                "Crear cuenta"
                            }
                            button {
                                class: "secondary wide",
                                onclick: move |_| {
                                    state.write().feedback = None;
                                    show_new_account.set(false);
                                },
                                "Cancelar"
                            }
                        }
                    }
                }
            }
        }
    }
}

fn snapshot_account_name(state: &Signal<AppState>) -> String {
    state.read().account_name.clone()
}
fn snapshot_account_bank(state: &Signal<AppState>) -> String {
    state.read().account_bank.clone()
}
fn snapshot_account_currency(state: &Signal<AppState>) -> EntryCurrency {
    state.read().account_currency
}
fn snapshot_account_balance(state: &Signal<AppState>) -> String {
    state.read().account_balance.clone()
}
fn snapshot_account_currency_code(state: &Signal<AppState>) -> &'static str {
    state.read().account_currency.code()
}
