use dioxus::prelude::*;
use finance_core::{AccountId, CardId, format_cents_input};

use crate::state::{AppState, EntryCurrency, raw_digits_from_input};

#[derive(Props, Clone, PartialEq)]
pub struct CardTopUpProps {
    pub state: Signal<AppState>,
}

#[component]
pub fn CardTopUp(props: CardTopUpProps) -> Element {
    let mut state = props.state;
    let snapshot = state.read();
    let feedback = snapshot.feedback.clone();
    let accounts_list: Vec<(i64, String)> = snapshot
        .accounts
        .iter()
        .filter(|a| a.is_active)
        .map(|account| (account.id.get(), account.name.clone()))
        .collect();
    let cards_list: Vec<(i64, String)> = snapshot
        .cards
        .iter()
        .filter(|c| c.is_active)
        .map(|card| (card.id.get(), card.name.clone()))
        .collect();
    let accounts_ref = &accounts_list;
    let cards_ref = &cards_list;
    let from_selected = snapshot.topup_from_account;
    let to_selected = snapshot.topup_to_card;
    let amount = snapshot.topup_amount.clone();
    let currency = snapshot.topup_currency;
    drop(snapshot);

    let currency_label = if currency == EntryCurrency::Ves {
        "Bs"
    } else {
        "USD"
    };

    rsx! {
        div { class: "page",
            div { class: "card",
                h3 { "Recarga a tarjeta" }
                p { class: "muted",
                    "Carga saldo a una tarjeta con saldo propio, por ejemplo el Metro de Caracas SuVe."
                }
                if accounts_list.is_empty() || cards_list.is_empty() {
                    p { class: "muted", "Primero crea al menos una cuenta y una tarjeta." }
                } else {
                    label { class: "field-label", "Cuenta de origen" }
                    select {
                        class: "text-input",
                        value: from_selected.map(|id| id.get().to_string()).unwrap_or_default(),
                        onchange: move |event| {
                            state.write().topup_from_account =
                                event.value().parse::<i64>().ok().map(AccountId::new);
                        },
                        option { value: "", "Selecciona una cuenta" }
                        for (id, name) in accounts_ref {
                            option { value: "{id}", "{name}" }
                        }
                    }
                    label { class: "field-label", "Tarjeta de destino" }
                    select {
                        class: "text-input",
                        value: to_selected.map(|id| id.get().to_string()).unwrap_or_default(),
                        onchange: move |event| {
                            state.write().topup_to_card =
                                event.value().parse::<i64>().ok().map(CardId::new);
                        },
                        option { value: "", "Selecciona una tarjeta" }
                        for (id, name) in cards_ref {
                            option { value: "{id}", "{name}" }
                        }
                    }
                    label { class: "field-label", "Importe ({currency_label})" }
                    input {
                        class: "text-input",
                        value: format_cents_input(&amount, currency.code()),
                        inputmode: "decimal",
                        placeholder: "2000.00",
                        oninput: move |event| { state.write().topup_amount = raw_digits_from_input(&event.value()); },
                    }
                    label { class: "field-label", "Moneda" }
                    select {
                        class: "text-input",
                        value: if currency == EntryCurrency::Ves { "VES" } else { "USD" },
                        onchange: move |event| {
                            state.write().topup_currency = match event.value().as_str() {
                                "VES" => EntryCurrency::Ves,
                                _ => EntryCurrency::Usd,
                            };
                        },
                        option { value: "USD", "USD" }
                        option { value: "VES", "Bs" }
                    }
                    if let Some(message) = feedback.clone() {
                        p { class: "feedback", "{message}" }
                    }
                    button {
                        class: "primary wide",
                        disabled: from_selected.is_none() || to_selected.is_none(),
                        onclick: move |_| state.write().confirm_topup(),
                        "Recargar"
                    }
                    button {
                        class: "secondary wide",
                        onclick: move |_| state.write().cancel_topup(),
                        "Cancelar"
                    }
                }
            }
        }
    }
}
