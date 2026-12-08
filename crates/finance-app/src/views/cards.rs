use dioxus::prelude::*;
use finance_core::format_cents_input;

use crate::{
    components::icon::Icon,
    state::{AppState, EntryCurrency, money_in, raw_digits_from_input},
};

#[derive(Props, Clone, PartialEq)]
pub struct CardsProps {
    pub state: Signal<AppState>,
}

#[component]
pub fn Cards(props: CardsProps) -> Element {
    let mut state = props.state;
    let snapshot = state.read();
    let feedback = snapshot.feedback.clone();
    let cards_rows: Vec<(i64, String, String, String, &'static str)> = snapshot
        .cards
        .iter()
        .map(|card| {
            let label = if card.currency.as_str() == "USD" {
                "USD"
            } else {
                "Bs"
            };
            (
                card.id.get(),
                card.name.clone(),
                card.provider.clone(),
                money_in(card.balance_cents, card.currency.as_str()),
                label,
            )
        })
        .collect();
    drop(snapshot);

    rsx! {
        div { class: "page",
            div { class: "card",
                h3 { "Tarjetas y billeteras" }
                p { class: "muted",
                    "Tarjetas con saldo propio, como el Metro de Caracas SuVe."
                }
                if cards_rows.is_empty() {
                    p { class: "muted", "Aún no hay tarjetas creadas." }
                } else {
                    for (id, name, provider, balance, label) in cards_rows {
                        div { class: "category-row",
                            Icon { name: "card", class: "icon" }
                            span { class: "grow account-meta",
                                strong { "{name}" }
                                small { class: "muted", "{provider} · {label}" }
                            }
                            span { class: "mono",
                                "{balance}"
                            }
                            button {
                                class: "icon-button",
                                aria_label: "Eliminar tarjeta",
                                onclick: move |_| state.write().delete_card(
                                    finance_core::CardId::new(id)
                                ),
                                Icon { name: "delete", class: "icon" }
                            }
                        }
                    }
                }
            }

            div { class: "card",
                h3 { "Nueva tarjeta" }
                label { class: "field-label", "Nombre de la tarjeta" }
                input {
                    class: "text-input",
                    value: snapshot_card_name(&state),
                    placeholder: "Ej. SuVe Metro",
                    maxlength: "80",
                    oninput: move |event| { state.write().card_name = event.value(); },
                }
                label { class: "field-label", "Proveedor" }
                input {
                    class: "text-input",
                    value: snapshot_card_provider(&state),
                    placeholder: "Ej. Metro de Caracas",
                    maxlength: "80",
                    oninput: move |event| { state.write().card_provider = event.value(); },
                }
                label { class: "field-label", "Moneda" }
                select {
                    class: "text-input",
                    value: if snapshot_card_currency(&state) == EntryCurrency::Ves { "VES" } else { "USD" },
                    onchange: move |event| {
                        state.write().card_currency = match event.value().as_str() {
                            "VES" => EntryCurrency::Ves,
                            _ => EntryCurrency::Usd,
                        };
                    },
                    option { value: "USD", "USD" }
                    option { value: "VES", "Bs" }
                }
                label { class: "field-label", "Saldo inicial (ej. 50.00)" }
                input {
                    class: "text-input",
                    value: format_cents_input(&snapshot_card_balance(&state), snapshot_card_currency_code(&state)),
                    inputmode: "decimal",
                    placeholder: "50.00",
                    oninput: move |event| { state.write().card_balance = raw_digits_from_input(&event.value()); },
                }
                if let Some(message) = feedback.clone() {
                    p { class: "feedback", "{message}" }
                }
                button { class: "primary wide", onclick: move |_| state.write().add_card(),
                    "Crear tarjeta"
                }
            }
        }
    }
}

fn snapshot_card_name(state: &Signal<AppState>) -> String {
    state.read().card_name.clone()
}
fn snapshot_card_provider(state: &Signal<AppState>) -> String {
    state.read().card_provider.clone()
}
fn snapshot_card_currency(state: &Signal<AppState>) -> EntryCurrency {
    state.read().card_currency
}
fn snapshot_card_balance(state: &Signal<AppState>) -> String {
    state.read().card_balance.clone()
}
fn snapshot_card_currency_code(state: &Signal<AppState>) -> &'static str {
    state.read().card_currency.code()
}
